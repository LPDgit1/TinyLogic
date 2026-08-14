//! Synchronous adapter services used by thin Tauri commands and direct tests.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use tinylogic::ast::TruthConstant;
use tinylogic::compiler::CompileError;
use tinylogic::evaluator::{finite as finite_evaluator, scalar as boolean_evaluator};
use tinylogic::evaluator::{DenseTraceMatrixCoordinate, TraceOperation};
use tinylogic::laboratory as lab;
use tinylogic::logic::{
    builtin_logic, builtin_logics, AssignmentEnumerationError, AssignmentSpace, FiniteLogic,
    FiniteLogicError, TruthTableCellLocation, TruthTableOperator, TruthValueId,
};
use tinylogic::parser::ParseError;
use tinylogic::query::{
    boolean as boolean_query, finite as finite_query, prepare_equivalence,
    EquivalencePreparationError, EquivalenceResult, FormulaSide, QueryError, QueryPolicy,
    ValidityResult,
};

use crate::dto::*;
use crate::editor::{
    EditableCellLocation, EditableConstant, EditableLogic, EditableLogicError, ValueKey,
};

pub type ServiceResult<T> = Result<T, CommandErrorDto>;

pub(crate) struct DesktopSession {
    pub(crate) editor: EditableLogic,
    pub(crate) draft_revision: u64,
    pub(crate) draft_base: Option<DraftBaseLogic>,
    pub(crate) active_custom: Option<ActiveCustomLogic>,
    pub(crate) authoring: WorkspaceAuthoringDto,
    pub(crate) current_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub(crate) struct DraftBaseLogic {
    pub(crate) logic: FiniteLogic,
    pub(crate) editor: EditableLogic,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveCustomLogic {
    pub(crate) logic: FiniteLogic,
    /// Exact stable-key snapshot from which the runtime logic was compiled.
    /// This keeps dense runtime coordinates navigable after later draft edits.
    pub(crate) editor: EditableLogic,
    pub(crate) revision: u64,
}

/// Shared desktop state: one current stable-key draft and its optional compiled logic.
pub struct DesktopState {
    pub(crate) session: Mutex<DesktopSession>,
    pub(crate) synthesis: Mutex<SynthesisRegistry>,
}

#[derive(Default)]
pub(crate) struct SynthesisRegistry {
    next_job_id: u64,
    active: Option<Arc<SynthesisJob>>,
}

struct SynthesisJob {
    id: u64,
    cancellation_requested: AtomicBool,
    data: Mutex<SynthesisJobData>,
    base: Option<SynthesisBase>,
    editor_template: EditableLogic,
}

#[derive(Clone)]
struct SynthesisBase {
    logic: FiniteLogic,
    candidate_to_base: Vec<TruthValueId>,
}

struct SynthesisJobData {
    status: SynthesisJobStatus,
    progress: lab::SynthesisProgress,
    candidates: Vec<lab::SynthesisCandidate>,
    exhaustion: Option<lab::WorkBudgetExhaustion>,
    error: Option<CommandErrorDto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SynthesisJobStatus {
    Running,
    Complete,
    WorkBudgetExhausted,
    Cancelled,
    Failed,
}

impl Default for DesktopState {
    fn default() -> Self {
        Self {
            session: Mutex::new(DesktopSession {
                editor: EditableLogic::new("custom", "Custom Logic"),
                draft_revision: 0,
                draft_base: None,
                active_custom: None,
                authoring: WorkspaceAuthoringDto::default(),
                current_path: None,
            }),
            synthesis: Mutex::new(SynthesisRegistry::default()),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum SelectedLogic {
    Boolean,
    Finite {
        selection_id: String,
        custom: bool,
        logic: Box<FiniteLogic>,
        editor: Option<Box<EditableLogic>>,
    },
}

impl SelectedLogic {
    fn selection_id(&self) -> &str {
        match self {
            Self::Boolean => "boolean",
            Self::Finite { selection_id, .. } => selection_id,
        }
    }

    pub(crate) fn summary(&self) -> LogicSummaryDto {
        match self {
            Self::Boolean => boolean_summary(),
            Self::Finite {
                selection_id,
                custom,
                logic,
                ..
            } => finite_summary(selection_id, logic, *custom),
        }
    }

    pub(crate) fn finite(&self) -> ServiceResult<&FiniteLogic> {
        match self {
            Self::Boolean => Err(command_error(
                "finiteLogicRequired",
                "this operation requires a validated finite logic; select classical, K3, LP, L3, or the compiled custom logic",
            )),
            Self::Finite { logic, .. } => Ok(logic.as_ref()),
        }
    }

    fn is_custom(&self) -> bool {
        matches!(self, Self::Finite { custom: true, .. })
    }
}

pub(crate) fn lock_session(state: &DesktopState) -> ServiceResult<MutexGuard<'_, DesktopSession>> {
    state.session.lock().map_err(|_| {
        command_error(
            "stateUnavailable",
            "desktop state is unavailable because an earlier operation terminated unexpectedly",
        )
    })
}

pub(crate) fn lock_synthesis_registry(
    state: &DesktopState,
) -> ServiceResult<MutexGuard<'_, SynthesisRegistry>> {
    state.synthesis.lock().map_err(|_| {
        command_error(
            "synthesisStateUnavailable",
            "synthesis job state is unavailable because an earlier worker terminated unexpectedly",
        )
    })
}

pub(crate) fn clear_synthesis_registry(registry: &mut SynthesisRegistry) {
    if let Some(active) = registry.active.take() {
        active.cancellation_requested.store(true, Ordering::Release);
    }
}

fn lock_synthesis_data(job: &SynthesisJob) -> ServiceResult<MutexGuard<'_, SynthesisJobData>> {
    job.data.lock().map_err(|_| {
        command_error(
            "synthesisJobUnavailable",
            "the synthesis job is unavailable because its worker terminated unexpectedly",
        )
    })
}

fn synthesis_job(state: &DesktopState, job_id: u64) -> ServiceResult<Arc<SynthesisJob>> {
    lock_synthesis_registry(state)?
        .active
        .as_ref()
        .filter(|job| job.id == job_id)
        .cloned()
        .ok_or_else(|| {
            command_error(
                "unknownSynthesisJob",
                format!("synthesis job {job_id} is not the active local job"),
            )
        })
}

pub(crate) fn resolve_logic(
    state: &DesktopState,
    selection_id: &str,
) -> ServiceResult<SelectedLogic> {
    if selection_id == "boolean" {
        return Ok(SelectedLogic::Boolean);
    }
    if selection_id == "custom" {
        let session = lock_session(state)?;
        return session
            .active_custom
            .as_ref()
            .map(|active| SelectedLogic::Finite {
                selection_id: "custom".to_owned(),
                custom: true,
                logic: Box::new(active.logic.clone()),
                editor: Some(Box::new(active.editor.clone())),
            })
            .ok_or_else(|| {
                command_error(
                    "customLogicUnavailable",
                    "no editor revision has been applied as the active custom logic yet",
                )
            });
    }
    builtin_logic(selection_id)
        .cloned()
        .map(|logic| SelectedLogic::Finite {
            selection_id: selection_id.to_owned(),
            custom: false,
            logic: Box::new(logic),
            editor: None,
        })
        .ok_or_else(|| {
            command_error(
                "unknownLogic",
                format!("unknown logic selection '{selection_id}'"),
            )
        })
}

pub fn list_logics_service(state: &DesktopState) -> ServiceResult<Vec<LogicSummaryDto>> {
    let mut summaries = vec![boolean_summary()];
    summaries.extend(
        builtin_logics()
            .into_iter()
            .map(|logic| finite_summary(logic.id(), logic, false)),
    );
    if let Some(active) = &lock_session(state)?.active_custom {
        summaries.push(finite_summary("custom", &active.logic, true));
    }
    Ok(summaries)
}

pub fn parse_formula_service(source: &str) -> ServiceResult<ParseFormulaDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    Ok(ParseFormulaDto {
        canonical_source: prepared.canonical_source(),
        variables: prepared.variable_names().to_vec(),
        info: formula_info_dto(prepared.info()),
    })
}

pub fn evaluate_formula_service(
    source: &str,
    selected: &SelectedLogic,
    assignment: &[u8],
) -> ServiceResult<EvaluationDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let summary = selected.summary();
    let (assignment_dto, result) = match selected {
        SelectedLogic::Boolean => {
            let values = boolean_assignment(assignment)?;
            let result = boolean_evaluator::evaluate(prepared.program(), &values)
                .map_err(|error| command_error("invalidAssignment", error.to_string()))?;
            (
                assignment_bool_dto(prepared.variable_names(), &values),
                boolean_value(result),
            )
        }
        SelectedLogic::Finite { logic, .. } => {
            let values = assignment
                .iter()
                .copied()
                .map(TruthValueId)
                .collect::<Vec<_>>();
            let result = finite_evaluator::evaluate(prepared.program(), logic, &values)
                .map_err(|error| command_error("invalidAssignment", error.to_string()))?;
            (
                assignment_finite_dto(prepared.variable_names(), &values, logic),
                finite_value(logic, result),
            )
        }
    };
    Ok(EvaluationDto {
        logic: summary,
        canonical_source: prepared.canonical_source(),
        assignment: assignment_dto,
        result,
    })
}

pub fn evaluation_trace_service(
    source: &str,
    selected: &SelectedLogic,
    assignment: &[u8],
) -> ServiceResult<EvaluationTraceDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let summary = selected.summary();
    let canonical_source = prepared.canonical_source();
    match selected {
        SelectedLogic::Boolean => {
            let values = boolean_assignment(assignment)?;
            let trace = boolean_evaluator::evaluate_with_trace(prepared.program(), &values)
                .map_err(|error| command_error("invalidAssignment", error.to_string()))?;
            Ok(EvaluationTraceDto {
                logic: summary,
                canonical_source,
                assignment: assignment_bool_dto(prepared.variable_names(), &values),
                steps: trace
                    .steps
                    .into_iter()
                    .map(|step| EvaluationTraceStepDto {
                        instruction_index: step.instruction_index,
                        operation: trace_operation_name(step.operation),
                        source_label: trace_source_label(step.operation, prepared.variable_names()),
                        destination_register: step.destination.0,
                        inputs: step
                            .inputs
                            .into_iter()
                            .map(|input| TraceInputDto {
                                register: input.register.0,
                                value: boolean_value(input.value),
                            })
                            .collect(),
                        result: boolean_value(step.result),
                        matrix: None,
                    })
                    .collect(),
                result: boolean_value(trace.result),
            })
        }
        SelectedLogic::Finite { logic, .. } => {
            let values = assignment
                .iter()
                .copied()
                .map(TruthValueId)
                .collect::<Vec<_>>();
            let trace = finite_evaluator::evaluate_with_trace(prepared.program(), logic, &values)
                .map_err(|error| command_error("invalidAssignment", error.to_string()))?;
            Ok(EvaluationTraceDto {
                logic: summary,
                canonical_source,
                assignment: assignment_finite_dto(prepared.variable_names(), &values, logic),
                steps: trace
                    .steps
                    .into_iter()
                    .map(|step| EvaluationTraceStepDto {
                        instruction_index: step.instruction_index,
                        operation: trace_operation_name(step.operation),
                        source_label: trace_source_label(step.operation, prepared.variable_names()),
                        destination_register: step.destination.0,
                        inputs: step
                            .inputs
                            .into_iter()
                            .map(|input| TraceInputDto {
                                register: input.register.0,
                                value: finite_value(logic, input.value),
                            })
                            .collect(),
                        result: finite_value(logic, step.result),
                        matrix: step
                            .matrix_coordinate
                            .map(|coordinate| trace_matrix_dto(selected, coordinate)),
                    })
                    .collect(),
                result: finite_value(logic, trace.result),
            })
        }
    }
}

fn trace_operation_name(operation: TraceOperation) -> String {
    match operation {
        TraceOperation::Constant(_) => "constant",
        TraceOperation::Variable(_) => "variable",
        TraceOperation::Not => "not",
        TraceOperation::And => "and",
        TraceOperation::Or => "or",
        TraceOperation::Implies => "implies",
        TraceOperation::Iff => "iff",
    }
    .to_owned()
}

