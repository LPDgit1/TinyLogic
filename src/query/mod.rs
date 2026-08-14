//! Library-level semantic queries shared by presentation clients.
//!
//! This module returns structured values only. Terminal text, GUI widgets, and
//! other presentation choices belong to callers. Boolean and generic finite
//! semantics have separate entry-point modules but share result, policy, and
//! error types.

use std::error::Error;
use std::fmt;
use std::ops::Range;

use crate::evaluator::{bitparallel::BitParallelError, EvaluationError};
use crate::logic::{AssignmentEnumerationError, AssignmentSpace};

pub mod boolean;
pub mod finite;
mod prepared;

pub use prepared::{
    prepare_equivalence, EquivalencePreparationError, FormulaSide, PreparedEquivalence,
    VariableLayout,
};

/// Default maximum number of valuations examined by one exhaustive query.
pub const DEFAULT_MAX_EXHAUSTIVE_ROWS: usize = 1 << 20;

/// Default maximum number of rows evaluated by one truth-table page request.
pub const DEFAULT_MAX_TABLE_PAGE_ROWS: usize = 1 << 20;

/// Default number of truth-table rows offered to a presentation client.
///
/// This is not a semantic computation limit. Callers can request another
/// bounded range while retaining the independent compute safety budget.
pub const DEFAULT_MAX_DISPLAY_ROWS: usize = 1_000;

/// Independent exhaustive-query, table-page, and presentation limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryPolicy {
    /// Maximum complete assignment space accepted by validity/equivalence.
    pub max_exhaustive_rows: usize,
    /// Maximum number of rows evaluated by one truth-table cursor/page.
    pub max_table_page_rows: usize,
    /// Default number of truth-table rows returned by a new cursor.
    pub default_display_rows: usize,
}

impl QueryPolicy {
    /// TinyLogic's conservative default query policy.
    pub const DEFAULT: Self = Self {
        max_exhaustive_rows: DEFAULT_MAX_EXHAUSTIVE_ROWS,
        max_table_page_rows: DEFAULT_MAX_TABLE_PAGE_ROWS,
        default_display_rows: DEFAULT_MAX_DISPLAY_ROWS,
    };

    /// Creates a policy with independent exhaustive, page, and display limits.
    #[must_use]
    pub const fn new(
        max_exhaustive_rows: usize,
        max_table_page_rows: usize,
        default_display_rows: usize,
    ) -> Self {
        Self {
            max_exhaustive_rows,
            max_table_page_rows,
            default_display_rows,
        }
    }
}

impl Default for QueryPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The structured outcome of a validity query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidityResult<V> {
    /// Every valuation produced a designated result.
    Valid,
    /// The first deterministic valuation with a non-designated result.
    Invalid { assignment: Vec<V>, result: V },
}

impl<V> ValidityResult<V> {
    /// Returns whether the formula was designated under every valuation.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        matches!(self, Self::Valid)
    }
}

/// The structured outcome of an exact raw-value equivalence query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EquivalenceResult<V> {
    /// Both formulas returned the same raw value under every valuation.
    Equivalent,
    /// The first deterministic valuation at which raw results differed.
    Different {
        assignment: Vec<V>,
        left: V,
        right: V,
    },
}

impl<V> EquivalenceResult<V> {
    /// Returns whether both formulas had equal raw values everywhere.
    #[must_use]
    pub const fn is_equivalent(&self) -> bool {
        matches!(self, Self::Equivalent)
    }
}

/// One borrowed row produced by a reusable truth-table cursor.
///
/// The assignment borrows the cursor's internal buffer and remains valid only
/// until the next mutable cursor operation. Callers that need to retain a row
/// can copy just that assignment rather than materializing the complete table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TruthTableRow<'a, V> {
    /// Stable zero-based row number in the complete assignment space.
    pub row_index: usize,
    /// Values in deterministic variable-ID order.
    pub assignment: &'a [V],
    /// Raw semantic result for this row.
    pub result: V,
}

/// The role of a query-owned reusable buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryBufferKind {
    /// Semantic values in variable-slot order.
    Assignment,
    /// Compact base-k digits used while decoding Boolean assignments.
    AssignmentDigits,
    /// Evaluator registers reused across assignment rows.
    RegisterScratch,
    /// Bit-parallel values in variable-slot order.
    VariableWords,
}

impl fmt::Display for QueryBufferKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Assignment => "assignment",
            Self::AssignmentDigits => "assignment-digit",
            Self::RegisterScratch => "register-scratch",
            Self::VariableWords => "variable-word",
        })
    }
}

/// A structured query-planning or execution failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryError {
    /// The finite assignment space could not be represented or materialized.
    AssignmentSpace(AssignmentEnumerationError),
    /// The complete exhaustive space exceeds the configured compute budget.
    ComputeBudgetExceeded {
        required_rows: usize,
        max_exhaustive_rows: usize,
    },
    /// A bounded truth-table request contains too many rows.
    TablePageBudgetExceeded {
        requested_rows: usize,
        max_table_page_rows: usize,
    },
    /// A requested truth-table page is not a valid half-open row range.
    RowRangeOutOfBounds {
        start: usize,
        end: usize,
        total_rows: usize,
    },
    /// A query-owned buffer cannot reserve its requested number of elements.
    BufferAllocation {
        buffer: QueryBufferKind,
        requested: usize,
    },
    /// The programs have incompatible assignment-vector widths.
    ///
    /// Equal widths establish slot compatibility only. They cannot prove that
    /// both programs use the same variable-name-to-slot mapping; ensuring that
    /// mapping is an equivalence caller precondition.
    VariableCountMismatch { left: usize, right: usize },
    /// Boolean scalar execution rejected an internally generated evaluation.
    BooleanEvaluation(EvaluationError),
    /// Boolean bit-parallel execution rejected an internally generated block.
    BitParallelEvaluation(BitParallelError),
}

