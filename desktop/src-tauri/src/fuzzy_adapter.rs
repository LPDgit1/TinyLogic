//! Thin DTO adapter for the continuous fuzzy backend.
//!
//! This module deliberately does not reuse finite `TruthValueId` or matrix
//! coordinates. Fuzzy families are defined by equations over checked `f64`
//! degrees, and all grid results are explicitly finite samples.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tinylogic::ast::TruthConstant;
use tinylogic::evaluator::fuzzy as fuzzy_evaluator;
use tinylogic::evaluator::TraceOperation;
use tinylogic::fuzzy::{FuzzyFamily, FuzzySampleGrid, MAX_FUZZY_GRID_RESOLUTION};
use tinylogic::laboratory as lab;
use tinylogic::symbols::SymbolId;

use crate::service::{command_error, ServiceResult};

const MAX_FUZZY_FAMILIES_PER_SAMPLE: usize = 4;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyFamilyDto {
    pub id: String,
    pub label: String,
    pub description: String,
    pub not: String,
    pub and: String,
    pub or: String,
    pub implies: String,
    pub iff: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyAssignmentDto {
    pub variable: String,
    pub value: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyEvaluationDto {
    pub family: FuzzyFamilyDto,
    pub canonical_source: String,
    pub assignment: Vec<FuzzyAssignmentDto>,
    pub result: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyTraceInputDto {
    pub register: u32,
    pub value: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyTraceStepDto {
    pub instruction_index: usize,
    pub operation: String,
    pub source_label: String,
    pub destination_register: u32,
    pub inputs: Vec<FuzzyTraceInputDto>,
    pub result: f64,
    pub definition: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyTraceDto {
    pub family: FuzzyFamilyDto,
    pub canonical_source: String,
    pub assignment: Vec<FuzzyAssignmentDto>,
    pub steps: Vec<FuzzyTraceStepDto>,
    pub result: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzySampleExtremumDto {
    pub value: f64,
    pub location: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzySampleDto {
    pub family_id: String,
    pub family_label: String,
    pub x_variable: String,
    pub y_variable: Option<String>,
    pub fixed_assignments: BTreeMap<String, f64>,
    pub resolution: usize,
    pub values: Vec<f64>,
    pub sampled_minimum: FuzzySampleExtremumDto,
    pub sampled_maximum: FuzzySampleExtremumDto,
}

pub fn list_fuzzy_families_service() -> Vec<FuzzyFamilyDto> {
    FuzzyFamily::all()
        .into_iter()
        .map(fuzzy_family_dto)
        .collect()
}

pub fn evaluate_fuzzy_formula_service(
    source: &str,
    family_id: &str,
    assignment: Vec<FuzzyAssignmentDtoInput>,
) -> ServiceResult<FuzzyEvaluationDto> {
    let family = parse_family(family_id)?;
    let prepared = prepare(source)?;
    let values = ordered_assignment(prepared.variable_names(), assignment)?;
    let result = fuzzy_evaluator::evaluate(prepared.program(), family, &values)
        .map_err(|error| command_error("invalidFuzzyAssignment", error.to_string()))?;
    Ok(FuzzyEvaluationDto {
        family: fuzzy_family_dto(family),
        canonical_source: prepared.canonical_source(),
        assignment: assignment_dtos(prepared.variable_names(), &values),
        result,
    })
}

pub fn fuzzy_evaluation_trace_service(
    source: &str,
    family_id: &str,
    assignment: Vec<FuzzyAssignmentDtoInput>,
) -> ServiceResult<FuzzyTraceDto> {
    let family = parse_family(family_id)?;
    let prepared = prepare(source)?;
    let values = ordered_assignment(prepared.variable_names(), assignment)?;
    let trace = fuzzy_evaluator::evaluate_with_trace(prepared.program(), family, &values)
        .map_err(|error| command_error("invalidFuzzyAssignment", error.to_string()))?;
    let definition = family.definition();
    Ok(FuzzyTraceDto {
        family: fuzzy_family_dto(family),
        canonical_source: prepared.canonical_source(),
        assignment: assignment_dtos(prepared.variable_names(), &values),
        steps: trace
            .steps
            .into_iter()
            .map(|step| FuzzyTraceStepDto {
                instruction_index: step.instruction_index,
                operation: operation_name(step.operation).to_owned(),
                source_label: source_label(step.operation, prepared.variable_names()),
                destination_register: step.destination.0,
                inputs: step
                    .inputs
                    .into_iter()
                    .map(|input| FuzzyTraceInputDto {
                        register: input.register.0,
                        value: input.value,
                    })
                    .collect(),
                result: step.result,
                definition: operation_definition(step.operation, definition).to_owned(),
            })
            .collect(),
        result: trace.result,
    })
}

pub fn sample_fuzzy_formula_service(
    source: &str,
    family_ids: Vec<String>,
    x_variable: &str,
    y_variable: Option<&str>,
    fixed_assignments: Vec<FuzzyAssignmentDtoInput>,
    resolution: usize,
) -> ServiceResult<Vec<FuzzySampleDto>> {
    if family_ids.is_empty() || family_ids.len() > MAX_FUZZY_FAMILIES_PER_SAMPLE {
        return Err(command_error(
            "invalidFuzzyFamilyCount",
            format!(
                "select between 1 and {MAX_FUZZY_FAMILIES_PER_SAMPLE} fuzzy families for one sample"
            ),
        ));
    }
    if !(2..=MAX_FUZZY_GRID_RESOLUTION).contains(&resolution) {
        return Err(command_error(
            "invalidFuzzyResolution",
            format!("fuzzy sample resolution must be in 2..={MAX_FUZZY_GRID_RESOLUTION} per axis"),
        ));
    }
    let mut unique_families = BTreeSet::new();
    let families = family_ids
        .iter()
        .map(|id| {
            if !unique_families.insert(id.as_str()) {
                return Err(command_error(
                    "duplicateFuzzyFamily",
                    format!("fuzzy family '{id}' was selected more than once"),
                ));
            }
            parse_family(id)
        })
        .collect::<ServiceResult<Vec<_>>>()?;
    let prepared = prepare(source)?;
    let variable_names = prepared.variable_names();
    let x_index = variable_index(variable_names, x_variable)?;
    let y_index = y_variable
        .map(|name| variable_index(variable_names, name))
        .transpose()?;
    if y_index == Some(x_index) {
        return Err(command_error(
            "duplicateFuzzyAxis",
            "fuzzy sample axes must be different variables",
        ));
    }

    let supplied = assignment_map(fixed_assignments)?;
    reject_unknown_variables(variable_names, &supplied)?;
    let mut fixed = Vec::with_capacity(variable_names.len());
    let mut fixed_dto = BTreeMap::new();
    for (index, variable) in variable_names.iter().enumerate() {
        if index == x_index || Some(index) == y_index {
            fixed.push(0.0);
        } else {
            let value = supplied.get(variable).copied().ok_or_else(|| {
                command_error(
                    "missingFuzzyAssignment",
                    format!("fixed fuzzy variable '{variable}' has no assignment"),
                )
            })?;
            validate_input_value(variable, value)?;
            fixed.push(value);
            fixed_dto.insert(variable.clone(), value);
        }
    }

    let x_symbol = symbol_id(x_index)?;
    let y_symbol = y_index.map(symbol_id).transpose()?;
    let grid = FuzzySampleGrid::new(x_symbol, y_symbol, fixed, resolution)
        .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;

    families
        .into_iter()
        .map(|family| {
            let values = grid
                .sample(prepared.program(), family)
                .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;
            let (minimum_index, minimum) = extremum(&values, f64::total_cmp, true)
                .ok_or_else(|| command_error("emptyFuzzySample", "fuzzy sample is empty"))?;
            let (maximum_index, maximum) = extremum(&values, f64::total_cmp, false)
                .ok_or_else(|| command_error("emptyFuzzySample", "fuzzy sample is empty"))?;
            Ok(FuzzySampleDto {
                family_id: family.id().to_owned(),
                family_label: family.name().to_owned(),
                x_variable: x_variable.to_owned(),
                y_variable: y_variable.map(str::to_owned),
                fixed_assignments: fixed_dto.clone(),
                resolution,
                sampled_minimum: FuzzySampleExtremumDto {
                    value: minimum,
                    location: sample_location(&grid, minimum_index, x_variable, y_variable)?,
                },
                sampled_maximum: FuzzySampleExtremumDto {
                    value: maximum,
                    location: sample_location(&grid, maximum_index, x_variable, y_variable)?,
                },
                values,
            })
        })
        .collect()
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyAssignmentDtoInput {
    pub variable: String,
    pub value: f64,
}

fn prepare(source: &str) -> ServiceResult<lab::PreparedFormula> {
    lab::prepare_formula(source).map_err(|error| {
        command_error(
            "formulaPreparationError",
            format!("could not prepare formula for fuzzy evaluation: {error}"),
        )
    })
}

fn parse_family(id: &str) -> ServiceResult<FuzzyFamily> {
    FuzzyFamily::from_id(id)
        .ok_or_else(|| command_error("unknownFuzzyFamily", format!("unknown fuzzy family '{id}'")))
}

fn fuzzy_family_dto(family: FuzzyFamily) -> FuzzyFamilyDto {
    let definition = family.definition();
    FuzzyFamilyDto {
        id: definition.id.to_owned(),
        label: definition.name.to_owned(),
        description: format!(
            "NOT {}; AND {}; OR {}; IMPLIES {}; IFF {}",
            definition.not, definition.and, definition.or, definition.implies, definition.iff
        ),
        not: definition.not.to_owned(),
        and: definition.and.to_owned(),
        or: definition.or.to_owned(),
        implies: definition.implies.to_owned(),
        iff: definition.iff.to_owned(),
    }
}

fn assignment_map(
    assignments: Vec<FuzzyAssignmentDtoInput>,
) -> ServiceResult<BTreeMap<String, f64>> {
    let mut mapped = BTreeMap::new();
    for assignment in assignments {
        if mapped
            .insert(assignment.variable.clone(), assignment.value)
            .is_some()
        {
            return Err(command_error(
                "duplicateFuzzyAssignment",
                format!(
                    "fuzzy assignment variable '{}' occurs more than once",
                    assignment.variable
                ),
            ));
        }
    }
    Ok(mapped)
}

fn ordered_assignment(
    variable_names: &[String],
    assignments: Vec<FuzzyAssignmentDtoInput>,
) -> ServiceResult<Vec<f64>> {
    let supplied = assignment_map(assignments)?;
    reject_unknown_variables(variable_names, &supplied)?;
    variable_names
        .iter()
        .map(|variable| {
            let value = supplied.get(variable).copied().ok_or_else(|| {
                command_error(
                    "missingFuzzyAssignment",
                    format!("fuzzy variable '{variable}' has no assignment"),
                )
            })?;
            validate_input_value(variable, value)?;
            Ok(value)
        })
        .collect()
}

fn reject_unknown_variables(
    variable_names: &[String],
    assignments: &BTreeMap<String, f64>,
) -> ServiceResult<()> {
    if let Some(variable) = assignments
        .keys()
        .find(|variable| !variable_names.contains(variable))
    {
        Err(command_error(
            "unknownFuzzyAssignmentVariable",
            format!("formula has no variable named '{variable}'"),
        ))
    } else {
        Ok(())
    }
}

fn validate_input_value(variable: &str, value: f64) -> ServiceResult<()> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(command_error(
            "invalidFuzzyAssignment",
            format!("fuzzy assignment '{variable}' must be a finite value in [0,1]"),
        ))
    }
}

fn assignment_dtos(names: &[String], values: &[f64]) -> Vec<FuzzyAssignmentDto> {
    names
        .iter()
        .cloned()
        .zip(values.iter().copied())
        .map(|(variable, value)| FuzzyAssignmentDto { variable, value })
        .collect()
}

fn variable_index(names: &[String], variable: &str) -> ServiceResult<usize> {
    names
        .iter()
        .position(|candidate| candidate == variable)
        .ok_or_else(|| {
            command_error(
                "unknownFuzzySampleVariable",
                format!("formula has no variable named '{variable}'"),
            )
        })
}

fn symbol_id(index: usize) -> ServiceResult<SymbolId> {
    u32::try_from(index).map(SymbolId).map_err(|_| {
        command_error(
            "tooManyVariables",
            "fuzzy sample variable index exceeds the compact symbol range",
        )
    })
}

fn sample_location(
    grid: &FuzzySampleGrid,
    index: usize,
    x_variable: &str,
    y_variable: Option<&str>,
) -> ServiceResult<BTreeMap<String, f64>> {
    let (x, y) = grid
        .coordinates(index)
        .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;
    let mut location = BTreeMap::from([(x_variable.to_owned(), x)]);
    if let (Some(name), Some(value)) = (y_variable, y) {
        location.insert(name.to_owned(), value);
    }
    Ok(location)
}

fn extremum(
    values: &[f64],
    compare: impl Fn(&f64, &f64) -> std::cmp::Ordering,
    minimum: bool,
) -> Option<(usize, f64)> {
    values.iter().copied().enumerate().reduce(|left, right| {
        let ordering = compare(&left.1, &right.1);
        if (minimum && ordering.is_le()) || (!minimum && ordering.is_ge()) {
            left
        } else {
            right
        }
    })
}

fn operation_name(operation: TraceOperation) -> &'static str {
    match operation {
        TraceOperation::Constant(_) => "constant",
        TraceOperation::Variable(_) => "variable",
        TraceOperation::Not => "not",
        TraceOperation::And => "and",
        TraceOperation::Or => "or",
        TraceOperation::Implies => "implies",
        TraceOperation::Iff => "iff",
    }
}

fn source_label(operation: TraceOperation, variables: &[String]) -> String {
    match operation {
        TraceOperation::Constant(TruthConstant::False) => "false".to_owned(),
        TraceOperation::Constant(TruthConstant::True) => "true".to_owned(),
        TraceOperation::Variable(variable) => variables
            .get(variable.index())
            .cloned()
            .unwrap_or_else(|| format!("variable {}", variable.0)),
        TraceOperation::Not => "NOT".to_owned(),
        TraceOperation::And => "AND".to_owned(),
        TraceOperation::Or => "OR".to_owned(),
        TraceOperation::Implies => "IMPLIES".to_owned(),
        TraceOperation::Iff => "IFF".to_owned(),
    }
}

fn operation_definition(
    operation: TraceOperation,
    definition: tinylogic::fuzzy::FuzzyFamilyDefinition,
) -> &'static str {
    match operation {
        TraceOperation::Constant(TruthConstant::False) => "0",
        TraceOperation::Constant(TruthConstant::True) => "1",
        TraceOperation::Variable(_) => "assigned degree",
        TraceOperation::Not => definition.not,
        TraceOperation::And => definition.and,
        TraceOperation::Or => definition.or,
        TraceOperation::Implies => definition.implies,
        TraceOperation::Iff => definition.iff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignment(variable: &str, value: f64) -> FuzzyAssignmentDtoInput {
        FuzzyAssignmentDtoInput {
            variable: variable.to_owned(),
            value,
        }
    }

    #[test]
    fn family_inventory_exposes_every_primitive_equation() {
        let families = list_fuzzy_families_service();
        assert_eq!(families.len(), 4);
        assert_eq!(families[0].id, "zadeh-kd");
        assert!(families.iter().all(|family| {
            !family.not.is_empty()
                && !family.and.is_empty()
                && !family.or.is_empty()
                && !family.implies.is_empty()
                && !family.iff.is_empty()
        }));
    }

    #[test]
    fn direct_evaluation_and_trace_keep_fuzzy_values_out_of_finite_dtos() {
        let evaluated = evaluate_fuzzy_formula_service(
            "p & q",
            "lukasiewicz-strong",
            vec![assignment("p", 0.8), assignment("q", 0.6)],
        )
        .expect("fuzzy evaluation");
        assert!((evaluated.result - 0.4).abs() < 1e-12);

        let trace = fuzzy_evaluation_trace_service(
            "p & q",
            "lukasiewicz-strong",
            vec![assignment("p", 0.8), assignment("q", 0.6)],
        )
        .expect("fuzzy trace");
        assert_eq!(trace.result, evaluated.result);
        assert!(trace
            .steps
            .iter()
            .any(|step| step.definition == "max(0,a+b-1)"));
    }

    #[test]
    fn one_round_trip_samples_multiple_families_with_explicit_extrema() {
        let samples = sample_fuzzy_formula_service(
            "p -> q",
            vec!["zadeh-kd".to_owned(), "godel".to_owned()],
            "p",
            Some("q"),
            Vec::new(),
            11,
        )
        .expect("two-family sample");
        assert_eq!(samples.len(), 2);
        assert!(samples.iter().all(|sample| sample.values.len() == 121));
        assert!(samples.iter().all(|sample| {
            sample.sampled_minimum.location.contains_key("p")
                && sample.sampled_maximum.location.contains_key("q")
        }));
    }

    #[test]
    fn invalid_degree_is_rejected_without_clamping() {
        let error = evaluate_fuzzy_formula_service("p", "godel", vec![assignment("p", 1.25)])
            .expect_err("out-of-range value must fail");
        assert_eq!(error.code, "invalidFuzzyAssignment");
    }
}
