//! A small recursive Boolean evaluator used as a correctness oracle.

use crate::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};

use super::{validate_assignment_length, EvaluationError};

/// Evaluates an AST directly.
///
/// The required assignment length is one greater than the largest symbol ID,
/// or zero for a constant expression. Parsed formulas use dense symbol IDs.
pub fn evaluate(expr: &Expr, assignment: &[bool]) -> Result<bool, EvaluationError> {
    evaluate_with_variable_count(expr, required_assignment_len(expr), assignment)
}

/// Evaluates an AST while validating against an explicit symbol-table size.
///
/// This variant is useful when a shared symbol table contains variables that
/// do not occur in this particular expression.
pub fn evaluate_with_variable_count(
    expr: &Expr,
    variable_count: usize,
    assignment: &[bool],
) -> Result<bool, EvaluationError> {
    validate_expression(expr, variable_count)?;
    validate_assignment_length(assignment, variable_count)?;
    Ok(evaluate_unchecked(expr, assignment))
}

/// Returns the compact assignment size implied by the expression's symbol IDs.
#[must_use]
pub fn required_assignment_len(expr: &Expr) -> usize {
    let mut required = 0usize;
    let mut pending = vec![expr];

    while let Some(current) = pending.pop() {
        match current {
            Expr::Const(_) => {}
            Expr::Var(variable) => {
                required = required.max(variable.index().saturating_add(1));
            }
            Expr::Not(input) => pending.push(input),
            Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Implies(left, right)
            | Expr::Iff(left, right) => {
                pending.push(right);
                pending.push(left);
            }
        }
    }

    required
}

fn validate_expression(expr: &Expr, variable_count: usize) -> Result<(), EvaluationError> {
    let mut pending = vec![(expr, 1usize)];

    while let Some((current, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(EvaluationError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            });
        }

        match current {
            Expr::Const(_) => {}
            Expr::Var(variable) => {
                if variable.index() >= variable_count {
                    return Err(EvaluationError::VariableOutOfRange {
                        variable: *variable,
                        variable_count,
                    });
                }
            }
            Expr::Not(input) => pending.push((input, depth + 1)),
            Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Implies(left, right)
            | Expr::Iff(left, right) => {
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
        }
    }

    Ok(())
}

fn evaluate_unchecked(expr: &Expr, assignment: &[bool]) -> bool {
    match expr {
        Expr::Const(value) => match value {
            TruthConstant::False => false,
            TruthConstant::True => true,
        },
        Expr::Var(variable) => assignment[variable.0 as usize],
        Expr::Not(input) => !evaluate_unchecked(input, assignment),
        Expr::And(left, right) => {
            evaluate_unchecked(left, assignment) && evaluate_unchecked(right, assignment)
        }
        Expr::Or(left, right) => {
            evaluate_unchecked(left, assignment) || evaluate_unchecked(right, assignment)
        }
        Expr::Implies(left, right) => {
            !evaluate_unchecked(left, assignment) || evaluate_unchecked(right, assignment)
        }
        Expr::Iff(left, right) => {
            evaluate_unchecked(left, assignment) == evaluate_unchecked(right, assignment)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::symbols::SymbolId;

    use super::*;

    #[test]
    fn evaluates_modus_ponens_as_valid() {
        let p = Expr::Var(SymbolId(0));
        let q = Expr::Var(SymbolId(1));
        let expr = Expr::Implies(
            Box::new(Expr::And(
                Box::new(p.clone()),
                Box::new(Expr::Implies(Box::new(p), Box::new(q.clone()))),
            )),
            Box::new(q),
        );

        for assignment in [[false, false], [false, true], [true, false], [true, true]] {
            assert!(evaluate(&expr, &assignment).expect("valid assignment"));
        }
    }

    #[test]
    fn reports_the_required_assignment_length() {
        let expr = Expr::Not(Box::new(Expr::Var(SymbolId(2))));

        assert_eq!(required_assignment_len(&expr), 3);
        assert_eq!(
            evaluate(&expr, &[false, false]),
            Err(EvaluationError::AssignmentLength {
                expected: 3,
                actual: 2,
            })
        );
    }

    #[test]
    fn rejects_out_of_range_variables_even_when_short_circuited() {
        let invalid = Expr::Var(SymbolId(1));
        let expressions = [
            invalid.clone(),
            Expr::And(
                Box::new(Expr::Const(TruthConstant::False)),
                Box::new(invalid.clone()),
            ),
            Expr::Or(
                Box::new(Expr::Const(TruthConstant::True)),
                Box::new(invalid),
            ),
        ];

        for expr in expressions {
            assert_eq!(
                evaluate_with_variable_count(&expr, 1, &[false]),
                Err(EvaluationError::VariableOutOfRange {
                    variable: SymbolId(1),
                    variable_count: 1,
                })
            );
        }
    }

    #[test]
    fn rejects_overdeep_ast_before_recursive_evaluation() {
        let mut expr = Expr::Const(TruthConstant::True);
        for _ in 0..MAX_EXPRESSION_DEPTH {
            expr = Expr::Not(Box::new(expr));
        }

        assert_eq!(
            evaluate(&expr, &[]),
            Err(EvaluationError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            })
        );
    }
}
