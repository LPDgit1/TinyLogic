//! Bounded contiguous fuzzy batch evaluation.

use std::error::Error;
use std::fmt;

use crate::evaluator::fuzzy::{
    evaluate_validated_assignment_with_scratch, validate_scratch, FuzzyEvaluationError,
};
use crate::fuzzy::{validate_fuzzy_value, FuzzyFamily};
use crate::ir::CompiledFormula;

/// Maximum assignments accepted by one batch call.
pub const MAX_FUZZY_BATCH_ASSIGNMENTS: usize = 201 * 201;

/// Maximum scalar inputs accepted by one batch call.
pub const MAX_FUZZY_BATCH_VALUES: usize = 1_000_000;

/// A malformed or over-budget fuzzy batch.
#[derive(Clone, Debug, PartialEq)]
pub enum FuzzyBatchError {
    /// Flattened assignment data is not an exact sequence of complete rows.
    AssignmentDataLength {
        actual: usize,
        variable_count: usize,
    },
    /// One output slot is required per assignment row.
    OutputLength { expected: usize, actual: usize },
    /// The explicit assignment-count safety bound was exceeded.
    TooManyAssignments { actual: usize, maximum: usize },
    /// The total flattened input-value safety bound was exceeded.
    TooManyValues { actual: usize, maximum: usize },
    /// A scratch register file could not be allocated.
    ScratchAllocation { requested: usize },
    /// Assignment-value or scratch validation failed.
    Evaluation(FuzzyEvaluationError),
}

impl fmt::Display for FuzzyBatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentDataLength {
                actual,
                variable_count,
            } => write!(
                formatter,
                "flattened fuzzy batch contains {actual} values, which is not a whole number of {variable_count}-value assignments"
            ),
            Self::OutputLength { expected, actual } => write!(
                formatter,
                "fuzzy batch output has {actual} slots; exactly {expected} are required"
            ),
            Self::TooManyAssignments { actual, maximum } => write!(
                formatter,
                "fuzzy batch contains {actual} assignments; the limit is {maximum}"
            ),
            Self::TooManyValues { actual, maximum } => write!(
                formatter,
                "fuzzy batch contains {actual} scalar inputs; the limit is {maximum}"
            ),
            Self::ScratchAllocation { requested } => write!(
                formatter,
                "could not allocate {requested} fuzzy evaluator scratch registers"
            ),
            Self::Evaluation(error) => write!(formatter, "fuzzy batch evaluation failed: {error}"),
        }
    }
}

impl Error for FuzzyBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Evaluation(error) => Some(error),
            Self::AssignmentDataLength { .. }
            | Self::OutputLength { .. }
            | Self::TooManyAssignments { .. }
            | Self::TooManyValues { .. }
            | Self::ScratchAllocation { .. } => None,
        }
    }
}

impl From<FuzzyEvaluationError> for FuzzyBatchError {
    fn from(error: FuzzyEvaluationError) -> Self {
        Self::Evaluation(error)
    }
}

/// Evaluates a row-major flattened assignment batch into contiguous output.
///
/// For a program with `n > 0` variables, each consecutive `n` input values are
/// one assignment. For a constant program (`n == 0`), the empty input is
/// evaluated once per output slot. One register file is allocated and reused.
pub fn evaluate_batch(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignments: &[f64],
    output: &mut [f64],
) -> Result<(), FuzzyBatchError> {
    validate_batch_request(program.variable_count(), assignments, output.len())?;

    let mut scratch = Vec::new();
    scratch
        .try_reserve_exact(program.register_count())
        .map_err(|_| FuzzyBatchError::ScratchAllocation {
            requested: program.register_count(),
        })?;
    scratch.resize(program.register_count(), 0.0);
    evaluate_validated_batch(program, family, assignments, output, &mut scratch);
    Ok(())
}

/// Evaluates a bounded contiguous batch with caller-owned register scratch.
///
/// All shape, budget, value, and scratch checks occur before any output is
/// modified. The evaluation loop allocates nothing and reuses `scratch` for
/// every row.
pub fn evaluate_batch_with_scratch(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignments: &[f64],
    output: &mut [f64],
    scratch: &mut [f64],
) -> Result<(), FuzzyBatchError> {
    let variable_count = program.variable_count();
    validate_batch_request(variable_count, assignments, output.len())?;
    validate_scratch(scratch, program.register_count())?;

    evaluate_validated_batch(program, family, assignments, output, scratch);
    Ok(())
}

fn evaluate_validated_batch(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignments: &[f64],
    output: &mut [f64],
    scratch: &mut [f64],
) {
    let variable_count = program.variable_count();
    if variable_count == 0 {
        for result in output {
            *result = evaluate_validated_assignment_with_scratch(program, family, &[], scratch);
        }
    } else {
        for (assignment, result) in assignments
            .chunks_exact(variable_count)
            .zip(output.iter_mut())
        {
            *result =
                evaluate_validated_assignment_with_scratch(program, family, assignment, scratch);
        }
    }
}

fn validate_batch_request(
    variable_count: usize,
    assignments: &[f64],
    output_len: usize,
) -> Result<(), FuzzyBatchError> {
    let assignment_count = validate_batch_shape(variable_count, assignments, output_len)?;
    validate_batch_budget(assignment_count, assignments.len())?;
    for (index, value) in assignments.iter().copied().enumerate() {
        validate_fuzzy_value(index, value).map_err(FuzzyEvaluationError::AssignmentValue)?;
    }
    Ok(())
}

fn validate_batch_shape(
    variable_count: usize,
    assignments: &[f64],
    output_len: usize,
) -> Result<usize, FuzzyBatchError> {
    if variable_count == 0 {
        if !assignments.is_empty() {
            return Err(FuzzyBatchError::AssignmentDataLength {
                actual: assignments.len(),
                variable_count,
            });
        }
        return Ok(output_len);
    }
    if assignments.len() % variable_count != 0 {
        return Err(FuzzyBatchError::AssignmentDataLength {
            actual: assignments.len(),
            variable_count,
        });
    }
    let assignment_count = assignments.len() / variable_count;
    if output_len != assignment_count {
        return Err(FuzzyBatchError::OutputLength {
            expected: assignment_count,
            actual: output_len,
        });
    }
    Ok(assignment_count)
}

fn validate_batch_budget(
    assignment_count: usize,
    value_count: usize,
) -> Result<(), FuzzyBatchError> {
    if assignment_count > MAX_FUZZY_BATCH_ASSIGNMENTS {
        Err(FuzzyBatchError::TooManyAssignments {
            actual: assignment_count,
            maximum: MAX_FUZZY_BATCH_ASSIGNMENTS,
        })
    } else if value_count > MAX_FUZZY_BATCH_VALUES {
        Err(FuzzyBatchError::TooManyValues {
            actual: value_count,
            maximum: MAX_FUZZY_BATCH_VALUES,
        })
    } else {
        Ok(())
    }
}
