//! Deterministic, bounded search for validity-separating formulas.

use std::error::Error;
use std::fmt;

use crate::ast::{Expr, TruthConstant};
use crate::compiler::{compile, CompileError};
use crate::logic::{AssignmentEnumerationError, AssignmentSpace, FiniteLogic, TruthValueId};
use crate::query::{finite, QueryError, QueryPolicy, ValidityResult};
use crate::symbols::SymbolId;

use super::formula::render_formula;
use super::resource::{WorkAccount, WorkBudgetExhaustion, WorkResource};

/// Deliberately small Phase 4 search-domain limit.
pub const MAX_SEPARATOR_VARIABLES: usize = 4;
/// Deliberately small Phase 4 syntactic-size limit.
pub const MAX_SEPARATOR_FORMULA_SIZE: usize = 15;
/// Hard protection against accidental combinatorial searches.
pub const MAX_SEPARATOR_CANDIDATES: usize = 1_000_000;
/// Hard protection for the aggregate (not merely per-query) semantic work.
pub const MAX_SEPARATOR_SEMANTIC_ROWS: usize = 1_000_000_000;
/// Default aggregate semantic-row budget for an interactive search.
pub const DEFAULT_SEPARATOR_SEMANTIC_ROWS: usize = 2_000_000;

/// Explicit bounds for one separator search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeparatorSearchOptions {
    pub variable_count: usize,
    pub max_formula_size: usize,
    pub candidate_budget: usize,
    /// Conservative aggregate charge: both complete valuation spaces are
    /// charged for every candidate, even when validity exits early.
    pub max_semantic_rows: usize,
    pub query_policy: QueryPolicy,
}

impl Default for SeparatorSearchOptions {
    fn default() -> Self {
        Self {
            variable_count: 2,
            max_formula_size: 7,
            candidate_budget: 20_000,
            max_semantic_rows: DEFAULT_SEPARATOR_SEMANTIC_ROWS,
            query_policy: QueryPolicy::DEFAULT,
        }
    }
}

/// One selected logic's validity status for a separator candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeparatorLogicStatus {
    pub logic_id: String,
    pub logic_name: String,
    pub validity: ValidityResult<TruthValueId>,
}

/// A minimum-size candidate (within the requested enumeration) whose validity differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeparatorFound {
    /// Backend-neutral syntax tree.
    pub expression: Expr,
    /// Stable, fully parenthesized ASCII rendering.
    pub formula: String,
    /// `leaf = 1`, `not = 1 + child`, `binary = 1 + left + right`.
    pub size: usize,
    pub logic_a: SeparatorLogicStatus,
    pub logic_b: SeparatorLogicStatus,
}

/// Bounded search outcome. Neither negative variant claims mathematical non-existence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeparatorSearchResult {
    Found {
        separator: Box<SeparatorFound>,
        candidates_checked: usize,
        budget: usize,
        semantic_rows_charged: usize,
        semantic_row_budget: usize,
    },
    NoSeparatorWithinBounds {
        candidates_checked: usize,
        max_size: usize,
        budget: usize,
        semantic_rows_charged: usize,
        semantic_row_budget: usize,
    },
    CandidateBudgetExhausted {
        candidates_checked: usize,
        largest_complete_size: usize,
        budget: usize,
        semantic_rows_charged: usize,
        semantic_row_budget: usize,
    },
    SemanticWorkBudgetExhausted {
        candidates_checked: usize,
        largest_complete_size: usize,
        semantic_rows_charged: usize,
        next_candidate_rows: usize,
        semantic_row_budget: usize,
    },
}

/// Invalid bounds or a checked planning/execution failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeparatorSearchError {
    TooManyVariables {
        requested: usize,
        maximum: usize,
    },
    FormulaSizeTooLarge {
        requested: usize,
        maximum: usize,
    },
    CandidateBudgetTooLarge {
        requested: usize,
        maximum: usize,
    },
    SemanticRowBudgetTooLarge {
        requested: usize,
        maximum: usize,
    },
    WorkEstimateOverflow,
    AssignmentSpace {
        logic_id: String,
        source: AssignmentEnumerationError,
    },
    ExhaustiveBudgetExceeded {
        logic_id: String,
        required_rows: usize,
        max_exhaustive_rows: usize,
    },
    Compile(CompileError),
    Query(QueryError),
}