fn trace_source_label(operation: TraceOperation, variables: &[String]) -> String {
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

fn trace_matrix_dto(
    selected: &SelectedLogic,
    coordinate: DenseTraceMatrixCoordinate,
) -> MatrixCoordinateDto {
    if let SelectedLogic::Finite {
        editor: Some(editor),
        ..
    } = selected
    {
        let row = editor.values()[coordinate.row.index()].key().raw();
        let column = coordinate
            .column
            .map(|value| editor.values()[value.index()].key().raw());
        return MatrixCoordinateDto {
            coordinate_space: "editorKey".to_owned(),
            operator: coordinate.operator.as_str().to_owned(),
            row,
            column,
            flat_index: Some(coordinate.flat_index),
        };
    }

    MatrixCoordinateDto {
        coordinate_space: "denseIndex".to_owned(),
        operator: coordinate.operator.as_str().to_owned(),
        row: u64::from(coordinate.row.0),
        column: coordinate.column.map(|value| u64::from(value.0)),
        flat_index: Some(coordinate.flat_index),
    }
}

pub fn validity_service(source: &str, selected: &SelectedLogic) -> ServiceResult<ValidityDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let variables = prepared.variable_names().to_vec();
    let canonical_source = prepared.canonical_source();
    match selected {
        SelectedLogic::Boolean => {
            let space = AssignmentSpace::new(2, prepared.variable_count())
                .map_err(assignment_space_error)?;
            let result = boolean_query::valid(prepared.program(), QueryPolicy::DEFAULT)
                .map_err(query_error)?;
            Ok(validity_bool_dto(
                selected.summary(),
                canonical_source,
                variables,
                space.row_count(),
                result,
            ))
        }
        SelectedLogic::Finite { logic, .. } => {
            let space = AssignmentSpace::new(logic.value_count(), prepared.variable_count())
                .map_err(assignment_space_error)?;
            let result = finite_query::valid(prepared.program(), logic, QueryPolicy::DEFAULT)
                .map_err(query_error)?;
            Ok(validity_finite_dto(
                selected.summary(),
                canonical_source,
                variables,
                space.row_count(),
                logic,
                result,
            ))
        }
    }
}

pub fn equivalence_service(
    left_source: &str,
    right_source: &str,
    selected: &SelectedLogic,
) -> ServiceResult<EquivalenceDto> {
    let prepared = prepare_equivalence(left_source, right_source).map_err(equivalence_error)?;
    let variables = prepared.variable_layout().names().to_vec();
    match selected {
        SelectedLogic::Boolean => {
            let total_rows = AssignmentSpace::new(2, variables.len())
                .map_err(assignment_space_error)?
                .row_count();
            let result =
                boolean_query::equivalent(&prepared, QueryPolicy::DEFAULT).map_err(query_error)?;
            Ok(equivalence_bool_dto(
                selected.summary(),
                variables,
                total_rows,
                result,
            ))
        }
        SelectedLogic::Finite { logic, .. } => {
            let total_rows = AssignmentSpace::new(logic.value_count(), variables.len())
                .map_err(assignment_space_error)?
                .row_count();
            let result = finite_query::equivalent(&prepared, logic, QueryPolicy::DEFAULT)
                .map_err(query_error)?;
            Ok(equivalence_finite_dto(
                selected.summary(),
                variables,
                total_rows,
                logic,
                result,
            ))
        }
    }
}

pub fn truth_table_page_service(
    source: &str,
    selected: &SelectedLogic,
    start: usize,
    limit: usize,
) -> ServiceResult<TruthTablePageDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let requested_end = start.checked_add(limit).ok_or_else(|| {
        command_error(
            "rowRangeOverflow",
            "truth-table page start plus limit exceeds the platform row range",
        )
    })?;
    let variables = prepared.variable_names().to_vec();
    let canonical_source = prepared.canonical_source();
    let summary = selected.summary();
    match selected {
        SelectedLogic::Boolean => {
            let total_rows = AssignmentSpace::new(2, prepared.variable_count())
                .map_err(assignment_space_error)?
                .row_count();
            let end = requested_end.min(total_rows);
            let mut cursor = boolean_query::truth_table_range(
                prepared.program(),
                QueryPolicy::DEFAULT,
                start..end,
            )
            .map_err(query_error)?;
            debug_assert_eq!(cursor.total_rows(), total_rows);
            let truncated = cursor.is_truncated();
            let mut rows = Vec::with_capacity(end - start);
            while let Some(row) = cursor.next_row().map_err(query_error)? {
                rows.push(TruthTableRowDto {
                    row_index: row.row_index,
                    assignment: assignment_bool_dto(&variables, row.assignment),
                    result: boolean_value(row.result),
                });
            }
            Ok(TruthTablePageDto {
                logic: summary,
                canonical_source,
                variables,
                total_rows,
                start,
                end,
                truncated,
                rows,
            })
        }
        SelectedLogic::Finite { logic, .. } => {
            let total_rows = AssignmentSpace::new(logic.value_count(), prepared.variable_count())
                .map_err(assignment_space_error)?
                .row_count();
            let end = requested_end.min(total_rows);
            let mut cursor = finite_query::truth_table_range(
                prepared.program(),
                logic,
                QueryPolicy::DEFAULT,
                start..end,
            )
            .map_err(query_error)?;
            debug_assert_eq!(cursor.total_rows(), total_rows);
            let truncated = cursor.is_truncated();
            let mut rows = Vec::with_capacity(end - start);
            while let Some(row) = cursor.next_row().map_err(query_error)? {
                rows.push(TruthTableRowDto {
                    row_index: row.row_index,
                    assignment: assignment_finite_dto(&variables, row.assignment, logic),
                    result: finite_value(logic, row.result),
                });
            }
            Ok(TruthTablePageDto {
                logic: summary,
                canonical_source,
                variables,
                total_rows,
                start,
                end,
                truncated,
                rows,
            })
        }
    }
}

pub fn formula_structure_service(source: &str) -> ServiceResult<FormulaStructureDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let ast = prepared.ast_graph();
    let dag = prepared.dag_graph();
    Ok(FormulaStructureDto {
        canonical_source: prepared.canonical_source(),
        info: formula_info_dto(prepared.info()),
        ast: AstGraphDto {
            root: ast.root,
            nodes: ast
                .nodes
                .into_iter()
                .map(|node| AstNodeDto {
                    id: node.id,
                    kind: node_kind(node.kind),
                    label: node.label,
                    children: node.children,
                })
                .collect(),
        },
        dag: DagGraphDto {
            root: dag.root,
            result_register: dag.result_register.0,
            nodes: dag
                .nodes
                .into_iter()
                .map(|node| DagNodeDto {
                    id: node.id,
                    kind: node_kind(node.kind),
                    label: node.label,
                    inputs: node.inputs,
                    result_register: node.result_register.0,
                })
                .collect(),
        },
    })
}

pub fn compare_logics_service(
    source: &str,
    selected: &[SelectedLogic],
) -> ServiceResult<CompareLogicsDto> {
    let prepared = lab::prepare_formula(source).map_err(formula_preparation_error)?;
    let mut logics = Vec::with_capacity(selected.len());
    for selection in selected {
        logics.push(selection.finite()?.clone());
    }
    let references = logics.iter().collect::<Vec<_>>();
    let comparisons =
        lab::compare_formula_across_logics(prepared.program(), &references, QueryPolicy::DEFAULT)
            .map_err(query_error)?;
    let canonical_source = prepared.canonical_source();
    let variables = prepared.variable_names().to_vec();
    let converted = comparisons
        .into_iter()
        .zip(selected.iter())
        .zip(logics.iter())
        .map(|((comparison, selection), logic)| {
            comparison_dto(
                comparison,
                selection.summary(),
                &canonical_source,
                &variables,
                logic,
            )
        })
        .collect();
    Ok(CompareLogicsDto {
        canonical_source,
        variables,
        comparisons: converted,
    })
}

pub fn logic_diff_service(
    first: &SelectedLogic,
    second: &SelectedLogic,
    explicit_mapping: Option<Vec<u8>>,
) -> ServiceResult<LogicDiffDto> {
    let first_logic = first.finite()?;
    let second_logic = second.finite()?;
    let mapping = if let Some(mapping) = explicit_mapping {
        Some(
            lab::LogicValueMapping::try_new(
                lab::ValueMappingSource::Explicit,
                mapping.into_iter().map(TruthValueId).collect(),
                first_logic.value_count(),
                second_logic.value_count(),
            )
            .map_err(logic_diff_error)?,
        )
    } else if first.selection_id() == second.selection_id() {
        let source = if first.is_custom() {
            lab::ValueMappingSource::SharedEditorIdentity
        } else {
            lab::ValueMappingSource::KnownCorrespondence
        };
        Some(
            lab::LogicValueMapping::identity(source, first_logic.value_count())
                .map_err(logic_diff_error)?,
        )
    } else if known_builtin_correspondence(first, second) {
        Some(
            lab::LogicValueMapping::identity(
                lab::ValueMappingSource::KnownCorrespondence,
                first_logic.value_count(),
            )
            .map_err(logic_diff_error)?,
        )
    } else {
        lab::find_isomorphism(first_logic, second_logic)
            .map_err(|error| command_error("isomorphismDomainTooLarge", error.to_string()))?
            .map(|certificate| {
                lab::LogicValueMapping::try_new(
                    lab::ValueMappingSource::CertifiedIsomorphism,
                    certificate.mapping,
                    first_logic.value_count(),
                    second_logic.value_count(),
                )
            })
            .transpose()
            .map_err(logic_diff_error)?
    };
    let diff = lab::diff_logics(first_logic, second_logic, mapping).map_err(logic_diff_error)?;
    let (
        alignment_status,
        mapping_source,
        mapping,
        values,
        false_constant,
        true_constant,
        operators,
    ) = if let Some(aligned) = diff.aligned {
        (
            "aligned".to_owned(),
            Some(value_mapping_source(aligned.mapping.source)),
            aligned
                .mapping
                .first_to_second
                .iter()
                .map(|value| value.0)
                .collect(),
            aligned
                .values
                .into_iter()
                .map(|value| LogicDiffValueDto {
                    first: value.first.0,
                    second: value.second.0,
                    first_label: value.first_label,
                    second_label: value.second_label,
                    label_differs: value.label_differs,
                    first_designated: value.first_designated,
                    second_designated: value.second_designated,
                })
                .collect(),
            Some(logic_diff_constant_dto(aligned.false_constant)),
            Some(logic_diff_constant_dto(aligned.true_constant)),
            aligned
                .operators
                .into_iter()
                .map(|operator| LogicDiffOperatorDto {
                    operator: operator.operator.as_str().to_owned(),
                    differing_cell_count: operator.differing_cell_count(),
                    differing_cells: operator
                        .differing_cells
                        .into_iter()
                        .map(|cell| LogicDiffCellDto {
                            first_row: cell.first_row.0,
                            first_column: cell.first_column.map(|value| value.0),
                            second_row: cell.second_row.0,
                            second_column: cell.second_column.map(|value| value.0),
                            first_output: cell.first_output.0,
                            mapped_first_output: cell.mapped_first_output.0,
                            second_output: cell.second_output.0,
                        })
                        .collect(),
                })
                .collect(),
        )
    } else {
        (
            "unaligned".to_owned(),
            None,
            Vec::new(),
            Vec::new(),
            None,
            None,
            Vec::new(),
        )
    };
    Ok(LogicDiffDto {
        first: first.summary(),
        second: second.summary(),
        ids_differ: diff.ids_differ,
        names_differ: diff.names_differ,
        value_counts_differ: diff.value_counts_differ,
        alignment_status,
        mapping_source,
        mapping,
        values,
        false_constant,
        true_constant,
        operators,
        unaligned_reason: diff.unaligned_reason,
    })
}

fn known_builtin_correspondence(first: &SelectedLogic, second: &SelectedLogic) -> bool {
    if first.is_custom() || second.is_custom() {
        return false;
    }
    let three_valued = ["k3", "lp", "l3"];
    three_valued.contains(&first.selection_id()) && three_valued.contains(&second.selection_id())
}

fn value_mapping_source(source: lab::ValueMappingSource) -> String {
    match source {
        lab::ValueMappingSource::SharedEditorIdentity => "sharedEditorIdentity",
        lab::ValueMappingSource::Explicit => "explicit",
        lab::ValueMappingSource::CertifiedIsomorphism => "certifiedIsomorphism",
        lab::ValueMappingSource::KnownCorrespondence => "knownCorrespondence",
    }
    .to_owned()
}

fn logic_diff_constant_dto(constant: lab::ConstantDiff) -> LogicDiffConstantDto {
    LogicDiffConstantDto {
        first: constant.first.0,
        mapped_first: constant.mapped_first.0,
        second: constant.second.0,
        differs: constant.differs,
    }
}

fn logic_diff_error(error: lab::LogicDiffError) -> CommandErrorDto {
    command_error("invalidLogicMapping", error.to_string())
}

