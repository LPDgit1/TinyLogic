//! Deterministic human-readable and streamed tabular exports.

use std::collections::BTreeMap;
use std::io::{BufWriter, Write};

use tinylogic::fuzzy::{FuzzyFamily, FuzzySampleGrid};
use tinylogic::laboratory as lab;
use tinylogic::logic::{AssignmentSpace, TruthValueId};
use tinylogic::query::{boolean as boolean_query, finite as finite_query, QueryPolicy};
use tinylogic::symbols::SymbolId;

use crate::dto::*;
use crate::persistence::{
    atomic_write, atomic_write_bytes, checked_path, validate_authoring, validate_fuzzy,
};
use crate::service::{
    command_error, editor_snapshot_dto, equivalence_service, evaluate_formula_service,
    lock_session, resolve_logic, validity_service, DesktopState, SelectedLogic, ServiceResult,
};

pub(crate) const MAX_CSV_EXPORT_ROWS: usize = 1 << 20;

pub fn markdown_report_export_service(
    state: &DesktopState,
    path: String,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    let path = checked_path(path, "md", "Markdown report")?;
    let report = render_markdown_report(state, &authoring)?;
    atomic_write_bytes(&path, report.as_bytes())
}

pub fn truth_table_csv_export_service(
    state: &DesktopState,
    path: String,
    source: String,
    logic_id: String,
    row_limit: usize,
) -> ServiceResult<TruthTableCsvExportDto> {
    let path = checked_path(path, "csv", "truth-table CSV")?;
    let prepared_export = prepare_truth_table_export(state, &source, &logic_id, row_limit)?;
    let selected = prepared_export.selected;
    let prepared = prepared_export.prepared;
    let variables = prepared.variable_names();
    let total_rows = prepared_export.total_rows;
    let exported_rows = prepared_export.exported_rows;
    let policy = QueryPolicy::new(row_limit, row_limit, row_limit);
    let written = atomic_write(&path, |writer| {
        write_truth_table_header(
            writer,
            variables,
            !matches!(selected, SelectedLogic::Boolean),
        )?;
        match &selected {
            SelectedLogic::Boolean => {
                let mut cursor =
                    boolean_query::truth_table_range(prepared.program(), policy, 0..exported_rows)
                        .map_err(|error| command_error("queryError", error.to_string()))?;
                while let Some(row) = cursor
                    .next_row()
                    .map_err(|error| command_error("queryError", error.to_string()))?
                {
                    let mut first = true;
                    for value in row.assignment {
                        write_csv_field(writer, if *value { "true" } else { "false" }, &mut first)?;
                    }
                    write_csv_field(
                        writer,
                        if row.result { "true" } else { "false" },
                        &mut first,
                    )?;
                    finish_csv_row(writer)?;
                }
            }
            SelectedLogic::Finite { logic, .. } => {
                let mut cursor = finite_query::truth_table_range(
                    prepared.program(),
                    logic,
                    policy,
                    0..exported_rows,
                )
                .map_err(|error| command_error("queryError", error.to_string()))?;
                while let Some(row) = cursor
                    .next_row()
                    .map_err(|error| command_error("queryError", error.to_string()))?
                {
                    let mut first = true;
                    for value in row.assignment {
                        write_csv_field(writer, finite_name(logic, *value)?, &mut first)?;
                    }
                    write_csv_field(writer, finite_name(logic, row.result)?, &mut first)?;
                    write_csv_field(
                        writer,
                        if logic.is_designated(row.result) {
                            "true"
                        } else {
                            "false"
                        },
                        &mut first,
                    )?;
                    finish_csv_row(writer)?;
                }
            }
        }
        Ok(())
    })?;
    Ok(TruthTableCsvExportDto {
        path: written.path,
        total_rows,
        exported_rows,
        truncated: exported_rows < total_rows,
        bytes_written: written.bytes_written,
    })
}