impl fmt::Display for SeparatorSearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyVariables { requested, maximum } => write!(
                formatter,
                "separator search requested {requested} variables; the Phase 4 limit is {maximum}"
            ),
            Self::FormulaSizeTooLarge { requested, maximum } => write!(
                formatter,
                "separator search requested formula size {requested}; the Phase 4 limit is {maximum}"
            ),
            Self::CandidateBudgetTooLarge { requested, maximum } => write!(
                formatter,
                "separator search requested {requested} candidates; the Phase 4 limit is {maximum}"
            ),
            Self::SemanticRowBudgetTooLarge { requested, maximum } => write!(
                formatter,
                "separator search requested a total semantic budget of {requested} rows; the Phase 5 limit is {maximum}"
            ),
            Self::WorkEstimateOverflow => write!(
                formatter,
                "separator semantic-work estimate exceeds the platform row range"
            ),
            Self::AssignmentSpace { logic_id, source } => {
                write!(formatter, "could not plan assignments for logic '{logic_id}': {source}")
            }
            Self::ExhaustiveBudgetExceeded {
                logic_id,
                required_rows,
                max_exhaustive_rows,
            } => write!(
                formatter,
                "logic '{logic_id}' requires {required_rows} rows per candidate, exceeding the exhaustive budget of {max_exhaustive_rows}"
            ),
            Self::Compile(error) => write!(formatter, "could not compile generated formula: {error}"),
            Self::Query(error) => write!(formatter, "separator query failed: {error}"),
        }
    }
}

impl Error for SeparatorSearchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::AssignmentSpace { source, .. } => Some(source),
            Self::Compile(error) => Some(error),
            Self::Query(error) => Some(error),
            Self::TooManyVariables { .. }
            | Self::FormulaSizeTooLarge { .. }
            | Self::CandidateBudgetTooLarge { .. }
            | Self::SemanticRowBudgetTooLarge { .. }
            | Self::WorkEstimateOverflow
            | Self::ExhaustiveBudgetExceeded { .. } => None,
        }
    }
}

/// Searches by increasing exact syntactic size and deterministic operand order.
///
/// Leaf order is variables by ID, then `false`, then `true`. At larger sizes,
/// `Not` candidates precede binary candidates; binary operator order is AND,
/// OR, IMPLIES, IFF, followed by increasing left-child size and existing
/// operand order. The grammar is injective by size/operator/ordered operands,
/// so it produces each exact syntax tree once without semantic quotienting.
pub fn find_validity_separator(
    logic_a: &FiniteLogic,
    logic_b: &FiniteLogic,
    options: SeparatorSearchOptions,
) -> Result<SeparatorSearchResult, SeparatorSearchError> {
    validate_options(options)?;
    let rows_a = preflight_logic(logic_a, options)?;
    let rows_b = preflight_logic(logic_b, options)?;
    let rows_per_candidate = rows_a
        .checked_add(rows_b)
        .ok_or(SeparatorSearchError::WorkEstimateOverflow)?;
    let mut semantic_work = WorkAccount::new(
        WorkResource::SemanticValuationRows,
        options.max_semantic_rows,
    );

    if options.max_formula_size == 0 {
        return Ok(SeparatorSearchResult::NoSeparatorWithinBounds {
            candidates_checked: 0,
            max_size: 0,
            budget: options.candidate_budget,
            semantic_rows_charged: 0,
            semantic_row_budget: options.max_semantic_rows,
        });
    }

    let mut by_size = vec![Vec::<Expr>::new(); options.max_formula_size + 1];
    let mut checked = 0usize;

    for size in 1..=options.max_formula_size {
        // The extra sentinel lets the loop distinguish "the final candidate
        // exactly consumed the budget" from "another candidate exists".
        // Generation therefore never materializes a size layer larger than
        // the remaining evaluation budget plus one.
        let generation_limit = options
            .candidate_budget
            .saturating_sub(checked)
            .saturating_add(1);
        let candidates =
            candidates_of_size(size, options.variable_count, &by_size, generation_limit);
        for candidate in candidates {
            if checked == options.candidate_budget {
                return Ok(SeparatorSearchResult::CandidateBudgetExhausted {
                    candidates_checked: checked,
                    largest_complete_size: size - 1,
                    budget: options.candidate_budget,
                    semantic_rows_charged: semantic_work.consumed(),
                    semantic_row_budget: semantic_work.limit(),
                });
            }

            if let Err(WorkBudgetExhaustion { requested, .. }) =
                semantic_work.try_charge(rows_per_candidate)
            {
                return Ok(SeparatorSearchResult::SemanticWorkBudgetExhausted {
                    candidates_checked: checked,
                    largest_complete_size: size - 1,
                    semantic_rows_charged: semantic_work.consumed(),
                    next_candidate_rows: requested,
                    semantic_row_budget: semantic_work.limit(),
                });
            }

            let program = compile(&candidate, options.variable_count)
                .map_err(SeparatorSearchError::Compile)?;
            let validity_a = finite::valid(&program, logic_a, options.query_policy)
                .map_err(SeparatorSearchError::Query)?;
            let validity_b = finite::valid(&program, logic_b, options.query_policy)
                .map_err(SeparatorSearchError::Query)?;
            checked += 1;

            if validity_a.is_valid() != validity_b.is_valid() {
                return Ok(SeparatorSearchResult::Found {
                    separator: Box::new(SeparatorFound {
                        formula: render_formula(&candidate),
                        expression: candidate,
                        size,
                        logic_a: logic_status(logic_a, validity_a),
                        logic_b: logic_status(logic_b, validity_b),
                    }),
                    candidates_checked: checked,
                    budget: options.candidate_budget,
                    semantic_rows_charged: semantic_work.consumed(),
                    semantic_row_budget: semantic_work.limit(),
                });
            }

            by_size[size].push(candidate);
        }
    }

    Ok(SeparatorSearchResult::NoSeparatorWithinBounds {
        candidates_checked: checked,
        max_size: options.max_formula_size,
        budget: options.candidate_budget,
        semantic_rows_charged: semantic_work.consumed(),
        semantic_row_budget: semantic_work.limit(),
    })
}