pub fn inspect_logic_service(selected: &SelectedLogic) -> ServiceResult<LogicInspectionDto> {
    let logic = selected.finite()?;
    Ok(LogicInspectionDto {
        logic: selected.summary(),
        false_value: logic.false_value().0,
        true_value: logic.true_value().0,
        not: logic
            .not_table()
            .entries()
            .iter()
            .map(|value| value.0)
            .collect(),
        and: binary_matrix(logic.and_table().entries(), logic.value_count()),
        or: binary_matrix(logic.or_table().entries(), logic.value_count()),
        implies: binary_matrix(logic.implies_table().entries(), logic.value_count()),
        iff: binary_matrix(logic.iff_table().entries(), logic.value_count()),
    })
}

fn comparison_dto(
    comparison: lab::LogicFormulaComparison,
    summary: LogicSummaryDto,
    canonical_source: &str,
    variables: &[String],
    logic: &FiniteLogic,
) -> LogicComparisonDto {
    let total_assignments = comparison.total_assignments;
    let analysis = match comparison.analysis {
        lab::LogicFormulaAnalysis::Complete(statistics) => {
            let validity = validity_finite_dto(
                summary.clone(),
                canonical_source.to_owned(),
                variables.to_vec(),
                total_assignments,
                logic,
                statistics.validity,
            );
            LogicFormulaAnalysisDto {
                status: "complete".to_owned(),
                validity: Some(validity),
                counterexample_row: statistics.counterexample_row,
                designated_rows: Some(statistics.designated_rows),
                raw_distribution: Some(
                    statistics
                        .raw_distribution
                        .into_iter()
                        .map(|frequency| ValueFrequencyDto {
                            value: finite_value(logic, frequency.value),
                            rows: frequency.rows,
                        })
                        .collect(),
                ),
                required_rows: None,
                maximum_rows: None,
            }
        }
        lab::LogicFormulaAnalysis::ExhaustiveBudgetExceeded {
            required_rows,
            max_exhaustive_rows,
        } => LogicFormulaAnalysisDto {
            status: "exhaustiveBudgetExceeded".to_owned(),
            validity: None,
            counterexample_row: None,
            designated_rows: None,
            raw_distribution: None,
            required_rows: Some(required_rows),
            maximum_rows: Some(max_exhaustive_rows),
        },
    };
    LogicComparisonDto {
        logic: summary,
        total_assignments,
        analysis,
    }
}

fn boolean_summary() -> LogicSummaryDto {
    LogicSummaryDto {
        selection_id: "boolean".to_owned(),
        logic_id: "boolean".to_owned(),
        name: "Boolean (native)".to_owned(),
        value_count: 2,
        values: vec![boolean_value(false), boolean_value(true)],
        boolean: true,
        custom: false,
    }
}

fn finite_summary(selection_id: &str, logic: &FiniteLogic, custom: bool) -> LogicSummaryDto {
    LogicSummaryDto {
        selection_id: selection_id.to_owned(),
        logic_id: logic.id().to_owned(),
        name: logic.name().to_owned(),
        value_count: logic.value_count(),
        values: (0..logic.value_count())
            .map(|index| finite_value(logic, TruthValueId(index as u8)))
            .collect(),
        boolean: false,
        custom,
    }
}

fn boolean_value(value: bool) -> TruthValueDto {
    TruthValueDto {
        id: u8::from(value),
        name: value.to_string(),
        designated: value,
    }
}

fn finite_value(logic: &FiniteLogic, value: TruthValueId) -> TruthValueDto {
    TruthValueDto {
        id: value.0,
        name: logic
            .value_name(value)
            .unwrap_or("<out-of-range>")
            .to_owned(),
        designated: logic.is_designated(value),
    }
}

fn boolean_assignment(assignment: &[u8]) -> ServiceResult<Vec<bool>> {
    assignment
        .iter()
        .copied()
        .enumerate()
        .map(|(index, value)| match value {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(command_error(
                "invalidAssignmentValue",
                format!("Boolean assignment value {value} at slot {index} must be 0 or 1"),
            )),
        })
        .collect()
}

fn assignment_bool_dto(names: &[String], assignment: &[bool]) -> Vec<AssignmentValueDto> {
    names
        .iter()
        .zip(assignment)
        .map(|(variable, value)| AssignmentValueDto {
            variable: variable.clone(),
            value: boolean_value(*value),
        })
        .collect()
}

fn assignment_finite_dto(
    names: &[String],
    assignment: &[TruthValueId],
    logic: &FiniteLogic,
) -> Vec<AssignmentValueDto> {
    names
        .iter()
        .zip(assignment)
        .map(|(variable, value)| AssignmentValueDto {
            variable: variable.clone(),
            value: finite_value(logic, *value),
        })
        .collect()
}

fn formula_info_dto(info: lab::FormulaInfo) -> FormulaInfoDto {
    FormulaInfoDto {
        variables: info.variables,
        ast_node_count: info.ast_node_count,
        ast_depth: info.ast_depth,
        dag_node_count: info.dag_node_count,
        compiled_instruction_count: info.compiled_instruction_count,
        register_count: info.register_count,
        operator_counts: OperatorCountsDto {
            constants: info.operator_counts.constants,
            variables: info.operator_counts.variables,
            not: info.operator_counts.not,
            and: info.operator_counts.and,
            or: info.operator_counts.or,
            implies: info.operator_counts.implies,
            iff: info.operator_counts.iff,
        },
        shared_subexpression_savings: info.shared_subexpression_savings,
    }
}

fn node_kind(kind: lab::FormulaNodeKind) -> String {
    match kind {
        lab::FormulaNodeKind::Constant(_) => "constant",
        lab::FormulaNodeKind::Variable(_) => "variable",
        lab::FormulaNodeKind::Not => "not",
        lab::FormulaNodeKind::And => "and",
        lab::FormulaNodeKind::Or => "or",
        lab::FormulaNodeKind::Implies => "implies",
        lab::FormulaNodeKind::Iff => "iff",
    }
    .to_owned()
}

fn binary_matrix(entries: &[TruthValueId], value_count: usize) -> Vec<Vec<u8>> {
    entries
        .chunks(value_count)
        .map(|row| row.iter().map(|value| value.0).collect())
        .collect()
}

fn validity_bool_dto(
    logic: LogicSummaryDto,
    canonical_source: String,
    variables: Vec<String>,
    total_rows: usize,
    result: ValidityResult<bool>,
) -> ValidityDto {
    let counterexample = match result {
        ValidityResult::Valid => None,
        ValidityResult::Invalid { assignment, result } => Some(ValidityWitnessDto {
            row_index: canonical_row_index_bool(&assignment),
            assignment: assignment_bool_dto(&variables, &assignment),
            result: boolean_value(result),
        }),
    };
    ValidityDto {
        logic,
        canonical_source,
        variables,
        total_rows,
        valid: counterexample.is_none(),
        counterexample,
    }
}

fn validity_finite_dto(
    logic_summary: LogicSummaryDto,
    canonical_source: String,
    variables: Vec<String>,
    total_rows: usize,
    logic: &FiniteLogic,
    result: ValidityResult<TruthValueId>,
) -> ValidityDto {
    let counterexample = match result {
        ValidityResult::Valid => None,
        ValidityResult::Invalid { assignment, result } => Some(ValidityWitnessDto {
            row_index: canonical_row_index_finite(logic.value_count(), &assignment),
            assignment: assignment_finite_dto(&variables, &assignment, logic),
            result: finite_value(logic, result),
        }),
    };
    ValidityDto {
        logic: logic_summary,
        canonical_source,
        variables,
        total_rows,
        valid: counterexample.is_none(),
        counterexample,
    }
}

fn equivalence_bool_dto(
    logic: LogicSummaryDto,
    variables: Vec<String>,
    total_rows: usize,
    result: EquivalenceResult<bool>,
) -> EquivalenceDto {
    let witness = match result {
        EquivalenceResult::Equivalent => None,
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => Some(EquivalenceWitnessDto {
            row_index: canonical_row_index_bool(&assignment),
            assignment: assignment_bool_dto(&variables, &assignment),
            left: boolean_value(left),
            right: boolean_value(right),
        }),
    };
    EquivalenceDto {
        logic,
        variables,
        total_rows,
        equivalent: witness.is_none(),
        witness,
    }
}

fn equivalence_finite_dto(
    logic_summary: LogicSummaryDto,
    variables: Vec<String>,
    total_rows: usize,
    logic: &FiniteLogic,
    result: EquivalenceResult<TruthValueId>,
) -> EquivalenceDto {
    let witness = match result {
        EquivalenceResult::Equivalent => None,
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => Some(EquivalenceWitnessDto {
            row_index: canonical_row_index_finite(logic.value_count(), &assignment),
            assignment: assignment_finite_dto(&variables, &assignment, logic),
            left: finite_value(logic, left),
            right: finite_value(logic, right),
        }),
    };
    EquivalenceDto {
        logic: logic_summary,
        variables,
        total_rows,
        equivalent: witness.is_none(),
        witness,
    }
}

fn canonical_row_index_bool(assignment: &[bool]) -> usize {
    assignment.iter().fold(0usize, |row, value| {
        row.saturating_mul(2).saturating_add(usize::from(*value))
    })
}

fn canonical_row_index_finite(base: usize, assignment: &[TruthValueId]) -> usize {
    assignment.iter().fold(0usize, |row, value| {
        row.saturating_mul(base).saturating_add(value.index())
    })
}

pub fn editor_new_service(
    state: &DesktopState,
    id: String,
    name: String,
) -> ServiceResult<EditorSnapshotDto> {
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    session.editor = EditableLogic::new(id, name);
    session.draft_revision = revision;
    session.draft_base = None;
    Ok(editor_snapshot_dto(&session))
}

pub fn editor_clone_builtin_service(
    state: &DesktopState,
    logic_id: &str,
) -> ServiceResult<EditorSnapshotDto> {
    let logic = builtin_logic(logic_id).cloned().ok_or_else(|| {
        command_error(
            "unknownLogic",
            format!("unknown built-in logic '{logic_id}'"),
        )
    })?;
    let editor = EditableLogic::from_logic(&logic);
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    session.editor = editor.clone();
    session.draft_revision = revision;
    session.draft_base = Some(DraftBaseLogic { logic, editor });
    Ok(editor_snapshot_dto(&session))
}

pub fn editor_set_metadata_service(
    state: &DesktopState,
    id: Option<String>,
    name: Option<String>,
) -> ServiceResult<EditorSnapshotDto> {
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    if let Some(id) = id {
        session.editor.set_id(id);
    }
    if let Some(name) = name {
        session.editor.set_name(name);
    }
    session.draft_revision = revision;
    Ok(editor_snapshot_dto(&session))
}

pub fn editor_add_value_service(
    state: &DesktopState,
    name: String,
) -> ServiceResult<EditorAddValueDto> {
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    let key = session
        .editor
        .add_value(name)
        .map_err(editable_logic_error)?;
    session.draft_revision = revision;
    Ok(EditorAddValueDto {
        key: key.raw(),
        snapshot: editor_snapshot_dto(&session),
    })
}

pub fn editor_remove_value_service(
    state: &DesktopState,
    key: ValueKey,
) -> ServiceResult<EditorSnapshotDto> {
    editor_mutation(state, |editor| editor.remove_value(key))
}

pub fn editor_rename_value_service(
    state: &DesktopState,
    key: ValueKey,
    name: String,
) -> ServiceResult<EditorSnapshotDto> {
    editor_mutation(state, |editor| editor.rename_value(key, name))
}

pub fn editor_reorder_value_service(
    state: &DesktopState,
    key: ValueKey,
    new_position: usize,
) -> ServiceResult<EditorSnapshotDto> {
    editor_mutation(state, |editor| editor.reorder_value(key, new_position))
}

pub fn editor_set_designated_service(
    state: &DesktopState,
    key: ValueKey,
    designated: bool,
) -> ServiceResult<EditorSnapshotDto> {
    editor_mutation(state, |editor| editor.set_designated(key, designated))
}

pub fn editor_set_constant_service(
    state: &DesktopState,
    constant: &str,
    value: Option<ValueKey>,
) -> ServiceResult<EditorSnapshotDto> {
    let constant = parse_editable_constant(constant)?;
    editor_mutation(state, |editor| editor.set_constant(constant, value))
}

pub fn editor_set_cell_service(
    state: &DesktopState,
    operator: &str,
    row: ValueKey,
    column: Option<ValueKey>,
    output: Option<ValueKey>,
) -> ServiceResult<EditorSnapshotDto> {
    let operator = parse_operator(operator)?;
    match operator {
        TruthTableOperator::Not => {
            if column.is_some() {
                return Err(command_error(
                    "wrongOperatorArity",
                    "negation cells do not accept a column",
                ));
            }
            editor_mutation(state, |editor| {
                editor.set_unary_output(operator, row, output)
            })
        }
        _ => {
            let column = column.ok_or_else(|| {
                command_error(
                    "missingColumn",
                    format!("operator '{operator}' requires a column value"),
                )
            })?;
            editor_mutation(state, |editor| {
                editor.set_binary_output(operator, row, column, output)
            })
        }
    }
}