pub fn truth_table_csv_plan_service(
    state: &DesktopState,
    source: String,
    logic_id: String,
    row_limit: usize,
) -> ServiceResult<TruthTableCsvPlanDto> {
    let prepared = prepare_truth_table_export(state, &source, &logic_id, row_limit)?;
    Ok(TruthTableCsvPlanDto {
        logic: prepared.selected.summary(),
        canonical_source: prepared.prepared.canonical_source(),
        variables: prepared.prepared.variable_names().to_vec(),
        total_rows: prepared.total_rows,
        row_limit,
        exported_rows: prepared.exported_rows,
        truncated: prepared.exported_rows < prepared.total_rows,
    })
}

struct PreparedTruthTableExport {
    selected: SelectedLogic,
    prepared: lab::PreparedFormula,
    total_rows: usize,
    exported_rows: usize,
}

fn prepare_truth_table_export(
    state: &DesktopState,
    source: &str,
    logic_id: &str,
    row_limit: usize,
) -> ServiceResult<PreparedTruthTableExport> {
    validate_row_limit(row_limit)?;
    let selected = resolve_logic(state, logic_id)?;
    let prepared = lab::prepare_formula(source).map_err(|error| {
        command_error(
            "formulaPreparationError",
            format!("could not prepare formula for CSV export: {error}"),
        )
    })?;
    let total_rows = match &selected {
        SelectedLogic::Boolean => AssignmentSpace::new(2, prepared.variable_count()),
        SelectedLogic::Finite { logic, .. } => {
            AssignmentSpace::new(logic.value_count(), prepared.variable_count())
        }
    }
    .map_err(|error| command_error("assignmentSpaceError", error.to_string()))?
    .row_count();
    Ok(PreparedTruthTableExport {
        selected,
        prepared,
        total_rows,
        exported_rows: total_rows.min(row_limit),
    })
}

pub fn fuzzy_sample_csv_export_service(
    path: String,
    source: String,
    fuzzy: FuzzyAuthoringDto,
) -> ServiceResult<FuzzyCsvExportDto> {
    let path = checked_path(path, "csv", "fuzzy sample CSV")?;
    let sample = prepare_fuzzy_sample(&source, &fuzzy)?;
    let written = atomic_write(&path, |writer| {
        let mut first = true;
        write_csv_field(writer, &sample.x_name, &mut first)?;
        if let Some(y_name) = &sample.y_name {
            write_csv_field(writer, y_name, &mut first)?;
        }
        write_csv_field(writer, "result", &mut first)?;
        finish_csv_row(writer)?;

        for (index, result) in sample.results.iter().enumerate() {
            let (x, y) = sample
                .grid
                .coordinates(index)
                .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;
            let mut first = true;
            write_csv_field(writer, &x.to_string(), &mut first)?;
            if let Some(y) = y {
                write_csv_field(writer, &y.to_string(), &mut first)?;
            }
            write_csv_field(writer, &result.to_string(), &mut first)?;
            finish_csv_row(writer)?;
        }
        Ok(())
    })?;
    Ok(FuzzyCsvExportDto {
        path: written.path,
        dimensions: sample.grid.dimension(),
        exported_rows: sample.grid.point_count(),
        bytes_written: written.bytes_written,
    })
}

