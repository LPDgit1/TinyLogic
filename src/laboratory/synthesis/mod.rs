//! Deterministic, bounded synthesis of missing finite-logic table cells.
//!
//! Runtime [`FiniteLogic`] remains total and validated. This module owns the
//! separate partial model, propagates explicit constraints before branching,
//! steps a resumable depth-first search, and certifies every stored candidate
//! through the ordinary validator, analyzer, evaluator, and query machinery.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use crate::ir::CompiledFormula;
use crate::logic::{
    AssignmentSpace, FiniteLogic, FiniteLogicDefinition, FiniteLogicError, TruthTableOperator,
    TruthValueId,
};
use crate::query::{
    finite as finite_query, EquivalenceResult, PreparedEquivalence, QueryError, QueryPolicy,
};

use super::algebra::{analyze_logic, AlgebraAnalysis, BinaryOperator};
use super::isomorphism::{canonical_fingerprint, CanonicalLogicFingerprint};
use super::resource::{WorkAccount, WorkBudgetExhaustion, WorkResource};

pub const MAX_SYNTHESIS_VALUES: usize = 5;
pub const MAX_SYNTHESIS_UNKNOWN_CELLS: usize = 20;
pub const MAX_SYNTHESIS_SEARCH_NODES: usize = 1_000_000;
pub const MAX_SYNTHESIS_STORED_CANDIDATES: usize = 128;
pub const MAX_SYNTHESIS_SEMANTIC_ROWS: usize = 10_000_000;
pub const MAX_SYNTHESIS_NAIVE_POSSIBILITIES: usize = 100_000_000;

/// A synthesis cell is deliberately distinct from every runtime truth value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartialCell {
    Fixed(TruthValueId),
    Unknown,
}

/// Fixed metadata plus five partial primitive tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialFiniteLogic {
    pub id: String,
    pub name: String,
    pub value_names: Vec<String>,
    pub designated: Vec<TruthValueId>,
    pub false_value: TruthValueId,
    pub true_value: TruthValueId,
    pub not: Vec<PartialCell>,
    pub and: Vec<PartialCell>,
    pub or: Vec<PartialCell>,
    pub implies: Vec<PartialCell>,
    pub iff: Vec<PartialCell>,
}

impl PartialFiniteLogic {
    #[must_use]
    pub fn from_logic(logic: &FiniteLogic) -> Self {
        let fixed =
            |entries: &[TruthValueId]| entries.iter().copied().map(PartialCell::Fixed).collect();
        Self {
            id: logic.id().to_owned(),
            name: logic.name().to_owned(),
            value_names: logic.value_names().to_vec(),
            designated: logic.designated_values().to_vec(),
            false_value: logic.false_value(),
            true_value: logic.true_value(),
            not: fixed(logic.not_table().entries()),
            and: fixed(logic.and_table().entries()),
            or: fixed(logic.or_table().entries()),
            implies: fixed(logic.implies_table().entries()),
            iff: fixed(logic.iff_table().entries()),
        }
    }

    #[must_use]
    pub fn value_count(&self) -> usize {
        self.value_names.len()
    }

    pub fn clear_operator(&mut self, operator: TruthTableOperator) {
        self.table_mut(operator).fill(PartialCell::Unknown);
    }

    pub fn set_cell(
        &mut self,
        operator: TruthTableOperator,
        row: TruthValueId,
        column: Option<TruthValueId>,
        cell: PartialCell,
    ) -> Result<(), SynthesisError> {
        let value_count = self.value_count();
        let index = cell_index(operator, row, column, value_count)?;
        let expected = expected_table_len(operator, value_count);
        let table = self.table_mut(operator);
        if index >= table.len() {
            return Err(SynthesisError::TableLength {
                operator,
                expected,
                actual: table.len(),
            });
        }
        table[index] = cell;
        Ok(())
    }

    #[must_use]
    pub fn operator_mode(&self, operator: TruthTableOperator) -> OperatorSearchMode {
        let unknown = self
            .table(operator)
            .iter()
            .filter(|cell| **cell == PartialCell::Unknown)
            .count();
        if unknown == 0 {
            OperatorSearchMode::Fixed
        } else if unknown == self.table(operator).len() {
            OperatorSearchMode::Synthesized
        } else {
            OperatorSearchMode::PartiallySpecified
        }
    }

    fn table(&self, operator: TruthTableOperator) -> &[PartialCell] {
        match operator {
            TruthTableOperator::Not => &self.not,
            TruthTableOperator::And => &self.and,
            TruthTableOperator::Or => &self.or,
            TruthTableOperator::Implies => &self.implies,
            TruthTableOperator::Iff => &self.iff,
        }
    }

