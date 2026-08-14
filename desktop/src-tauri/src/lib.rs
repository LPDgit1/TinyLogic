//! Thin local desktop adapter for the dependency-free TinyLogic engine.

#![forbid(unsafe_code)]

mod dialogs;
pub mod dto;
pub mod editor;
mod export;
mod fuzzy_adapter;
mod persistence;
mod service;

pub use dto::*;
pub use service::DesktopState;

use editor::ValueKey;
use service::ServiceResult;

#[tauri::command]
fn list_logics(state: tauri::State<'_, DesktopState>) -> ServiceResult<Vec<LogicSummaryDto>> {
    service::list_logics_service(&state)
}

#[tauri::command]
fn parse_formula(source: String) -> ServiceResult<ParseFormulaDto> {
    service::parse_formula_service(&source)
}

#[tauri::command]
fn evaluate_formula(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_id: String,
    assignment: Vec<u8>,
) -> ServiceResult<EvaluationDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    service::evaluate_formula_service(&source, &logic, &assignment)
}

#[tauri::command]
fn evaluation_trace(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_id: String,
    assignment: Vec<u8>,
) -> ServiceResult<EvaluationTraceDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    service::evaluation_trace_service(&source, &logic, &assignment)
}

#[tauri::command]
fn list_fuzzy_families() -> Vec<fuzzy_adapter::FuzzyFamilyDto> {
    fuzzy_adapter::list_fuzzy_families_service()
}

#[tauri::command]
fn evaluate_fuzzy_formula(
    source: String,
    family_id: String,
    assignment: Vec<fuzzy_adapter::FuzzyAssignmentDtoInput>,
) -> ServiceResult<fuzzy_adapter::FuzzyEvaluationDto> {
    fuzzy_adapter::evaluate_fuzzy_formula_service(&source, &family_id, assignment)
}

#[tauri::command]
fn fuzzy_evaluation_trace(
    source: String,
    family_id: String,
    assignment: Vec<fuzzy_adapter::FuzzyAssignmentDtoInput>,
) -> ServiceResult<fuzzy_adapter::FuzzyTraceDto> {
    fuzzy_adapter::fuzzy_evaluation_trace_service(&source, &family_id, assignment)
}

#[tauri::command]
async fn sample_fuzzy_formula(
    source: String,
    family_ids: Vec<String>,
    x_variable: String,
    y_variable: Option<String>,
    fixed_assignments: Vec<fuzzy_adapter::FuzzyAssignmentDtoInput>,
    resolution: usize,
) -> ServiceResult<Vec<fuzzy_adapter::FuzzySampleDto>> {
    run_blocking(move || {
        fuzzy_adapter::sample_fuzzy_formula_service(
            &source,
            family_ids,
            &x_variable,
            y_variable.as_deref(),
            fixed_assignments,
            resolution,
        )
    })
    .await
}

#[tauri::command]
async fn pick_open_path(app: tauri::AppHandle, kind: String) -> ServiceResult<Option<String>> {
    dialogs::pick_open_path_service(app, kind).await
}

#[tauri::command]
async fn pick_save_path(
    app: tauri::AppHandle,
    kind: String,
    suggested_name: String,
) -> ServiceResult<Option<String>> {
    dialogs::pick_save_path_service(app, kind, suggested_name).await
}

#[tauri::command]
async fn validity(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_id: String,
) -> ServiceResult<ValidityDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    run_blocking(move || service::validity_service(&source, &logic)).await
}

#[tauri::command]
async fn equivalence(
    state: tauri::State<'_, DesktopState>,
    left_source: String,
    right_source: String,
    logic_id: String,
) -> ServiceResult<EquivalenceDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    run_blocking(move || service::equivalence_service(&left_source, &right_source, &logic)).await
}

#[tauri::command]
async fn truth_table_page(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_id: String,
    start: usize,
    limit: usize,
) -> ServiceResult<TruthTablePageDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    run_blocking(move || service::truth_table_page_service(&source, &logic, start, limit)).await
}

#[tauri::command]
fn formula_structure(source: String) -> ServiceResult<FormulaStructureDto> {
    service::formula_structure_service(&source)
}

#[tauri::command]
async fn compare_logics(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_ids: Vec<String>,
) -> ServiceResult<CompareLogicsDto> {
    let logics = logic_ids
        .iter()
        .map(|logic_id| service::resolve_logic(&state, logic_id))
        .collect::<ServiceResult<Vec<_>>>()?;
    run_blocking(move || service::compare_logics_service(&source, &logics)).await
}

#[tauri::command]
fn logic_diff(
    state: tauri::State<'_, DesktopState>,
    first_logic_id: String,
    second_logic_id: String,
    mapping: Option<Vec<u8>>,
) -> ServiceResult<LogicDiffDto> {
    let first = service::resolve_logic(&state, &first_logic_id)?;
    let second = service::resolve_logic(&state, &second_logic_id)?;
    service::logic_diff_service(&first, &second, mapping)
}

#[tauri::command]
fn inspect_logic(
    state: tauri::State<'_, DesktopState>,
    logic_id: String,
) -> ServiceResult<LogicInspectionDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    service::inspect_logic_service(&logic)
}