fn render_markdown_report(
    state: &DesktopState,
    authoring: &WorkspaceAuthoringDto,
) -> ServiceResult<String> {
    let editor = {
        let session = lock_session(state)?;
        validate_authoring(authoring, &session.editor, session.active_custom.as_ref())?;
        editor_snapshot_dto(&session)
    };

    let fuzzy_selected = authoring.selected_semantics == "fuzzy"
        || authoring.selected_semantics.starts_with("fuzzy:")
        || matches!(
            authoring.selected_semantics.as_str(),
            "zadeh-kd" | "lukasiewicz-weak" | "lukasiewicz-strong" | "godel"
        );
    let selected = if fuzzy_selected {
        None
    } else {
        Some(resolve_logic(state, &authoring.selected_semantics)?)
    };

    let mut report = String::from("# TinyLogic Report\n\n");
    report.push_str(&format!(
        "Generated locally by TinyLogic {}.\n",
        env!("CARGO_PKG_VERSION")
    ));

    if !authoring.primary_formula.trim().is_empty() {
        let parsed = crate::service::parse_formula_service(&authoring.primary_formula)?;
        report.push_str("\n## Formula\n\nSource:\n\n");
        push_indented_code(&mut report, &authoring.primary_formula);
        report.push_str("\nCanonical form:\n\n");
        push_indented_code(&mut report, &parsed.canonical_source);

        if let Some(selected) = &selected {
            render_discrete_semantics(&mut report, authoring, selected, &parsed)?;
        }
    }

    if fuzzy_selected {
        render_fuzzy_authoring(
            &mut report,
            &authoring.fuzzy,
            (!authoring.primary_formula.trim().is_empty()).then_some(&authoring.primary_formula),
        )?;
    }

    if !editor.values.is_empty() {
        report.push_str("\n## Matrix Editor\n\n");
        report.push_str(&format!(
            "- Draft: {} (`{}`)\n- Truth values: {}\n- Draft revision: {}\n- Apply state: {}\n",
            markdown_text(&editor.name),
            markdown_text(&editor.id),
            editor.values.len(),
            editor.draft_revision,
            markdown_text(&editor.apply_state)
        ));
        if let Some(revision) = editor.active_revision {
            report.push_str(&format!("- Active custom revision: {revision}\n"));
        }
        if !editor.validation.valid {
            report.push_str("- Draft validation: incomplete or invalid (not silently repaired)\n");
        } else {
            report.push_str("- Draft validation: valid\n");
        }
    }

    if !editor.values.is_empty() || !authoring.pinned_candidates.is_empty() {
        render_synthesis_authoring(&mut report, authoring);
    }
    if !authoring.pinned_candidates.is_empty() {
        report.push_str("\n### Pinned candidates\n\n");
        for candidate in &authoring.pinned_candidates {
            report.push_str(&format!(
                "- {} — {} truth values\n",
                markdown_text(&candidate.label),
                candidate.logic.values.len()
            ));
        }
    }

    Ok(report)
}

