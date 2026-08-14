//! Scalar execution of compiled programs under validated finite semantics.

use std::error::Error;
use std::fmt;

use crate::ir::{CompiledFormula, Instruction};
use crate::logic::{FiniteLogic, TruthTableOperator, TruthValueId};
use crate::symbols::SymbolId;

use super::{
    trace, DenseTraceMatrixCoordinate, EvaluationTrace, EvaluationTraceStep, TraceOperation,
};

// The ordinary and traced loops expand this one semantic definition. Keeping
// the match in the hot loop preserves the measured Phase 3 code shape while
// trace collection remains instrumentation around exactly the same operations.
macro_rules! execute_instruction {
    ($instruction:expr, $logic:expr, $assignment:expr, $scratch:expr) => {
        match $instruction {
            Instruction::Const { dst, value } => {
                $scratch[dst.index()] = $logic.constant(value);
            }
            Instruction::Var { dst, variable } => {
                $scratch[dst.index()] = $assignment[variable.index()];
            }
            Instruction::Not { dst, input } => {
                $scratch[dst.index()] = $logic.apply_not($scratch[input.index()]);
            }
            Instruction::And { dst, left, right } => {
                $scratch[dst.index()] =
                    $logic.apply_and($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Or { dst, left, right } => {
                $scratch[dst.index()] =
                    $logic.apply_or($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Implies { dst, left, right } => {
                $scratch[dst.index()] =
                    $logic.apply_implies($scratch[left.index()], $scratch[right.index()]);
            }
            Instruction::Iff { dst, left, right } => {
                $scratch[dst.index()] =
                    $logic.apply_iff($scratch[left.index()], $scratch[right.index()]);
            }
        }
    };
}

/// A malformed finite-valued assignment, AST, or scratch register file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FiniteEvaluationError {
    /// The assignment must contain exactly one value for every symbol slot.
    AssignmentLength { expected: usize, actual: usize },
    /// An assignment contains a truth-value ID not defined by the logic.
    AssignmentValueOutOfRange {
        index: usize,
        value: TruthValueId,
        value_count: usize,
    },
    /// A caller-constructed AST refers to a variable outside its declared
    /// assignment domain.
    VariableOutOfRange {
        variable: SymbolId,
        variable_count: usize,
    },
    /// A caller-constructed AST is too deep for recursive reference
    /// evaluation.
    ExpressionTooDeep { maximum_depth: usize },
    /// The compiled evaluator needs at least one scratch slot per register.
    ScratchLength { required: usize, actual: usize },
}

impl fmt::Display for FiniteEvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentLength { expected, actual } => write!(
                formatter,
                "assignment has {actual} values, but this formula requires exactly {expected}"
            ),
            Self::AssignmentValueOutOfRange {
                index,
                value,
                value_count,
            } => write!(
                formatter,
                "assignment value ID {} at index {index} is outside the logic's range 0..{value_count}",
                value.0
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

impl Error for FiniteEvaluationError {}

/// Evaluates a compiled formula, allocating a register file for this call.
///
/// Call [`evaluate_with_scratch`] when repeatedly evaluating the same program
/// to reuse storage across assignments.
pub fn evaluate(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<TruthValueId, FiniteEvaluationError> {
    let mut scratch = vec![logic.false_value(); program.register_count()];
    evaluate_with_scratch(program, logic, assignment, &mut scratch)
}

/// Evaluates a compiled formula with caller-owned compact register storage.
///
/// The assignment and scratch buffers are fully validated before execution.
/// The instruction loop performs no allocation, so callers can reuse one
/// scratch buffer for every row of a finite truth table.
pub fn evaluate_with_scratch(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
    scratch: &mut [TruthValueId],
) -> Result<TruthValueId, FiniteEvaluationError> {
    validate_assignment(assignment, program.variable_count(), logic)?;
    if scratch.len() < program.register_count() {
        return Err(FiniteEvaluationError::ScratchLength {
            required: program.register_count(),
            actual: scratch.len(),
        });
    }

    Ok(evaluate_validated_assignment_with_scratch(
        program, logic, assignment, scratch,
    ))
}

/// Executes an assignment whose dimensions and values have already been
/// validated by TinyLogic itself.
///
/// This is crate-visible rather than public because callers must uphold all of
/// these invariants:
///
/// - `assignment.len() == program.variable_count()`;
/// - every assignment value belongs to `logic`;
/// - `scratch.len() >= program.register_count()`.
///
/// The query engine satisfies them with a validated `AssignmentSpace` and
/// correctly sized reusable buffers. The public [`evaluate_with_scratch`]
/// remains the checked entry point for externally supplied assignments. This
/// path uses no `unsafe`; violating its crate-internal contract may panic on a
/// bounds check, but cannot cause memory unsafety.
pub(crate) fn evaluate_validated_assignment_with_scratch(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
    scratch: &mut [TruthValueId],
) -> TruthValueId {
    debug_assert_eq!(assignment.len(), program.variable_count());
    debug_assert!(scratch.len() >= program.register_count());

    for instruction in program.instructions() {
        execute_instruction!(*instruction, logic, assignment, scratch);
    }

    scratch[program.result().index()]
}

/// Evaluates one checked finite assignment and records the exact primitive
/// matrix coordinates used by the ordinary compiled interpreter.
pub fn evaluate_with_trace(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<EvaluationTrace<TruthValueId>, FiniteEvaluationError> {
    validate_assignment(assignment, program.variable_count(), logic)?;
    let mut scratch = vec![logic.false_value(); program.register_count()];
    let mut steps = Vec::with_capacity(program.instructions().len());

    for (instruction_index, instruction) in program.instructions().iter().copied().enumerate() {
        let inputs = trace::inputs(instruction, &scratch);
        let operation = trace::operation(instruction);
        let matrix_coordinate = trace_matrix_coordinate(operation, &inputs, logic.value_count());
        execute_instruction!(instruction, logic, assignment, scratch);
        steps.push(EvaluationTraceStep {
            instruction_index,
            operation,
            destination: instruction.destination(),
            inputs,
            result: scratch[instruction.destination().index()],
            matrix_coordinate,
        });
    }

    Ok(EvaluationTrace {
        steps,
        result: scratch[program.result().index()],
    })
}

fn trace_matrix_coordinate(
    operation: TraceOperation,
    inputs: &[super::TraceInput<TruthValueId>],
    value_count: usize,
) -> Option<DenseTraceMatrixCoordinate> {
    let (operator, row, column) = match operation {
        TraceOperation::Not => (TruthTableOperator::Not, inputs[0].value, None),
        TraceOperation::And => (
            TruthTableOperator::And,
            inputs[0].value,
            Some(inputs[1].value),
        ),
        TraceOperation::Or => (
            TruthTableOperator::Or,
            inputs[0].value,
            Some(inputs[1].value),
        ),
        TraceOperation::Implies => (
            TruthTableOperator::Implies,
            inputs[0].value,
            Some(inputs[1].value),
        ),
        TraceOperation::Iff => (
            TruthTableOperator::Iff,
            inputs[0].value,
            Some(inputs[1].value),
        ),
        TraceOperation::Constant(_) | TraceOperation::Variable(_) => return None,
    };
    let flat_index = column.map_or(row.index(), |column| {
        row.index() * value_count + column.index()
    });
    Some(DenseTraceMatrixCoordinate {
        operator,
        row,
        column,
        flat_index,
    })
}

pub(crate) fn validate_assignment(
    assignment: &[TruthValueId],
    expected: usize,
    logic: &FiniteLogic,
) -> Result<(), FiniteEvaluationError> {
    if assignment.len() != expected {
        return Err(FiniteEvaluationError::AssignmentLength {
            expected,
            actual: assignment.len(),
        });
    }

    let value_count = logic.value_count();
    for (index, value) in assignment.iter().copied().enumerate() {
        if value.index() >= value_count {
            return Err(FiniteEvaluationError::AssignmentValueOutOfRange {
                index,
                value,
                value_count,
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::ast::{Expr, TruthConstant};
    use crate::compiler::compile;
    use crate::logic::k3;
    use crate::logic::FiniteLogicDefinition;
    use crate::symbols::SymbolId;

    use super::*;

    fn artificial_logic() -> FiniteLogic {
        // IDs are deliberately ordered T, U, F, so syntax constants cannot be
        // implemented by assuming false is zero or true is the largest ID.
        FiniteLogic::try_new(FiniteLogicDefinition {
            id: "test3".into(),
            name: "Artificial three-valued test logic".into(),
            value_names: vec!["T".into(), "U".into(), "F".into()],
            designated: vec![TruthValueId(0)],
            false_value: TruthValueId(2),
            true_value: TruthValueId(0),
            not: ids(&[2, 1, 0]),
            and: ids(&[0, 1, 2, 1, 1, 2, 2, 2, 2]),
            or: ids(&[0, 0, 0, 0, 1, 1, 0, 1, 2]),
            // This is intentionally not material implication derived from the
            // NOT and OR tables above.
            implies: ids(&[0, 2, 1, 1, 0, 2, 2, 1, 0]),
            iff: ids(&[0, 2, 2, 2, 0, 2, 2, 2, 0]),
        })
        .expect("the artificial logic should be well formed")
    }

    fn ids(values: &[u8]) -> Vec<TruthValueId> {
        values.iter().copied().map(TruthValueId).collect()
    }

    #[test]
    fn constants_use_the_logic_mapping() {
        let logic = artificial_logic();
        let false_program =
            compile(&Expr::Const(TruthConstant::False), 0).expect("false should compile");
        let true_program =
            compile(&Expr::Const(TruthConstant::True), 0).expect("true should compile");

        assert_eq!(evaluate(&false_program, &logic, &[]), Ok(TruthValueId(2)));
        assert_eq!(evaluate(&true_program, &logic, &[]), Ok(TruthValueId(0)));
    }

    #[test]
    fn implication_uses_its_own_dense_table() {
        let logic = artificial_logic();
        let p = Expr::Var(SymbolId(0));
        let q = Expr::Var(SymbolId(1));
        let implication = compile(&Expr::Implies(Box::new(p.clone()), Box::new(q.clone())), 2)
            .expect("implication should compile");
        let derived_not_or = compile(&Expr::Or(Box::new(Expr::Not(Box::new(p))), Box::new(q)), 2)
            .expect("derived expression should compile");
        let assignment = [TruthValueId(0), TruthValueId(1)];

        assert_eq!(
            evaluate(&implication, &logic, &assignment),
            Ok(TruthValueId(2))
        );
        assert_eq!(
            evaluate(&derived_not_or, &logic, &assignment),
            Ok(TruthValueId(1))
        );
    }

    #[test]
    fn caller_owned_scratch_can_be_reused() {
        let logic = artificial_logic();
        let expression = Expr::And(
            Box::new(Expr::Var(SymbolId(0))),
            Box::new(Expr::Var(SymbolId(1))),
        );
        let program = compile(&expression, 2).expect("conjunction should compile");
        let mut scratch = vec![TruthValueId(2); program.register_count()];

        assert_eq!(
            evaluate_with_scratch(
                &program,
                &logic,
                &[TruthValueId(0), TruthValueId(1)],
                &mut scratch,
            ),
            Ok(TruthValueId(1))
        );
        assert_eq!(
            evaluate_with_scratch(
                &program,
                &logic,
                &[TruthValueId(1), TruthValueId(2)],
                &mut scratch,
            ),
            Ok(TruthValueId(2))
        );
    }

    #[test]
    fn rejects_bad_lengths_and_assignment_value_ids_before_execution() {
        let logic = artificial_logic();
        let program = compile(&Expr::Var(SymbolId(0)), 1).expect("variable should compile");

        assert_eq!(
            evaluate(&program, &logic, &[]),
            Err(FiniteEvaluationError::AssignmentLength {
                expected: 1,
                actual: 0,
            })
        );
        assert_eq!(
            evaluate(&program, &logic, &[TruthValueId(3)]),
            Err(FiniteEvaluationError::AssignmentValueOutOfRange {
                index: 0,
                value: TruthValueId(3),
                value_count: 3,
            })
        );
        assert_eq!(
            evaluate_with_scratch(&program, &logic, &[TruthValueId(0)], &mut []),
            Err(FiniteEvaluationError::ScratchLength {
                required: 1,
                actual: 0,
            })
        );
    }

    #[test]
    fn trace_matches_evaluator_and_identifies_exact_dense_matrix_cells() {
        let expression = Expr::And(
            Box::new(Expr::Var(SymbolId(0))),
            Box::new(Expr::Not(Box::new(Expr::Var(SymbolId(1))))),
        );
        let program = compile(&expression, 2).expect("formula compiles");
        let assignment = [TruthValueId(1), TruthValueId(0)];
        let trace = evaluate_with_trace(&program, k3(), &assignment).expect("trace evaluates");
        assert_eq!(trace.result, evaluate(&program, k3(), &assignment).unwrap());

        let not_step = trace
            .steps
            .iter()
            .find(|step| step.operation == TraceOperation::Not)
            .expect("NOT step");
        assert_eq!(
            not_step.matrix_coordinate,
            Some(DenseTraceMatrixCoordinate {
                operator: TruthTableOperator::Not,
                row: TruthValueId(0),
                column: None,
                flat_index: 0,
            })
        );

        let and_step = trace
            .steps
            .iter()
            .find(|step| step.operation == TraceOperation::And)
            .expect("AND step");
        assert_eq!(
            and_step.matrix_coordinate,
            Some(DenseTraceMatrixCoordinate {
                operator: TruthTableOperator::And,
                row: TruthValueId(1),
                column: Some(TruthValueId(2)),
                flat_index: 5,
            })
        );
        assert_eq!(and_step.result, TruthValueId(1));
    }
}
