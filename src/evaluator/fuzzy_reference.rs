//! Independent direct recursive AST oracle for fuzzy semantics.

use crate::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};
use crate::fuzzy::FuzzyFamily;

use super::fuzzy::{validate_assignment, FuzzyEvaluationError};

/// Evaluates an AST using the assignment width implied by its symbol IDs.
pub fn evaluate(
    expression: &Expr,
    family: FuzzyFamily,
    assignment: &[f64],
) -> Result<f64, FuzzyEvaluationError> {
    evaluate_with_variable_count(
        expression,
        required_assignment_len(expression),
        family,
        assignment,
    )
}

/// Evaluates an AST against an explicit shared variable-slot count.
///
/// Shape, variable IDs, assignment length, and every fuzzy degree are checked
/// iteratively before the deliberately recursive oracle starts.
pub fn evaluate_with_variable_count(
    expression: &Expr,
    variable_count: usize,
    family: FuzzyFamily,
    assignment: &[f64],
) -> Result<f64, FuzzyEvaluationError> {
    validate_expression(expression, variable_count)?;
    validate_assignment(assignment, variable_count)?;
    Ok(evaluate_unchecked(expression, family, assignment))
}

/// Returns the dense assignment width implied by an expression's symbol IDs.
#[must_use]
pub fn required_assignment_len(expression: &Expr) -> usize {
    let mut required = 0usize;
    let mut pending = vec![expression];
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

fn validate_expression(
    expression: &Expr,
    variable_count: usize,
) -> Result<(), FuzzyEvaluationError> {
    let mut pending = vec![(expression, 1usize)];
    while let Some((current, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(FuzzyEvaluationError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            });
        }
        match current {
            Expr::Const(_) => {}
            Expr::Var(variable) => {
                if variable.index() >= variable_count {
                    return Err(FuzzyEvaluationError::VariableOutOfRange {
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

fn evaluate_unchecked(expression: &Expr, family: FuzzyFamily, assignment: &[f64]) -> f64 {
    match expression {
        Expr::Const(TruthConstant::False) => 0.0,
        Expr::Const(TruthConstant::True) => 1.0,
        Expr::Var(variable) => assignment[variable.index()],
        Expr::Not(input) => reference_not(family, evaluate_unchecked(input, family, assignment)),
        Expr::And(left, right) => reference_and(
            family,
            evaluate_unchecked(left, family, assignment),
            evaluate_unchecked(right, family, assignment),
        ),
        Expr::Or(left, right) => reference_or(
            family,
            evaluate_unchecked(left, family, assignment),
            evaluate_unchecked(right, family, assignment),
        ),
        Expr::Implies(left, right) => reference_implies(
            family,
            evaluate_unchecked(left, family, assignment),
            evaluate_unchecked(right, family, assignment),
        ),
        Expr::Iff(left, right) => {
            let left = evaluate_unchecked(left, family, assignment);
            let right = evaluate_unchecked(right, family, assignment);
            reference_and(
                family,
                reference_implies(family, left, right),
                reference_implies(family, right, left),
            )
        }
    }
}

// These equations intentionally do not call `FuzzyFamily::apply_*`. The
// recursive interpreter is a correctness oracle for the compiled evaluator,
// so sharing its primitive implementation would let the same equation bug
// pass both sides of cross-validation.
fn reference_not(family: FuzzyFamily, value: f64) -> f64 {
    match family {
        FuzzyFamily::ZadehKleeneDienes
        | FuzzyFamily::LukasiewiczWeak
        | FuzzyFamily::LukasiewiczStrong => 1.0 - value,
        FuzzyFamily::Godel => {
            if value == 0.0 {
                1.0
            } else {
                0.0
            }
        }
    }
}

fn reference_and(family: FuzzyFamily, left: f64, right: f64) -> f64 {
    match family {
        FuzzyFamily::ZadehKleeneDienes | FuzzyFamily::LukasiewiczWeak | FuzzyFamily::Godel => {
            left.min(right)
        }
        FuzzyFamily::LukasiewiczStrong => (left + right - 1.0).max(0.0),
    }
}

fn reference_or(family: FuzzyFamily, left: f64, right: f64) -> f64 {
    match family {
        FuzzyFamily::ZadehKleeneDienes | FuzzyFamily::LukasiewiczWeak | FuzzyFamily::Godel => {
            left.max(right)
        }
        FuzzyFamily::LukasiewiczStrong => (left + right).min(1.0),
    }
}

fn reference_implies(family: FuzzyFamily, left: f64, right: f64) -> f64 {
    match family {
        FuzzyFamily::ZadehKleeneDienes => (1.0 - left).max(right),
        FuzzyFamily::LukasiewiczWeak | FuzzyFamily::LukasiewiczStrong => {
            (1.0 - left + right).min(1.0)
        }
        FuzzyFamily::Godel => {
            if left <= right {
                1.0
            } else {
                right
            }
        }
    }
}