fn render_discrete_semantics(
    report: &mut String,
    authoring: &WorkspaceAuthoringDto,
    selected: &SelectedLogic,
    parsed: &ParseFormulaDto,
) -> ServiceResult<()> {
    let summary = selected.summary();
    report.push_str("\n## Semantics\n\n");
    report.push_str(&format!(
        "- Selection: {}\n- Logic ID: `{}`\n- Truth values: {}\n",
        markdown_text(&summary.name),
        markdown_text(&summary.logic_id),
        summary.value_count
    ));

    let named = authoring
        .assignments
        .iter()
        .map(|assignment| (assignment.variable.as_str(), assignment.value))
        .collect::<BTreeMap<_, _>>();
    let complete = parsed
        .variables
        .iter()
        .all(|variable| named.contains_key(variable.as_str()));
    if complete {
        let dense = parsed
            .variables
            .iter()
            .map(|variable| {
                u8::try_from(named[variable.as_str()]).map_err(|_| {
                    command_error(
                        "assignmentValueOutOfRange",
                        format!("assignment for '{variable}' does not fit a semantic value ID"),
                    )
                })
            })
            .collect::<ServiceResult<Vec<_>>>()?;
        let evaluation = evaluate_formula_service(&authoring.primary_formula, selected, &dense)?;
        report.push_str("\n## Evaluation\n\n");
        report.push_str("| Variable | Value | Designated |\n|---|---|---|\n");
        for assignment in &evaluation.assignment {
            report.push_str(&format!(
                "| {} | {} | {} |\n",
                markdown_text(&assignment.variable),
                markdown_text(&assignment.value.name),
                yes_no(assignment.value.designated)
            ));
        }
        report.push_str(&format!(
            "\nResult: **{}** ({}designated).\n",
            markdown_text(&evaluation.result.name),
            if evaluation.result.designated {
                ""
            } else {
                "not "
            }
        ));
    } else if !parsed.variables.is_empty() {
        report.push_str(
            "\nEvaluation was not included because some named assignments are missing.\n",
        );
    }

    report.push_str("\n## Validity\n\n");
    match validity_service(&authoring.primary_formula, selected) {
        Ok(validity) => {
            report.push_str(if validity.valid {
                "The formula is valid under the selected finite semantics.\n"
            } else {
                "The formula is not valid under the selected finite semantics.\n"
            });
            if let Some(witness) = validity.counterexample {
                report.push_str("\nFirst canonical counterexample:\n\n");
                report.push_str("| Variable | Value |\n|---|---|\n");
                for assignment in witness.assignment {
                    report.push_str(&format!(
                        "| {} | {} |\n",
                        markdown_text(&assignment.variable),
                        markdown_text(&assignment.value.name)
                    ));
                }
                report.push_str(&format!(
                    "\nResult: {} (not designated), row {}.\n",
                    markdown_text(&witness.result.name),
                    witness.row_index
                ));
            }
        }
        Err(error) => report.push_str(&format!(
            "Not computed: {} (`{}`).\n",
            markdown_text(&error.message),
            markdown_text(&error.code)
        )),
    }

    if !authoring.comparison_formula.trim().is_empty() {
        report.push_str("\n## Equivalence comparison\n\nSecond formula:\n\n");
        push_indented_code(report, &authoring.comparison_formula);
        match equivalence_service(
            &authoring.primary_formula,
            &authoring.comparison_formula,
            selected,
        ) {
            Ok(comparison) => {
                report.push_str(if comparison.equivalent {
                    "\nThe formulas return the same raw truth value on every valuation.\n"
                } else {
                    "\nThe formulas are not raw-value equivalent.\n"
                });
                if let Some(witness) = comparison.witness {
                    report.push_str(&format!(
                        "First witness row {} returns {} versus {}.\n",
                        witness.row_index,
                        markdown_text(&witness.left.name),
                        markdown_text(&witness.right.name)
                    ));
                }
            }
            Err(error) => report.push_str(&format!(
                "\nNot computed: {} (`{}`).\n",
                markdown_text(&error.message),
                markdown_text(&error.code)
            )),
        }
    }
    Ok(())
}

fn render_synthesis_authoring(report: &mut String, authoring: &WorkspaceAuthoringDto) {
    let request = &authoring.synthesis.request;
    let mut constraints = Vec::new();
    for (enabled, name) in [
        (request.commutative, "commutative"),
        (request.associative, "associative"),
        (request.idempotent, "idempotent"),
        (request.involutive, "involutive"),
        (request.and_distributes_over_or, "AND distributes over OR"),
        (request.or_distributes_over_and, "OR distributes over AND"),
        (request.absorption, "absorption"),
        (request.de_morgan_and, "De Morgan AND"),
        (request.de_morgan_or, "De Morgan OR"),
        (request.excluded_middle, "excluded middle"),
        (request.non_contradiction, "non-contradiction"),
        (request.modus_ponens, "modus ponens"),
        (request.contraposition, "contraposition"),
        (request.explosion, "explosion"),
    ] {
        if enabled {
            constraints.push(name);
        }
    }
    report.push_str("\n## Synthesis authoring\n\n");
    report.push_str(&format!(
        "- Target operator: {}\n- Constraints: {}\n- Search-node limit: {}\n- Semantic-row limit: {}\n- Stored-candidate limit: {}\n",
        markdown_text(&request.operator),
        if constraints.is_empty() {
            "none".to_owned()
        } else {
            constraints.join(", ")
        },
        request.max_search_nodes,
        request.max_semantic_rows,
        request.max_stored_candidates
    ));
    if let Some(base) = &authoring.synthesis.selected_base {
        report.push_str(&format!("- Selected base: {}\n", markdown_text(base)));
    }
}