pub fn editor_snapshot_service(state: &DesktopState) -> ServiceResult<EditorSnapshotDto> {
    let session = lock_session(state)?;
    Ok(editor_snapshot_dto(&session))
}

pub fn editor_use_custom_service(state: &DesktopState) -> ServiceResult<EditorSnapshotDto> {
    let mut session = lock_session(state)?;
    let compiled = session.editor.compile().map_err(editable_logic_error)?;
    session.active_custom = Some(ActiveCustomLogic {
        logic: compiled,
        editor: session.editor.clone(),
        revision: session.draft_revision,
    });
    Ok(editor_snapshot_dto(&session))
}

fn editor_mutation(
    state: &DesktopState,
    mutate: impl FnOnce(&mut EditableLogic) -> Result<(), EditableLogicError>,
) -> ServiceResult<EditorSnapshotDto> {
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    mutate(&mut session.editor).map_err(editable_logic_error)?;
    session.draft_revision = revision;
    Ok(editor_snapshot_dto(&session))
}

pub(crate) fn next_draft_revision(session: &DesktopSession) -> ServiceResult<u64> {
    session.draft_revision.checked_add(1).ok_or_else(|| {
        command_error(
            "revisionExhausted",
            "the editor revision counter is exhausted; restart TinyLogic before editing again",
        )
    })
}

pub(crate) fn editor_snapshot_dto(session: &DesktopSession) -> EditorSnapshotDto {
    let editor = &session.editor;
    let values = editor.values();
    let binary_cells = |operator| {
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
    let validation = match editor.compile() {
        Ok(_) => EditorValidationDto {
            valid: true,
            error: None,
        },
        Err(error) => EditorValidationDto {
            valid: false,
            error: Some(editable_logic_error(error)),
        },
    };
    let active_revision = session.active_custom.as_ref().map(|active| active.revision);
    let apply_state = match active_revision {
        None => "neverApplied",
        Some(revision) if revision == session.draft_revision => "applied",
        Some(_) => "unappliedChanges",
    };
    EditorSnapshotDto {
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
            and: binary_cells(TruthTableOperator::And),
            or: binary_cells(TruthTableOperator::Or),
            implies: binary_cells(TruthTableOperator::Implies),
            iff: binary_cells(TruthTableOperator::Iff),
        },
        validation,
        draft_revision: session.draft_revision,
        active_revision,
        apply_state: apply_state.to_owned(),
        compiled_custom: session
            .active_custom
            .as_ref()
            .map(|active| finite_summary("custom", &active.logic, true)),
    }
}

pub fn synthesis_estimate_service(
    state: &DesktopState,
    request: SynthesisRequestDto,
) -> ServiceResult<SynthesisEstimateDto> {
    let prepared = synthesis_problem_from_state(state, &request)?;
    let estimate = lab::estimate_synthesis(&prepared.problem).map_err(synthesis_error)?;
    Ok(synthesis_estimate_dto(estimate))
}

pub fn synthesis_start_service(
    state: &DesktopState,
    request: SynthesisRequestDto,
) -> ServiceResult<SynthesisStartDto> {
    let prepared = synthesis_problem_from_state(state, &request)?;
    let session = lab::SynthesisSession::new(prepared.problem).map_err(synthesis_error)?;
    let estimate = synthesis_estimate_dto(session.estimate());

    let mut registry = lock_synthesis_registry(state)?;
    if let Some(active) = &registry.active {
        if lock_synthesis_data(active)?.status == SynthesisJobStatus::Running
            && !active.cancellation_requested.load(Ordering::Acquire)
        {
            return Err(command_error(
                "synthesisJobActive",
                "cancel or finish the active synthesis job before starting another",
            ));
        }
    }
    let job_id = registry.next_job_id.checked_add(1).ok_or_else(|| {
        command_error(
            "synthesisJobIdExhausted",
            "the local synthesis job identifier space is exhausted",
        )
    })?;
    registry.next_job_id = job_id;
    let job = Arc::new(SynthesisJob {
        id: job_id,
        cancellation_requested: AtomicBool::new(false),
        data: Mutex::new(SynthesisJobData {
            status: SynthesisJobStatus::Running,
            progress: lab::SynthesisProgress::default(),
            candidates: Vec::new(),
            exhaustion: None,
            error: None,
        }),
        base: prepared.base,
        editor_template: prepared.editor,
    });
    registry.active = Some(Arc::clone(&job));
    drop(registry);

    let worker_job = Arc::clone(&job);
    if let Err(error) = std::thread::Builder::new()
        .name(format!("tinylogic-synthesis-{job_id}"))
        .spawn(move || run_synthesis_worker(worker_job, session))
    {
        let failure = command_error(
            "synthesisWorkerStartFailed",
            format!("could not start local synthesis worker: {error}"),
        );
        if let Ok(mut data) = job.data.lock() {
            data.status = SynthesisJobStatus::Failed;
            data.error = Some(failure.clone());
        }
        return Err(failure);
    }

    Ok(SynthesisStartDto { job_id, estimate })
}

pub fn synthesis_poll_service(state: &DesktopState, job_id: u64) -> ServiceResult<SynthesisJobDto> {
    let job = synthesis_job(state, job_id)?;
    synthesis_job_dto(&job)
}

pub fn synthesis_cancel_service(
    state: &DesktopState,
    job_id: u64,
) -> ServiceResult<SynthesisJobDto> {
    let job = synthesis_job(state, job_id)?;
    job.cancellation_requested.store(true, Ordering::Release);
    synthesis_job_dto(&job)
}

pub fn synthesis_candidate_service(
    state: &DesktopState,
    job_id: u64,
    index: usize,
) -> ServiceResult<SynthesisCandidateDto> {
    let job = synthesis_job(state, job_id)?;
    let candidate = lock_synthesis_data(&job)?
        .candidates
        .get(index)
        .cloned()
        .ok_or_else(|| {
            command_error(
                "unknownSynthesisCandidate",
                format!("synthesis job {job_id} has no stored candidate at index {index}"),
            )
        })?;
    let selected = SelectedLogic::Finite {
        selection_id: format!("synthesis:{job_id}:{index}"),
        custom: false,
        logic: Box::new(candidate.logic.clone()),
        editor: None,
    };
    let known_logic = builtin_logics().into_iter().find_map(|builtin| {
        lab::find_isomorphism(&candidate.logic, builtin)
            .ok()
            .flatten()
            .map(|certificate| KnownLogicMatchDto {
                logic_id: builtin.id().to_owned(),
                logic_name: builtin.name().to_owned(),
                mapping: certificate
                    .mapping
                    .into_iter()
                    .map(|value| value.0)
                    .collect(),
            })
    });
    let base_diff = job
        .base
        .as_ref()
        .map(|base| {
            let base_selected = SelectedLogic::Finite {
                selection_id: "synthesisBase".to_owned(),
                custom: false,
                logic: Box::new(base.logic.clone()),
                editor: None,
            };
            logic_diff_service(
                &selected,
                &base_selected,
                Some(base.candidate_to_base.iter().map(|value| value.0).collect()),
            )
        })
        .transpose()?;
    let base_analysis = job
        .base
        .as_ref()
        .map(|base| {
            let base_selected = SelectedLogic::Finite {
                selection_id: "synthesisBase".to_owned(),
                custom: false,
                logic: Box::new(base.logic.clone()),
                editor: None,
            };
            analyze_logic_service(&base_selected)
        })
        .transpose()?;
    Ok(SynthesisCandidateDto {
        index,
        logic: selected.summary(),
        canonical_fingerprint: candidate.canonical_fingerprint.0,
        known_logic,
        inspection: inspect_logic_service(&selected)?,
        analysis: analyze_logic_service(&selected)?,
        base_diff,
        base_analysis,
    })
}

pub fn synthesis_candidate_to_editor_service(
    state: &DesktopState,
    job_id: u64,
    index: usize,
) -> ServiceResult<EditorSnapshotDto> {
    let job = synthesis_job(state, job_id)?;
    let candidate = lock_synthesis_data(&job)?
        .candidates
        .get(index)
        .cloned()
        .ok_or_else(|| {
            command_error(
                "unknownSynthesisCandidate",
                format!("synthesis job {job_id} has no stored candidate at index {index}"),
            )
        })?;
    let mut editor = job.editor_template.clone();
    editor
        .load_logic_preserving_keys(&candidate.logic)
        .map_err(editable_logic_error)?;
    let mut session = lock_session(state)?;
    let revision = next_draft_revision(&session)?;
    session.editor = editor.clone();
    session.draft_revision = revision;
    session.draft_base = Some(DraftBaseLogic {
        logic: candidate.logic,
        editor,
    });
    Ok(editor_snapshot_dto(&session))
}

pub fn synthesis_pin_candidate_service(
    state: &DesktopState,
    job_id: u64,
    index: usize,
    label: Option<String>,
) -> ServiceResult<Vec<PinnedCandidateSummaryDto>> {
    let job = synthesis_job(state, job_id)?;
    let candidate = lock_synthesis_data(&job)?
        .candidates
        .get(index)
        .cloned()
        .ok_or_else(|| {
            command_error(
                "unknownSynthesisCandidate",
                format!("synthesis job {job_id} has no stored candidate at index {index}"),
            )
        })?;
    let id = candidate.canonical_fingerprint.0.clone();
    let label = label.unwrap_or_else(|| format!("Candidate {}", index + 1));
    if label.trim().is_empty() || label.len() > 4_096 {
        return Err(command_error(
            "invalidPinnedCandidateLabel",
            "pinned candidate label must contain 1..=4096 UTF-8 bytes",
        ));
    }
    let mut editor = job.editor_template.clone();
    editor
        .load_logic_preserving_keys(&candidate.logic)
        .map_err(editable_logic_error)?;
    editor.compile().map_err(editable_logic_error)?;
    let pinned = PinnedCandidateDto {
        id: id.clone(),
        label,
        logic: crate::persistence::portable_editor(&editor),
    };

    let mut session = lock_session(state)?;
    if let Some(existing) = session
        .authoring
        .pinned_candidates
        .iter_mut()
        .find(|existing| existing.id == id)
    {
        *existing = pinned;
    } else {
        if session.authoring.pinned_candidates.len() >= crate::persistence::MAX_PINNED_CANDIDATES {
            return Err(command_error(
                "pinnedCandidateLimitExceeded",
                format!(
                    "a workspace can retain at most {} pinned synthesis candidates",
                    crate::persistence::MAX_PINNED_CANDIDATES
                ),
            ));
        }
        session.authoring.pinned_candidates.push(pinned);
    }
    Ok(crate::persistence::pinned_candidate_summaries(
        &session.authoring.pinned_candidates,
    ))
}

pub fn synthesis_unpin_candidate_service(
    state: &DesktopState,
    candidate_id: &str,
) -> ServiceResult<Vec<PinnedCandidateSummaryDto>> {
    let mut session = lock_session(state)?;
    let previous_len = session.authoring.pinned_candidates.len();
    session
        .authoring
        .pinned_candidates
        .retain(|candidate| candidate.id != candidate_id);
    if session.authoring.pinned_candidates.len() == previous_len {
        return Err(command_error(
            "unknownPinnedCandidate",
            format!("workspace has no pinned candidate '{candidate_id}'"),
        ));
    }
    Ok(crate::persistence::pinned_candidate_summaries(
        &session.authoring.pinned_candidates,
    ))
}

struct PreparedDesktopSynthesis {
    problem: lab::SynthesisProblem,
    editor: EditableLogic,
    base: Option<SynthesisBase>,
}