#[tauri::command]
async fn analyze_logic(
    state: tauri::State<'_, DesktopState>,
    logic_id: String,
) -> ServiceResult<AlgebraAnalysisDto> {
    let logic = service::resolve_logic(&state, &logic_id)?;
    run_blocking(move || service::analyze_logic_service(&logic)).await
}

#[tauri::command]
async fn find_separator(
    state: tauri::State<'_, DesktopState>,
    logic_a_id: String,
    logic_b_id: String,
    options: SeparatorOptionsDto,
) -> ServiceResult<SeparatorResultDto> {
    let logic_a = service::resolve_logic(&state, &logic_a_id)?;
    let logic_b = service::resolve_logic(&state, &logic_b_id)?;
    run_blocking(move || service::find_separator_service(&logic_a, &logic_b, options)).await
}

#[tauri::command]
fn editor_new(
    state: tauri::State<'_, DesktopState>,
    id: String,
    name: String,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_new_service(&state, id, name)
}

#[tauri::command]
fn editor_clone_builtin(
    state: tauri::State<'_, DesktopState>,
    logic_id: String,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_clone_builtin_service(&state, &logic_id)
}

#[tauri::command]
fn editor_set_metadata(
    state: tauri::State<'_, DesktopState>,
    id: Option<String>,
    name: Option<String>,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_set_metadata_service(&state, id, name)
}

#[tauri::command]
fn editor_add_value(
    state: tauri::State<'_, DesktopState>,
    name: String,
) -> ServiceResult<EditorAddValueDto> {
    service::editor_add_value_service(&state, name)
}

#[tauri::command]
fn editor_remove_value(
    state: tauri::State<'_, DesktopState>,
    key: ValueKey,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_remove_value_service(&state, key)
}

#[tauri::command]
fn editor_rename_value(
    state: tauri::State<'_, DesktopState>,
    key: ValueKey,
    name: String,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_rename_value_service(&state, key, name)
}

#[tauri::command]
fn editor_reorder_value(
    state: tauri::State<'_, DesktopState>,
    key: ValueKey,
    new_position: usize,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_reorder_value_service(&state, key, new_position)
}

#[tauri::command]
fn editor_set_designated(
    state: tauri::State<'_, DesktopState>,
    key: ValueKey,
    designated: bool,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_set_designated_service(&state, key, designated)
}

#[tauri::command]
fn editor_set_constant(
    state: tauri::State<'_, DesktopState>,
    constant: String,
    value_key: Option<ValueKey>,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_set_constant_service(&state, &constant, value_key)
}

#[tauri::command]
fn editor_set_cell(
    state: tauri::State<'_, DesktopState>,
    operator: String,
    row: ValueKey,
    column: Option<ValueKey>,
    output: Option<ValueKey>,
) -> ServiceResult<EditorSnapshotDto> {
    service::editor_set_cell_service(&state, &operator, row, column, output)
}

#[tauri::command]
fn editor_snapshot(state: tauri::State<'_, DesktopState>) -> ServiceResult<EditorSnapshotDto> {
    service::editor_snapshot_service(&state)
}

#[tauri::command]
fn editor_use_custom(state: tauri::State<'_, DesktopState>) -> ServiceResult<EditorSnapshotDto> {
    service::editor_use_custom_service(&state)
}

#[tauri::command]
fn editor_restore_snapshot(
    state: tauri::State<'_, DesktopState>,
    snapshot: PortableEditorDto,
) -> ServiceResult<EditorSnapshotDto> {
    persistence::editor_restore_snapshot_service(&state, snapshot)
}

#[tauri::command]
fn workspace_new(state: tauri::State<'_, DesktopState>) -> ServiceResult<WorkspaceDocumentDto> {
    persistence::workspace_new_service(&state)
}

#[tauri::command]
fn workspace_snapshot(
    state: tauri::State<'_, DesktopState>,
) -> ServiceResult<WorkspaceDocumentDto> {
    persistence::workspace_snapshot_service(&state)
}

#[tauri::command]
fn workspace_open(
    state: tauri::State<'_, DesktopState>,
    path: String,
) -> ServiceResult<WorkspaceDocumentDto> {
    persistence::workspace_open_service(&state, path)
}

#[tauri::command]
fn workspace_save(
    state: tauri::State<'_, DesktopState>,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    persistence::workspace_save_service(&state, authoring)
}

#[tauri::command]
fn workspace_save_as(
    state: tauri::State<'_, DesktopState>,
    path: String,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    persistence::workspace_save_as_service(&state, path, authoring)
}

#[tauri::command]
fn portable_logic_import(
    state: tauri::State<'_, DesktopState>,
    path: String,
) -> ServiceResult<EditorSnapshotDto> {
    persistence::portable_logic_import_service(&state, path)
}

#[tauri::command]
fn portable_logic_export(
    state: tauri::State<'_, DesktopState>,
    path: String,
) -> ServiceResult<FileWriteDto> {
    persistence::portable_logic_export_service(&state, path)
}