fn render_fuzzy_authoring(
    report: &mut String,
    fuzzy: &FuzzyAuthoringDto,
    source: Option<&String>,
) -> ServiceResult<()> {
    let family = FuzzyFamily::from_id(&fuzzy.family_id).ok_or_else(|| {
        command_error(
            "unknownFuzzyFamily",
            format!("unknown fuzzy family '{}'", fuzzy.family_id),
        )
    })?;
    report.push_str("\n## Sampled fuzzy analysis\n\n");
    report.push_str(&format!(
        "- Family: {} (`{}`)\n- Varying variables: {}\n- Resolution: {}{}\n- Interpretation: sampled numerical data, not a proof over `[0,1]`.\n",
        markdown_text(family.name()),
        family.id(),
        if fuzzy.sample.varying_variables.is_empty() {
            "none".to_owned()
        } else {
            fuzzy
                .sample
                .varying_variables
                .iter()
                .map(|value| markdown_text(value))
                .collect::<Vec<_>>()
                .join(", ")
        },
        fuzzy.sample.resolution_x,
        fuzzy
            .sample
            .resolution_y
            .map(|value| format!(" × {value}"))
            .unwrap_or_default()
    ));
    if !fuzzy.assignments.is_empty() {
        report.push_str("\nDirect Workbench assignments:\n\n| Variable | Degree |\n|---|---:|\n");
        for assignment in &fuzzy.assignments {
            report.push_str(&format!(
                "| {} | {} |\n",
                markdown_text(&assignment.variable),
                assignment.value
            ));
        }
    }
    if !fuzzy.sample.fixed_assignments.is_empty() {
        report.push_str("\nFixed sample assignments:\n\n| Variable | Degree |\n|---|---:|\n");
        for assignment in &fuzzy.sample.fixed_assignments {
            report.push_str(&format!(
                "| {} | {} |\n",
                markdown_text(&assignment.variable),
                assignment.value
            ));
        }
    }
    if let Some(source) = source.filter(|_| !fuzzy.sample.varying_variables.is_empty()) {
        let sample = prepare_fuzzy_sample(source, fuzzy)?;
        let minimum = sample
            .results
            .iter()
            .enumerate()
            .min_by(|left, right| left.1.total_cmp(right.1))
            .expect("validated fuzzy grids contain at least two points");
        let maximum = sample
            .results
            .iter()
            .enumerate()
            .max_by(|left, right| left.1.total_cmp(right.1))
            .expect("validated fuzzy grids contain at least two points");
        let minimum_coordinates = sample
            .grid
            .coordinates(minimum.0)
            .expect("sample index comes from the grid");
        let maximum_coordinates = sample
            .grid
            .coordinates(maximum.0)
            .expect("sample index comes from the grid");
        report.push_str(&format!(
            "\n- Sampled minimum: {} at {}\n- Sampled maximum: {} at {}\n",
            minimum.1,
            fuzzy_coordinates(&sample, minimum_coordinates),
            maximum.1,
            fuzzy_coordinates(&sample, maximum_coordinates)
        ));
    }
    Ok(())
}

struct PreparedFuzzySample {
    x_name: String,
    y_name: Option<String>,
    grid: FuzzySampleGrid,
    results: Vec<f64>,
}