    fn table_mut(&mut self, operator: TruthTableOperator) -> &mut Vec<PartialCell> {
        match operator {
            TruthTableOperator::Not => &mut self.not,
            TruthTableOperator::And => &mut self.and,
            TruthTableOperator::Or => &mut self.or,
            TruthTableOperator::Implies => &mut self.implies,
            TruthTableOperator::Iff => &mut self.iff,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorSearchMode {
    Fixed,
    PartiallySpecified,
    Synthesized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnaryCellConstraint {
    pub input: TruthValueId,
    pub output: TruthValueId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnaryConstraints {
    pub involutive: bool,
    pub required_fixed_points: Vec<TruthValueId>,
    pub forbidden_fixed_points: Vec<TruthValueId>,
    pub specific_cells: Vec<UnaryCellConstraint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BinaryCellConstraint {
    pub left: TruthValueId,
    pub right: TruthValueId,
    pub output: TruthValueId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryConstraints {
    pub operator: BinaryOperator,
    pub commutative: bool,
    pub associative: bool,
    pub idempotent: bool,
    pub left_identity: Option<TruthValueId>,
    pub right_identity: Option<TruthValueId>,
    pub left_absorber: Option<TruthValueId>,
    pub right_absorber: Option<TruthValueId>,
    pub specific_cells: Vec<BinaryCellConstraint>,
}

impl BinaryConstraints {
    #[must_use]
    pub const fn new(operator: BinaryOperator) -> Self {
        Self {
            operator,
            commutative: false,
            associative: false,
            idempotent: false,
            left_identity: None,
            right_identity: None,
            left_absorber: None,
            right_absorber: None,
            specific_cells: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_two_sided_identity(mut self, value: TruthValueId) -> Self {
        self.left_identity = Some(value);
        self.right_identity = Some(value);
        self
    }

    #[must_use]
    pub fn with_two_sided_absorber(mut self, value: TruthValueId) -> Self {
        self.left_absorber = Some(value);
        self.right_absorber = Some(value);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrossOperationConstraints {
    pub and_distributes_over_or: bool,
    pub or_distributes_over_and: bool,
    pub absorption: bool,
    pub de_morgan_and: bool,
    pub de_morgan_or: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesignationConstraints {
    pub excluded_middle: bool,
    pub non_contradiction: bool,
    pub modus_ponens: bool,
    pub contraposition: bool,
    pub explosion: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormulaBehavior {
    Valid,
    Invalid,
    RawEquivalent,
    Different,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormulaBehaviorConstraint {
    Valid(CompiledFormula),
    Invalid(CompiledFormula),
    RawEquivalent(PreparedEquivalence),
    Different(PreparedEquivalence),
}

impl FormulaBehaviorConstraint {
    #[must_use]
    pub const fn behavior(&self) -> FormulaBehavior {
        match self {
            Self::Valid(_) => FormulaBehavior::Valid,
            Self::Invalid(_) => FormulaBehavior::Invalid,
            Self::RawEquivalent(_) => FormulaBehavior::RawEquivalent,
            Self::Different(_) => FormulaBehavior::Different,
        }
    }

    fn variable_count(&self) -> usize {
        match self {
            Self::Valid(program) | Self::Invalid(program) => program.variable_count(),
            Self::RawEquivalent(prepared) | Self::Different(prepared) => prepared.variable_count(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthesisConstraints {
    pub unary: UnaryConstraints,
    pub binary: Vec<BinaryConstraints>,
    pub cross: CrossOperationConstraints,
    pub designation: DesignationConstraints,
    pub formulas: Vec<FormulaBehaviorConstraint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SynthesisLimits {
    pub max_search_nodes: usize,
    pub max_semantic_rows: usize,
    pub max_stored_candidates: usize,
    pub max_naive_possibilities: usize,
}

impl Default for SynthesisLimits {
    fn default() -> Self {
        Self {
            max_search_nodes: 100_000,
            max_semantic_rows: 2_000_000,
            max_stored_candidates: 64,
            max_naive_possibilities: 10_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SynthesisProblem {
    pub partial: PartialFiniteLogic,
    pub constraints: SynthesisConstraints,
    pub limits: SynthesisLimits,
    pub deduplicate_isomorphic: bool,
}

impl SynthesisProblem {
    #[must_use]
    pub fn new(partial: PartialFiniteLogic) -> Self {
        Self {
            partial,
            constraints: SynthesisConstraints::default(),
            limits: SynthesisLimits::default(),
            deduplicate_isomorphic: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SynthesisEstimate {
    pub unknown_cell_count: usize,
    pub immediately_fixed_cells: usize,
    pub independent_unknown_count: usize,
    pub naive_possibilities: usize,
    pub effective_possibilities: usize,
    pub configured_node_budget: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SynthesisError {
    EmptyDomain,
    TooManyValues {
        requested: usize,
        maximum: usize,
    },
    TooManyUnknownCells {
        requested: usize,
        maximum: usize,
    },
    TableLength {
        operator: TruthTableOperator,
        expected: usize,
        actual: usize,
    },
    ValueOutOfRange {
        value: TruthValueId,
        value_count: usize,
    },
    WrongCellArity {
        operator: TruthTableOperator,
    },
    ConstraintConflict {
        operator: TruthTableOperator,
        flat_index: usize,
        existing: TruthValueId,
        required: TruthValueId,
    },
    SearchSpaceOverflow,
    SearchSpaceTooLarge {
        estimated: usize,
        maximum: usize,
    },
    LimitTooLarge {
        resource: WorkResource,
        requested: usize,
        maximum: usize,
    },
    FiniteValidation(FiniteLogicError),
    FormulaQuery(QueryError),
    IsomorphismDomainTooLarge {
        value_count: usize,
        maximum: usize,
    },
}

impl fmt::Display for SynthesisError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDomain => formatter.write_str("synthesis requires at least one truth value"),
            Self::TooManyValues { requested, maximum } => write!(
                formatter,
                "synthesis requested {requested} truth values; the Phase 5 limit is {maximum}"
            ),
            Self::TooManyUnknownCells { requested, maximum } => write!(
                formatter,
                "synthesis has {requested} unknown cells; the Phase 5 limit is {maximum}"
            ),
            Self::TableLength {
                operator,
                expected,
                actual,
            } => write!(
                formatter,
                "partial table '{operator}' requires {expected} cells, found {actual}"
            ),
            Self::ValueOutOfRange { value, value_count } => write!(
                formatter,
                "truth-value ID {value} is outside the synthesis domain 0..{value_count}"
            ),
            Self::WrongCellArity { operator } => {
                write!(formatter, "cell coordinate has the wrong arity for '{operator}'")
            }
            Self::ConstraintConflict {
                operator,
                flat_index,
                existing,
                required,
            } => write!(
                formatter,
                "constraint for '{operator}' cell {flat_index} requires {required}, conflicting with fixed value {existing}"
            ),
            Self::SearchSpaceOverflow => {
                formatter.write_str("checked synthesis search-space estimation overflowed")
            }
            Self::SearchSpaceTooLarge { estimated, maximum } => write!(
                formatter,
                "effective synthesis space {estimated} exceeds the configured safety limit {maximum}"
            ),
            Self::LimitTooLarge {
                resource,
                requested,
                maximum,
            } => write!(
                formatter,
                "configured {resource} limit {requested} exceeds the Phase 5 maximum {maximum}"
            ),
            Self::FiniteValidation(error) => write!(formatter, "candidate validation failed: {error}"),
            Self::FormulaQuery(error) => write!(formatter, "candidate formula check failed: {error}"),
            Self::IsomorphismDomainTooLarge { value_count, maximum } => write!(
                formatter,
                "candidate domain {value_count} exceeds the exact isomorphism limit {maximum}"
            ),
        }
    }
}

impl Error for SynthesisError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::FiniteValidation(error) => Some(error),
            Self::FormulaQuery(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthesisStatus {
    Running,
    Complete,
    WorkBudgetExhausted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthesisProgress {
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

#[derive(Clone, Debug)]
pub struct SynthesisCandidate {
    pub logic: FiniteLogic,
    pub canonical_fingerprint: CanonicalLogicFingerprint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SynthesisStep {
    pub status: SynthesisStatus,
    pub progress: SynthesisProgress,
    pub newly_discovered_candidates: Vec<usize>,
    pub exhaustion: Option<WorkBudgetExhaustion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CellRef {
    operator: TruthTableOperator,
    index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SearchVariable {
    cells: Vec<CellRef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SearchTables {
    not: Vec<Option<TruthValueId>>,
    and: Vec<Option<TruthValueId>>,
    or: Vec<Option<TruthValueId>>,
    implies: Vec<Option<TruthValueId>>,
    iff: Vec<Option<TruthValueId>>,
}

impl SearchTables {
    fn from_partial(partial: &PartialFiniteLogic) -> Self {
        let convert = |cells: &[PartialCell]| {
            cells
                .iter()
                .map(|cell| match cell {
                    PartialCell::Fixed(value) => Some(*value),
                    PartialCell::Unknown => None,
                })
                .collect()
        };
        Self {
            not: convert(&partial.not),
            and: convert(&partial.and),
            or: convert(&partial.or),
            implies: convert(&partial.implies),
            iff: convert(&partial.iff),
        }
    }

    fn table(&self, operator: TruthTableOperator) -> &[Option<TruthValueId>] {
        match operator {
            TruthTableOperator::Not => &self.not,
            TruthTableOperator::And => &self.and,
            TruthTableOperator::Or => &self.or,
            TruthTableOperator::Implies => &self.implies,
            TruthTableOperator::Iff => &self.iff,
        }
    }

    fn table_mut(&mut self, operator: TruthTableOperator) -> &mut [Option<TruthValueId>] {
        match operator {
            TruthTableOperator::Not => &mut self.not,
            TruthTableOperator::And => &mut self.and,
            TruthTableOperator::Or => &mut self.or,
            TruthTableOperator::Implies => &mut self.implies,
            TruthTableOperator::Iff => &mut self.iff,
        }
    }

    fn assign(&mut self, variable: &SearchVariable, output: TruthValueId) {
        for cell in &variable.cells {
            self.table_mut(cell.operator)[cell.index] = Some(output);
        }
    }
}

#[derive(Clone, Debug)]
struct SearchNode {
    tables: SearchTables,
    depth: usize,
}

struct PreparedProblem {
    problem: SynthesisProblem,
    root_tables: SearchTables,
    variables: Vec<SearchVariable>,
    estimate: SynthesisEstimate,
    semantic_rows_per_candidate: usize,
}

/// Applies direct constraints and returns a checked search estimate without
/// executing any branch.
pub fn estimate_synthesis(problem: &SynthesisProblem) -> Result<SynthesisEstimate, SynthesisError> {
    Ok(prepare_problem(problem.clone())?.estimate)
}

fn prepare_problem(problem: SynthesisProblem) -> Result<PreparedProblem, SynthesisError> {
    validate_limits(problem.limits)?;
    validate_partial(&problem.partial)?;
    validate_constraints(&problem)?;
    let value_count = problem.partial.value_count();
    let unknown_cell_count = all_operators()
        .into_iter()
        .map(|operator| {
            problem
                .partial
                .table(operator)
                .iter()
                .filter(|cell| **cell == PartialCell::Unknown)
                .count()
        })
        .sum::<usize>();
    if unknown_cell_count > MAX_SYNTHESIS_UNKNOWN_CELLS {
        return Err(SynthesisError::TooManyUnknownCells {
            requested: unknown_cell_count,
            maximum: MAX_SYNTHESIS_UNKNOWN_CELLS,
        });
    }

    let mut tables = SearchTables::from_partial(&problem.partial);
    apply_direct_constraints(&problem.constraints, &mut tables, value_count)?;
    propagate_commutative_fixed_cells(&problem.constraints, &mut tables, value_count)?;
    let remaining_unknown_cells = all_operators()
        .into_iter()
        .map(|operator| {
            tables
                .table(operator)
                .iter()
                .filter(|cell| cell.is_none())
                .count()
        })
        .sum::<usize>();
    let immediately_fixed_cells = unknown_cell_count.saturating_sub(remaining_unknown_cells);
    let variables = build_search_variables(&problem.constraints, &tables, value_count);
    let naive_possibilities = checked_power(value_count, unknown_cell_count)?;
    let effective_possibilities = checked_power(value_count, variables.len())?;
    if effective_possibilities > problem.limits.max_naive_possibilities {
        return Err(SynthesisError::SearchSpaceTooLarge {
            estimated: effective_possibilities,
            maximum: problem.limits.max_naive_possibilities,
        });
    }
    let semantic_rows_per_candidate = formula_semantic_rows(&problem, value_count)?;
    Ok(PreparedProblem {
        estimate: SynthesisEstimate {
            unknown_cell_count,
            immediately_fixed_cells,
            independent_unknown_count: variables.len(),
            naive_possibilities,
            effective_possibilities,
            configured_node_budget: problem.limits.max_search_nodes,
        },
        problem,
        root_tables: tables,
        variables,
        semantic_rows_per_candidate,
    })
}

fn validate_limits(limits: SynthesisLimits) -> Result<(), SynthesisError> {
    for (resource, requested, maximum) in [
        (
            WorkResource::PartialSearchNodes,
            limits.max_search_nodes,
            MAX_SYNTHESIS_SEARCH_NODES,
        ),
        (
            WorkResource::SemanticValuationRows,
            limits.max_semantic_rows,
            MAX_SYNTHESIS_SEMANTIC_ROWS,
        ),
        (
            WorkResource::CompleteCandidates,
            limits.max_stored_candidates,
            MAX_SYNTHESIS_STORED_CANDIDATES,
        ),
        (
            WorkResource::Candidates,
            limits.max_naive_possibilities,
            MAX_SYNTHESIS_NAIVE_POSSIBILITIES,
        ),
    ] {
        if requested > maximum {
            return Err(SynthesisError::LimitTooLarge {
                resource,
                requested,
                maximum,
            });
        }
    }
    Ok(())
}

fn validate_partial(partial: &PartialFiniteLogic) -> Result<(), SynthesisError> {
    let value_count = partial.value_count();
    if value_count == 0 {
        return Err(SynthesisError::EmptyDomain);
    }
    if value_count > MAX_SYNTHESIS_VALUES {
        return Err(SynthesisError::TooManyValues {
            requested: value_count,
            maximum: MAX_SYNTHESIS_VALUES,
        });
    }
    for operator in all_operators() {
        let expected = expected_table_len(operator, value_count);
        let actual = partial.table(operator).len();
        if actual != expected {
            return Err(SynthesisError::TableLength {
                operator,
                expected,
                actual,
            });
        }
        for cell in partial.table(operator) {
            if let PartialCell::Fixed(value) = cell {
                ensure_value(*value, value_count)?;
            }
        }
    }
    ensure_value(partial.false_value, value_count)?;
    ensure_value(partial.true_value, value_count)?;
    for value in &partial.designated {
        ensure_value(*value, value_count)?;
    }
    // Validate all fixed metadata with the ordinary runtime constructor. The
    // temporary constant tables are total but have no synthesis meaning.
    let filler = vec![partial.false_value; value_count * value_count];
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: partial.id.clone(),
        name: partial.name.clone(),
        value_names: partial.value_names.clone(),
        designated: partial.designated.clone(),
        false_value: partial.false_value,
        true_value: partial.true_value,
        not: vec![partial.false_value; value_count],
        and: filler.clone(),
        or: filler.clone(),
        implies: filler.clone(),
        iff: filler,
    })
    .map_err(SynthesisError::FiniteValidation)?;
    Ok(())
}

fn validate_constraints(problem: &SynthesisProblem) -> Result<(), SynthesisError> {
    let value_count = problem.partial.value_count();
    for value in problem
        .constraints
        .unary
        .required_fixed_points
        .iter()
        .chain(&problem.constraints.unary.forbidden_fixed_points)
    {
        ensure_value(*value, value_count)?;
    }
    for cell in &problem.constraints.unary.specific_cells {
        ensure_value(cell.input, value_count)?;
        ensure_value(cell.output, value_count)?;
    }
    for constraint in &problem.constraints.binary {
        for value in [
            constraint.left_identity,
            constraint.right_identity,
            constraint.left_absorber,
            constraint.right_absorber,
        ]
        .into_iter()
        .flatten()
        {
            ensure_value(value, value_count)?;
        }
        for cell in &constraint.specific_cells {
            ensure_value(cell.left, value_count)?;
            ensure_value(cell.right, value_count)?;
            ensure_value(cell.output, value_count)?;
        }
    }
    Ok(())
}

fn apply_direct_constraints(
    constraints: &SynthesisConstraints,
    tables: &mut SearchTables,
    value_count: usize,
) -> Result<(), SynthesisError> {
    for cell in &constraints.unary.specific_cells {
        require_cell(
            tables,
            TruthTableOperator::Not,
            cell.input.index(),
            cell.output,
        )?;
    }
    for &value in &constraints.unary.required_fixed_points {
        require_cell(tables, TruthTableOperator::Not, value.index(), value)?;
    }
    for constraint in &constraints.binary {
        let operator = constraint.operator.truth_table_operator();
        for cell in &constraint.specific_cells {
            require_cell(
                tables,
                operator,
                binary_index(cell.left.index(), cell.right.index(), value_count),
                cell.output,
            )?;
        }
        if constraint.idempotent {
            for value in 0..value_count {
                require_cell(
                    tables,
                    operator,
                    binary_index(value, value, value_count),
                    dense_value(value),
                )?;
            }
        }
        if let Some(identity) = constraint.left_identity {
            for argument in 0..value_count {
                require_cell(
                    tables,
                    operator,
                    binary_index(identity.index(), argument, value_count),
                    dense_value(argument),
                )?;
            }
        }
        if let Some(identity) = constraint.right_identity {
            for argument in 0..value_count {
                require_cell(
                    tables,
                    operator,
                    binary_index(argument, identity.index(), value_count),
                    dense_value(argument),
                )?;
            }
        }
        if let Some(absorber) = constraint.left_absorber {
            for argument in 0..value_count {
                require_cell(
                    tables,
                    operator,
                    binary_index(absorber.index(), argument, value_count),
                    absorber,
                )?;
            }
        }
        if let Some(absorber) = constraint.right_absorber {
            for argument in 0..value_count {
                require_cell(
                    tables,
                    operator,
                    binary_index(argument, absorber.index(), value_count),
                    absorber,
                )?;
            }
        }
    }
    Ok(())
}

fn require_cell(
    tables: &mut SearchTables,
    operator: TruthTableOperator,
    index: usize,
    required: TruthValueId,
) -> Result<(), SynthesisError> {
    let cell = &mut tables.table_mut(operator)[index];
    if let Some(existing) = *cell {
        if existing != required {
            return Err(SynthesisError::ConstraintConflict {
                operator,
                flat_index: index,
                existing,
                required,
            });
        }
    } else {
        *cell = Some(required);
    }
    Ok(())
}

fn propagate_commutative_fixed_cells(
    constraints: &SynthesisConstraints,
    tables: &mut SearchTables,
    value_count: usize,
) -> Result<(), SynthesisError> {
    for constraint in &constraints.binary {
        if !constraint.commutative {
            continue;
        }
        let operator = constraint.operator.truth_table_operator();
        for row in 0..value_count {
            for column in row + 1..value_count {
                let first = binary_index(row, column, value_count);
                let second = binary_index(column, row, value_count);
                match (
                    tables.table(operator)[first],
                    tables.table(operator)[second],
                ) {
                    (Some(left), Some(right)) if left != right => {
                        return Err(SynthesisError::ConstraintConflict {
                            operator,
                            flat_index: second,
                            existing: right,
                            required: left,
                        });
                    }
                    (Some(value), None) => tables.table_mut(operator)[second] = Some(value),
                    (None, Some(value)) => tables.table_mut(operator)[first] = Some(value),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn build_search_variables(
    constraints: &SynthesisConstraints,
    tables: &SearchTables,
    value_count: usize,
) -> Vec<SearchVariable> {
    let commutative = |operator: TruthTableOperator| {
        constraints.binary.iter().any(|constraint| {
            constraint.operator.truth_table_operator() == operator && constraint.commutative
        })
    };
    let mut consumed = BTreeSet::new();
    let mut variables = Vec::new();
    for operator in all_operators() {
        for index in 0..tables.table(operator).len() {
            let cell = CellRef { operator, index };
            if tables.table(operator)[index].is_some() || consumed.contains(&cell) {
                continue;
            }
            let mut cells = vec![cell];
            consumed.insert(cell);
            if operator != TruthTableOperator::Not && commutative(operator) {
                let row = index / value_count;
                let column = index % value_count;
                let symmetric = CellRef {
                    operator,
                    index: binary_index(column, row, value_count),
                };
                if symmetric != cell && tables.table(operator)[symmetric.index].is_none() {
                    cells.push(symmetric);
                    consumed.insert(symmetric);
                }
            }
            variables.push(SearchVariable { cells });
        }
    }
    variables
}

fn formula_semantic_rows(
    problem: &SynthesisProblem,
    value_count: usize,
) -> Result<usize, SynthesisError> {
    let mut rows = 0usize;
    for formula in &problem.constraints.formulas {
        let row_count = AssignmentSpace::new(value_count, formula.variable_count())
            .map_err(|_| SynthesisError::SearchSpaceOverflow)?
            .row_count();
        rows = rows
            .checked_add(row_count)
            .ok_or(SynthesisError::SearchSpaceOverflow)?;
    }
    Ok(rows)
}

fn checked_power(base: usize, exponent: usize) -> Result<usize, SynthesisError> {
    (0..exponent).try_fold(1usize, |value, _| {
        value
            .checked_mul(base)
            .ok_or(SynthesisError::SearchSpaceOverflow)
    })
}

/// Resumable deterministic DFS over one prepared partial definition.
pub struct SynthesisSession {
    problem: SynthesisProblem,
    estimate: SynthesisEstimate,
    variables: Vec<SearchVariable>,
    frontier: Vec<SearchNode>,
    node_work: WorkAccount,
    semantic_work: WorkAccount,
    candidate_work: WorkAccount,
    semantic_rows_per_candidate: usize,
    status: SynthesisStatus,
    progress: SynthesisProgress,
    candidates: Vec<SynthesisCandidate>,
    fingerprints: BTreeSet<CanonicalLogicFingerprint>,
    exhaustion: Option<WorkBudgetExhaustion>,
}

impl SynthesisSession {
    pub fn new(problem: SynthesisProblem) -> Result<Self, SynthesisError> {
        let prepared = prepare_problem(problem)?;
        let node_limit = prepared.problem.limits.max_search_nodes;
        let semantic_limit = prepared.problem.limits.max_semantic_rows;
        let candidate_limit = prepared.problem.limits.max_stored_candidates;
        Ok(Self {
            problem: prepared.problem,
            estimate: prepared.estimate,
            variables: prepared.variables,
            frontier: vec![SearchNode {
                tables: prepared.root_tables,
                depth: 0,
            }],
            node_work: WorkAccount::new(WorkResource::PartialSearchNodes, node_limit),
            semantic_work: WorkAccount::new(WorkResource::SemanticValuationRows, semantic_limit),
            candidate_work: WorkAccount::new(WorkResource::CompleteCandidates, candidate_limit),
            semantic_rows_per_candidate: prepared.semantic_rows_per_candidate,
            status: SynthesisStatus::Running,
            progress: SynthesisProgress::default(),
            candidates: Vec::new(),
            fingerprints: BTreeSet::new(),
            exhaustion: None,
        })
    }

    #[must_use]
    pub const fn estimate(&self) -> SynthesisEstimate {
        self.estimate
    }

    #[must_use]
    pub const fn status(&self) -> SynthesisStatus {
        self.status
    }

    #[must_use]
    pub fn progress(&self) -> &SynthesisProgress {
        &self.progress
    }

    #[must_use]
    pub fn candidates(&self) -> &[SynthesisCandidate] {
        &self.candidates
    }

    #[must_use]
    pub fn candidate(&self, index: usize) -> Option<&SynthesisCandidate> {
        self.candidates.get(index)
    }

    /// Visits at most `work_budget` accepted DFS nodes. A finite step quota is
    /// not global exhaustion: callers can resume by stepping again.
    pub fn step(&mut self, work_budget: usize) -> Result<SynthesisStep, SynthesisError> {
        let mut visited_this_step = 0usize;
        let mut newly_discovered = Vec::new();
        while self.status == SynthesisStatus::Running && visited_this_step < work_budget {
            let Some(node) = self.frontier.pop() else {
                self.status = SynthesisStatus::Complete;
                break;
            };
            if let Err(exhaustion) = self.node_work.try_charge(1) {
                self.frontier.push(node);
                self.exhaust(exhaustion);
                break;
            }
            visited_this_step += 1;
            self.progress.partial_nodes_visited = self.node_work.consumed();
            self.progress.current_depth = node.depth;

            if node.depth == self.variables.len() {
                self.progress.completed_candidates += 1;
                if self.semantic_rows_per_candidate > 0 {
                    if let Err(exhaustion) = self
                        .semantic_work
                        .try_charge(self.semantic_rows_per_candidate)
                    {
                        self.exhaust(exhaustion);
                        break;
                    }
                    self.progress.semantic_rows_charged = self.semantic_work.consumed();
                }
                self.certify_complete_node(node, &mut newly_discovered)?;
                continue;
            }

            let variable = self.variables[node.depth].clone();
            // Stack order is reversed so dense output 0 is visited first.
            for output_index in (0..self.problem.partial.value_count()).rev() {
                let mut child_tables = node.tables.clone();
                child_tables.assign(&variable, dense_value(output_index));
                match first_partial_violation(
                    &self.problem.constraints,
                    &child_tables,
                    self.problem.partial.value_count(),
                    &self.problem.partial.designated,
                ) {
                    Some(reason) => self.record_prune(reason),
                    None => self.frontier.push(SearchNode {
                        tables: child_tables,
                        depth: node.depth + 1,
                    }),
                }
            }
        }

        if self.status == SynthesisStatus::Running && self.frontier.is_empty() {
            self.status = SynthesisStatus::Complete;
        } else if self.status == SynthesisStatus::Running
            && self.node_work.remaining() == 0
            && !self.frontier.is_empty()
        {
            self.exhaust(WorkBudgetExhaustion {
                resource: WorkResource::PartialSearchNodes,
                consumed: self.node_work.consumed(),
                requested: 1,
                limit: self.node_work.limit(),
            });
        }

        Ok(SynthesisStep {
            status: self.status,
            progress: self.progress.clone(),
            newly_discovered_candidates: newly_discovered,
            exhaustion: self.exhaustion,
        })
    }

    fn certify_complete_node(
        &mut self,
        node: SearchNode,
        newly_discovered: &mut Vec<usize>,
    ) -> Result<(), SynthesisError> {
        let logic = complete_logic(&self.problem.partial, &node.tables)?;
        if !certify_constraints(&logic, &self.problem.constraints)? {
            self.record_prune("candidate certification");
            return Ok(());
        }
        self.progress.raw_solutions += 1;
        let fingerprint = canonical_fingerprint(&logic).map_err(|error| {
            SynthesisError::IsomorphismDomainTooLarge {
                value_count: error.value_count,
                maximum: error.maximum,
            }
        })?;
        let is_new_class = self.fingerprints.insert(fingerprint.clone());
        if !is_new_class {
            self.progress.isomorphic_duplicates += 1;
        }
        self.progress.unique_classes = self.fingerprints.len();
        if self.problem.deduplicate_isomorphic && !is_new_class {
            return Ok(());
        }
        if let Err(exhaustion) = self.candidate_work.try_charge(1) {
            self.exhaust(exhaustion);
            return Ok(());
        }
        let index = self.candidates.len();
        self.candidates.push(SynthesisCandidate {
            logic,
            canonical_fingerprint: fingerprint,
        });
        newly_discovered.push(index);
        Ok(())
    }

    fn record_prune(&mut self, reason: &'static str) {
        self.progress.pruned_nodes += 1;
        *self
            .progress
            .prune_count_by_constraint
            .entry(reason.to_owned())
            .or_default() += 1;
    }

    fn exhaust(&mut self, exhaustion: WorkBudgetExhaustion) {
        self.status = SynthesisStatus::WorkBudgetExhausted;
        self.exhaustion = Some(exhaustion);
    }
}

fn complete_logic(
    partial: &PartialFiniteLogic,
    tables: &SearchTables,
) -> Result<FiniteLogic, SynthesisError> {
    let complete = |operator| {
        tables
            .table(operator)
            .iter()
            .map(|value| value.expect("a complete search node assigns every cell"))
            .collect::<Vec<_>>()
    };
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: partial.id.clone(),
        name: partial.name.clone(),
        value_names: partial.value_names.clone(),
        designated: partial.designated.clone(),
        false_value: partial.false_value,
        true_value: partial.true_value,
        not: complete(TruthTableOperator::Not),
        and: complete(TruthTableOperator::And),
        or: complete(TruthTableOperator::Or),
        implies: complete(TruthTableOperator::Implies),
        iff: complete(TruthTableOperator::Iff),
    })
    .map_err(SynthesisError::FiniteValidation)
}

fn certify_constraints(
    logic: &FiniteLogic,
    constraints: &SynthesisConstraints,
) -> Result<bool, SynthesisError> {
    let analysis = analyze_logic(logic);
    if !certify_unary(logic, &analysis, &constraints.unary)
        || !certify_binary(logic, &analysis, &constraints.binary)
        || !certify_cross(&analysis, &constraints.cross)
        || !certify_designation(&analysis, &constraints.designation)
    {
        return Ok(false);
    }
    certify_formulas(logic, &constraints.formulas)
}

fn certify_unary(
    logic: &FiniteLogic,
    analysis: &AlgebraAnalysis,
    constraints: &UnaryConstraints,
) -> bool {
    if constraints.involutive && !analysis.negation.involution.is_holds() {
        return false;
    }
    if constraints
        .required_fixed_points
        .iter()
        .any(|value| !analysis.negation.fixed_points.contains(value))
        || constraints
            .forbidden_fixed_points
            .iter()
            .any(|value| analysis.negation.fixed_points.contains(value))
    {
        return false;
    }
    constraints
        .specific_cells
        .iter()
        .all(|cell| logic.not_table().entries()[cell.input.index()] == cell.output)
}

fn certify_binary(
    logic: &FiniteLogic,
    analysis: &AlgebraAnalysis,
    constraints: &[BinaryConstraints],
) -> bool {
    constraints.iter().all(|constraint| {
        let operation = analysis
            .binary_operations
            .iter()
            .find(|operation| operation.operator == constraint.operator)
            .expect("the analyzer reports every fixed binary operator");
        (!constraint.commutative || operation.commutativity.is_holds())
            && (!constraint.associative || operation.associativity.is_holds())
            && (!constraint.idempotent || operation.idempotence.is_holds())
            && constraint.left_identity.map_or(true, |value| {
                operation.identities.left.elements.contains(&value)
            })
            && constraint.right_identity.map_or(true, |value| {
                operation.identities.right.elements.contains(&value)
            })
            && constraint.left_absorber.map_or(true, |value| {
                operation.absorbing_elements.left.elements.contains(&value)
            })
            && constraint.right_absorber.map_or(true, |value| {
                operation.absorbing_elements.right.elements.contains(&value)
            })
            && constraint.specific_cells.iter().all(|cell| {
                constraint.operator.table(logic).entries()
                    [cell.left.index() * logic.value_count() + cell.right.index()]
                    == cell.output
            })
    })
}

fn certify_cross(analysis: &AlgebraAnalysis, constraints: &CrossOperationConstraints) -> bool {
    let distributivity = &analysis.relationships.distributivity;
    let absorption = &analysis.relationships.absorption;
    (!constraints.and_distributes_over_or
        || (distributivity.and_over_or_left.is_holds()
            && distributivity.and_over_or_right.is_holds()))
        && (!constraints.or_distributes_over_and
            || (distributivity.or_over_and_left.is_holds()
                && distributivity.or_over_and_right.is_holds()))
        && (!constraints.absorption
            || (absorption.and_absorbs_or.is_holds() && absorption.or_absorbs_and.is_holds()))
        && (!constraints.de_morgan_and || analysis.negation.de_morgan_and.is_holds())
        && (!constraints.de_morgan_or || analysis.negation.de_morgan_or.is_holds())
}

fn certify_designation(analysis: &AlgebraAnalysis, constraints: &DesignationConstraints) -> bool {
    let semantic = &analysis.semantic_laws;
    (!constraints.excluded_middle || semantic.excluded_middle.is_holds())
        && (!constraints.non_contradiction || semantic.non_contradiction.is_holds())
        && (!constraints.modus_ponens || semantic.modus_ponens.is_holds())
        && (!constraints.contraposition || semantic.contraposition.is_holds())
        && (!constraints.explosion || semantic.explosion.is_holds())
}

fn certify_formulas(
    logic: &FiniteLogic,
    constraints: &[FormulaBehaviorConstraint],
) -> Result<bool, SynthesisError> {
    for constraint in constraints {
        let holds = match constraint {
            FormulaBehaviorConstraint::Valid(program) => finite_query::valid(
                program,
                logic,
                QueryPolicy::new(
                    MAX_SYNTHESIS_SEMANTIC_ROWS,
                    QueryPolicy::DEFAULT.max_table_page_rows,
                    QueryPolicy::DEFAULT.default_display_rows,
                ),
            )
            .map_err(SynthesisError::FormulaQuery)?
            .is_valid(),
            FormulaBehaviorConstraint::Invalid(program) => !finite_query::valid(
                program,
                logic,
                QueryPolicy::new(
                    MAX_SYNTHESIS_SEMANTIC_ROWS,
                    QueryPolicy::DEFAULT.max_table_page_rows,
                    QueryPolicy::DEFAULT.default_display_rows,
                ),
            )
            .map_err(SynthesisError::FormulaQuery)?
            .is_valid(),
            FormulaBehaviorConstraint::RawEquivalent(prepared) => matches!(
                finite_query::equivalent(
                    prepared,
                    logic,
                    QueryPolicy::new(
                        MAX_SYNTHESIS_SEMANTIC_ROWS,
                        QueryPolicy::DEFAULT.max_table_page_rows,
                        QueryPolicy::DEFAULT.default_display_rows,
                    ),
                )
                .map_err(SynthesisError::FormulaQuery)?,
                EquivalenceResult::Equivalent
            ),
            FormulaBehaviorConstraint::Different(prepared) => matches!(
                finite_query::equivalent(
                    prepared,
                    logic,
                    QueryPolicy::new(
                        MAX_SYNTHESIS_SEMANTIC_ROWS,
                        QueryPolicy::DEFAULT.max_table_page_rows,
                        QueryPolicy::DEFAULT.default_display_rows,
                    ),
                )
                .map_err(SynthesisError::FormulaQuery)?,
                EquivalenceResult::Different { .. }
            ),
        };
        if !holds {
            return Ok(false);
        }
    }
    Ok(true)
}

fn first_partial_violation(
    constraints: &SynthesisConstraints,
    tables: &SearchTables,
    value_count: usize,
    designated: &[TruthValueId],
) -> Option<&'static str> {
    if constraints.unary.involutive {
        for value in 0..value_count {
            if let Some(negated) = unary(tables, value) {
                if let Some(double_negated) = unary(tables, negated) {
                    if double_negated != value {
                        return Some("NOT involution");
                    }
                }
            }
        }
    }
    for value in &constraints.unary.forbidden_fixed_points {
        if unary(tables, value.index()) == Some(value.index()) {
            return Some("forbidden NOT fixed point");
        }
    }

    for constraint in &constraints.binary {
        if constraint.associative
            && partial_associativity_fails(tables, constraint.operator, value_count)
        {
            return Some("binary associativity");
        }
    }

    if constraints.cross.and_distributes_over_or
        && (partial_distributivity_fails(
            tables,
            BinaryOperator::And,
            BinaryOperator::Or,
            true,
            value_count,
        ) || partial_distributivity_fails(
            tables,
            BinaryOperator::And,
            BinaryOperator::Or,
            false,
            value_count,
        ))
    {
        return Some("AND distributes over OR");
    }
    if constraints.cross.or_distributes_over_and
        && (partial_distributivity_fails(
            tables,
            BinaryOperator::Or,
            BinaryOperator::And,
            true,
            value_count,
        ) || partial_distributivity_fails(
            tables,
            BinaryOperator::Or,
            BinaryOperator::And,
            false,
            value_count,
        ))
    {
        return Some("OR distributes over AND");
    }
    if constraints.cross.absorption
        && (partial_absorption_fails(tables, BinaryOperator::And, BinaryOperator::Or, value_count)
            || partial_absorption_fails(
                tables,
                BinaryOperator::Or,
                BinaryOperator::And,
                value_count,
            ))
    {
        return Some("absorption");
    }
    if constraints.cross.de_morgan_and
        && partial_de_morgan_fails(tables, BinaryOperator::And, BinaryOperator::Or, value_count)
    {
        return Some("De Morgan AND");
    }
    if constraints.cross.de_morgan_or
        && partial_de_morgan_fails(tables, BinaryOperator::Or, BinaryOperator::And, value_count)
    {
        return Some("De Morgan OR");
    }

    first_designation_violation(&constraints.designation, tables, value_count, designated)
}

fn partial_associativity_fails(
    tables: &SearchTables,
    operator: BinaryOperator,
    value_count: usize,
) -> bool {
    for a in 0..value_count {
        for b in 0..value_count {
            for c in 0..value_count {
                let Some(a_op_b) = binary(tables, operator, a, b, value_count) else {
                    continue;
                };
                let Some(b_op_c) = binary(tables, operator, b, c, value_count) else {
                    continue;
                };
                if let (Some(left), Some(right)) = (
                    binary(tables, operator, a_op_b, c, value_count),
                    binary(tables, operator, a, b_op_c, value_count),
                ) {
                    if left != right {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn partial_distributivity_fails(
    tables: &SearchTables,
    outer: BinaryOperator,
    inner: BinaryOperator,
    left_orientation: bool,
    value_count: usize,
) -> bool {
    for a in 0..value_count {
        for b in 0..value_count {
            for c in 0..value_count {
                let values = if left_orientation {
                    let Some(inner_result) = binary(tables, inner, b, c, value_count) else {
                        continue;
                    };
                    let Some(left_result) = binary(tables, outer, a, inner_result, value_count)
                    else {
                        continue;
                    };
                    let (Some(first_branch), Some(second_branch)) = (
                        binary(tables, outer, a, b, value_count),
                        binary(tables, outer, a, c, value_count),
                    ) else {
                        continue;
                    };
                    binary(tables, inner, first_branch, second_branch, value_count)
                        .map(|right_result| (left_result, right_result))
                } else {
                    let Some(inner_result) = binary(tables, inner, a, b, value_count) else {
                        continue;
                    };
                    let Some(left_result) = binary(tables, outer, inner_result, c, value_count)
                    else {
                        continue;
                    };
                    let (Some(first_branch), Some(second_branch)) = (
                        binary(tables, outer, a, c, value_count),
                        binary(tables, outer, b, c, value_count),
                    ) else {
                        continue;
                    };
                    binary(tables, inner, first_branch, second_branch, value_count)
                        .map(|right_result| (left_result, right_result))
                };
                if values.is_some_and(|(left, right)| left != right) {
                    return true;
                }
            }
        }
    }
    false
}

fn partial_absorption_fails(
    tables: &SearchTables,
    outer: BinaryOperator,
    inner: BinaryOperator,
    value_count: usize,
) -> bool {
    for a in 0..value_count {
        for b in 0..value_count {
            let Some(inner_result) = binary(tables, inner, a, b, value_count) else {
                continue;
            };
            if binary(tables, outer, a, inner_result, value_count).is_some_and(|result| result != a)
            {
                return true;
            }
        }
    }
    false
}

fn partial_de_morgan_fails(
    tables: &SearchTables,
    combined_operator: BinaryOperator,
    right_operator: BinaryOperator,
    value_count: usize,
) -> bool {
    for a in 0..value_count {
        for b in 0..value_count {
            let Some(combined) = binary(tables, combined_operator, a, b, value_count) else {
                continue;
            };
            let (Some(left_result), Some(not_a), Some(not_b)) =
                (unary(tables, combined), unary(tables, a), unary(tables, b))
            else {
                continue;
            };
            if binary(tables, right_operator, not_a, not_b, value_count)
                .is_some_and(|right_result| left_result != right_result)
            {
                return true;
            }
        }
    }
    false
}

fn first_designation_violation(
    constraints: &DesignationConstraints,
    tables: &SearchTables,
    value_count: usize,
    designated_values: &[TruthValueId],
) -> Option<&'static str> {
    let mut designated = vec![false; value_count];
    for value in designated_values {
        designated[value.index()] = true;
    }
    for value in 0..value_count {
        let Some(negated) = unary(tables, value) else {
            continue;
        };
        if constraints.excluded_middle {
            if let Some(result) = binary(tables, BinaryOperator::Or, value, negated, value_count) {
                if !designated[result] {
                    return Some("excluded middle");
                }
            }
        }
        if constraints.non_contradiction {
            if let Some(contradiction) =
                binary(tables, BinaryOperator::And, value, negated, value_count)
            {
                if let Some(result) = unary(tables, contradiction) {
                    if !designated[result] {
                        return Some("non-contradiction");
                    }
                }
            }
        }
        if constraints.explosion
            && designated[value]
            && designated[negated]
            && designated.iter().any(|is_designated| !is_designated)
        {
            return Some("explosion");
        }
    }
    if constraints.modus_ponens {
        for antecedent in 0..value_count {
            for consequent in 0..value_count {
                if let Some(implication) = binary(
                    tables,
                    BinaryOperator::Implies,
                    antecedent,
                    consequent,
                    value_count,
                ) {
                    if designated[antecedent] && designated[implication] && !designated[consequent]
                    {
                        return Some("modus ponens");
                    }
                }
            }
        }
    }
    if constraints.contraposition {
        for antecedent in 0..value_count {
            for consequent in 0..value_count {
                let Some(implication) = binary(
                    tables,
                    BinaryOperator::Implies,
                    antecedent,
                    consequent,
                    value_count,
                ) else {
                    continue;
                };
                let (Some(not_consequent), Some(not_antecedent)) =
                    (unary(tables, consequent), unary(tables, antecedent))
                else {
                    continue;
                };
                if let Some(contrapositive) = binary(
                    tables,
                    BinaryOperator::Implies,
                    not_consequent,
                    not_antecedent,
                    value_count,
                ) {
                    if designated[implication] && !designated[contrapositive] {
                        return Some("contraposition");
                    }
                }
            }
        }
    }
    None
}

fn unary(tables: &SearchTables, input: usize) -> Option<usize> {
    tables.not[input].map(TruthValueId::index)
}

fn binary(
    tables: &SearchTables,
    operator: BinaryOperator,
    left: usize,
    right: usize,
    value_count: usize,
) -> Option<usize> {
    tables.table(operator.truth_table_operator())[binary_index(left, right, value_count)]
        .map(TruthValueId::index)
}

const fn all_operators() -> [TruthTableOperator; 5] {
    [
        TruthTableOperator::Not,
        TruthTableOperator::And,
        TruthTableOperator::Or,
        TruthTableOperator::Implies,
        TruthTableOperator::Iff,
    ]
}

const fn expected_table_len(operator: TruthTableOperator, value_count: usize) -> usize {
    match operator {
        TruthTableOperator::Not => value_count,
        TruthTableOperator::And
        | TruthTableOperator::Or
        | TruthTableOperator::Implies
        | TruthTableOperator::Iff => value_count * value_count,
    }
}

fn cell_index(
    operator: TruthTableOperator,
    row: TruthValueId,
    column: Option<TruthValueId>,
    value_count: usize,
) -> Result<usize, SynthesisError> {
    ensure_value(row, value_count)?;
    match (operator, column) {
        (TruthTableOperator::Not, None) => Ok(row.index()),
        (TruthTableOperator::Not, Some(_)) | (_, None) => {
            Err(SynthesisError::WrongCellArity { operator })
        }
        (_, Some(column)) => {
            ensure_value(column, value_count)?;
            Ok(binary_index(row.index(), column.index(), value_count))
        }
    }
}

const fn binary_index(left: usize, right: usize, value_count: usize) -> usize {
    left * value_count + right
}

fn ensure_value(value: TruthValueId, value_count: usize) -> Result<(), SynthesisError> {
    if value.index() < value_count {
        Ok(())
    } else {
        Err(SynthesisError::ValueOutOfRange { value, value_count })
    }
}

fn dense_value(index: usize) -> TruthValueId {
    TruthValueId(u8::try_from(index).expect("bounded synthesis value index fits in u8"))
}