impl fmt::Display for QueryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentSpace(error) => write!(formatter, "could not plan assignments: {error}"),
            Self::ComputeBudgetExceeded {
                required_rows,
                max_exhaustive_rows,
            } => write!(
                formatter,
                "exhaustive query requires {required_rows} rows, exceeding the exhaustive budget of {max_exhaustive_rows}"
            ),
            Self::TablePageBudgetExceeded {
                requested_rows,
                max_table_page_rows,
            } => write!(
                formatter,
                "truth-table page requests {requested_rows} rows, exceeding the page budget of {max_table_page_rows}"
            ),
            Self::RowRangeOutOfBounds {
                start,
                end,
                total_rows,
            } => write!(
                formatter,
                "truth-table row range {start}..{end} is outside 0..{total_rows}"
            ),
            Self::BufferAllocation { buffer, requested } => write!(
                formatter,
                "could not allocate the {buffer} query buffer with {requested} elements"
            ),
            Self::VariableCountMismatch { left, right } => write!(
                formatter,
                "equivalence programs use incompatible assignment widths ({left} and {right}); align their variable slots before querying"
            ),
            Self::BooleanEvaluation(error) => {
                write!(formatter, "Boolean query evaluation failed: {error}")
            }
            Self::BitParallelEvaluation(error) => {
                write!(formatter, "bit-parallel Boolean query evaluation failed: {error}")
            }
        }
    }
}

impl Error for QueryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::AssignmentSpace(error) => Some(error),
            Self::BooleanEvaluation(error) => Some(error),
            Self::BitParallelEvaluation(error) => Some(error),
            Self::ComputeBudgetExceeded { .. }
            | Self::TablePageBudgetExceeded { .. }
            | Self::RowRangeOutOfBounds { .. }
            | Self::BufferAllocation { .. }
            | Self::VariableCountMismatch { .. } => None,
        }
    }
}

impl From<AssignmentEnumerationError> for QueryError {
    fn from(error: AssignmentEnumerationError) -> Self {
        Self::AssignmentSpace(error)
    }
}

impl From<EvaluationError> for QueryError {
    fn from(error: EvaluationError) -> Self {
        Self::BooleanEvaluation(error)
    }
}

impl From<BitParallelError> for QueryError {
    fn from(error: BitParallelError) -> Self {
        Self::BitParallelEvaluation(error)
    }
}

pub(crate) fn plan_exhaustive_space(
    value_count: usize,
    variable_count: usize,
    policy: QueryPolicy,
) -> Result<AssignmentSpace, QueryError> {
    let space = AssignmentSpace::new(value_count, variable_count)?;
    if space.row_count() > policy.max_exhaustive_rows {
        return Err(QueryError::ComputeBudgetExceeded {
            required_rows: space.row_count(),
            max_exhaustive_rows: policy.max_exhaustive_rows,
        });
    }
    Ok(space)
}

pub(crate) fn plan_table_space(
    value_count: usize,
    variable_count: usize,
) -> Result<AssignmentSpace, QueryError> {
    AssignmentSpace::new(value_count, variable_count).map_err(QueryError::from)
}

pub(crate) fn default_display_range(
    space: AssignmentSpace,
    policy: QueryPolicy,
) -> Result<Range<usize>, QueryError> {
    let range = 0..space.row_count().min(policy.default_display_rows);
    validate_table_range(range, space.row_count(), policy)
}

pub(crate) fn validate_table_range(
    range: Range<usize>,
    total_rows: usize,
    policy: QueryPolicy,
) -> Result<Range<usize>, QueryError> {
    if range.start > range.end || range.end > total_rows {
        return Err(QueryError::RowRangeOutOfBounds {
            start: range.start,
            end: range.end,
            total_rows,
        });
    }
    let requested_rows = range.end - range.start;
    if requested_rows > policy.max_table_page_rows {
        return Err(QueryError::TablePageBudgetExceeded {
            requested_rows,
            max_table_page_rows: policy.max_table_page_rows,
        });
    }
    Ok(range)
}

pub(crate) fn validate_equivalence_widths(left: usize, right: usize) -> Result<usize, QueryError> {
    if left == right {
        Ok(left)
    } else {
        Err(QueryError::VariableCountMismatch { left, right })
    }
}

pub(crate) fn try_filled_buffer<T: Clone>(
    buffer: QueryBufferKind,
    requested: usize,
    value: T,
) -> Result<Vec<T>, QueryError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(requested)
        .map_err(|_| QueryError::BufferAllocation { buffer, requested })?;
    values.resize(requested, value);
    Ok(values)
}