fn prepare_fuzzy_sample(
    source: &str,
    fuzzy: &FuzzyAuthoringDto,
) -> ServiceResult<PreparedFuzzySample> {
    validate_fuzzy(fuzzy)?;
    if fuzzy.sample.varying_variables.is_empty() {
        return Err(command_error(
            "missingFuzzySampleAxis",
            "fuzzy sample export requires one or two varying variables",
        ));
    }
    let family = FuzzyFamily::from_id(&fuzzy.family_id).ok_or_else(|| {
        command_error(
            "unknownFuzzyFamily",
            format!("unknown fuzzy family '{}'", fuzzy.family_id),
        )
    })?;
    let prepared = lab::prepare_formula(source).map_err(|error| {
        command_error(
            "formulaPreparationError",
            format!("could not prepare formula for fuzzy sampling: {error}"),
        )
    })?;
    let names = prepared.variable_names();
    let axis_index = |name: &str| {
        names
            .iter()
            .position(|candidate| candidate == name)
            .ok_or_else(|| {
                command_error(
                    "unknownFuzzySampleVariable",
                    format!("formula has no variable named '{name}'"),
                )
            })
    };
    let x_index = axis_index(&fuzzy.sample.varying_variables[0])?;
    let y_index = fuzzy
        .sample
        .varying_variables
        .get(1)
        .map(|name| axis_index(name))
        .transpose()?;
    let assignments = fuzzy
        .sample
        .fixed_assignments
        .iter()
        .map(|assignment| (assignment.variable.as_str(), assignment.value))
        .collect::<BTreeMap<_, _>>();
    let mut fixed = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        if let Some(value) = assignments.get(name.as_str()) {
            fixed.push(*value);
        } else if index == x_index || Some(index) == y_index {
            fixed.push(0.0);
        } else {
            return Err(command_error(
                "missingFuzzyAssignment",
                format!("fixed fuzzy variable '{name}' has no assignment"),
            ));
        }
    }
    let x_raw = u32::try_from(x_index).map_err(|_| {
        command_error(
            "tooManyVariables",
            "fuzzy sample variable index exceeds the compact symbol range",
        )
    })?;
    let y_raw = y_index
        .map(|index| {
            u32::try_from(index).map_err(|_| {
                command_error(
                    "tooManyVariables",
                    "fuzzy sample variable index exceeds the compact symbol range",
                )
            })
        })
        .transpose()?;
    let grid = FuzzySampleGrid::new(
        SymbolId(x_raw),
        y_raw.map(SymbolId),
        fixed,
        fuzzy.sample.resolution_x,
    )
    .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;
    let results = grid
        .sample(prepared.program(), family)
        .map_err(|error| command_error("fuzzySampleError", error.to_string()))?;
    Ok(PreparedFuzzySample {
        x_name: names[x_index].clone(),
        y_name: y_index.map(|index| names[index].clone()),
        grid,
        results,
    })
}

fn fuzzy_coordinates(sample: &PreparedFuzzySample, coordinates: (f64, Option<f64>)) -> String {
    if let (Some(y_name), Some(y)) = (&sample.y_name, coordinates.1) {
        format!("{}={}, {}={y}", sample.x_name, coordinates.0, y_name)
    } else {
        format!("{}={}", sample.x_name, coordinates.0)
    }
}

fn validate_row_limit(row_limit: usize) -> ServiceResult<()> {
    if row_limit == 0 || row_limit > MAX_CSV_EXPORT_ROWS {
        let mut error = command_error(
            "invalidExportRowLimit",
            format!("truth-table CSV row limit must be in 1..={MAX_CSV_EXPORT_ROWS}"),
        );
        error.details.required_rows = Some(row_limit);
        error.details.maximum_rows = Some(MAX_CSV_EXPORT_ROWS);
        Err(error)
    } else {
        Ok(())
    }
}

fn write_truth_table_header(
    writer: &mut BufWriter<std::fs::File>,
    variables: &[String],
    finite: bool,
) -> ServiceResult<()> {
    let mut first = true;
    for variable in variables {
        write_csv_field(writer, variable, &mut first)?;
    }
    write_csv_field(writer, "result", &mut first)?;
    if finite {
        write_csv_field(writer, "designated", &mut first)?;
    }
    finish_csv_row(writer)
}

