//! Serializable command-boundary types for the desktop client.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpanDto {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixCoordinateDto {
    pub coordinate_space: String,
    pub operator: String,
    pub row: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flat_index: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandErrorDto {
    pub code: String,
    pub message: String,
    #[serde(flatten)]
    pub details: Box<CommandErrorDetailsDto>,
}

/// Optional diagnostic metadata is boxed to keep `Result<_, CommandErrorDto>`
/// compact while preserving the same flat JSON error object.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandErrorDetailsDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<SourceSpanDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula_side: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixCoordinateDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum_rows: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruthValueDto {
    pub id: u8,
    pub name: String,
    pub designated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicSummaryDto {
    pub selection_id: String,
    pub logic_id: String,
    pub name: String,
    pub value_count: usize,
    pub values: Vec<TruthValueDto>,
    pub boolean: bool,
    pub custom: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatorCountsDto {
    pub constants: usize,
    pub variables: usize,
    pub not: usize,
    pub and: usize,
    pub or: usize,
    pub implies: usize,
    pub iff: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormulaInfoDto {
    pub variables: Vec<String>,
    pub ast_node_count: usize,
    pub ast_depth: usize,
    pub dag_node_count: usize,
    pub compiled_instruction_count: usize,
    pub register_count: usize,
    pub operator_counts: OperatorCountsDto,
    pub shared_subexpression_savings: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseFormulaDto {
    pub canonical_source: String,
    pub variables: Vec<String>,
    pub info: FormulaInfoDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentValueDto {
    pub variable: String,
    pub value: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationDto {
    pub logic: LogicSummaryDto,
    pub canonical_source: String,
    pub assignment: Vec<AssignmentValueDto>,
    pub result: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceInputDto {
    pub register: u32,
    pub value: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationTraceStepDto {
    pub instruction_index: usize,
    pub operation: String,
    pub source_label: String,
    pub destination_register: u32,
    pub inputs: Vec<TraceInputDto>,
    pub result: TruthValueDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixCoordinateDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationTraceDto {
    pub logic: LogicSummaryDto,
    pub canonical_source: String,
    pub assignment: Vec<AssignmentValueDto>,
    pub steps: Vec<EvaluationTraceStepDto>,
    pub result: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidityWitnessDto {
    pub row_index: usize,
    pub assignment: Vec<AssignmentValueDto>,
    pub result: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidityDto {
    pub logic: LogicSummaryDto,
    pub canonical_source: String,
    pub variables: Vec<String>,
    pub total_rows: usize,
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counterexample: Option<ValidityWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquivalenceWitnessDto {
    pub row_index: usize,
    pub assignment: Vec<AssignmentValueDto>,
    pub left: TruthValueDto,
    pub right: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquivalenceDto {
    pub logic: LogicSummaryDto,
    pub variables: Vec<String>,
    pub total_rows: usize,
    pub equivalent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<EquivalenceWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruthTableRowDto {
    pub row_index: usize,
    pub assignment: Vec<AssignmentValueDto>,
    pub result: TruthValueDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruthTablePageDto {
    pub logic: LogicSummaryDto,
    pub canonical_source: String,
    pub variables: Vec<String>,
    pub total_rows: usize,
    pub start: usize,
    pub end: usize,
    pub truncated: bool,
    pub rows: Vec<TruthTableRowDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AstNodeDto {
    pub id: usize,
    pub kind: String,
    pub label: String,
    pub children: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AstGraphDto {
    pub root: usize,
    pub nodes: Vec<AstNodeDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DagNodeDto {
    pub id: usize,
    pub kind: String,
    pub label: String,
    pub inputs: Vec<usize>,
    pub result_register: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DagGraphDto {
    pub root: usize,
    pub result_register: u32,
    pub nodes: Vec<DagNodeDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormulaStructureDto {
    pub canonical_source: String,
    pub info: FormulaInfoDto,
    pub ast: AstGraphDto,
    pub dag: DagGraphDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueFrequencyDto {
    pub value: TruthValueDto,
    pub rows: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicFormulaAnalysisDto {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validity: Option<ValidityDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counterexample_row: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub designated_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_distribution: Option<Vec<ValueFrequencyDto>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum_rows: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicComparisonDto {
    pub logic: LogicSummaryDto,
    pub total_assignments: usize,
    pub analysis: LogicFormulaAnalysisDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareLogicsDto {
    pub canonical_source: String,
    pub variables: Vec<String>,
    pub comparisons: Vec<LogicComparisonDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDiffValueDto {
    pub first: u8,
    pub second: u8,
    pub first_label: String,
    pub second_label: String,
    pub label_differs: bool,
    pub first_designated: bool,
    pub second_designated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDiffConstantDto {
    pub first: u8,
    pub mapped_first: u8,
    pub second: u8,
    pub differs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDiffCellDto {
    pub first_row: u8,
    pub first_column: Option<u8>,
    pub second_row: u8,
    pub second_column: Option<u8>,
    pub first_output: u8,
    pub mapped_first_output: u8,
    pub second_output: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDiffOperatorDto {
    pub operator: String,
    pub differing_cell_count: usize,
    pub differing_cells: Vec<LogicDiffCellDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicDiffDto {
    pub first: LogicSummaryDto,
    pub second: LogicSummaryDto,
    pub ids_differ: bool,
    pub names_differ: bool,
    pub value_counts_differ: bool,
    pub alignment_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mapping_source: Option<String>,
    pub mapping: Vec<u8>,
    pub values: Vec<LogicDiffValueDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub false_constant: Option<LogicDiffConstantDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub true_constant: Option<LogicDiffConstantDto>,
    pub operators: Vec<LogicDiffOperatorDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unaligned_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicInspectionDto {
    pub logic: LogicSummaryDto,
    pub false_value: u8,
    pub true_value: u8,
    pub not: Vec<u8>,
    pub and: Vec<Vec<u8>>,
    pub or: Vec<Vec<u8>>,
    pub implies: Vec<Vec<u8>>,
    pub iff: Vec<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyResultDto<W> {
    pub holds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<W>,
}

macro_rules! witness_dto {
    ($name:ident { $($field:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $(pub $field: u8),+ }
    };
}

witness_dto!(CommutativityWitnessDto {
    a,
    b,
    a_op_b,
    b_op_a
});
witness_dto!(AssociativityWitnessDto {
    a,
    b,
    c,
    a_op_b,
    left_result,
    b_op_c,
    right_result
});
witness_dto!(IdempotenceWitnessDto { value, result });
witness_dto!(InvolutionWitnessDto {
    value,
    negated,
    double_negated
});
witness_dto!(ExcludedMiddleWitnessDto {
    value,
    negated,
    result
});
witness_dto!(NonContradictionWitnessDto {
    value,
    negated,
    contradiction,
    result
});
witness_dto!(ModusPonensWitnessDto {
    antecedent,
    consequent,
    implication
});
witness_dto!(ExplosionWitnessDto {
    contradiction_value,
    negated_contradiction_value,
    conclusion
});

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementRejectionDto {
    pub candidate: u8,
    pub side: String,
    pub argument: u8,
    pub result: u8,
    pub expected: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementPropertyDto {
    pub elements: Vec<u8>,
    pub rejections: Vec<ElementRejectionDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementAnalysisDto {
    pub left: ElementPropertyDto,
    pub right: ElementPropertyDto,
    pub two_sided: ElementPropertyDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BinaryOperationAnalysisDto {
    pub operator: String,
    pub commutativity: PropertyResultDto<CommutativityWitnessDto>,
    pub associativity: PropertyResultDto<AssociativityWitnessDto>,
    pub idempotence: PropertyResultDto<IdempotenceWitnessDto>,
    pub identities: ElementAnalysisDto,
    pub absorbing_elements: ElementAnalysisDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributivityWitnessDto {
    pub outer: String,
    pub inner: String,
    pub orientation: String,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub inner_result: u8,
    pub left_result: u8,
    pub first_branch: u8,
    pub second_branch: u8,
    pub right_result: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributivityAnalysisDto {
    pub and_over_or_left: PropertyResultDto<DistributivityWitnessDto>,
    pub and_over_or_right: PropertyResultDto<DistributivityWitnessDto>,
    pub or_over_and_left: PropertyResultDto<DistributivityWitnessDto>,
    pub or_over_and_right: PropertyResultDto<DistributivityWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbsorptionWitnessDto {
    pub outer: String,
    pub inner: String,
    pub a: u8,
    pub b: u8,
    pub inner_result: u8,
    pub result: u8,
    pub expected: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbsorptionAnalysisDto {
    pub and_absorbs_or: PropertyResultDto<AbsorptionWitnessDto>,
    pub or_absorbs_and: PropertyResultDto<AbsorptionWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipAnalysisDto {
    pub distributivity: DistributivityAnalysisDto,
    pub absorption: AbsorptionAnalysisDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeMorganWitnessDto {
    pub law: String,
    pub a: u8,
    pub b: u8,
    pub combined: u8,
    pub left_result: u8,
    pub not_a: u8,
    pub not_b: u8,
    pub right_result: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NegationAnalysisDto {
    pub involution: PropertyResultDto<InvolutionWitnessDto>,
    pub fixed_points: Vec<u8>,
    pub de_morgan_and: PropertyResultDto<DeMorganWitnessDto>,
    pub de_morgan_or: PropertyResultDto<DeMorganWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubleNegationWitnessDto {
    pub direction: String,
    pub value: u8,
    pub negated: u8,
    pub double_negated: u8,
    pub implication: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubleNegationAnalysisDto {
    pub introduction: PropertyResultDto<DoubleNegationWitnessDto>,
    pub elimination: PropertyResultDto<DoubleNegationWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrapositionWitnessDto {
    pub antecedent: u8,
    pub consequent: u8,
    pub implication: u8,
    pub not_consequent: u8,
    pub not_antecedent: u8,
    pub contrapositive: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticLawAnalysisDto {
    pub excluded_middle: PropertyResultDto<ExcludedMiddleWitnessDto>,
    pub non_contradiction: PropertyResultDto<NonContradictionWitnessDto>,
    pub double_negation: DoubleNegationAnalysisDto,
    pub modus_ponens: PropertyResultDto<ModusPonensWitnessDto>,
    pub contraposition: PropertyResultDto<ContrapositionWitnessDto>,
    pub explosion: PropertyResultDto<ExplosionWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlgebraAnalysisDto {
    pub logic: LogicSummaryDto,
    pub binary_operations: Vec<BinaryOperationAnalysisDto>,
    pub relationships: RelationshipAnalysisDto,
    pub negation: NegationAnalysisDto,
    pub semantic_laws: SemanticLawAnalysisDto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SeparatorOptionsDto {
    pub variable_count: usize,
    pub max_formula_size: usize,
    pub candidate_budget: usize,
    pub max_exhaustive_rows: usize,
    pub max_semantic_rows: usize,
}

impl Default for SeparatorOptionsDto {
    fn default() -> Self {
        Self {
            variable_count: 2,
            max_formula_size: 7,
            candidate_budget: 20_000,
            max_exhaustive_rows: 1 << 20,
            max_semantic_rows: 2_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparatorLogicStatusDto {
    pub selection_id: String,
    pub logic_id: String,
    pub logic_name: String,
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counterexample: Option<ValidityWitnessDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparatorFoundDto {
    pub formula: String,
    pub size: usize,
    pub logic_a: SeparatorLogicStatusDto,
    pub logic_b: SeparatorLogicStatusDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparatorResultDto {
    pub status: String,
    pub candidates_checked: usize,
    pub budget: usize,
    pub semantic_rows_charged: usize,
    pub semantic_row_budget: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_candidate_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub largest_complete_size: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separator: Option<SeparatorFoundDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorValueDto {
    pub key: u64,
    pub name: String,
    pub designated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorUnaryCellDto {
    pub row: u64,
    pub output: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorBinaryCellDto {
    pub row: u64,
    pub column: u64,
    pub output: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorMatricesDto {
    pub not: Vec<EditorUnaryCellDto>,
    pub and: Vec<EditorBinaryCellDto>,
    pub or: Vec<EditorBinaryCellDto>,
    pub implies: Vec<EditorBinaryCellDto>,
    pub iff: Vec<EditorBinaryCellDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorValidationDto {
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CommandErrorDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSnapshotDto {
    pub id: String,
    pub name: String,
    pub values: Vec<EditorValueDto>,
    /// Monotone stable-key allocator state required for exact undo/redo.
    pub next_value_key: u64,
    pub false_value: Option<u64>,
    pub true_value: Option<u64>,
    pub matrices: EditorMatricesDto,
    pub validation: EditorValidationDto,
    pub draft_revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_revision: Option<u64>,
    pub apply_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compiled_custom: Option<LogicSummaryDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorAddValueDto {
    pub key: u64,
    pub snapshot: EditorSnapshotDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SynthesisRequestDto {
    pub operator: String,
    pub commutative: bool,
    pub associative: bool,
    pub idempotent: bool,
    pub involutive: bool,
    pub two_sided_identity: Option<u64>,
    pub two_sided_absorber: Option<u64>,
    pub required_fixed_points: Vec<u64>,
    pub forbidden_fixed_points: Vec<u64>,
    pub and_distributes_over_or: bool,
    pub or_distributes_over_and: bool,
    pub absorption: bool,
    pub de_morgan_and: bool,
    pub de_morgan_or: bool,
    pub excluded_middle: bool,
    pub non_contradiction: bool,
    pub modus_ponens: bool,
    pub contraposition: bool,
    pub explosion: bool,
    pub max_search_nodes: usize,
    pub max_semantic_rows: usize,
    pub max_stored_candidates: usize,
    pub max_naive_possibilities: usize,
}

impl Default for SynthesisRequestDto {
    fn default() -> Self {
        Self {
            operator: "and".to_owned(),
            commutative: true,
            associative: true,
            idempotent: false,
            involutive: false,
            two_sided_identity: None,
            two_sided_absorber: None,
            required_fixed_points: Vec::new(),
            forbidden_fixed_points: Vec::new(),
            and_distributes_over_or: false,
            or_distributes_over_and: false,
            absorption: false,
            de_morgan_and: false,
            de_morgan_or: false,
            excluded_middle: false,
            non_contradiction: false,
            modus_ponens: false,
            contraposition: false,
            explosion: false,
            max_search_nodes: 100_000,
            max_semantic_rows: 2_000_000,
            max_stored_candidates: 64,
            max_naive_possibilities: 10_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisEstimateDto {
    pub unknown_cell_count: usize,
    pub immediately_fixed_cells: usize,
    pub independent_unknown_count: usize,
    pub naive_possibilities: usize,
    pub effective_possibilities: usize,
    pub configured_node_budget: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisProgressDto {
    pub partial_nodes_visited: usize,
    pub current_depth: usize,
    pub completed_candidates: usize,
    pub pruned_nodes: usize,
    pub raw_solutions: usize,
    pub isomorphic_duplicates: usize,
    pub unique_classes: usize,
    pub semantic_rows_charged: usize,
    pub prune_count_by_constraint: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkBudgetExhaustionDto {
    pub resource: String,
    pub consumed: usize,
    pub requested: usize,
    pub limit: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisStartDto {
    pub job_id: u64,
    pub estimate: SynthesisEstimateDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisJobDto {
    pub job_id: u64,
    pub status: String,
    pub cancellation_requested: bool,
    pub progress: SynthesisProgressDto,
    pub candidate_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exhaustion: Option<WorkBudgetExhaustionDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CommandErrorDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownLogicMatchDto {
    pub logic_id: String,
    pub logic_name: String,
    pub mapping: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisCandidateDto {
    pub index: usize,
    pub logic: LogicSummaryDto,
    pub canonical_fingerprint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_logic: Option<KnownLogicMatchDto>,
    pub inspection: LogicInspectionDto,
    pub analysis: AlgebraAnalysisDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_diff: Option<LogicDiffDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_analysis: Option<AlgebraAnalysisDto>,
}

/// One finite/Boolean assignment retained by variable name instead of a
/// transient parser slot. Custom finite values use their stable editor key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceAssignmentDto {
    pub variable: String,
    pub value: u64,
}

/// Small, durable UI orientation. Focus, hover, open popovers, and other
/// transient widget state intentionally do not belong here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WorkspaceOrientationDto {
    pub major_section: String,
    pub workbench_tool: String,
    pub matrix_operator: String,
    pub advanced_mode: bool,
}

impl Default for WorkspaceOrientationDto {
    fn default() -> Self {
        Self {
            major_section: "workbench".to_owned(),
            workbench_tool: "evaluate".to_owned(),
            matrix_operator: "and".to_owned(),
            advanced_mode: false,
        }
    }
}

/// Exact stable-key editor representation used by portable logic files and
/// pinned synthesis candidates. Unlike [`EditorSnapshotDto`], this contains no
/// derived validation or applied-state fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableEditorDto {
    pub id: String,
    pub name: String,
    pub values: Vec<EditorValueDto>,
    pub next_value_key: u64,
    pub false_value: Option<u64>,
    pub true_value: Option<u64>,
    pub matrices: EditorMatricesDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedCandidateDto {
    pub id: String,
    pub label: String,
    pub logic: PortableEditorDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedCandidateSummaryDto {
    pub id: String,
    pub label: String,
    pub logic_id: String,
    pub logic_name: String,
    pub value_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SynthesisAuthoringDto {
    pub request: SynthesisRequestDto,
    pub selected_base: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyAssignmentDto {
    pub variable: String,
    pub value: f64,
}

/// Reproducible one- or two-dimensional fuzzy sampling configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FuzzySampleConfigDto {
    pub varying_variables: Vec<String>,
    /// Values held constant while the axes vary. These are intentionally
    /// separate from the direct Workbench assignment above.
    pub fixed_assignments: Vec<FuzzyAssignmentDto>,
    pub resolution_x: usize,
    pub resolution_y: Option<usize>,
}

impl Default for FuzzySampleConfigDto {
    fn default() -> Self {
        Self {
            varying_variables: Vec::new(),
            fixed_assignments: Vec::new(),
            resolution_x: 101,
            resolution_y: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FuzzyAuthoringDto {
    pub family_id: String,
    pub assignments: Vec<FuzzyAssignmentDto>,
    pub sample: FuzzySampleConfigDto,
}

impl Default for FuzzyAuthoringDto {
    fn default() -> Self {
        Self {
            family_id: "zadeh-kd".to_owned(),
            assignments: Vec::new(),
            sample: FuzzySampleConfigDto::default(),
        }
    }
}

/// Authoring inputs saved in a `.tinylogic` workspace. Derived query results,
/// search jobs, traces, and sampled datasets are deliberately excluded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WorkspaceAuthoringDto {
    pub primary_formula: String,
    pub comparison_formula: String,
    pub selected_semantics: String,
    pub assignments: Vec<WorkspaceAssignmentDto>,
    pub orientation: WorkspaceOrientationDto,
    pub synthesis: SynthesisAuthoringDto,
    pub pinned_candidates: Vec<PinnedCandidateDto>,
    pub fuzzy: FuzzyAuthoringDto,
}

impl Default for WorkspaceAuthoringDto {
    fn default() -> Self {
        Self {
            primary_formula: String::new(),
            comparison_formula: String::new(),
            selected_semantics: "boolean".to_owned(),
            assignments: Vec::new(),
            orientation: WorkspaceOrientationDto::default(),
            synthesis: SynthesisAuthoringDto::default(),
            pinned_candidates: Vec::new(),
            fuzzy: FuzzyAuthoringDto::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDocumentDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub authoring: WorkspaceAuthoringDto,
    pub editor: EditorSnapshotDto,
    pub pinned_candidates: Vec<PinnedCandidateSummaryDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileWriteDto {
    pub path: String,
    pub bytes_written: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruthTableCsvExportDto {
    pub path: String,
    pub total_rows: usize,
    pub exported_rows: usize,
    pub truncated: bool,
    pub bytes_written: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruthTableCsvPlanDto {
    pub logic: LogicSummaryDto,
    pub canonical_source: String,
    pub variables: Vec<String>,
    pub total_rows: usize,
    pub row_limit: usize,
    pub exported_rows: usize,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyCsvExportDto {
    pub path: String,
    pub dimensions: usize,
    pub exported_rows: usize,
    pub bytes_written: u64,
}