#[tauri::command]
fn export_markdown_report(
    state: tauri::State<'_, DesktopState>,
    path: String,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    export::markdown_report_export_service(&state, path, authoring)
}

#[tauri::command]
fn export_truth_table_csv(
    state: tauri::State<'_, DesktopState>,
    path: String,
    source: String,
    logic_id: String,
    row_limit: usize,
) -> ServiceResult<TruthTableCsvExportDto> {
    export::truth_table_csv_export_service(&state, path, source, logic_id, row_limit)
}

#[tauri::command]
fn plan_truth_table_csv_export(
    state: tauri::State<'_, DesktopState>,
    source: String,
    logic_id: String,
    row_limit: usize,
) -> ServiceResult<TruthTableCsvPlanDto> {
    export::truth_table_csv_plan_service(&state, source, logic_id, row_limit)
}

#[tauri::command]
fn export_fuzzy_sample_csv(
    path: String,
    source: String,
    fuzzy: FuzzyAuthoringDto,
) -> ServiceResult<FuzzyCsvExportDto> {
    export::fuzzy_sample_csv_export_service(path, source, fuzzy)
}

#[tauri::command]
fn synthesis_estimate(
    state: tauri::State<'_, DesktopState>,
    request: SynthesisRequestDto,
) -> ServiceResult<SynthesisEstimateDto> {
    service::synthesis_estimate_service(&state, request)
}

#[tauri::command]
fn synthesis_start(
    state: tauri::State<'_, DesktopState>,
    request: SynthesisRequestDto,
) -> ServiceResult<SynthesisStartDto> {
    service::synthesis_start_service(&state, request)
}

#[tauri::command]
fn synthesis_poll(
    state: tauri::State<'_, DesktopState>,
    job_id: u64,
) -> ServiceResult<SynthesisJobDto> {
    service::synthesis_poll_service(&state, job_id)
}

#[tauri::command]
fn synthesis_cancel(
    state: tauri::State<'_, DesktopState>,
    job_id: u64,
) -> ServiceResult<SynthesisJobDto> {
    service::synthesis_cancel_service(&state, job_id)
}

#[tauri::command]
fn synthesis_candidate(
    state: tauri::State<'_, DesktopState>,
    job_id: u64,
    index: usize,
) -> ServiceResult<SynthesisCandidateDto> {
    service::synthesis_candidate_service(&state, job_id, index)
}

#[tauri::command]
fn synthesis_candidate_to_editor(
    state: tauri::State<'_, DesktopState>,
    job_id: u64,
    index: usize,
) -> ServiceResult<EditorSnapshotDto> {
    service::synthesis_candidate_to_editor_service(&state, job_id, index)
}

#[tauri::command]
fn synthesis_pin_candidate(
    state: tauri::State<'_, DesktopState>,
    job_id: u64,
    index: usize,
    label: Option<String>,
) -> ServiceResult<Vec<PinnedCandidateSummaryDto>> {
    service::synthesis_pin_candidate_service(&state, job_id, index, label)
}

#[tauri::command]
fn synthesis_unpin_candidate(
    state: tauri::State<'_, DesktopState>,
    candidate_id: String,
) -> ServiceResult<Vec<PinnedCandidateSummaryDto>> {
    service::synthesis_unpin_candidate_service(&state, &candidate_id)
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> ServiceResult<T> + Send + 'static,
) -> ServiceResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| {
            service::command_error(
                "backgroundTaskFailed",
                format!("background analysis task failed: {error}"),
            )
        })?
}

#[tauri::command]
fn exit_application(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(DesktopState::default())
        .invoke_handler(tauri::generate_handler![
            list_logics,
            parse_formula,
            evaluate_formula,
            evaluation_trace,
            list_fuzzy_families,
            evaluate_fuzzy_formula,
            fuzzy_evaluation_trace,
            sample_fuzzy_formula,
            pick_open_path,
            pick_save_path,
            validity,
            equivalence,
            truth_table_page,
            formula_structure,
            compare_logics,
            logic_diff,
            inspect_logic,
            analyze_logic,
            find_separator,
            editor_new,
            editor_clone_builtin,
            editor_set_metadata,
            editor_add_value,
            editor_remove_value,
            editor_rename_value,
            editor_reorder_value,
            editor_set_designated,
            editor_set_constant,
            editor_set_cell,
            editor_snapshot,
            editor_use_custom,
            editor_restore_snapshot,
            workspace_new,
            exit_application,
            workspace_snapshot,
            workspace_open,
            workspace_save,
            workspace_save_as,
            portable_logic_import,
            portable_logic_export,
            export_markdown_report,
            plan_truth_table_csv_export,
            export_truth_table_csv,
            export_fuzzy_sample_csv,
            synthesis_estimate,
            synthesis_start,
            synthesis_poll,
            synthesis_cancel,
            synthesis_candidate,
            synthesis_candidate_to_editor,
            synthesis_pin_candidate,
            synthesis_unpin_candidate,
        ])
        .run(tauri::generate_context!())
        .expect("TinyLogic desktop runtime failed");
}