fn write_csv_field(writer: &mut impl Write, value: &str, first: &mut bool) -> ServiceResult<()> {
    if !*first {
        writer
            .write_all(b",")
            .map_err(|error| export_io_error("write CSV separator", error))?;
    }
    *first = false;
    if value
        .as_bytes()
        .iter()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'))
    {
        writer
            .write_all(b"\"")
            .map_err(|error| export_io_error("write CSV quote", error))?;
        for byte in value.as_bytes() {
            if *byte == b'"' {
                writer
                    .write_all(b"\"\"")
                    .map_err(|error| export_io_error("escape CSV quote", error))?;
            } else {
                writer
                    .write_all(&[*byte])
                    .map_err(|error| export_io_error("write CSV field", error))?;
            }
        }
        writer
            .write_all(b"\"")
            .map_err(|error| export_io_error("write CSV quote", error))?;
    } else {
        writer
            .write_all(value.as_bytes())
            .map_err(|error| export_io_error("write CSV field", error))?;
    }
    Ok(())
}

fn finish_csv_row(writer: &mut impl Write) -> ServiceResult<()> {
    writer
        .write_all(b"\n")
        .map_err(|error| export_io_error("finish CSV row", error))
}

fn finite_name(logic: &tinylogic::logic::FiniteLogic, value: TruthValueId) -> ServiceResult<&str> {
    logic.value_name(value).ok_or_else(|| {
        command_error(
            "invalidRuntimeValue",
            format!("runtime produced out-of-range finite value {}", value.0),
        )
    })
}

fn export_io_error(action: &str, error: std::io::Error) -> CommandErrorDto {
    command_error("exportIoError", format!("could not {action}: {error}"))
}

fn push_indented_code(report: &mut String, source: &str) {
    for line in source.lines() {
        report.push_str("    ");
        report.push_str(line);
        report.push('\n');
    }
    if source.is_empty() {
        report.push_str("    \n");
    }
}

fn markdown_text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
}

const fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ValueKey;
    use crate::service::{
        editor_clone_builtin_service, editor_rename_value_service, editor_reorder_value_service,
        editor_use_custom_service,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_path(extension: &str) -> PathBuf {
        let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "tinylogic-export-test-{}-{counter}.{extension}",
            std::process::id()
        ))
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_file(path);
    }

    #[test]
    fn markdown_report_is_deterministic_and_uses_structured_results() {
        let state = DesktopState::default();
        let authoring = WorkspaceAuthoringDto {
            primary_formula: "p -> p".to_owned(),
            comparison_formula: "!p | p".to_owned(),
            assignments: vec![WorkspaceAssignmentDto {
                variable: "p".to_owned(),
                value: 1,
            }],
            ..WorkspaceAuthoringDto::default()
        };
        let first = render_markdown_report(&state, &authoring).expect("report");
        let second = render_markdown_report(&state, &authoring).expect("same report");
        assert_eq!(first, second);
        assert!(first.contains("Canonical form:"));
        assert!(first.contains("Result: **true** (designated)."));
        assert!(first.contains("The formula is valid"));
        assert!(first.contains("raw truth value on every valuation"));
    }

    #[test]
    fn boolean_csv_has_headers_canonical_rows_and_expected_row_count() {
        let path = test_path("csv");
        let result = truth_table_csv_export_service(
            &DesktopState::default(),
            path.to_string_lossy().into_owned(),
            "p -> q".to_owned(),
            "boolean".to_owned(),
            4,
        )
        .expect("CSV export");
        assert_eq!(result.total_rows, 4);
        assert_eq!(result.exported_rows, 4);
        assert!(!result.truncated);
        let csv = fs::read_to_string(&path).expect("read CSV");
        assert_eq!(
            csv,
            "p,q,result\nfalse,false,true\nfalse,true,true\ntrue,false,false\ntrue,true,true\n"
        );
        cleanup(&path);
    }

    #[test]
    fn finite_csv_escapes_value_names_and_includes_designation() {
        let path = test_path("csv");
        let state = DesktopState::default();
        let snapshot = editor_clone_builtin_service(&state, "k3").expect("K3");
        let middle = snapshot
            .values
            .iter()
            .find(|value| value.name == "U")
            .expect("U")
            .key;
        editor_rename_value_service(
            &state,
            ValueKey::from_raw(middle),
            "Maybe, unknown".to_owned(),
        )
        .expect("rename");
        editor_use_custom_service(&state).expect("apply");
        truth_table_csv_export_service(
            &state,
            path.to_string_lossy().into_owned(),
            "p".to_owned(),
            "custom".to_owned(),
            3,
        )
        .expect("CSV export");
        let csv = fs::read_to_string(&path).expect("read CSV");
        assert_eq!(csv.lines().next(), Some("p,result,designated"));
        assert!(csv.contains("\"Maybe, unknown\",\"Maybe, unknown\",false"));
        cleanup(&path);
    }

    #[test]
    fn large_space_export_stops_at_explicit_limit_without_materializing_table() {
        let path = test_path("csv");
        let formula = (0..21)
            .map(|index| format!("p{index}"))
            .collect::<Vec<_>>()
            .join(" & ");
        let result = truth_table_csv_export_service(
            &DesktopState::default(),
            path.to_string_lossy().into_owned(),
            formula,
            "boolean".to_owned(),
            10,
        )
        .expect("bounded CSV export");
        assert_eq!(result.total_rows, 1 << 21);
        assert_eq!(result.exported_rows, 10);
        assert!(result.truncated);
        assert_eq!(fs::read_to_string(&path).expect("CSV").lines().count(), 11);
        cleanup(&path);
    }

    #[test]
    fn reordered_custom_csv_uses_current_runtime_value_order() {
        let path = test_path("csv");
        let state = DesktopState::default();
        let snapshot = editor_clone_builtin_service(&state, "k3").expect("K3");
        let true_key = snapshot
            .values
            .iter()
            .find(|value| value.name == "T")
            .expect("T")
            .key;
        editor_reorder_value_service(&state, ValueKey::from_raw(true_key), 0).expect("reorder");
        editor_use_custom_service(&state).expect("apply");
        truth_table_csv_export_service(
            &state,
            path.to_string_lossy().into_owned(),
            "p".to_owned(),
            "custom".to_owned(),
            3,
        )
        .expect("CSV export");
        let csv = fs::read_to_string(&path).expect("CSV");
        assert_eq!(csv.lines().nth(1), Some("T,T,true"));
        cleanup(&path);
    }

    #[test]
    fn fuzzy_sample_csv_uses_bounded_core_grid_order() {
        let path = test_path("csv");
        let fuzzy = FuzzyAuthoringDto {
            family_id: "zadeh-kd".to_owned(),
            assignments: Vec::new(),
            sample: FuzzySampleConfigDto {
                varying_variables: vec!["p".to_owned()],
                fixed_assignments: Vec::new(),
                resolution_x: 3,
                resolution_y: None,
            },
        };
        let result = fuzzy_sample_csv_export_service(
            path.to_string_lossy().into_owned(),
            "p".to_owned(),
            fuzzy,
        )
        .expect("fuzzy CSV");
        assert_eq!(result.dimensions, 1);
        assert_eq!(result.exported_rows, 3);
        assert_eq!(
            fs::read_to_string(&path).expect("CSV"),
            "p,result\n0,0\n0.5,0.5\n1,1\n"
        );
        cleanup(&path);
    }

    #[test]
    fn fuzzy_two_axis_csv_is_x_fastest_and_explicitly_sampled() {
        let path = test_path("csv");
        let fuzzy = FuzzyAuthoringDto {
            family_id: "lukasiewicz-strong".to_owned(),
            assignments: Vec::new(),
            sample: FuzzySampleConfigDto {
                varying_variables: vec!["p".to_owned(), "q".to_owned()],
                fixed_assignments: Vec::new(),
                resolution_x: 2,
                resolution_y: Some(2),
            },
        };
        let result = fuzzy_sample_csv_export_service(
            path.to_string_lossy().into_owned(),
            "p & q".to_owned(),
            fuzzy,
        )
        .expect("fuzzy CSV");
        assert_eq!(result.dimensions, 2);
        assert_eq!(
            fs::read_to_string(&path).expect("CSV"),
            "p,q,result\n0,0,0\n1,0,0\n0,1,0\n1,1,1\n"
        );
        cleanup(&path);
    }
}