fn synthesis_problem_from_state(
    state: &DesktopState,
    request: &SynthesisRequestDto,
) -> ServiceResult<PreparedDesktopSynthesis> {
    let (editor, draft_base) = {
        let session = lock_session(state)?;
        (session.editor.clone(), session.draft_base.clone())
    };
    let selected_operator = parse_operator(&request.operator)?;
    let partial = partial_from_editor(&editor)?;
    for operator in [
        TruthTableOperator::Not,
        TruthTableOperator::And,
        TruthTableOperator::Or,
        TruthTableOperator::Implies,
        TruthTableOperator::Iff,
    ] {
        if operator != selected_operator
            && partial_table(&partial, operator).contains(&lab::PartialCell::Unknown)
        {
            return Err(command_error(
                "missingCellsOutsideSelectedOperator",
                format!(
                    "operator '{}' still has missing cells; Phase 5 desktop synthesis fills one selected operator at a time",
                    operator.as_str()
                ),
            ));
        }
    }

    let dense_by_key = editor
        .values()
        .iter()
        .enumerate()
        .map(|(index, value)| {
            (
                value.key(),
                TruthValueId(u8::try_from(index).expect("editor domain fits compact IDs")),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let dense_request_value = |raw: u64| -> ServiceResult<TruthValueId> {
        editor
            .values()
            .iter()
            .find(|value| value.key().raw() == raw)
            .and_then(|value| dense_by_key.get(&value.key()).copied())
            .ok_or_else(|| {
                command_error(
                    "unknownValue",
                    format!("synthesis constraint references unknown editor key {raw}"),
                )
            })
    };

    let mut constraints = lab::SynthesisConstraints::default();
    if selected_operator == TruthTableOperator::Not {
        if request.two_sided_identity.is_some() || request.two_sided_absorber.is_some() {
            return Err(command_error(
                "wrongOperatorArity",
                "identity and absorber constraints require a binary operator",
            ));
        }
        constraints.unary.involutive = request.involutive;
        constraints.unary.required_fixed_points = request
            .required_fixed_points
            .iter()
            .copied()
            .map(dense_request_value)
            .collect::<ServiceResult<Vec<_>>>()?;
        constraints.unary.forbidden_fixed_points = request
            .forbidden_fixed_points
            .iter()
            .copied()
            .map(dense_request_value)
            .collect::<ServiceResult<Vec<_>>>()?;
    } else {
        let mut binary = lab::BinaryConstraints::new(binary_operator(selected_operator));
        binary.commutative = request.commutative;
        binary.associative = request.associative;
        binary.idempotent = request.idempotent;
        if let Some(key) = request.two_sided_identity {
            let value = dense_request_value(key)?;
            binary.left_identity = Some(value);
            binary.right_identity = Some(value);
        }
        if let Some(key) = request.two_sided_absorber {
            let value = dense_request_value(key)?;
            binary.left_absorber = Some(value);
            binary.right_absorber = Some(value);
        }
        constraints.binary.push(binary);
    }
    constraints.cross = lab::CrossOperationConstraints {
        and_distributes_over_or: request.and_distributes_over_or,
        or_distributes_over_and: request.or_distributes_over_and,
        absorption: request.absorption,
        de_morgan_and: request.de_morgan_and,
        de_morgan_or: request.de_morgan_or,
    };
    constraints.designation = lab::DesignationConstraints {
        excluded_middle: request.excluded_middle,
        non_contradiction: request.non_contradiction,
        modus_ponens: request.modus_ponens,
        contraposition: request.contraposition,
        explosion: request.explosion,
    };
    let mut problem = lab::SynthesisProblem::new(partial);
    problem.constraints = constraints;
    problem.limits = lab::SynthesisLimits {
        max_search_nodes: request.max_search_nodes,
        max_semantic_rows: request.max_semantic_rows,
        max_stored_candidates: request.max_stored_candidates,
        max_naive_possibilities: request.max_naive_possibilities,
    };
    let base = draft_base.and_then(|base| synthesis_base(&editor, &base));
    Ok(PreparedDesktopSynthesis {
        problem,
        editor,
        base,
    })
}

fn partial_from_editor(editor: &EditableLogic) -> ServiceResult<lab::PartialFiniteLogic> {
    let values = editor.values();
    if values.is_empty() {
        return Err(command_error(
            "noTruthValues",
            "the editor draft has no truth values to synthesize",
        ));
    }
    let dense = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            (
                value.key(),
                TruthValueId(u8::try_from(index).expect("editor domain fits compact IDs")),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let convert = |output: Option<ValueKey>| {
        output.map_or(lab::PartialCell::Unknown, |key| {
            lab::PartialCell::Fixed(dense[&key])
        })
    };
    let unary = values
        .iter()
        .map(|value| convert(editor.unary_output(value.key()).flatten()))
        .collect();
    let binary = |operator| {
        values
            .iter()
            .flat_map(|row| {
                values.iter().map(|column| {
                    convert(
                        editor
                            .binary_output(operator, row.key(), column.key())
                            .flatten(),
                    )
                })
            })
            .collect()
    };
    let false_value = editor
        .false_value()
        .and_then(|key| dense.get(&key).copied())
        .ok_or_else(|| command_error("incompleteConstant", "false has no selected value"))?;
    let true_value = editor
        .true_value()
        .and_then(|key| dense.get(&key).copied())
        .ok_or_else(|| command_error("incompleteConstant", "true has no selected value"))?;
    Ok(lab::PartialFiniteLogic {
        id: editor.id().to_owned(),
        name: editor.name().to_owned(),
        value_names: values.iter().map(|value| value.name().to_owned()).collect(),
        designated: values
            .iter()
            .filter(|value| value.is_designated())
            .map(|value| dense[&value.key()])
            .collect(),
        false_value,
        true_value,
        not: unary,
        and: binary(TruthTableOperator::And),
        or: binary(TruthTableOperator::Or),
        implies: binary(TruthTableOperator::Implies),
        iff: binary(TruthTableOperator::Iff),
    })
}

fn partial_table(
    partial: &lab::PartialFiniteLogic,
    operator: TruthTableOperator,
) -> &[lab::PartialCell] {
    match operator {
        TruthTableOperator::Not => &partial.not,
        TruthTableOperator::And => &partial.and,
        TruthTableOperator::Or => &partial.or,
        TruthTableOperator::Implies => &partial.implies,
        TruthTableOperator::Iff => &partial.iff,
    }
}

fn binary_operator(operator: TruthTableOperator) -> lab::BinaryOperator {
    match operator {
        TruthTableOperator::Not => unreachable!("caller rejects unary operator"),
        TruthTableOperator::And => lab::BinaryOperator::And,
        TruthTableOperator::Or => lab::BinaryOperator::Or,
        TruthTableOperator::Implies => lab::BinaryOperator::Implies,
        TruthTableOperator::Iff => lab::BinaryOperator::Iff,
    }
}

fn synthesis_base(editor: &EditableLogic, base: &DraftBaseLogic) -> Option<SynthesisBase> {
    if editor.values().len() != base.editor.values().len()
        || editor.values().len() != base.logic.value_count()
    {
        return None;
    }
    let mapping = editor
        .values()
        .iter()
        .map(|value| {
            base.editor
                .values()
                .iter()
                .position(|base_value| base_value.key() == value.key())
                .and_then(|index| u8::try_from(index).ok())
                .map(TruthValueId)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(SynthesisBase {
        logic: base.logic.clone(),
        candidate_to_base: mapping,
    })
}

fn run_synthesis_worker(job: Arc<SynthesisJob>, mut session: lab::SynthesisSession) {
    loop {
        if job.cancellation_requested.load(Ordering::Acquire) {
            if let Ok(mut data) = job.data.lock() {
                data.status = SynthesisJobStatus::Cancelled;
            }
            return;
        }
        let step = match session.step(128) {
            Ok(step) => step,
            Err(error) => {
                if let Ok(mut data) = job.data.lock() {
                    data.status = SynthesisJobStatus::Failed;
                    data.error = Some(synthesis_error(error));
                }
                return;
            }
        };
        if job.cancellation_requested.load(Ordering::Acquire) {
            if let Ok(mut data) = job.data.lock() {
                data.status = SynthesisJobStatus::Cancelled;
            }
            return;
        }
        if let Ok(mut data) = job.data.lock() {
            data.progress = step.progress;
            data.candidates = session.candidates().to_vec();
            data.exhaustion = step.exhaustion;
            data.status = match step.status {
                lab::SynthesisStatus::Running => SynthesisJobStatus::Running,
                lab::SynthesisStatus::Complete => SynthesisJobStatus::Complete,
                lab::SynthesisStatus::WorkBudgetExhausted => {
                    SynthesisJobStatus::WorkBudgetExhausted
                }
            };
        } else {
            return;
        }
        if step.status != lab::SynthesisStatus::Running {
            return;
        }
        std::thread::yield_now();
    }
}

fn synthesis_estimate_dto(estimate: lab::SynthesisEstimate) -> SynthesisEstimateDto {
    SynthesisEstimateDto {
        unknown_cell_count: estimate.unknown_cell_count,
        immediately_fixed_cells: estimate.immediately_fixed_cells,
        independent_unknown_count: estimate.independent_unknown_count,
        naive_possibilities: estimate.naive_possibilities,
        effective_possibilities: estimate.effective_possibilities,
        configured_node_budget: estimate.configured_node_budget,
    }
}

fn synthesis_progress_dto(progress: &lab::SynthesisProgress) -> SynthesisProgressDto {
    SynthesisProgressDto {
        partial_nodes_visited: progress.partial_nodes_visited,
        current_depth: progress.current_depth,
        completed_candidates: progress.completed_candidates,
        pruned_nodes: progress.pruned_nodes,
        raw_solutions: progress.raw_solutions,
        isomorphic_duplicates: progress.isomorphic_duplicates,
        unique_classes: progress.unique_classes,
        semantic_rows_charged: progress.semantic_rows_charged,
        prune_count_by_constraint: progress.prune_count_by_constraint.clone(),
    }
}

fn synthesis_job_dto(job: &SynthesisJob) -> ServiceResult<SynthesisJobDto> {
    let data = lock_synthesis_data(job)?;
    Ok(SynthesisJobDto {
        job_id: job.id,
        status: match data.status {
            SynthesisJobStatus::Running => "running",
            SynthesisJobStatus::Complete => "complete",
            SynthesisJobStatus::WorkBudgetExhausted => "workBudgetExhausted",
            SynthesisJobStatus::Cancelled => "cancelled",
            SynthesisJobStatus::Failed => "failed",
        }
        .to_owned(),
        cancellation_requested: job.cancellation_requested.load(Ordering::Acquire),
        progress: synthesis_progress_dto(&data.progress),
        candidate_count: data.candidates.len(),
        exhaustion: data.exhaustion.map(|exhaustion| WorkBudgetExhaustionDto {
            resource: exhaustion.resource.to_string(),
            consumed: exhaustion.consumed,
            requested: exhaustion.requested,
            limit: exhaustion.limit,
        }),
        error: data.error.clone(),
    })
}

fn synthesis_error(error: lab::SynthesisError) -> CommandErrorDto {
    let message = error.to_string();
    match error {
        lab::SynthesisError::SearchSpaceTooLarge { estimated, maximum } => {
            let mut dto = command_error("searchSpaceTooLarge", message);
            dto.details.required_rows = Some(estimated);
            dto.details.maximum_rows = Some(maximum);
            dto
        }
        lab::SynthesisError::TooManyUnknownCells { .. } => {
            command_error("tooManyUnknownSynthesisCells", message)
        }
        lab::SynthesisError::ConstraintConflict { operator, .. } => {
            let mut dto = command_error("synthesisConstraintConflict", message);
            dto.details.operator = Some(operator.as_str().to_owned());
            dto
        }
        lab::SynthesisError::FiniteValidation(error) => finite_logic_error(error),
        _ => command_error("synthesisError", message),
    }
}

fn parse_operator(operator: &str) -> ServiceResult<TruthTableOperator> {
    match operator {
        "not" => Ok(TruthTableOperator::Not),
        "and" => Ok(TruthTableOperator::And),
        "or" => Ok(TruthTableOperator::Or),
        "implies" => Ok(TruthTableOperator::Implies),
        "iff" => Ok(TruthTableOperator::Iff),
        _ => Err(command_error(
            "unknownOperator",
            format!("unknown truth-table operator '{operator}'"),
        )),
    }
}

fn parse_editable_constant(constant: &str) -> ServiceResult<EditableConstant> {
    match constant {
        "false" => Ok(EditableConstant::False),
        "true" => Ok(EditableConstant::True),
        _ => Err(command_error(
            "unknownConstant",
            format!("unknown syntax constant '{constant}'"),
        )),
    }
}

pub(crate) fn command_error(
    code: impl Into<String>,
    message: impl Into<String>,
) -> CommandErrorDto {
    CommandErrorDto {
        code: code.into(),
        message: message.into(),
        details: Box::default(),
    }
}

fn parse_error(error: ParseError) -> CommandErrorDto {
    let mut dto = command_error("parseError", error.message);
    dto.details.span = Some(SourceSpanDto {
        start: error.span.start,
        end: error.span.end,
    });
    dto
}

fn compile_error(error: CompileError) -> CommandErrorDto {
    command_error("compileError", error.to_string())
}

fn formula_preparation_error(error: lab::FormulaPreparationError) -> CommandErrorDto {
    match error {
        lab::FormulaPreparationError::Parse(error) => parse_error(error),
        lab::FormulaPreparationError::Compile(error) => compile_error(error),
    }
}

fn formula_side(side: FormulaSide) -> String {
    match side {
        FormulaSide::Left => "left",
        FormulaSide::Right => "right",
    }
    .to_owned()
}

fn equivalence_error(error: EquivalencePreparationError) -> CommandErrorDto {
    match error {
        EquivalencePreparationError::Parse { side, error } => {
            let mut dto = parse_error(error);
            dto.details.formula_side = Some(formula_side(side));
            dto
        }
        EquivalencePreparationError::Compile { side, error } => {
            let mut dto = compile_error(error);
            dto.details.formula_side = Some(formula_side(side));
            dto
        }
    }
}

fn assignment_space_error(error: AssignmentEnumerationError) -> CommandErrorDto {
    command_error("assignmentSpaceError", error.to_string())
}

fn query_error(error: QueryError) -> CommandErrorDto {
    match error {
        QueryError::ComputeBudgetExceeded {
            required_rows,
            max_exhaustive_rows,
        } => {
            let mut dto = command_error(
                "computeBudgetExceeded",
                format!(
                    "exhaustive query requires {required_rows} rows, exceeding the exhaustive budget of {max_exhaustive_rows}"
                ),
            );
            dto.details.required_rows = Some(required_rows);
            dto.details.maximum_rows = Some(max_exhaustive_rows);
            dto
        }
        QueryError::TablePageBudgetExceeded {
            requested_rows,
            max_table_page_rows,
        } => {
            let mut dto = command_error(
                "tablePageBudgetExceeded",
                format!(
                    "truth-table page requests {requested_rows} rows, exceeding the page budget of {max_table_page_rows}"
                ),
            );
            dto.details.required_rows = Some(requested_rows);
            dto.details.maximum_rows = Some(max_table_page_rows);
            dto
        }
        QueryError::RowRangeOutOfBounds {
            start,
            end,
            total_rows,
        } => command_error(
            "rowRangeOutOfBounds",
            format!("truth-table row range {start}..{end} is outside 0..{total_rows}"),
        ),
        other => command_error("queryError", other.to_string()),
    }
}

pub(crate) fn editable_logic_error(error: EditableLogicError) -> CommandErrorDto {
    let message = error.to_string();
    match error {
        EditableLogicError::MissingCell { location }
        | EditableLogicError::DuplicateCell { location }
        | EditableLogicError::IncompleteCell { location }
        | EditableLogicError::DanglingCellResult { location, .. } => {
            let mut dto = command_error("invalidEditorCell", message);
            dto.details.operator = Some(location.operator.as_str().to_owned());
            dto.details.matrix = Some(editor_matrix_coordinate(location));
            dto
        }
        EditableLogicError::IncompleteConstant { constant } => {
            let mut dto = command_error("incompleteConstant", message);
            dto.details.operator = Some(constant.to_string());
            dto
        }
        EditableLogicError::Core(error) => finite_logic_error(error),
        EditableLogicError::TooManyTruthValues { .. } => {
            command_error("tooManyTruthValues", message)
        }
        EditableLogicError::KeySpaceExhausted => command_error("keySpaceExhausted", message),
        EditableLogicError::DuplicateValueKey { .. } => {
            command_error("duplicateStableValueKey", message)
        }
        EditableLogicError::InvalidNextKey { .. } => command_error("invalidNextValueKey", message),
        EditableLogicError::UnknownValue { .. } => command_error("unknownValue", message),
        EditableLogicError::InvalidPosition { .. } => command_error("invalidPosition", message),
        EditableLogicError::WrongOperatorArity { operator, .. } => {
            let mut dto = command_error("wrongOperatorArity", message);
            dto.details.operator = Some(operator.as_str().to_owned());
            dto
        }
        EditableLogicError::NoTruthValues => command_error("noTruthValues", message),
        EditableLogicError::DomainSizeMismatch { .. } => {
            command_error("editorDomainSizeMismatch", message)
        }
    }
}

fn editor_matrix_coordinate(location: EditableCellLocation) -> MatrixCoordinateDto {
    MatrixCoordinateDto {
        coordinate_space: "editorKey".to_owned(),
        operator: location.operator.as_str().to_owned(),
        row: location.row.raw(),
        column: location.column.map(ValueKey::raw),
        flat_index: None,
    }
}

fn finite_logic_error(error: FiniteLogicError) -> CommandErrorDto {
    let message = error.to_string();
    match error {
        FiniteLogicError::TableLength { operator, .. } => {
            let mut dto = command_error("invalidTableLength", message);
            dto.details.operator = Some(operator.as_str().to_owned());
            dto
        }
        FiniteLogicError::TableResultOutOfRange {
            operator, location, ..
        } => {
            let mut dto = command_error("invalidTableResult", message);
            dto.details.operator = Some(operator.as_str().to_owned());
            dto.details.matrix = Some(dense_matrix_coordinate(operator, location));
            dto
        }
        FiniteLogicError::EmptyId => command_error("emptyLogicId", message),
        FiniteLogicError::EmptyName => command_error("emptyLogicName", message),
        FiniteLogicError::NoTruthValues => command_error("noTruthValues", message),
        FiniteLogicError::TooManyTruthValues { .. } => command_error("tooManyTruthValues", message),
        FiniteLogicError::EmptyTruthValueName { .. } => {
            command_error("emptyTruthValueName", message)
        }
        FiniteLogicError::DuplicateTruthValueName { .. } => {
            command_error("duplicateTruthValueName", message)
        }
        FiniteLogicError::DesignatedValueOutOfRange { .. } => {
            command_error("designatedValueOutOfRange", message)
        }
        FiniteLogicError::DuplicateDesignatedValue { .. } => {
            command_error("duplicateDesignatedValue", message)
        }
        FiniteLogicError::ConstantOutOfRange { constant, .. } => {
            let mut dto = command_error("constantOutOfRange", message);
            dto.details.operator = Some(
                match constant {
                    TruthConstant::False => "false",
                    TruthConstant::True => "true",
                }
                .to_owned(),
            );
            dto
        }
    }
}

fn dense_matrix_coordinate(
    operator: TruthTableOperator,
    location: TruthTableCellLocation,
) -> MatrixCoordinateDto {
    MatrixCoordinateDto {
        coordinate_space: "denseIndex".to_owned(),
        operator: operator.as_str().to_owned(),
        row: u64::try_from(location.row()).unwrap_or(u64::MAX),
        column: location
            .column()
            .map(|column| u64::try_from(column).unwrap_or(u64::MAX)),
        flat_index: Some(location.flat_index()),
    }
}

pub fn analyze_logic_service(selected: &SelectedLogic) -> ServiceResult<AlgebraAnalysisDto> {
    let logic = selected.finite()?;
    let analysis = lab::analyze_logic(logic);
    Ok(AlgebraAnalysisDto {
        logic: selected.summary(),
        binary_operations: analysis
            .binary_operations
            .into_iter()
            .map(binary_operation_dto)
            .collect(),
        relationships: RelationshipAnalysisDto {
            distributivity: DistributivityAnalysisDto {
                and_over_or_left: property_result_dto(
                    analysis.relationships.distributivity.and_over_or_left,
                    distributivity_witness_dto,
                ),
                and_over_or_right: property_result_dto(
                    analysis.relationships.distributivity.and_over_or_right,
                    distributivity_witness_dto,
                ),
                or_over_and_left: property_result_dto(
                    analysis.relationships.distributivity.or_over_and_left,
                    distributivity_witness_dto,
                ),
                or_over_and_right: property_result_dto(
                    analysis.relationships.distributivity.or_over_and_right,
                    distributivity_witness_dto,
                ),
            },
            absorption: AbsorptionAnalysisDto {
                and_absorbs_or: property_result_dto(
                    analysis.relationships.absorption.and_absorbs_or,
                    absorption_witness_dto,
                ),
                or_absorbs_and: property_result_dto(
                    analysis.relationships.absorption.or_absorbs_and,
                    absorption_witness_dto,
                ),
            },
        },
        negation: NegationAnalysisDto {
            involution: property_result_dto(analysis.negation.involution, |witness| {
                InvolutionWitnessDto {
                    value: witness.value.0,
                    negated: witness.negated.0,
                    double_negated: witness.double_negated.0,
                }
            }),
            fixed_points: analysis
                .negation
                .fixed_points
                .into_iter()
                .map(|value| value.0)
                .collect(),
            de_morgan_and: property_result_dto(
                analysis.negation.de_morgan_and,
                de_morgan_witness_dto,
            ),
            de_morgan_or: property_result_dto(
                analysis.negation.de_morgan_or,
                de_morgan_witness_dto,
            ),
        },
        semantic_laws: semantic_laws_dto(analysis.semantic_laws),
    })
}

fn binary_operation_dto(analysis: lab::BinaryOperationAnalysis) -> BinaryOperationAnalysisDto {
    BinaryOperationAnalysisDto {
        operator: binary_operator_name(analysis.operator),
        commutativity: property_result_dto(analysis.commutativity, |witness| {
            CommutativityWitnessDto {
                a: witness.a.0,
                b: witness.b.0,
                a_op_b: witness.a_op_b.0,
                b_op_a: witness.b_op_a.0,
            }
        }),
        associativity: property_result_dto(analysis.associativity, |witness| {
            AssociativityWitnessDto {
                a: witness.a.0,
                b: witness.b.0,
                c: witness.c.0,
                a_op_b: witness.a_op_b.0,
                left_result: witness.left_result.0,
                b_op_c: witness.b_op_c.0,
                right_result: witness.right_result.0,
            }
        }),
        idempotence: property_result_dto(analysis.idempotence, |witness| IdempotenceWitnessDto {
            value: witness.value.0,
            result: witness.result.0,
        }),
        identities: element_analysis_dto(analysis.identities),
        absorbing_elements: element_analysis_dto(analysis.absorbing_elements),
    }
}

fn property_result_dto<W, D>(
    result: lab::PropertyResult<W>,
    convert: impl FnOnce(W) -> D,
) -> PropertyResultDto<D> {
    match result {
        lab::PropertyResult::Holds => PropertyResultDto {
            holds: true,
            witness: None,
        },
        lab::PropertyResult::Fails(witness) => PropertyResultDto {
            holds: false,
            witness: Some(convert(witness)),
        },
    }
}

fn element_analysis_dto(analysis: lab::ElementAnalysis) -> ElementAnalysisDto {
    ElementAnalysisDto {
        left: element_property_dto(analysis.left),
        right: element_property_dto(analysis.right),
        two_sided: element_property_dto(analysis.two_sided),
    }
}

fn element_property_dto(analysis: lab::ElementPropertyAnalysis) -> ElementPropertyDto {
    ElementPropertyDto {
        elements: analysis.elements.into_iter().map(|value| value.0).collect(),
        rejections: analysis
            .rejections
            .into_iter()
            .map(|rejection| ElementRejectionDto {
                candidate: rejection.candidate.0,
                side: element_side_name(rejection.side),
                argument: rejection.argument.0,
                result: rejection.result.0,
                expected: rejection.expected.0,
            })
            .collect(),
    }
}

fn distributivity_witness_dto(witness: lab::DistributivityWitness) -> DistributivityWitnessDto {
    DistributivityWitnessDto {
        outer: binary_operator_name(witness.outer),
        inner: binary_operator_name(witness.inner),
        orientation: distributivity_orientation_name(witness.orientation),
        a: witness.a.0,
        b: witness.b.0,
        c: witness.c.0,
        inner_result: witness.inner_result.0,
        left_result: witness.left_result.0,
        first_branch: witness.first_branch.0,
        second_branch: witness.second_branch.0,
        right_result: witness.right_result.0,
    }
}

fn absorption_witness_dto(witness: lab::AbsorptionWitness) -> AbsorptionWitnessDto {
    AbsorptionWitnessDto {
        outer: binary_operator_name(witness.outer),
        inner: binary_operator_name(witness.inner),
        a: witness.a.0,
        b: witness.b.0,
        inner_result: witness.inner_result.0,
        result: witness.result.0,
        expected: witness.expected.0,
    }
}

fn de_morgan_witness_dto(witness: lab::DeMorganWitness) -> DeMorganWitnessDto {
    DeMorganWitnessDto {
        law: match witness.law {
            lab::DeMorganLaw::And => "and",
            lab::DeMorganLaw::Or => "or",
        }
        .to_owned(),
        a: witness.a.0,
        b: witness.b.0,
        combined: witness.combined.0,
        left_result: witness.left_result.0,
        not_a: witness.not_a.0,
        not_b: witness.not_b.0,
        right_result: witness.right_result.0,
    }
}

fn semantic_laws_dto(analysis: lab::SemanticLawAnalysis) -> SemanticLawAnalysisDto {
    SemanticLawAnalysisDto {
        excluded_middle: property_result_dto(analysis.excluded_middle, |witness| {
            ExcludedMiddleWitnessDto {
                value: witness.value.0,
                negated: witness.negated.0,
                result: witness.result.0,
            }
        }),
        non_contradiction: property_result_dto(analysis.non_contradiction, |witness| {
            NonContradictionWitnessDto {
                value: witness.value.0,
                negated: witness.negated.0,
                contradiction: witness.contradiction.0,
                result: witness.result.0,
            }
        }),
        double_negation: DoubleNegationAnalysisDto {
            introduction: property_result_dto(
                analysis.double_negation.introduction,
                double_negation_witness_dto,
            ),
            elimination: property_result_dto(
                analysis.double_negation.elimination,
                double_negation_witness_dto,
            ),
        },
        modus_ponens: property_result_dto(analysis.modus_ponens, |witness| ModusPonensWitnessDto {
            antecedent: witness.antecedent.0,
            consequent: witness.consequent.0,
            implication: witness.implication.0,
        }),
        contraposition: property_result_dto(analysis.contraposition, |witness| {
            ContrapositionWitnessDto {
                antecedent: witness.antecedent.0,
                consequent: witness.consequent.0,
                implication: witness.implication.0,
                not_consequent: witness.not_consequent.0,
                not_antecedent: witness.not_antecedent.0,
                contrapositive: witness.contrapositive.0,
            }
        }),
        explosion: property_result_dto(analysis.explosion, |witness| ExplosionWitnessDto {
            contradiction_value: witness.contradiction_value.0,
            negated_contradiction_value: witness.negated_contradiction_value.0,
            conclusion: witness.conclusion.0,
        }),
    }
}

fn double_negation_witness_dto(witness: lab::DoubleNegationWitness) -> DoubleNegationWitnessDto {
    DoubleNegationWitnessDto {
        direction: match witness.direction {
            lab::DoubleNegationDirection::Introduction => "introduction",
            lab::DoubleNegationDirection::Elimination => "elimination",
        }
        .to_owned(),
        value: witness.value.0,
        negated: witness.negated.0,
        double_negated: witness.double_negated.0,
        implication: witness.implication.0,
    }
}

fn binary_operator_name(operator: lab::BinaryOperator) -> String {
    match operator {
        lab::BinaryOperator::And => "and",
        lab::BinaryOperator::Or => "or",
        lab::BinaryOperator::Implies => "implies",
        lab::BinaryOperator::Iff => "iff",
    }
    .to_owned()
}

fn element_side_name(side: lab::ElementSide) -> String {
    match side {
        lab::ElementSide::Left => "left",
        lab::ElementSide::Right => "right",
    }
    .to_owned()
}

fn distributivity_orientation_name(orientation: lab::DistributivityOrientation) -> String {
    match orientation {
        lab::DistributivityOrientation::Left => "left",
        lab::DistributivityOrientation::Right => "right",
    }
    .to_owned()
}

pub fn find_separator_service(
    logic_a: &SelectedLogic,
    logic_b: &SelectedLogic,
    options: SeparatorOptionsDto,
) -> ServiceResult<SeparatorResultDto> {
    let finite_a = logic_a.finite()?;
    let finite_b = logic_b.finite()?;
    let search_options = lab::SeparatorSearchOptions {
        variable_count: options.variable_count,
        max_formula_size: options.max_formula_size,
        candidate_budget: options.candidate_budget,
        max_semantic_rows: options.max_semantic_rows,
        query_policy: QueryPolicy::new(
            options.max_exhaustive_rows,
            QueryPolicy::DEFAULT.max_table_page_rows,
            QueryPolicy::DEFAULT.default_display_rows,
        ),
    };
    let result = lab::find_validity_separator(finite_a, finite_b, search_options)
        .map_err(separator_search_error)?;
    let variables = separator_variable_names(options.variable_count);
    Ok(match result {
        lab::SeparatorSearchResult::Found {
            separator,
            candidates_checked,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
        } => SeparatorResultDto {
            status: "found".to_owned(),
            candidates_checked,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
            next_candidate_rows: None,
            max_size: None,
            largest_complete_size: None,
            separator: Some(SeparatorFoundDto {
                formula: separator.formula,
                size: separator.size,
                logic_a: separator_logic_status_dto(
                    separator.logic_a,
                    logic_a.selection_id(),
                    finite_a,
                    &variables,
                ),
                logic_b: separator_logic_status_dto(
                    separator.logic_b,
                    logic_b.selection_id(),
                    finite_b,
                    &variables,
                ),
            }),
        },
        lab::SeparatorSearchResult::NoSeparatorWithinBounds {
            candidates_checked,
            max_size,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
        } => SeparatorResultDto {
            status: "noSeparatorWithinBounds".to_owned(),
            candidates_checked,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
            next_candidate_rows: None,
            max_size: Some(max_size),
            largest_complete_size: None,
            separator: None,
        },
        lab::SeparatorSearchResult::CandidateBudgetExhausted {
            candidates_checked,
            largest_complete_size,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
        } => SeparatorResultDto {
            status: "candidateBudgetExhausted".to_owned(),
            candidates_checked,
            budget,
            semantic_rows_charged,
            semantic_row_budget,
            next_candidate_rows: None,
            max_size: None,
            largest_complete_size: Some(largest_complete_size),
            separator: None,
        },
        lab::SeparatorSearchResult::SemanticWorkBudgetExhausted {
            candidates_checked,
            largest_complete_size,
            semantic_rows_charged,
            next_candidate_rows,
            semantic_row_budget,
        } => SeparatorResultDto {
            status: "semanticWorkBudgetExhausted".to_owned(),
            candidates_checked,
            budget: options.candidate_budget,
            semantic_rows_charged,
            semantic_row_budget,
            next_candidate_rows: Some(next_candidate_rows),
            max_size: None,
            largest_complete_size: Some(largest_complete_size),
            separator: None,
        },
    })
}

fn separator_logic_status_dto(
    status: lab::SeparatorLogicStatus,
    selection_id: &str,
    logic: &FiniteLogic,
    variables: &[String],
) -> SeparatorLogicStatusDto {
    let counterexample = match status.validity {
        ValidityResult::Valid => None,
        ValidityResult::Invalid { assignment, result } => Some(ValidityWitnessDto {
            row_index: canonical_row_index_finite(logic.value_count(), &assignment),
            assignment: assignment_finite_dto(variables, &assignment, logic),
            result: finite_value(logic, result),
        }),
    };
    SeparatorLogicStatusDto {
        selection_id: selection_id.to_owned(),
        logic_id: status.logic_id,
        logic_name: status.logic_name,
        valid: counterexample.is_none(),
        counterexample,
    }
}

fn separator_variable_names(count: usize) -> Vec<String> {
    const SHORT_NAMES: [&str; 4] = ["p", "q", "r", "s"];
    (0..count)
        .map(|index| {
            SHORT_NAMES
                .get(index)
                .map_or_else(|| format!("v{index}"), |name| (*name).to_owned())
        })
        .collect()
}

fn separator_search_error(error: lab::SeparatorSearchError) -> CommandErrorDto {
    let message = error.to_string();
    match error {
        lab::SeparatorSearchError::TooManyVariables { .. } => {
            command_error("tooManySeparatorVariables", message)
        }
        lab::SeparatorSearchError::FormulaSizeTooLarge { .. } => {
            command_error("separatorFormulaSizeTooLarge", message)
        }
        lab::SeparatorSearchError::CandidateBudgetTooLarge { .. } => {
            command_error("separatorCandidateBudgetTooLarge", message)
        }
        lab::SeparatorSearchError::SemanticRowBudgetTooLarge { .. } => {
            command_error("separatorSemanticBudgetTooLarge", message)
        }
        lab::SeparatorSearchError::WorkEstimateOverflow => {
            command_error("separatorWorkEstimateOverflow", message)
        }
        lab::SeparatorSearchError::AssignmentSpace { .. } => {
            command_error("assignmentSpaceError", message)
        }
        lab::SeparatorSearchError::ExhaustiveBudgetExceeded {
            required_rows,
            max_exhaustive_rows,
            ..
        } => {
            let mut dto = command_error("computeBudgetExceeded", message);
            dto.details.required_rows = Some(required_rows);
            dto.details.maximum_rows = Some(max_exhaustive_rows);
            dto
        }
        lab::SeparatorSearchError::Compile(_) => command_error("compileError", message),
        lab::SeparatorSearchError::Query(_) => command_error("queryError", message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(state: &DesktopState, id: &str) -> SelectedLogic {
        resolve_logic(state, id).expect("test logic exists")
    }

    fn key(raw: u64) -> ValueKey {
        serde_json::from_value(serde_json::json!(raw)).expect("numeric stable key")
    }

    fn wait_for_synthesis(state: &DesktopState, job_id: u64) -> SynthesisJobDto {
        for _ in 0..100_000 {
            let snapshot = synthesis_poll_service(state, job_id).expect("poll synthesis");
            if snapshot.status != "running" {
                return snapshot;
            }
            std::thread::yield_now();
        }
        panic!("synthesis worker did not reach a terminal state");
    }

    #[test]
    fn parse_errors_keep_source_span_and_serialize_in_camel_case() {
        let error = parse_formula_service("p & -> q").expect_err("invalid formula");
        assert_eq!(error.code, "parseError");
        assert_eq!(error.details.span, Some(SourceSpanDto { start: 4, end: 6 }));

        let encoded = serde_json::to_value(error).expect("serializable error DTO");
        assert_eq!(encoded["span"]["start"], 4);
        assert!(encoded.get("formulaSide").is_none());
        assert!(encoded.get("formula_side").is_none());
    }

    #[test]
    fn evaluation_uses_selected_boolean_and_finite_semantics() {
        let state = DesktopState::default();
        let boolean = evaluate_formula_service("p -> q", &selected(&state, "boolean"), &[1, 0])
            .expect("Boolean evaluation");
        assert_eq!(boolean.result.name, "false");
        assert!(!boolean.result.designated);

        let k3 =
            evaluate_formula_service("!p", &selected(&state, "k3"), &[1]).expect("K3 evaluation");
        assert_eq!(k3.result.name, "U");
        assert!(!k3.result.designated);
    }

    #[test]
    fn evaluation_trace_matches_result_and_maps_active_custom_cells_to_stable_keys() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("clone K3");
        editor_reorder_value_service(&state, key(1), 2).expect("move U after T");
        editor_use_custom_service(&state).expect("activate reordered custom");
        let custom = selected(&state, "custom");

        // Dense assignment [2, 0] means [U, F] after reorder. NOT F uses
        // stable key 0 and AND(U,T) uses stable keys (1,2).
        let trace =
            evaluation_trace_service("p & !q", &custom, &[2, 0]).expect("finite evaluation trace");
        let ordinary =
            evaluate_formula_service("p & !q", &custom, &[2, 0]).expect("ordinary evaluation");
        assert_eq!(trace.result, ordinary.result);

        let and_step = trace
            .steps
            .iter()
            .find(|step| step.operation == "and")
            .expect("AND trace step");
        assert_eq!(
            and_step.matrix,
            Some(MatrixCoordinateDto {
                coordinate_space: "editorKey".to_owned(),
                operator: "and".to_owned(),
                row: 1,
                column: Some(2),
                flat_index: Some(7),
            })
        );
    }

    #[test]
    fn validity_and_equivalence_keep_canonical_witness_rows() {
        let state = DesktopState::default();
        let boolean = selected(&state, "boolean");
        let validity = validity_service("p", &boolean).expect("validity result");
        assert!(!validity.valid);
        assert_eq!(validity.total_rows, 2);
        assert_eq!(validity.counterexample.expect("witness").row_index, 0);

        let equivalence =
            equivalence_service("p", "q", &boolean).expect("safe shared-name preparation");
        let witness = equivalence.witness.expect("different formulas");
        assert_eq!(equivalence.variables, ["p", "q"]);
        assert_eq!(equivalence.total_rows, 4);
        assert_eq!(witness.row_index, 1);
        assert_eq!(witness.assignment[0].variable, "p");
        assert_eq!(witness.assignment[1].variable, "q");
    }

    #[test]
    fn truth_table_paging_returns_final_partial_page_at_high_offset() {
        let state = DesktopState::default();
        let formula = "a | b | c | d | e | f | g | h | i | j";
        let page = truth_table_page_service(formula, &selected(&state, "boolean"), 1_000, 100)
            .expect("partial final page");
        assert_eq!(page.total_rows, 1_024);
        assert_eq!(page.start, 1_000);
        assert_eq!(page.end, 1_024);
        assert_eq!(page.rows.len(), 24);
        assert_eq!(page.rows.first().expect("row").row_index, 1_000);
        assert_eq!(page.rows.last().expect("row").row_index, 1_023);
    }

    #[test]
    fn huge_page_limit_is_clamped_without_raw_limit_allocation() {
        let state = DesktopState::default();
        let page = truth_table_page_service("p | q", &selected(&state, "boolean"), 0, usize::MAX)
            .expect("huge limit is bounded by actual table");
        assert_eq!(page.end, 4);
        assert_eq!(page.rows.len(), 4);
    }

    #[test]
    fn page_start_beyond_total_is_a_structured_error() {
        let state = DesktopState::default();
        let error = truth_table_page_service("p", &selected(&state, "boolean"), 3, 1)
            .expect_err("start outside table");
        assert_eq!(error.code, "rowRangeOutOfBounds");
    }

    #[test]
    fn structure_exposes_exact_compiled_sharing() {
        let structure =
            formula_structure_service("(p & q) | (p & q)").expect("structure inspection");
        assert!(structure.info.shared_subexpression_savings > 0);
        assert_eq!(
            structure
                .dag
                .nodes
                .iter()
                .filter(|node| node.kind == "and")
                .count(),
            1
        );
        let root = &structure.dag.nodes[structure.dag.root];
        assert_eq!(root.inputs[0], root.inputs[1]);
    }

    #[test]
    fn comparison_keeps_logic_domains_independent() {
        let state = DesktopState::default();
        let logics = vec![selected(&state, "classical"), selected(&state, "k3")];
        let comparison = compare_logics_service("p | !p", &logics).expect("cross-logic comparison");
        assert_eq!(comparison.comparisons.len(), 2);
        assert!(
            comparison.comparisons[0]
                .analysis
                .validity
                .as_ref()
                .expect("complete")
                .valid
        );
        let k3 = &comparison.comparisons[1];
        assert_eq!(k3.total_assignments, 3);
        assert!(!k3.analysis.validity.as_ref().expect("complete").valid);
        assert_eq!(k3.analysis.counterexample_row, Some(1));
    }

    #[test]
    fn logic_diff_uses_declared_correspondence_and_exposes_k3_lp_designation() {
        let state = DesktopState::default();
        let diff = logic_diff_service(&selected(&state, "k3"), &selected(&state, "lp"), None)
            .expect("known built-in correspondence");
        assert_eq!(diff.alignment_status, "aligned");
        assert_eq!(diff.mapping_source.as_deref(), Some("knownCorrespondence"));
        assert_eq!(diff.mapping, [0, 1, 2]);
        assert!(!diff.values[1].first_designated);
        assert!(diff.values[1].second_designated);
        assert!(diff
            .operators
            .iter()
            .all(|operator| operator.differing_cell_count == 0));
    }

    #[test]
    fn algebra_analysis_returns_typed_properties_and_witnesses() {
        let state = DesktopState::default();
        let analysis = analyze_logic_service(&selected(&state, "k3")).expect("K3 algebra");
        assert_eq!(analysis.binary_operations.len(), 4);
        assert!(analysis.binary_operations[0].commutativity.holds);
        assert_eq!(analysis.negation.fixed_points, [1]);

        let classical =
            analyze_logic_service(&selected(&state, "classical")).expect("classical algebra");
        let implication = classical
            .binary_operations
            .iter()
            .find(|analysis| analysis.operator == "implies")
            .expect("implication analysis");
        assert!(!implication.commutativity.holds);
        assert!(implication.commutativity.witness.is_some());
    }

    #[test]
    fn separator_search_reports_a_bounded_validity_separator() {
        let state = DesktopState::default();
        let result = find_separator_service(
            &selected(&state, "classical"),
            &selected(&state, "k3"),
            SeparatorOptionsDto::default(),
        )
        .expect("bounded separator search");
        assert_eq!(result.status, "found");
        assert!(result.candidates_checked <= result.budget);
        let separator = result.separator.expect("separator details");
        assert_ne!(separator.logic_a.valid, separator.logic_b.valid);
    }

    #[test]
    fn editor_validation_preserves_exact_stable_matrix_coordinate() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("clone built-in");
        let snapshot = editor_set_cell_service(&state, "implies", key(1), Some(key(2)), None)
            .expect("clear known cell");
        assert!(!snapshot.validation.valid);
        let error = snapshot.validation.error.expect("structured validation");
        assert_eq!(error.code, "invalidEditorCell");
        assert_eq!(
            error.details.matrix,
            Some(MatrixCoordinateDto {
                coordinate_space: "editorKey".to_owned(),
                operator: "implies".to_owned(),
                row: 1,
                column: Some(2),
                flat_index: None,
            })
        );
    }

    #[test]
    fn active_custom_is_immutable_until_a_new_draft_revision_is_applied() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "lp").expect("clone LP");
        let snapshot = editor_use_custom_service(&state).expect("compile custom logic");
        assert!(snapshot.compiled_custom.is_some());
        assert_eq!(snapshot.apply_state, "applied");
        assert_eq!(snapshot.active_revision, Some(snapshot.draft_revision));
        assert!(list_logics_service(&state)
            .expect("logic list")
            .iter()
            .any(|logic| logic.selection_id == "custom"));

        let custom = selected(&state, "custom");
        let evaluation = evaluate_formula_service("p", &custom, &[1]).expect("custom evaluation");
        assert_eq!(evaluation.result.name, "B");
        assert!(evaluation.result.designated);

        let edited =
            editor_rename_value_service(&state, key(1), "Both".to_owned()).expect("rename");
        assert_eq!(edited.apply_state, "unappliedChanges");
        assert_ne!(edited.active_revision, Some(edited.draft_revision));

        let still_active = evaluate_formula_service("p", &selected(&state, "custom"), &[1])
            .expect("old active custom remains available");
        assert_eq!(still_active.result.name, "B");

        let applied = editor_use_custom_service(&state).expect("apply modified revision");
        assert_eq!(applied.apply_state, "applied");
        let updated = evaluate_formula_service("p", &selected(&state, "custom"), &[1])
            .expect("new active custom");
        assert_eq!(updated.result.name, "Both");
    }

    #[test]
    fn separator_status_preserves_custom_selection_identity() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("clone K3");
        // Make p -> p designated at U without changing the draft's runtime ID.
        editor_set_cell_service(&state, "implies", key(1), Some(key(1)), Some(key(2)))
            .expect("modify U implies U");
        editor_use_custom_service(&state).expect("activate custom");

        let result = find_separator_service(
            &selected(&state, "custom"),
            &selected(&state, "k3"),
            SeparatorOptionsDto::default(),
        )
        .expect("small validity separator");
        let found = result.separator.expect("custom and K3 differ");
        assert_eq!(found.logic_a.selection_id, "custom");
        assert_eq!(found.logic_a.logic_id, "k3");
        assert_eq!(found.logic_a.logic_name, "Kleene K3");
        assert_eq!(found.logic_b.selection_id, "k3");
    }

    #[test]
    fn phase4_smoke_flow_reaches_modified_custom_semantics() {
        let state = DesktopState::default();
        let formula = "p | !p";

        let classical =
            validity_service(formula, &selected(&state, "classical")).expect("classical validity");
        assert!(classical.valid);

        let k3_validity = validity_service(formula, &selected(&state, "k3")).expect("K3 validity");
        let counterexample = k3_validity.counterexample.expect("K3 counterexample");
        assert!(!k3_validity.valid);
        assert_eq!(counterexample.row_index, 1);
        assert_eq!(counterexample.assignment[0].value.name, "U");
        assert_eq!(counterexample.result.name, "U");

        editor_clone_builtin_service(&state, "k3").expect("clone K3");
        editor_rename_value_service(&state, key(1), "X".to_owned()).expect("rename U to X");
        editor_reorder_value_service(&state, key(1), 2).expect("move X after T");

        // Stable keys still identify the original T row/column after reorder.
        // Changing T AND T from T to F keeps the table complete but destroys
        // AND idempotence, which the Rust Laboratory analyzer must observe.
        let edited = editor_set_cell_service(&state, "and", key(2), Some(key(2)), Some(key(0)))
            .expect("edit stable-key AND cell");
        assert!(edited.validation.valid);

        editor_use_custom_service(&state).expect("compile edited custom logic");
        let custom = selected(&state, "custom");
        let custom_analysis = analyze_logic_service(&custom).expect("analyze custom logic");
        let and_analysis = custom_analysis
            .binary_operations
            .iter()
            .find(|operation| operation.operator == "and")
            .expect("AND analysis");
        assert!(!and_analysis.idempotence.holds);

        // Dense ID 2 is X after the visual reorder. The edited logic is used
        // immediately through the same compiled evaluator/query boundary.
        let evaluation =
            evaluate_formula_service(formula, &custom, &[2]).expect("custom evaluation");
        assert_eq!(evaluation.result.name, "X");
        assert!(!evaluation.result.designated);
    }

    #[test]
    fn synthesis_job_round_trip_preserves_keys_and_requires_explicit_apply() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "classical").expect("clone classical");
        editor_reorder_value_service(&state, key(1), 0).expect("put T before F");
        editor_use_custom_service(&state).expect("activate immutable baseline");
        for row in [key(1), key(0)] {
            for column in [key(1), key(0)] {
                editor_set_cell_service(&state, "and", row, Some(column), None)
                    .expect("clear AND cell");
            }
        }
        let request = SynthesisRequestDto {
            operator: "and".to_owned(),
            commutative: true,
            associative: true,
            idempotent: true,
            two_sided_identity: Some(1),
            two_sided_absorber: Some(0),
            ..SynthesisRequestDto::default()
        };
        let estimate = synthesis_estimate_service(&state, request.clone()).expect("safe estimate");
        assert_eq!(estimate.unknown_cell_count, 4);
        assert_eq!(estimate.immediately_fixed_cells, 4);

        let started = synthesis_start_service(&state, request).expect("start local worker");
        let finished = wait_for_synthesis(&state, started.job_id);
        assert_eq!(finished.status, "complete");
        assert_eq!(finished.progress.raw_solutions, 1);
        assert_eq!(finished.candidate_count, 1);

        let candidate =
            synthesis_candidate_service(&state, started.job_id, 0).expect("inspect candidate");
        assert_eq!(
            candidate
                .known_logic
                .as_ref()
                .map(|known| known.logic_id.as_str()),
            Some("classical")
        );
        assert!(candidate
            .base_diff
            .as_ref()
            .expect("source correspondence")
            .operators
            .iter()
            .all(|operator| operator.differing_cell_count == 0));

        let pinned = synthesis_pin_candidate_service(
            &state,
            started.job_id,
            0,
            Some("Recovered conjunction".to_owned()),
        )
        .expect("pin candidate without opening it");
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].label, "Recovered conjunction");
        assert_eq!(pinned[0].value_count, 2);
        assert_eq!(
            lock_session(&state).expect("session").editor.binary_output(
                TruthTableOperator::And,
                key(1),
                key(1)
            ),
            Some(None),
            "pinning must not mutate the Matrix Editor draft"
        );
        assert!(synthesis_unpin_candidate_service(&state, &pinned[0].id)
            .expect("unpin")
            .is_empty());

        let opened = synthesis_candidate_to_editor_service(&state, started.job_id, 0)
            .expect("open candidate as draft");
        assert_eq!(
            opened
                .values
                .iter()
                .map(|value| value.key)
                .collect::<Vec<_>>(),
            [1, 0]
        );
        assert_eq!(opened.apply_state, "unappliedChanges");
        assert!(resolve_logic(&state, "custom").is_ok());

        let applied = editor_use_custom_service(&state).expect("normal apply path");
        assert_eq!(applied.apply_state, "applied");
        let analysis = analyze_logic_service(&selected(&state, "custom"))
            .expect("ordinary analyzer accepts candidate");
        assert!(analysis.binary_operations[0].associativity.holds);
    }

    #[test]
    fn running_synthesis_job_accepts_cancellation() {
        let state = DesktopState::default();
        editor_clone_builtin_service(&state, "k3").expect("clone K3");
        for row in [key(0), key(1), key(2)] {
            for column in [key(0), key(1), key(2)] {
                editor_set_cell_service(&state, "iff", row, Some(column), None)
                    .expect("clear IFF cell");
            }
        }
        let request = SynthesisRequestDto {
            operator: "iff".to_owned(),
            commutative: false,
            associative: false,
            max_stored_candidates: 128,
            ..SynthesisRequestDto::default()
        };
        let started = synthesis_start_service(&state, request).expect("start cancellable job");
        synthesis_cancel_service(&state, started.job_id).expect("request cancellation");
        let terminal = wait_for_synthesis(&state, started.job_id);
        assert_eq!(terminal.status, "cancelled");
        assert!(terminal.cancellation_requested);
    }
}
