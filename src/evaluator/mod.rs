//! Semantic evaluation backends.
//!
//! [`mod@reference`] is deliberately recursive and simple. [`scalar`] executes
//! one classical Boolean assignment, while [`bitparallel`] executes Boolean
//! valuation blocks. [`finite`] and [`finite_reference`] provide the
//! corresponding generic finite paths. [`fuzzy`] and [`fuzzy_reference`]
//! interpret the same structural program over checked unit-interval values.

use std::error::Error;
use std::fmt;

use crate::symbols::SymbolId;

pub mod bitparallel;
pub mod finite;
pub mod finite_reference;
pub mod fuzzy;
pub mod fuzzy_reference;
pub mod reference;
pub mod scalar;
pub mod trace;

pub use trace::{
    DenseTraceMatrixCoordinate, EvaluationTrace, EvaluationTraceStep, TraceInput, TraceOperation,
};

/// A malformed assignment or insufficient caller-provided scratch space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvaluationError {
    /// The assignment must contain exactly one value for every symbol slot.
    AssignmentLength { expected: usize, actual: usize },
    /// A caller-constructed AST refers to a variable outside the declared
    /// assignment domain.
    VariableOutOfRange {
        variable: SymbolId,
        variable_count: usize,
    },
    /// A caller-constructed AST is too deep for the recursive reference
    /// evaluator to process safely.
    ExpressionTooDeep { maximum_depth: usize },
    /// The compiled evaluator needs at least one scratch slot per register.
    ScratchLength { required: usize, actual: usize },
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentLength { expected, actual } => write!(
                formatter,
                "assignment has {actual} values, but this formula requires exactly {expected}"
            ),
            Self::VariableOutOfRange {
                variable,
                variable_count,
            } => write!(
                formatter,
                "variable id {} is outside the declared range 0..{}",
                variable.0, variable_count
            ),
            Self::ExpressionTooDeep { maximum_depth } => write!(
                formatter,
                "expression exceeds the maximum supported depth of {maximum_depth}"
            ),
            Self::ScratchLength { required, actual } => write!(
                formatter,
                "scratch space has {actual} slots, but evaluation requires at least {required}"
            ),
        }
    }
}

impl Error for EvaluationError {}

pub(crate) fn validate_assignment_length(
    assignment: &[bool],
    expected: usize,
) -> Result<(), EvaluationError> {
    if assignment.len() == expected {
        Ok(())
    } else {
        Err(EvaluationError::AssignmentLength {
            expected,
            actual: assignment.len(),
        })
    }
}