fn validate_options(options: SeparatorSearchOptions) -> Result<(), SeparatorSearchError> {
    if options.variable_count > MAX_SEPARATOR_VARIABLES {
        return Err(SeparatorSearchError::TooManyVariables {
            requested: options.variable_count,
            maximum: MAX_SEPARATOR_VARIABLES,
        });
    }
    if options.max_formula_size > MAX_SEPARATOR_FORMULA_SIZE {
        return Err(SeparatorSearchError::FormulaSizeTooLarge {
            requested: options.max_formula_size,
            maximum: MAX_SEPARATOR_FORMULA_SIZE,
        });
    }
    if options.candidate_budget > MAX_SEPARATOR_CANDIDATES {
        return Err(SeparatorSearchError::CandidateBudgetTooLarge {
            requested: options.candidate_budget,
            maximum: MAX_SEPARATOR_CANDIDATES,
        });
    }
    if options.max_semantic_rows > MAX_SEPARATOR_SEMANTIC_ROWS {
        return Err(SeparatorSearchError::SemanticRowBudgetTooLarge {
            requested: options.max_semantic_rows,
            maximum: MAX_SEPARATOR_SEMANTIC_ROWS,
        });
    }
    Ok(())
}

fn preflight_logic(
    logic: &FiniteLogic,
    options: SeparatorSearchOptions,
) -> Result<usize, SeparatorSearchError> {
    let space =
        AssignmentSpace::new(logic.value_count(), options.variable_count).map_err(|source| {
            SeparatorSearchError::AssignmentSpace {
                logic_id: logic.id().to_owned(),
                source,
            }
        })?;
    if space.row_count() > options.query_policy.max_exhaustive_rows {
        return Err(SeparatorSearchError::ExhaustiveBudgetExceeded {
            logic_id: logic.id().to_owned(),
            required_rows: space.row_count(),
            max_exhaustive_rows: options.query_policy.max_exhaustive_rows,
        });
    }
    Ok(space.row_count())
}

fn candidates_of_size(
    size: usize,
    variable_count: usize,
    by_size: &[Vec<Expr>],
    limit: usize,
) -> Vec<Expr> {
    if size == 1 {
        let mut leaves = (0..variable_count)
            .map(|index| {
                Expr::Var(SymbolId(
                    u32::try_from(index).expect("the bounded variable index fits in u32"),
                ))
            })
            .collect::<Vec<_>>();
        leaves.push(Expr::Const(TruthConstant::False));
        leaves.push(Expr::Const(TruthConstant::True));
        leaves.truncate(limit);
        return leaves;
    }

    let mut candidates = by_size[size - 1]
        .iter()
        .take(limit)
        .cloned()
        .map(|child| Expr::Not(Box::new(child)))
        .collect::<Vec<_>>();

    if size < 3 || candidates.len() == limit {
        return candidates;
    }

    for constructor in [
        Expr::And as fn(Box<Expr>, Box<Expr>) -> Expr,
        Expr::Or,
        Expr::Implies,
        Expr::Iff,
    ] {
        for left_size in 1..=(size - 2) {
            let right_size = size - 1 - left_size;
            for left in &by_size[left_size] {
                for right in &by_size[right_size] {
                    candidates.push(constructor(Box::new(left.clone()), Box::new(right.clone())));
                    if candidates.len() == limit {
                        return candidates;
                    }
                }
            }
        }
    }
    candidates
}

fn logic_status(
    logic: &FiniteLogic,
    validity: ValidityResult<TruthValueId>,
) -> SeparatorLogicStatus {
    SeparatorLogicStatus {
        logic_id: logic.id().to_owned(),
        logic_name: logic.name().to_owned(),
        validity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_size_generation_never_exceeds_its_memory_limit() {
        let mut by_size = vec![Vec::<Expr>::new(); 5];
        for size in 1..=3 {
            by_size[size] = candidates_of_size(size, 1, &by_size, usize::MAX);
        }

        let capped = candidates_of_size(4, 1, &by_size, 7);
        assert_eq!(capped.len(), 7);
        assert_eq!(candidates_of_size(4, 1, &by_size, 0), Vec::new());
    }
}
