//! Scalar execution of compiled programs under continuous fuzzy semantics.

use std::error::Error;
use std::fmt;

use crate::fuzzy::{validate_fuzzy_value, FuzzyFamily, FuzzyValueError};
use crate::ir::{CompiledFormula, Instruction};
use crate::symbols::SymbolId;

use super::{trace, EvaluationTrace, EvaluationTraceStep};

macro_rules! execute_instruction {
    ($instruction:expr, $family:expr, $assignment:expr, $scratch:expr) => {
        match $instruction {
            Instruction::Const { dst, value } => {
                $scratch[dst.index()] = $family.constant(value);
            }
            Instruction::Var { dst, variable } => {
                $scratch[dst.index()] = $assignment[variable.index()];
            }
            Instruction::Not { dst, input } => {
                $scratch[dst.index()] = $family.apply_not($scratch[input.index()]);
            }
            Instruction::And { dst, left, right } => {
                $scratch[dst.index()] =
                    $family.apply_and($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Or { dst, left, right } => {
                $scratch[dst.index()] =
                    $family.apply_or($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Implies { dst, left, right } => {
                $scratch[dst.index()] =
                    $family.apply_implies($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Iff { dst, left, right } => {
                $scratch[dst.index()] =
                    $family.apply_iff($scratch[left.index()], $scratch[right.index()]);
            }
        }
    };
}

/// A malformed fuzzy assignment, AST, or scratch register file.
#[derive(Clone, Debug, PartialEq)]
pub enum FuzzyEvaluationError {
    /// The assignment must contain exactly one value for every symbol slot.
    AssignmentLength { expected: usize, actual: usize },
    /// One externally supplied fuzzy degree is invalid.
    AssignmentValue(FuzzyValueError),
    /// A caller-constructed AST refers to a variable outside its assignment.
    VariableOutOfRange {
        variable: SymbolId,
        variable_count: usize,
    },
    /// A caller-constructed AST exceeds the recursive oracle's safe depth.
    ExpressionTooDeep { maximum_depth: usize },
    /// The compiled evaluator needs at least one scratch slot per register.
    ScratchLength { required: usize, actual: usize },
}

impl fmt::Display for FuzzyEvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentLength { expected, actual } => write!(
                formatter,
                "assignment has {actual} values, but this formula requires exactly {expected}"
            ),
            Self::AssignmentValue(error) => write!(formatter, "invalid assignment: {error}"),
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
                "scratch space has {actual} slots, but fuzzy evaluation requires at least {required}"
            ),
        }
    }
}

impl Error for FuzzyEvaluationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::AssignmentValue(error) => Some(error),
            Self::AssignmentLength { .. }
            | Self::VariableOutOfRange { .. }
            | Self::ExpressionTooDeep { .. }
            | Self::ScratchLength { .. } => None,
        }
    }
}

impl From<FuzzyValueError> for FuzzyEvaluationError {
    fn from(error: FuzzyValueError) -> Self {
        Self::AssignmentValue(error)
    }
}

/// Evaluates one fuzzy assignment, allocating a register file for this call.
///
/// Use [`evaluate_with_scratch`] for repeated evaluation.
pub fn evaluate(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignment: &[f64],
) -> Result<f64, FuzzyEvaluationError> {
    let mut scratch = vec![0.0; program.register_count()];
    evaluate_with_scratch(program, family, assignment, &mut scratch)
}

/// Evaluates with caller-owned contiguous `f64` register storage.
///
/// Assignment length, every externally supplied degree, and scratch length are
/// checked before execution. The instruction loop performs no allocation.
pub fn evaluate_with_scratch(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignment: &[f64],
    scratch: &mut [f64],
) -> Result<f64, FuzzyEvaluationError> {
    validate_assignment(assignment, program.variable_count())?;
    validate_scratch(scratch, program.register_count())?;
    Ok(evaluate_validated_assignment_with_scratch(
        program, family, assignment, scratch,
    ))
}

/// Evaluates one assignment already validated by a crate-owned batch or grid.
pub(crate) fn evaluate_validated_assignment_with_scratch(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignment: &[f64],
    scratch: &mut [f64],
) -> f64 {
    debug_assert_eq!(assignment.len(), program.variable_count());
    debug_assert!(scratch.len() >= program.register_count());

    for instruction in program.instructions() {
        execute_instruction!(*instruction, family, assignment, scratch);
    }
    scratch[program.result().index()]
}

/// Evaluates one checked assignment and records every primitive instruction.
///
/// Fuzzy families are equation-defined rather than matrix-defined, so every
/// trace step deliberately has `matrix_coordinate == None`.
pub fn evaluate_with_trace(
    program: &CompiledFormula,
    family: FuzzyFamily,
    assignment: &[f64],
) -> Result<EvaluationTrace<f64>, FuzzyEvaluationError> {
    validate_assignment(assignment, program.variable_count())?;
    let mut scratch = vec![0.0; program.register_count()];
    let mut steps = Vec::with_capacity(program.instructions().len());

    for (instruction_index, instruction) in program.instructions().iter().copied().enumerate() {
        let inputs = trace::inputs(instruction, &scratch);
        execute_instruction!(instruction, family, assignment, scratch);
        steps.push(EvaluationTraceStep {
            instruction_index,
            operation: trace::operation(instruction),
            destination: instruction.destination(),
            inputs,
            result: scratch[instruction.destination().index()],
            matrix_coordinate: None,
        });
    }

    Ok(EvaluationTrace {
        steps,
        result: scratch[program.result().index()],
    })
}

pub(crate) fn validate_assignment(
    assignment: &[f64],
    expected: usize,
) -> Result<(), FuzzyEvaluationError> {
    if assignment.len() != expected {
        return Err(FuzzyEvaluationError::AssignmentLength {
            expected,
            actual: assignment.len(),
        });
    }
    for (index, value) in assignment.iter().copied().enumerate() {
        validate_fuzzy_value(index, value)?;
    }
    Ok(())
}

pub(crate) fn validate_scratch(
    scratch: &[f64],
    required: usize,
) -> Result<(), FuzzyEvaluationError> {
    if scratch.len() < required {
        Err(FuzzyEvaluationError::ScratchLength {
            required,
            actual: scratch.len(),
        })
    } else {
        Ok(())
    }
}
