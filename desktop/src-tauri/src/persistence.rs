//! Versioned local workspace and portable finite-logic persistence.
//!
//! The file schema is intentionally smaller than the desktop runtime state:
//! derived query results, traces, samples, and synthesis workers are rebuilt.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tinylogic::fuzzy::{FuzzyFamily, MAX_FUZZY_GRID_RESOLUTION};
use tinylogic::logic::{builtin_logic, TruthTableOperator};

use crate::dto::*;
use crate::editor::{EditableLogic, ValueKey};
use crate::service::{
    clear_synthesis_registry, command_error, editable_logic_error, editor_snapshot_dto,
    lock_session, lock_synthesis_registry, next_draft_revision, ActiveCustomLogic, DesktopSession,
    DesktopState, DraftBaseLogic, ServiceResult,
};

pub(crate) const WORKSPACE_FORMAT: &str = "tinylogic-workspace";
pub(crate) const PORTABLE_LOGIC_FORMAT: &str = "tinylogic-logic";
pub(crate) const SCHEMA_VERSION: u32 = 1;
pub(crate) const MAX_WORKSPACE_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const MAX_PORTABLE_LOGIC_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FORMULA_BYTES: usize = 256 * 1024;
const MAX_TEXT_FIELD_BYTES: usize = 4 * 1024;
const MAX_VARIABLES: usize = 4_096;
pub(crate) const MAX_PINNED_CANDIDATES: usize = 64;
const MAX_SYNTHESIS_NODES: usize = 100_000_000;
const MAX_SYNTHESIS_ROWS: usize = 100_000_000;
const MAX_SYNTHESIS_STORED_CANDIDATES: usize = 10_000;
const MAX_NAIVE_POSSIBILITIES: usize = 1_000_000_000;

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileHeader {
    format: Option<String>,
    schema_version: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WorkspaceFileV1 {
    format: String,
    schema_version: u32,
    app_version: String,
    workspace: WorkspaceV1,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WorkspaceV1 {
    authoring: WorkspaceAuthoringDto,
    draft: PortableEditorDto,
    draft_revision: u64,
    active_custom: Option<AppliedEditorV1>,
    draft_base: Option<PortableEditorDto>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AppliedEditorV1 {
    revision: u64,
    editor: PortableEditorDto,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PortableLogicFileV1 {
    format: String,
    schema_version: u32,
    app_version: String,
    logic: PortableEditorDto,
}

struct LoadedWorkspace {
    editor: EditableLogic,
    draft_revision: u64,
    draft_base: Option<DraftBaseLogic>,
    active_custom: Option<ActiveCustomLogic>,
    authoring: WorkspaceAuthoringDto,
}

pub fn workspace_new_service(state: &DesktopState) -> ServiceResult<WorkspaceDocumentDto> {
    let mut session = lock_session(state)?;
    let mut synthesis = lock_synthesis_registry(state)?;
    clear_synthesis_registry(&mut synthesis);
    *session = DesktopSession {
        editor: EditableLogic::new("custom", "Custom Logic"),
        draft_revision: 0,
        draft_base: None,
        active_custom: None,
        authoring: WorkspaceAuthoringDto::default(),
        current_path: None,
    };
    Ok(workspace_document(&session))
}

pub fn workspace_snapshot_service(state: &DesktopState) -> ServiceResult<WorkspaceDocumentDto> {
    let session = lock_session(state)?;
    Ok(workspace_document(&session))
}

pub fn workspace_open_service(
    state: &DesktopState,
    path: String,
) -> ServiceResult<WorkspaceDocumentDto> {
    let path = checked_path(path, "tinylogic", "workspace")?;
    let bytes = read_bounded(&path, MAX_WORKSPACE_BYTES, "workspace")?;
    let file: WorkspaceFileV1 = parse_versioned(
        &bytes,
        WORKSPACE_FORMAT,
        "workspace",
        "newerWorkspaceVersion",
    )?;
    let candidate = validate_workspace(file.workspace)?;

    // Nothing stateful is changed until every file, schema, editor, and runtime
    // check above has succeeded and both state locks are available.
    let mut session = lock_session(state)?;
    let mut synthesis = lock_synthesis_registry(state)?;
    clear_synthesis_registry(&mut synthesis);
    *session = DesktopSession {
        editor: candidate.editor,
        draft_revision: candidate.draft_revision,
        draft_base: candidate.draft_base,
        active_custom: candidate.active_custom,
        authoring: candidate.authoring,
        current_path: Some(path),
    };
    Ok(workspace_document(&session))
}

pub fn workspace_save_service(
    state: &DesktopState,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    let mut session = lock_session(state)?;
    let path = session.current_path.clone().ok_or_else(|| {
        command_error(
            "workspacePathRequired",
            "this workspace has no file path yet; use Save As",
        )
    })?;
    save_locked_workspace(&mut session, path, authoring)
}

pub fn workspace_save_as_service(
    state: &DesktopState,
    path: String,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    let path = checked_path(path, "tinylogic", "workspace")?;
    let mut session = lock_session(state)?;
    save_locked_workspace(&mut session, path, authoring)
}

pub fn portable_logic_export_service(
    state: &DesktopState,
    path: String,
) -> ServiceResult<FileWriteDto> {
    let path = checked_path(path, "tinylogic-logic", "portable logic")?;
    let session = lock_session(state)?;
    session.editor.compile().map_err(editable_logic_error)?;
    let file = PortableLogicFileV1 {
        format: PORTABLE_LOGIC_FORMAT.to_owned(),
        schema_version: SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        logic: portable_editor(&session.editor),
    };
    let bytes = serialize_bounded(&file, MAX_PORTABLE_LOGIC_BYTES, "portable logic")?;
    atomic_write_bytes(&path, &bytes)
}

pub fn portable_logic_import_service(
    state: &DesktopState,
    path: String,
) -> ServiceResult<EditorSnapshotDto> {
    let path = checked_path(path, "tinylogic-logic", "portable logic")?;
    let bytes = read_bounded(&path, MAX_PORTABLE_LOGIC_BYTES, "portable logic")?;
    let file: PortableLogicFileV1 = parse_versioned(
        &bytes,
        PORTABLE_LOGIC_FORMAT,
        "portable logic",
        "newerPortableLogicVersion",
    )?;
    let editor = restore_editor(&file.logic)?;
    let logic = editor.compile().map_err(editable_logic_error)?;

    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    session.editor = editor.clone();
    session.draft_revision = revision;
    session.draft_base = Some(DraftBaseLogic { logic, editor });
    // Import deliberately leaves active_custom unchanged. Apply remains an
    // explicit, independently visible action.
    Ok(editor_snapshot_dto(&session))
}

/// Transactional draft-only restore used by bounded frontend undo/redo.
pub fn editor_restore_snapshot_service(
    state: &DesktopState,
    snapshot: PortableEditorDto,
) -> ServiceResult<EditorSnapshotDto> {
    let restored = restore_editor(&snapshot)?;
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    session.editor = restored;
    session.draft_revision = revision;
    session.draft_base = None;
    Ok(editor_snapshot_dto(&session))
}

pub(crate) fn portable_editor(editor: &EditableLogic) -> PortableEditorDto {
    let values = editor.values();
    let binary = |operator| {
        values
            .iter()
            .flat_map(|row| {
                values.iter().map(move |column| EditorBinaryCellDto {
                    row: row.key().raw(),
                    column: column.key().raw(),
                    output: editor
                        .binary_output(operator, row.key(), column.key())
                        .flatten()
                        .map(ValueKey::raw),
                })
            })
            .collect()
    };
    PortableEditorDto {
        id: editor.id().to_owned(),
        name: editor.name().to_owned(),
        values: values
            .iter()
            .map(|value| EditorValueDto {
                key: value.key().raw(),
                name: value.name().to_owned(),
                designated: value.is_designated(),
            })
            .collect(),
        next_value_key: editor.next_key(),
        false_value: editor.false_value().map(ValueKey::raw),
        true_value: editor.true_value().map(ValueKey::raw),
        matrices: EditorMatricesDto {
            not: values
                .iter()
                .map(|value| EditorUnaryCellDto {
                    row: value.key().raw(),
                    output: editor
                        .unary_output(value.key())
                        .flatten()
                        .map(ValueKey::raw),
                })
                .collect(),
            and: binary(TruthTableOperator::And),
            or: binary(TruthTableOperator::Or),
            implies: binary(TruthTableOperator::Implies),
            iff: binary(TruthTableOperator::Iff),
        },
    }
}

pub(crate) fn restore_editor(snapshot: &PortableEditorDto) -> ServiceResult<EditableLogic> {
    validate_text("logic ID", &snapshot.id, MAX_TEXT_FIELD_BYTES, true)?;
    validate_text("logic name", &snapshot.name, MAX_TEXT_FIELD_BYTES, true)?;
    for value in &snapshot.values {
        validate_text("truth-value name", &value.name, MAX_TEXT_FIELD_BYTES, false)?;
    }
    let unary = snapshot
        .matrices
        .not
        .iter()
        .map(|cell| {
            (
                ValueKey::from_raw(cell.row),
                cell.output.map(ValueKey::from_raw),
            )
        })
        .collect();
    let binary = |cells: &[EditorBinaryCellDto]| {
        cells
            .iter()
            .map(|cell| {
                (
                    (
                        ValueKey::from_raw(cell.row),
                        ValueKey::from_raw(cell.column),
                    ),
                    cell.output.map(ValueKey::from_raw),
                )
            })
            .collect()
    };
    EditableLogic::from_persistence_parts(
        snapshot.id.clone(),
        snapshot.name.clone(),
        snapshot
            .values
            .iter()
            .map(|value| {
                (
                    ValueKey::from_raw(value.key),
                    value.name.clone(),
                    value.designated,
                )
            })
            .collect(),
        snapshot.next_value_key,
        snapshot.false_value.map(ValueKey::from_raw),
        snapshot.true_value.map(ValueKey::from_raw),
        unary,
        binary(&snapshot.matrices.and),
        binary(&snapshot.matrices.or),
        binary(&snapshot.matrices.implies),
        binary(&snapshot.matrices.iff),
    )
    .map_err(editable_logic_error)
}

fn save_locked_workspace(
    session: &mut DesktopSession,
    path: PathBuf,
    authoring: WorkspaceAuthoringDto,
) -> ServiceResult<FileWriteDto> {
    validate_authoring(&authoring, &session.editor, session.active_custom.as_ref())?;
    let workspace = workspace_v1(session, authoring.clone());
    let file = WorkspaceFileV1 {
        format: WORKSPACE_FORMAT.to_owned(),
        schema_version: SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        workspace,
    };
    let bytes = serialize_bounded(&file, MAX_WORKSPACE_BYTES, "workspace")?;
    let result = atomic_write_bytes(&path, &bytes)?;
    session.authoring = authoring;
    session.current_path = Some(path);
    Ok(result)
}

fn workspace_v1(session: &DesktopSession, authoring: WorkspaceAuthoringDto) -> WorkspaceV1 {
    WorkspaceV1 {
        authoring,
        draft: portable_editor(&session.editor),
        draft_revision: session.draft_revision,
        active_custom: session
            .active_custom
            .as_ref()
            .map(|active| AppliedEditorV1 {
                revision: active.revision,
                editor: portable_editor(&active.editor),
            }),
        draft_base: session
            .draft_base
            .as_ref()
            .map(|base| portable_editor(&base.editor)),
    }
}

fn validate_workspace(workspace: WorkspaceV1) -> ServiceResult<LoadedWorkspace> {
    let editor = restore_editor(&workspace.draft)?;
    let active_custom = workspace
        .active_custom
        .map(|active| {
            if active.revision > workspace.draft_revision {
                return Err(command_error(
                    "invalidActiveRevision",
                    format!(
                        "active custom revision {} is newer than draft revision {}",
                        active.revision, workspace.draft_revision
                    ),
                ));
            }
            if active.revision == workspace.draft_revision && active.editor != workspace.draft {
                return Err(command_error(
                    "activeDraftMismatch",
                    "active custom and draft snapshots differ despite sharing one revision",
                ));
            }
            let active_editor = restore_editor(&active.editor)?;
            let logic = active_editor.compile().map_err(editable_logic_error)?;
            Ok(ActiveCustomLogic {
                logic,
                editor: active_editor,
                revision: active.revision,
            })
        })
        .transpose()?;
    let draft_base = workspace
        .draft_base
        .map(|base| {
            let editor = restore_editor(&base)?;
            let logic = editor.compile().map_err(editable_logic_error)?;
            Ok::<_, CommandErrorDto>(DraftBaseLogic { logic, editor })
        })
        .transpose()?;
    validate_authoring(&workspace.authoring, &editor, active_custom.as_ref())?;
    Ok(LoadedWorkspace {
        editor,
        draft_revision: workspace.draft_revision,
        draft_base,
        active_custom,
        authoring: workspace.authoring,
    })
}

pub(crate) fn validate_authoring(
    authoring: &WorkspaceAuthoringDto,
    draft: &EditableLogic,
    active: Option<&ActiveCustomLogic>,
) -> ServiceResult<()> {
    validate_text(
        "primary formula",
        &authoring.primary_formula,
        MAX_FORMULA_BYTES,
        false,
    )?;
    validate_text(
        "comparison formula",
        &authoring.comparison_formula,
        MAX_FORMULA_BYTES,
        false,
    )?;
    validate_text(
        "selected semantics",
        &authoring.selected_semantics,
        MAX_TEXT_FIELD_BYTES,
        true,
    )?;
    validate_text(
        "major section",
        &authoring.orientation.major_section,
        MAX_TEXT_FIELD_BYTES,
        true,
    )?;
    validate_text(
        "workbench tool",
        &authoring.orientation.workbench_tool,
        MAX_TEXT_FIELD_BYTES,
        true,
    )?;
    validate_text(
        "matrix operator",
        &authoring.orientation.matrix_operator,
        MAX_TEXT_FIELD_BYTES,
        true,
    )?;

    if authoring.assignments.len() > MAX_VARIABLES {
        return Err(limit_error(
            "assignments",
            authoring.assignments.len(),
            MAX_VARIABLES,
        ));
    }
    let mut variables = BTreeSet::new();
    for assignment in &authoring.assignments {
        validate_variable(&assignment.variable)?;
        if !variables.insert(assignment.variable.as_str()) {
            return Err(command_error(
                "duplicateAssignmentVariable",
                format!(
                    "assignment variable '{}' occurs more than once",
                    assignment.variable
                ),
            ));
        }
    }

    validate_selected_semantics(authoring, active)?;
    validate_synthesis(&authoring.synthesis, draft)?;

    if authoring.pinned_candidates.len() > MAX_PINNED_CANDIDATES {
        return Err(limit_error(
            "pinned synthesis candidates",
            authoring.pinned_candidates.len(),
            MAX_PINNED_CANDIDATES,
        ));
    }
    let mut labels = BTreeSet::new();
    let mut pinned_ids = BTreeSet::new();
    for candidate in &authoring.pinned_candidates {
        validate_text(
            "pinned candidate ID",
            &candidate.id,
            MAX_TEXT_FIELD_BYTES,
            true,
        )?;
        if !pinned_ids.insert(candidate.id.as_str()) {
            return Err(command_error(
                "duplicatePinnedCandidateId",
                format!(
                    "pinned candidate ID '{}' occurs more than once",
                    candidate.id
                ),
            ));
        }
        validate_text(
            "pinned candidate label",
            &candidate.label,
            MAX_TEXT_FIELD_BYTES,
            true,
        )?;
        if !labels.insert(candidate.label.as_str()) {
            return Err(command_error(
                "duplicatePinnedCandidate",
                format!(
                    "pinned candidate '{}' occurs more than once",
                    candidate.label
                ),
            ));
        }
        restore_editor(&candidate.logic)?
            .compile()
            .map_err(editable_logic_error)?;
    }
    validate_fuzzy(&authoring.fuzzy)?;
    validate_reproducible_fuzzy_sample(authoring)
}

fn validate_reproducible_fuzzy_sample(authoring: &WorkspaceAuthoringDto) -> ServiceResult<()> {
    let varying = &authoring.fuzzy.sample.varying_variables;
    if varying.is_empty() {
        return Ok(());
    }

    let prepared =
        tinylogic::laboratory::prepare_formula(&authoring.primary_formula).map_err(|error| {
            command_error(
                "invalidFuzzySampleSource",
                format!("saved fuzzy sample source is not a valid formula: {error}"),
            )
        })?;
    let formula_variables = prepared
        .variable_names()
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    for variable in varying {
        if !formula_variables.contains(variable.as_str()) {
            return Err(command_error(
                "unknownFuzzySampleVariable",
                format!("saved fuzzy sample variable '{variable}' is not used by the formula"),
            ));
        }
    }
    let assigned = authoring
        .fuzzy
        .sample
        .fixed_assignments
        .iter()
        .map(|assignment| assignment.variable.as_str())
        .collect::<BTreeSet<_>>();
    for variable in &assigned {
        if !formula_variables.contains(*variable) {
            return Err(command_error(
                "unknownFuzzyFixedVariable",
                format!("fixed fuzzy variable '{variable}' is not used by the formula"),
            ));
        }
    }
    for variable in formula_variables {
        if !varying.iter().any(|varying| varying == variable) && !assigned.contains(variable) {
            return Err(command_error(
                "missingFuzzyAssignment",
                format!("fixed fuzzy variable '{variable}' has no saved assignment"),
            ));
        }
    }
    Ok(())
}

fn validate_selected_semantics(
    authoring: &WorkspaceAuthoringDto,
    active: Option<&ActiveCustomLogic>,
) -> ServiceResult<()> {
    let selected = authoring.selected_semantics.as_str();
    let value_count = if selected == "boolean" {
        Some(2)
    } else if selected == "custom" {
        Some(
            active
                .ok_or_else(|| {
                    command_error(
                        "customLogicUnavailable",
                        "workspace selects custom semantics but has no applied custom logic",
                    )
                })?
                .logic
                .value_count(),
        )
    } else if let Some(logic) = builtin_logic(selected) {
        Some(logic.value_count())
    } else if selected == "fuzzy" {
        None
    } else if let Some(family_id) = selected.strip_prefix("fuzzy:") {
        if !is_fuzzy_family(family_id) || family_id != authoring.fuzzy.family_id {
            return Err(command_error(
                "fuzzySelectionMismatch",
                format!(
                    "selected fuzzy semantics '{family_id}' does not match fuzzy authoring family '{}'",
                    authoring.fuzzy.family_id
                ),
            ));
        }
        None
    } else if is_fuzzy_family(selected) {
        if selected != authoring.fuzzy.family_id {
            return Err(command_error(
                "fuzzySelectionMismatch",
                format!(
                    "selected fuzzy semantics '{selected}' does not match fuzzy authoring family '{}'",
                    authoring.fuzzy.family_id
                ),
            ));
        }
        None
    } else {
        return Err(command_error(
            "unknownSemantics",
            format!("unknown workspace semantics selection '{selected}'"),
        ));
    };
    if let Some(value_count) = value_count {
        for assignment in &authoring.assignments {
            let in_range = usize::try_from(assignment.value).is_ok_and(|value| value < value_count);
            if !in_range {
                return Err(command_error(
                    "assignmentValueOutOfRange",
                    format!(
                        "assignment for '{}' uses value {}, outside 0..{}",
                        assignment.variable, assignment.value, value_count
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_synthesis(
    synthesis: &SynthesisAuthoringDto,
    draft: &EditableLogic,
) -> ServiceResult<()> {
    if !matches!(
        synthesis.request.operator.as_str(),
        "not" | "and" | "or" | "implies" | "iff"
    ) {
        return Err(command_error(
            "unknownOperator",
            format!(
                "unknown persisted synthesis operator '{}'",
                synthesis.request.operator
            ),
        ));
    }
    if let Some(base) = &synthesis.selected_base {
        validate_text("synthesis base", base, MAX_TEXT_FIELD_BYTES, true)?;
    }
    let request = &synthesis.request;
    validate_positive_limit(
        "synthesis search nodes",
        request.max_search_nodes,
        MAX_SYNTHESIS_NODES,
    )?;
    validate_positive_limit(
        "synthesis semantic rows",
        request.max_semantic_rows,
        MAX_SYNTHESIS_ROWS,
    )?;
    validate_positive_limit(
        "stored synthesis candidates",
        request.max_stored_candidates,
        MAX_SYNTHESIS_STORED_CANDIDATES,
    )?;
    validate_positive_limit(
        "naive synthesis possibilities",
        request.max_naive_possibilities,
        MAX_NAIVE_POSSIBILITIES,
    )?;
    let known = draft
        .values()
        .iter()
        .map(|value| value.key().raw())
        .collect::<BTreeSet<_>>();
    for key in request
        .two_sided_identity
        .iter()
        .chain(request.two_sided_absorber.iter())
        .chain(request.required_fixed_points.iter())
        .chain(request.forbidden_fixed_points.iter())
    {
        if !known.contains(key) {
            return Err(command_error(
                "unknownValue",
                format!("synthesis configuration references unknown editor key {key}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_fuzzy(fuzzy: &FuzzyAuthoringDto) -> ServiceResult<()> {
    if !is_fuzzy_family(&fuzzy.family_id) {
        return Err(command_error(
            "unknownFuzzyFamily",
            format!("unknown fuzzy family '{}'", fuzzy.family_id),
        ));
    }
    if fuzzy.assignments.len() > MAX_VARIABLES {
        return Err(limit_error(
            "fuzzy assignments",
            fuzzy.assignments.len(),
            MAX_VARIABLES,
        ));
    }
    let mut assignments = BTreeSet::new();
    for assignment in &fuzzy.assignments {
        validate_variable(&assignment.variable)?;
        if !assignment.value.is_finite() || !(0.0..=1.0).contains(&assignment.value) {
            return Err(command_error(
                "invalidFuzzyValue",
                format!(
                    "fuzzy assignment '{}' must be a finite value in [0,1]",
                    assignment.variable
                ),
            ));
        }
        if !assignments.insert(assignment.variable.as_str()) {
            return Err(command_error(
                "duplicateFuzzyAssignment",
                format!(
                    "fuzzy assignment variable '{}' occurs more than once",
                    assignment.variable
                ),
            ));
        }
    }
    let varying = &fuzzy.sample.varying_variables;
    if varying.len() > 2 {
        return Err(limit_error("varying fuzzy variables", varying.len(), 2));
    }
    let mut seen = BTreeSet::new();
    for variable in varying {
        validate_variable(variable)?;
        if !seen.insert(variable.as_str()) {
            return Err(command_error(
                "duplicateVaryingVariable",
                format!("varying fuzzy variable '{variable}' occurs more than once"),
            ));
        }
    }
    if fuzzy.sample.fixed_assignments.len() > MAX_VARIABLES {
        return Err(limit_error(
            "fixed fuzzy sample assignments",
            fuzzy.sample.fixed_assignments.len(),
            MAX_VARIABLES,
        ));
    }
    let mut fixed_variables = BTreeSet::new();
    for assignment in &fuzzy.sample.fixed_assignments {
        validate_variable(&assignment.variable)?;
        if !assignment.value.is_finite() || !(0.0..=1.0).contains(&assignment.value) {
            return Err(command_error(
                "invalidFuzzyValue",
                format!(
                    "fixed fuzzy sample assignment '{}' must be a finite value in [0,1]",
                    assignment.variable
                ),
            ));
        }
        if !fixed_variables.insert(assignment.variable.as_str()) {
            return Err(command_error(
                "duplicateFuzzyAssignment",
                format!(
                    "fixed fuzzy sample variable '{}' occurs more than once",
                    assignment.variable
                ),
            ));
        }
        if seen.contains(assignment.variable.as_str()) {
            return Err(command_error(
                "fixedFuzzyAxisConflict",
                format!(
                    "fuzzy sample variable '{}' cannot also be held fixed",
                    assignment.variable
                ),
            ));
        }
    }
    validate_resolution("fuzzy X resolution", fuzzy.sample.resolution_x)?;
    if let Some(resolution) = fuzzy.sample.resolution_y {
        validate_resolution("fuzzy Y resolution", resolution)?;
    }
    match varying.len() {
        0 | 1 if fuzzy.sample.resolution_y.is_some() => Err(command_error(
            "invalidFuzzySampleShape",
            "a Y resolution requires exactly two varying fuzzy variables",
        )),
        2 if fuzzy.sample.resolution_y.is_none() => Err(command_error(
            "invalidFuzzySampleShape",
            "two varying fuzzy variables require a Y resolution",
        )),
        2 if fuzzy.sample.resolution_y != Some(fuzzy.sample.resolution_x) => Err(command_error(
            "unsupportedFuzzySampleShape",
            "the current fuzzy backend requires the same bounded resolution on both axes",
        )),
        _ => Ok(()),
    }
}

fn is_fuzzy_family(value: &str) -> bool {
    FuzzyFamily::from_id(value).is_some()
}

fn validate_resolution(label: &str, resolution: usize) -> ServiceResult<()> {
    if (2..=MAX_FUZZY_GRID_RESOLUTION).contains(&resolution) {
        Ok(())
    } else {
        Err(command_error(
            "invalidFuzzyResolution",
            format!("{label} must be in 2..={MAX_FUZZY_GRID_RESOLUTION}"),
        ))
    }
}

fn validate_positive_limit(label: &str, value: usize, maximum: usize) -> ServiceResult<()> {
    if value == 0 || value > maximum {
        Err(command_error(
            "invalidPersistedLimit",
            format!("{label} must be in 1..={maximum}"),
        ))
    } else {
        Ok(())
    }
}

fn validate_variable(variable: &str) -> ServiceResult<()> {
    validate_text("variable name", variable, MAX_TEXT_FIELD_BYTES, true)
}

fn validate_text(label: &str, value: &str, maximum: usize, required: bool) -> ServiceResult<()> {
    if required && value.trim().is_empty() {
        return Err(command_error(
            "emptyPersistedField",
            format!("{label} must not be empty"),
        ));
    }
    if value.len() > maximum {
        return Err(limit_error(label, value.len(), maximum));
    }
    Ok(())
}

fn limit_error(label: &str, actual: usize, maximum: usize) -> CommandErrorDto {
    command_error(
        "persistedLimitExceeded",
        format!("{label} contains {actual} items/bytes, exceeding the limit of {maximum}"),
    )
}

pub(crate) fn checked_path(path: String, extension: &str, kind: &str) -> ServiceResult<PathBuf> {
    let path = PathBuf::from(path);
    if path.as_os_str().is_empty() {
        return Err(command_error(
            "invalidPath",
            format!("{kind} path is empty"),
        ));
    }
    let actual = path.extension().and_then(|value| value.to_str());
    if !actual.is_some_and(|value| value.eq_ignore_ascii_case(extension)) {
        return Err(command_error(
            "wrongFileExtension",
            format!("{kind} path must end in .{extension}"),
        ));
    }
    Ok(path)
}

fn read_bounded(path: &Path, maximum: u64, kind: &str) -> ServiceResult<Vec<u8>> {
    let metadata = fs::metadata(path).map_err(|error| file_error("read", kind, path, error))?;
    if !metadata.is_file() {
        return Err(command_error(
            "invalidFileType",
            format!("{} is not a regular {kind} file", path.display()),
        ));
    }
    if metadata.len() > maximum {
        return Err(command_error(
            "fileTooLarge",
            format!(
                "{kind} file is {} bytes, exceeding the limit of {maximum} bytes",
                metadata.len()
            ),
        ));
    }
    let mut file = File::open(path).map_err(|error| file_error("open", kind, path, error))?;
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len().min(maximum)).unwrap_or(0));
    Read::by_ref(&mut file)
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error("read", kind, path, error))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > maximum {
        return Err(command_error(
            "fileTooLarge",
            format!("{kind} file exceeds the limit of {maximum} bytes"),
        ));
    }
    Ok(bytes)
}

fn parse_versioned<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
    expected_format: &str,
    kind: &str,
    newer_code: &str,
) -> ServiceResult<T> {
    let header: FileHeader = serde_json::from_slice(bytes).map_err(|error| {
        command_error(
            "invalidJson",
            format!("could not parse {kind} JSON: {error}"),
        )
    })?;
    let format = header.format.ok_or_else(|| {
        command_error(
            "missingFormat",
            format!("{kind} file has no format identifier"),
        )
    })?;
    if format != expected_format {
        return Err(command_error(
            "incorrectFormat",
            format!("expected format '{expected_format}', but the file declares '{format}'"),
        ));
    }
    let version = header.schema_version.ok_or_else(|| {
        command_error(
            "missingSchemaVersion",
            format!("{kind} file has no schemaVersion"),
        )
    })?;
    if version > SCHEMA_VERSION {
        return Err(command_error(
            newer_code,
            format!(
                "This {kind} was created by a newer TinyLogic version (schema {version}; supported schema {SCHEMA_VERSION})."
            ),
        ));
    }
    if version != SCHEMA_VERSION {
        return Err(command_error(
            "unsupportedSchemaVersion",
            format!("unsupported {kind} schema {version}; supported schema is {SCHEMA_VERSION}"),
        ));
    }
    serde_json::from_slice(bytes).map_err(|error| {
        command_error(
            "invalidSchema",
            format!("{kind} does not match schema version {SCHEMA_VERSION}: {error}"),
        )
    })
}

fn serialize_bounded<T: Serialize>(value: &T, maximum: u64, kind: &str) -> ServiceResult<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        command_error(
            "serializationFailed",
            format!("could not serialize {kind}: {error}"),
        )
    })?;
    bytes.push(b'\n');
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > maximum {
        return Err(command_error(
            "fileTooLarge",
            format!("serialized {kind} exceeds the limit of {maximum} bytes"),
        ));
    }
    Ok(bytes)
}

pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> ServiceResult<FileWriteDto> {
    atomic_write(path, |writer| {
        writer
            .write_all(bytes)
            .map_err(|error| file_error("write", "output", path, error))
    })
}

pub(crate) fn atomic_write(
    path: &Path,
    write_content: impl FnOnce(&mut BufWriter<File>) -> ServiceResult<()>,
) -> ServiceResult<FileWriteDto> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(command_error(
            "outputDirectoryMissing",
            format!("output directory {} does not exist", parent.display()),
        ));
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(command_error(
                "unsafeOutputTarget",
                format!(
                    "refusing to replace non-regular output target {}",
                    path.display()
                ),
            ));
        }
    }

    let (temporary_path, file) = create_sibling(path, "tmp")?;
    let write_result = (|| {
        let mut writer = BufWriter::new(file);
        write_content(&mut writer)?;
        writer
            .flush()
            .map_err(|error| file_error("flush", "output", &temporary_path, error))?;
        let file = writer
            .into_inner()
            .map_err(|error| file_error("flush", "output", &temporary_path, error.into_error()))?;
        file.sync_all()
            .map_err(|error| file_error("sync", "output", &temporary_path, error))?;
        Ok::<_, CommandErrorDto>(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }

    if let Err(error) = replace_with_sibling(path, &temporary_path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }
    let bytes_written = fs::metadata(path)
        .map_err(|error| file_error("inspect", "output", path, error))?
        .len();
    Ok(FileWriteDto {
        path: path.to_string_lossy().into_owned(),
        bytes_written,
    })
}

fn create_sibling(target: &Path, suffix: &str) -> ServiceResult<(PathBuf, File)> {
    for _ in 0..128 {
        let candidate = sibling_name(target, suffix);
        match OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(file_error("create", "temporary output", &candidate, error)),
        }
    }
    Err(command_error(
        "temporaryFileUnavailable",
        format!(
            "could not reserve a temporary sibling for {}",
            target.display()
        ),
    ))
}

fn sibling_name(target: &Path, suffix: &str) -> PathBuf {
    let counter = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("tinylogic-output");
    target.with_file_name(format!(".{name}.{suffix}-{}-{counter}", std::process::id()))
}

fn replace_with_sibling(target: &Path, temporary: &Path) -> ServiceResult<()> {
    if !target.exists() {
        return fs::rename(temporary, target)
            .map_err(|error| file_error("replace", "output", target, error));
    }

    let backup = (0..128)
        .map(|_| sibling_name(target, "previous"))
        .find(|candidate| !candidate.exists())
        .ok_or_else(|| {
            command_error(
                "backupFileUnavailable",
                format!(
                    "could not reserve a replacement backup for {}",
                    target.display()
                ),
            )
        })?;
    fs::rename(target, &backup)
        .map_err(|error| file_error("prepare replacement", "output", target, error))?;
    if let Err(error) = fs::rename(temporary, target) {
        let restore = fs::rename(&backup, target);
        return Err(command_error(
            "fileReplaceFailed",
            if let Err(restore_error) = restore {
                format!(
                    "could not replace {} ({error}); recovery copy remains at {} and restoring it also failed: {restore_error}",
                    target.display(),
                    backup.display()
                )
            } else {
                format!(
                    "could not replace {}: {error}; the previous file was restored",
                    target.display()
                )
            },
        ));
    }
    let _ = fs::remove_file(backup);
    Ok(())
}

fn file_error(action: &str, kind: &str, path: &Path, error: io::Error) -> CommandErrorDto {
    command_error(
        "fileIoError",
        format!("could not {action} {kind} {}: {error}", path.display()),
    )
}

fn workspace_document(session: &DesktopSession) -> WorkspaceDocumentDto {
    WorkspaceDocumentDto {
        path: session
            .current_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        authoring: session.authoring.clone(),
        editor: editor_snapshot_dto(session),
        pinned_candidates: pinned_candidate_summaries(&session.authoring.pinned_candidates),
    }
}

pub(crate) fn pinned_candidate_summaries(
    candidates: &[PinnedCandidateDto],
) -> Vec<PinnedCandidateSummaryDto> {
    candidates
        .iter()
        .map(|candidate| PinnedCandidateSummaryDto {
            id: candidate.id.clone(),
            label: candidate.label.clone(),
            logic_id: candidate.logic.id.clone(),
            logic_name: candidate.logic.name.clone(),
            value_count: candidate.logic.values.len(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::{
        editor_clone_builtin_service, editor_rename_value_service, editor_reorder_value_service,
        editor_snapshot_service, editor_use_custom_service,
    };
    use std::sync::atomic::AtomicU64;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_path(extension: &str) -> PathBuf {
        let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "tinylogic-persistence-test-{}-{counter}.{extension}",
            std::process::id()
        ))
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_file(path);
    }

    #[test]
    fn workspace_round_trip_preserves_active_custom_and_newer_draft() {
        let path = test_path("tinylogic");
        let state = DesktopState::default();
        let applied = editor_clone_builtin_service(&state, "k3").expect("clone K3");
        editor_use_custom_service(&state).expect("apply K3");
        let middle = applied
            .values
            .iter()
            .find(|value| value.name == "U")
            .expect("K3 middle")
            .key;
        editor_rename_value_service(&state, ValueKey::from_raw(middle), "Maybe".to_owned())
            .expect("newer draft edit");

        let mut authoring = WorkspaceAuthoringDto {
            primary_formula: "p -> p".to_owned(),
            comparison_formula: "!p | p".to_owned(),
            selected_semantics: "custom".to_owned(),
            ..WorkspaceAuthoringDto::default()
        };
        authoring.assignments.push(WorkspaceAssignmentDto {
            variable: "p".to_owned(),
            value: 1,
        });
        authoring.pinned_candidates.push(PinnedCandidateDto {
            id: "k3-example".to_owned(),
            label: "K3 candidate".to_owned(),
            logic: portable_editor(
                &EditableLogic::from_builtin("k3").expect("registered built-in"),
            ),
        });
        workspace_save_as_service(
            &state,
            path.to_string_lossy().into_owned(),
            authoring.clone(),
        )
        .expect("save workspace");

        let reopened = DesktopState::default();
        let loaded = workspace_open_service(&reopened, path.to_string_lossy().into_owned())
            .expect("load workspace");
        assert_eq!(loaded.authoring, authoring);
        assert_eq!(loaded.editor.apply_state, "unappliedChanges");
        assert_eq!(loaded.editor.active_revision, Some(applied.draft_revision));
        assert!(loaded
            .editor
            .values
            .iter()
            .any(|value| value.name == "Maybe"));
        assert_eq!(
            loaded.editor.compiled_custom.expect("active custom").values[1].name,
            "U"
        );
        cleanup(&path);
    }

    #[test]
    fn reordered_stable_identity_survives_workspace_round_trip() {
        let path = test_path("tinylogic");
        let state = DesktopState::default();
        let original = editor_clone_builtin_service(&state, "k3").expect("clone K3");
        let false_key = original
            .values
            .iter()
            .find(|value| value.name == "F")
            .expect("F")
            .key;
        let true_key = original
            .values
            .iter()
            .find(|value| value.name == "T")
            .expect("T")
            .key;
        editor_reorder_value_service(&state, ValueKey::from_raw(true_key), 0).expect("reorder");
        workspace_save_as_service(
            &state,
            path.to_string_lossy().into_owned(),
            WorkspaceAuthoringDto::default(),
        )
        .expect("save");

        let reopened = DesktopState::default();
        workspace_open_service(&reopened, path.to_string_lossy().into_owned()).expect("load");
        let session = lock_session(&reopened).expect("session");
        assert_eq!(session.editor.values()[0].key().raw(), true_key);
        assert_eq!(
            session
                .editor
                .binary_output(
                    TruthTableOperator::And,
                    ValueKey::from_raw(false_key),
                    ValueKey::from_raw(true_key),
                )
                .flatten()
                .map(ValueKey::raw),
            Some(false_key)
        );
        session.editor.compile().expect("runtime remains valid");
        drop(session);
        cleanup(&path);
    }

    #[test]
    fn malformed_and_newer_files_leave_the_current_session_unchanged() {
        let malformed = test_path("tinylogic");
        fs::write(&malformed, b"{not-json").expect("write malformed test file");
        let newer = test_path("tinylogic");
        fs::write(
            &newer,
            br#"{"format":"tinylogic-workspace","schemaVersion":999}"#,
        )
        .expect("write newer test file");
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "lp").expect("distinct current draft");
        let before = editor_snapshot_service(&state).expect("before");

        assert_eq!(
            workspace_open_service(&state, malformed.to_string_lossy().into_owned())
                .expect_err("malformed file rejected")
                .code,
            "invalidJson"
        );
        assert_eq!(
            editor_snapshot_service(&state).expect("after malformed"),
            before
        );
        assert_eq!(
            workspace_open_service(&state, newer.to_string_lossy().into_owned())
                .expect_err("newer file rejected")
                .code,
            "newerWorkspaceVersion"
        );
        assert_eq!(
            editor_snapshot_service(&state).expect("after newer"),
            before
        );
        cleanup(&malformed);
        cleanup(&newer);
    }

    #[test]
    fn dangling_matrix_reference_is_rejected_transactionally() {
        let path = test_path("tinylogic");
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("draft");
        workspace_save_as_service(
            &state,
            path.to_string_lossy().into_owned(),
            WorkspaceAuthoringDto::default(),
        )
        .expect("save valid file");
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).expect("read")).expect("parse");
        json["workspace"]["draft"]["matrices"]["and"][0]["output"] =
            serde_json::Value::from(9_999_u64);
        fs::write(&path, serde_json::to_vec(&json).expect("serialize")).expect("corrupt");

        let target = DesktopState::default();
        editor_clone_builtin_service(&target, "lp").expect("current LP");
        let before = editor_snapshot_service(&target).expect("before");
        let error = workspace_open_service(&target, path.to_string_lossy().into_owned())
            .expect_err("dangling result rejected");
        assert_eq!(error.code, "invalidEditorCell");
        assert_eq!(editor_snapshot_service(&target).expect("after"), before);
        cleanup(&path);
    }

    #[test]
    fn portable_logic_round_trip_preserves_reordered_keys_and_does_not_apply() {
        let path = test_path("tinylogic-logic");
        let source = DesktopState::default();
        let snapshot = editor_clone_builtin_service(&source, "k3").expect("clone");
        let true_key = snapshot
            .values
            .iter()
            .find(|value| value.name == "T")
            .expect("T")
            .key;
        editor_reorder_value_service(&source, ValueKey::from_raw(true_key), 0).expect("reorder");
        portable_logic_export_service(&source, path.to_string_lossy().into_owned())
            .expect("export");

        let target = DesktopState::default();
        editor_clone_builtin_service(&target, "lp").expect("LP draft");
        editor_use_custom_service(&target).expect("apply LP");
        let imported = portable_logic_import_service(&target, path.to_string_lossy().into_owned())
            .expect("import");
        assert_eq!(imported.values[0].key, true_key);
        assert_eq!(imported.apply_state, "unappliedChanges");
        assert_eq!(
            imported
                .compiled_custom
                .expect("old active remains")
                .logic_id,
            "lp"
        );
        cleanup(&path);
    }

    #[test]
    fn fuzzy_authoring_round_trip_reproduces_direct_evaluation() {
        let path = test_path("tinylogic");
        let state = DesktopState::default();
        let authoring = WorkspaceAuthoringDto {
            primary_formula: "p -> q".to_owned(),
            selected_semantics: "fuzzy:lukasiewicz-strong".to_owned(),
            fuzzy: FuzzyAuthoringDto {
                family_id: "lukasiewicz-strong".to_owned(),
                assignments: vec![
                    FuzzyAssignmentDto {
                        variable: "p".to_owned(),
                        value: 0.75,
                    },
                    FuzzyAssignmentDto {
                        variable: "q".to_owned(),
                        value: 0.25,
                    },
                ],
                sample: FuzzySampleConfigDto {
                    varying_variables: vec!["p".to_owned(), "q".to_owned()],
                    fixed_assignments: Vec::new(),
                    resolution_x: 11,
                    resolution_y: Some(11),
                },
            },
            ..WorkspaceAuthoringDto::default()
        };
        let prepared =
            tinylogic::laboratory::prepare_formula(&authoring.primary_formula).expect("formula");
        let before = tinylogic::evaluator::fuzzy::evaluate(
            prepared.program(),
            FuzzyFamily::LukasiewiczStrong,
            &[0.75, 0.25],
        )
        .expect("direct fuzzy evaluation");
        workspace_save_as_service(
            &state,
            path.to_string_lossy().into_owned(),
            authoring.clone(),
        )
        .expect("save fuzzy workspace");

        let reopened = DesktopState::default();
        let loaded = workspace_open_service(&reopened, path.to_string_lossy().into_owned())
            .expect("load fuzzy workspace");
        assert_eq!(loaded.authoring.fuzzy, authoring.fuzzy);
        let assignments = prepared
            .variable_names()
            .iter()
            .map(|variable| {
                loaded
                    .authoring
                    .fuzzy
                    .assignments
                    .iter()
                    .find(|assignment| assignment.variable == *variable)
                    .expect("named assignment")
                    .value
            })
            .collect::<Vec<_>>();
        let after = tinylogic::evaluator::fuzzy::evaluate(
            prepared.program(),
            FuzzyFamily::LukasiewiczStrong,
            &assignments,
        )
        .expect("reproduced fuzzy evaluation");
        assert_eq!(after, before);
        cleanup(&path);
    }

    #[test]
    fn fuzzy_sample_fixed_values_round_trip_separately_from_direct_assignments() {
        let path = test_path("tinylogic");
        let state = DesktopState::default();
        let authoring = WorkspaceAuthoringDto {
            primary_formula: "(p -> q) & r".to_owned(),
            selected_semantics: "fuzzy:godel".to_owned(),
            fuzzy: FuzzyAuthoringDto {
                family_id: "godel".to_owned(),
                assignments: vec![
                    FuzzyAssignmentDto {
                        variable: "p".to_owned(),
                        value: 0.8,
                    },
                    FuzzyAssignmentDto {
                        variable: "q".to_owned(),
                        value: 0.6,
                    },
                    FuzzyAssignmentDto {
                        variable: "r".to_owned(),
                        value: 0.9,
                    },
                ],
                sample: FuzzySampleConfigDto {
                    varying_variables: vec!["p".to_owned()],
                    fixed_assignments: vec![
                        FuzzyAssignmentDto {
                            variable: "q".to_owned(),
                            value: 0.2,
                        },
                        FuzzyAssignmentDto {
                            variable: "r".to_owned(),
                            value: 0.3,
                        },
                    ],
                    resolution_x: 17,
                    resolution_y: None,
                },
            },
            ..WorkspaceAuthoringDto::default()
        };
        workspace_save_as_service(
            &state,
            path.to_string_lossy().into_owned(),
            authoring.clone(),
        )
        .expect("save fuzzy authoring");

        let reopened = DesktopState::default();
        let loaded = workspace_open_service(&reopened, path.to_string_lossy().into_owned())
            .expect("load fuzzy authoring");
        assert_eq!(loaded.authoring.fuzzy, authoring.fuzzy);
        assert_eq!(loaded.authoring.fuzzy.assignments[2].value, 0.9);
        assert_eq!(
            loaded.authoring.fuzzy.sample.fixed_assignments[1].value,
            0.3
        );
        cleanup(&path);
    }

    #[test]
    fn invalid_fuzzy_sample_variable_is_rejected_transactionally() {
        let path = test_path("tinylogic");
        let source = DesktopState::default();
        let authoring = WorkspaceAuthoringDto {
            primary_formula: "p -> q".to_owned(),
            selected_semantics: "fuzzy:zadeh-kd".to_owned(),
            fuzzy: FuzzyAuthoringDto {
                family_id: "zadeh-kd".to_owned(),
                assignments: vec![FuzzyAssignmentDto {
                    variable: "q".to_owned(),
                    value: 0.5,
                }],
                sample: FuzzySampleConfigDto {
                    varying_variables: vec!["x".to_owned()],
                    fixed_assignments: vec![FuzzyAssignmentDto {
                        variable: "q".to_owned(),
                        value: 0.25,
                    }],
                    resolution_x: 11,
                    resolution_y: None,
                },
            },
            ..WorkspaceAuthoringDto::default()
        };
        let valid_path = test_path("tinylogic");
        workspace_save_as_service(
            &source,
            valid_path.to_string_lossy().into_owned(),
            WorkspaceAuthoringDto::default(),
        )
        .expect("save structurally valid workspace");
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&valid_path).expect("read")).expect("parse");
        json["workspace"]["authoring"] = serde_json::to_value(authoring).expect("authoring JSON");
        fs::write(&path, serde_json::to_vec(&json).expect("serialize")).expect("write");

        let target = DesktopState::default();
        editor_clone_builtin_service(&target, "lp").expect("current LP draft");
        let before = editor_snapshot_service(&target).expect("before");
        let error = workspace_open_service(&target, path.to_string_lossy().into_owned())
            .expect_err("unknown fuzzy axis rejected");
        assert_eq!(error.code, "unknownFuzzySampleVariable");
        assert_eq!(editor_snapshot_service(&target).expect("after"), before);
        cleanup(&path);
        cleanup(&valid_path);
    }

    #[test]
    fn undo_restore_changes_only_the_draft_and_is_transactional() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("K3");
        let applied = editor_use_custom_service(&state).expect("apply");
        let mut restored = {
            let session = lock_session(&state).expect("session");
            portable_editor(&session.editor)
        };
        restored.name = "Restored draft".to_owned();
        let result = editor_restore_snapshot_service(&state, restored.clone()).expect("restore");
        assert_eq!(result.name, "Restored draft");
        assert_eq!(result.active_revision, Some(applied.draft_revision));
        assert_eq!(result.apply_state, "unappliedChanges");
        assert_eq!(
            result.compiled_custom.expect("active remains").name,
            "Kleene K3"
        );

        restored.matrices.not[0].output = Some(99_999);
        let before = editor_snapshot_service(&state).expect("before invalid restore");
        assert!(editor_restore_snapshot_service(&state, restored).is_err());
        assert_eq!(editor_snapshot_service(&state).expect("after"), before);
    }

    #[test]
    fn oversized_file_is_rejected_before_json_parsing() {
        let path = test_path("tinylogic");
        let file = File::create(&path).expect("create");
        file.set_len(MAX_WORKSPACE_BYTES + 1).expect("size file");
        let error = workspace_open_service(
            &DesktopState::default(),
            path.to_string_lossy().into_owned(),
        )
        .expect_err("oversized file rejected");
        assert_eq!(error.code, "fileTooLarge");
        cleanup(&path);
    }

    #[test]
    fn interrupted_sibling_write_preserves_old_file_and_removes_temporary_output() {
        let directory = test_path("directory");
        fs::create_dir(&directory).expect("create isolated directory");
        let target = directory.join("Existing workspace.tinylogic");
        fs::write(&target, b"old-authoring").expect("write existing target");

        let error = atomic_write(&target, |writer| {
            writer
                .write_all(b"partial replacement")
                .expect("write partial sibling");
            Err(command_error(
                "simulatedInterruption",
                "stop before flush and replacement",
            ))
        })
        .expect_err("simulated interruption must fail");

        assert_eq!(error.code, "simulatedInterruption");
        assert_eq!(
            fs::read(&target).expect("read old target"),
            b"old-authoring"
        );
        let entries = fs::read_dir(&directory)
            .expect("read test directory")
            .map(|entry| entry.expect("entry").file_name())
            .collect::<Vec<_>>();
        assert_eq!(
            entries,
            vec![target.file_name().expect("target name").to_owned()]
        );
        cleanup(&target);
        fs::remove_dir(&directory).expect("remove isolated directory");
    }

    #[test]
    fn failed_save_as_does_not_commit_authoring_or_a_workspace_path() {
        let state = DesktopState::default();
        let before = workspace_snapshot_service(&state).expect("snapshot before failed save");
        let missing_parent = test_path("missing").join("Research Ł3.tinylogic");
        let mut authoring = WorkspaceAuthoringDto::default();
        authoring.primary_formula = "p -> p".to_owned();

        let error = workspace_save_as_service(
            &state,
            missing_parent.to_string_lossy().into_owned(),
            authoring,
        )
        .expect_err("missing parent must fail");

        assert_eq!(error.code, "outputDirectoryMissing");
        assert_eq!(
            workspace_snapshot_service(&state).expect("snapshot after failed save"),
            before
        );
    }
}
