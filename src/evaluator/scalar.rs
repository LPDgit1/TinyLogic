//! Scalar execution of compiled programs under classical Boolean semantics.

use crate::ast::TruthConstant;
use crate::ir::{CompiledFormula, Instruction};

use super::{trace, EvaluationTrace, EvaluationTraceStep};
use super::{validate_assignment_length, EvaluationError};

// One macro owns the scalar instruction semantics and expands directly into
// both the hot ordinary loop and the instrumented trace loop. This preserves
// the Phase 3 optimizer-visible loop shape without maintaining two evaluators.
macro_rules! execute_instruction {
    ($instruction:expr, $assignment:expr, $scratch:expr) => {
        match $instruction {
            Instruction::Const { dst, value } => {
                $scratch[dst.index()] = match value {
                    TruthConstant::False => false,
                    TruthConstant::True => true,
                };
            }
            Instruction::Var { dst, variable } => {
                $scratch[dst.index()] = $assignment[variable.0 as usize];
            }
            Instruction::Not { dst, input } => {
                $scratch[dst.index()] = !$scratch[input.index()];
            }
            Instruction::And { dst, left, right } => {
                $scratch[dst.index()] = $scratch[left.index()] && $scratch[right.index()];
            }
            Instruction::Or { dst, left, right } => {
                $scratch[dst.index()] = $scratch[left.index()] || $scratch[right.index()];
            }
            Instruction::Implies { dst, left, right } => {
                $scratch[dst.index()] = !$scratch[left.index()] || $scratch[right.index()];
            }
            Instruction::Iff { dst, left, right } => {
                $scratch[dst.index()] = $scratch[left.index()] == $scratch[right.index()];
            }
        }
    };
}

/// Evaluates a compiled formula, allocating a register file for this call.
///
/// Call [`evaluate_with_scratch`] when repeatedly evaluating the same program
/// to reuse storage across assignments.
pub fn evaluate(program: &CompiledFormula, assignment: &[bool]) -> Result<bool, EvaluationError> {
    let mut scratch = vec![false; program.register_count()];
    evaluate_with_scratch(program, assignment, &mut scratch)
}

/// Evaluates a compiled formula with caller-owned register storage.
///
/// Length checks happen before execution. The instruction loop itself performs
/// no allocation, so the same scratch buffer can be reused for a truth table.
pub fn evaluate_with_scratch(
    program: &CompiledFormula,
    assignment: &[bool],
    scratch: &mut [bool],
) -> Result<bool, EvaluationError> {
    validate_assignment_length(assignment, program.variable_count())?;
    if scratch.len() < program.register_count() {
        return Err(EvaluationError::ScratchLength {
            required: program.register_count(),
            actual: scratch.len(),
        });
    }

    for instruction in program.instructions() {
        execute_instruction!(*instruction, assignment, scratch);
    }

    Ok(scratch[program.result().index()])
}

/// Evaluates with the same instruction interpreter while recording every
/// topologically ordered register result.
pub fn evaluate_with_trace(
    program: &CompiledFormula,
    assignment: &[bool],
) -> Result<EvaluationTrace<bool>, EvaluationError> {
    validate_assignment_length(assignment, program.variable_count())?;
    let mut scratch = vec![false; program.register_count()];
    let mut steps = Vec::with_capacity(program.instructions().len());
    for (instruction_index, instruction) in program.instructions().iter().copied().enumerate() {
        let inputs = trace::inputs(instruction, &scratch);
        execute_instruction!(instruction, assignment, scratch);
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

#[cfg(test)]
mod tests {
    use crate::ast::{Expr, TruthConstant};
    use crate::compiler::compile;
    use crate::symbols::SymbolId;

    use super::*;

    #[test]
    fn executes_all_boolean_operations() {
        let p = Expr::Var(SymbolId(0));
        let q = Expr::Var(SymbolId(1));
        let expr = Expr::Iff(
            Box::new(Expr::Implies(Box::new(p.clone()), Box::new(q.clone()))),
            Box::new(Expr::Or(
                Box::new(Expr::Not(Box::new(p))),
                Box::new(Expr::And(
                    Box::new(q),
                    Box::new(Expr::Const(TruthConstant::True)),
                )),
            )),
        );
        let program = compile(&expr, 2).expect("formula should compile");

        for assignment in [[false, false], [false, true], [true, false], [true, true]] {
            assert!(evaluate(&program, &assignment).expect("valid assignment"));
        }
    }

    #[test]
    fn reports_assignment_and_scratch_lengths() {
        let program = compile(&Expr::Var(SymbolId(0)), 1).expect("formula should compile");
        assert_eq!(
            evaluate(&program, &[]),
            Err(EvaluationError::AssignmentLength {
                expected: 1,
                actual: 0,
            })
        );
        assert_eq!(
            evaluate_with_scratch(&program, &[true], &mut []),
            Err(EvaluationError::ScratchLength {
                required: 1,
                actual: 0,
            })
        );
    }

    #[test]
    fn caller_owned_scratch_can_be_reused_across_assignments() {
        let expression = Expr::And(
            Box::new(Expr::Var(SymbolId(0))),
            Box::new(Expr::Not(Box::new(Expr::Var(SymbolId(1))))),
        );
        let program = compile(&expression, 2).expect("formula should compile");
        let mut scratch = vec![false; program.register_count()];

        assert!(
            evaluate_with_scratch(&program, &[true, false], &mut scratch)
                .expect("first assignment should evaluate")
        );
        assert!(
            !evaluate_with_scratch(&program, &[true, true], &mut scratch)
                .expect("second assignment should overwrite reused scratch")
        );
    }

    #[test]
    fn trace_final_result_is_the_ordinary_evaluator_result() {
        let expression = Expr::Implies(
            Box::new(Expr::And(
                Box::new(Expr::Var(SymbolId(0))),
                Box::new(Expr::Not(Box::new(Expr::Var(SymbolId(1))))),
            )),
            Box::new(Expr::Iff(
                Box::new(Expr::Var(SymbolId(0))),
                Box::new(Expr::Const(TruthConstant::True)),
            )),
        );
        let program = compile(&expression, 2).expect("formula compiles");
        for assignment in [[false, false], [false, true], [true, false], [true, true]] {
            let trace = evaluate_with_trace(&program, &assignment).expect("trace evaluates");
            assert_eq!(
                trace.result,
                evaluate(&program, &assignment).expect("ordinary result")
            );
            assert_eq!(trace.steps.len(), program.instructions().len());
            assert_eq!(
                trace.steps.last().expect("result step").destination,
                program.result()
            );
        }
    }
}
