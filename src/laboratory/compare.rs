//! Streaming comparison of one compiled formula across independent finite logics.
//!
//! Each logic owns its truth-value domain. This module deliberately reports
//! system-level facts per logic and never aligns valuations across domains by
//! positional truth-value IDs.

use crate::evaluator::finite::evaluate_validated_assignment_with_scratch;
use crate::ir::CompiledFormula;
use crate::logic::{AssignmentOdometer, AssignmentSpace, FiniteLogic, TruthValueId};
use crate::query::{try_filled_buffer, QueryBufferKind, QueryError, QueryPolicy, ValidityResult};

/// Frequency of one raw result value under a complete, bounded assignment scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueFrequency {
    /// Logic-local raw truth-value ID.
    pub value: TruthValueId,
    /// Number of assignments that produced `value`.
    pub rows: usize,
}

/// Statistics computed in one streaming pass over a logic's assignment space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicFormulaStatistics {
    /// Designated validity result with the first deterministic counterexample.
    pub validity: ValidityResult<TruthValueId>,
    /// Row index of the validity counterexample, when one exists.
    pub counterexample_row: Option<usize>,
    /// Number of rows whose raw result is designated.
    pub designated_rows: usize,
    /// Raw-result frequencies in truth-value ID order.
    pub raw_distribution: Vec<ValueFrequency>,
}

/// Whether exhaustive statistics fit the supplied resource policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogicFormulaAnalysis {
    /// The complete assignment space was scanned.
    Complete(LogicFormulaStatistics),
    /// The total space is known but exceeds the exhaustive-analysis budget.
    ExhaustiveBudgetExceeded {
        required_rows: usize,
        max_exhaustive_rows: usize,
    },
}

/// One independent per-logic comparison entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicFormulaComparison {
    pub logic_id: String,
    pub logic_name: String,
    pub value_count: usize,
    pub total_assignments: usize,
    pub analysis: LogicFormulaAnalysis,
}

/// Compares a formula's system-level behavior across finite logics.
///
/// A logic whose assignment space exceeds `policy.max_exhaustive_rows` gets a
/// structured omission while smaller selected logics are still analyzed. No
/// complete truth table is materialized: memory is proportional only to the
/// variables, compiled registers, and number of raw values.
pub fn compare_formula_across_logics(
    program: &CompiledFormula,
    logics: &[&FiniteLogic],
    policy: QueryPolicy,
) -> Result<Vec<LogicFormulaComparison>, QueryError> {
    logics
        .iter()
        .map(|logic| compare_one(program, logic, policy))
        .collect()
}

fn compare_one(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    policy: QueryPolicy,
) -> Result<LogicFormulaComparison, QueryError> {
    let space = AssignmentSpace::new(logic.value_count(), program.variable_count())?;
    let analysis = if space.row_count() > policy.max_exhaustive_rows {
        LogicFormulaAnalysis::ExhaustiveBudgetExceeded {
            required_rows: space.row_count(),
            max_exhaustive_rows: policy.max_exhaustive_rows,
        }
    } else {
        LogicFormulaAnalysis::Complete(scan(program, logic, space)?)
    };

    Ok(LogicFormulaComparison {
        logic_id: logic.id().to_owned(),
        logic_name: logic.name().to_owned(),
        value_count: logic.value_count(),
        total_assignments: space.row_count(),
        analysis,
    })
}

fn scan(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    space: AssignmentSpace,
) -> Result<LogicFormulaStatistics, QueryError> {
    let mut assignment = try_filled_buffer(
        QueryBufferKind::Assignment,
        program.variable_count(),
        logic.false_value(),
    )?;
    let mut scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        program.register_count(),
        logic.false_value(),
    )?;
    let mut counts = vec![0usize; logic.value_count()];
    let mut designated_rows = 0usize;
    let mut first_counterexample = None;
    let mut odometer = AssignmentOdometer::new(space, 0, &mut assignment)?;

    for row_index in 0..space.row_count() {
        debug_assert_eq!(odometer.current_row(), row_index);
        let result =
            evaluate_validated_assignment_with_scratch(program, logic, &assignment, &mut scratch);
        counts[result.index()] += 1;
        if logic.is_designated(result) {
            designated_rows += 1;
        } else if first_counterexample.is_none() {
            first_counterexample = Some((row_index, assignment.clone(), result));
        }

        if row_index + 1 < space.row_count() {
            let advanced = odometer.advance(&mut assignment);
            debug_assert!(advanced);
        }
    }

    let (validity, counterexample_row) = match first_counterexample {
        Some((row, assignment, result)) => {
            (ValidityResult::Invalid { assignment, result }, Some(row))
        }
        None => (ValidityResult::Valid, None),
    };
    let raw_distribution = counts
        .into_iter()
        .enumerate()
        .map(|(index, rows)| ValueFrequency {
            value: TruthValueId(
                u8::try_from(index).expect("validated truth-value indices fit in u8"),
            ),
            rows,
        })
        .collect();

    Ok(LogicFormulaStatistics {
        validity,
        counterexample_row,
        designated_rows,
        raw_distribution,
    })
}
