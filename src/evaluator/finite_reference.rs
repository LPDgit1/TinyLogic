//! A direct recursive AST oracle for validated finite semantics.

use crate::ast::{Expr, MAX_EXPRESSION_DEPTH};
use crate::logic::{FiniteLogic, TruthValueId};

use super::finite::{validate_assignment, FiniteEvaluationError};

/// Evaluates an AST directly under `logic`.
///
/// The required assignment length is one greater than the largest symbol ID,
/// or zero for a constant expression. Parsed formulas use dense symbol IDs.
pub fn evaluate(
    expr: &Expr,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<TruthValueId, FiniteEvaluationError> {
    evaluate_with_variable_count(expr, required_assignment_len(expr), logic, assignment)
}

/// Evaluates an AST while validating an explicit symbol-table size.
///
/// This variant supports a shared symbol table containing variables that do
/// not occur in this particular expression. AST shape, symbol IDs, assignment
/// length, and assignment truth-value IDs are all checked iteratively before
/// the deliberately recursive oracle begins.
pub fn evaluate_with_variable_count(
    expr: &Expr,
    variable_count: usize,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> Result<TruthValueId, FiniteEvaluationError> {
    validate_expression(expr, variable_count)?;
    validate_assignment(assignment, variable_count, logic)?;
    Ok(evaluate_unchecked(expr, logic, assignment))
}

/// Returns the compact assignment size implied by the expression's symbol
/// IDs.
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

fn validate_expression(expr: &Expr, variable_count: usize) -> Result<(), FiniteEvaluationError> {
    let mut pending = vec![(expr, 1usize)];

    while let Some((current, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(FiniteEvaluationError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            });
        }

        match current {
            Expr::Const(_) => {}
            Expr::Var(variable) => {
                if variable.index() >= variable_count {
                    return Err(FiniteEvaluationError::VariableOutOfRange {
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

fn evaluate_unchecked(
    expr: &Expr,
    logic: &FiniteLogic,
    assignment: &[TruthValueId],
) -> TruthValueId {
    match expr {
        Expr::Const(value) => logic.constant(*value),
        Expr::Var(variable) => assignment[variable.index()],
        Expr::Not(input) => logic.apply_not(evaluate_unchecked(input, logic, assignment)),
        Expr::And(left, right) => logic.apply_and(
            evaluate_unchecked(left, logic, assignment),
            evaluate_unchecked(right, logic, assignment),
        ),
        Expr::Or(left, right) => logic.apply_or(
            evaluate_unchecked(left, logic, assignment),
            evaluate_unchecked(right, logic, assignment),
        ),
        Expr::Implies(left, right) => logic.apply_implies(
            evaluate_unchecked(left, logic, assignment),
            evaluate_unchecked(right, logic, assignment),
        ),
        Expr::Iff(left, right) => logic.apply_iff(
            evaluate_unchecked(left, logic, assignment),
            evaluate_unchecked(right, logic, assignment),
        ),
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::TruthConstant;
    use crate::logic::FiniteLogicDefinition;
    use crate::symbols::SymbolId;

    use super::*;

    fn artificial_logic() -> FiniteLogic {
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
            implies: ids(&[0, 2, 1, 1, 0, 2, 2, 1, 0]),
            iff: ids(&[0, 2, 2, 2, 0, 2, 2, 2, 0]),
        })
        .expect("the artificial logic should be well formed")
    }

    fn ids(values: &[u8]) -> Vec<TruthValueId> {
        values.iter().copied().map(TruthValueId).collect()
    }

    #[test]
    fn maps_constants_and_uses_primitive_implication() {
        let logic = artificial_logic();
        assert_eq!(
            evaluate(&Expr::Const(TruthConstant::False), &logic, &[]),
            Ok(TruthValueId(2))
        );
        assert_eq!(
            evaluate(&Expr::Const(TruthConstant::True), &logic, &[]),
            Ok(TruthValueId(0))
        );

        let p = Expr::Var(SymbolId(0));
        let q = Expr::Var(SymbolId(1));
        let assignment = [TruthValueId(0), TruthValueId(1)];
        assert_eq!(
            evaluate(
                &Expr::Implies(Box::new(p.clone()), Box::new(q.clone())),
                &logic,
                &assignment,
            ),
            Ok(TruthValueId(2))
        );
        assert_eq!(
            evaluate(
                &Expr::Or(Box::new(Expr::Not(Box::new(p))), Box::new(q)),
                &logic,
                &assignment,
            ),
            Ok(TruthValueId(1))
        );
    }

    #[test]
    fn rejects_invalid_assignment_ids_before_recursing() {
        let logic = artificial_logic();
        let expression = Expr::Not(Box::new(Expr::Var(SymbolId(0))));

        assert_eq!(
            evaluate(&expression, &logic, &[TruthValueId(3)]),
            Err(FiniteEvaluationError::AssignmentValueOutOfRange {
                index: 0,
                value: TruthValueId(3),
                value_count: 3,
            })
        );
    }

    #[test]
    fn rejects_out_of_range_variables_before_recursing() {
        let logic = artificial_logic();
        let invalid = Expr::And(
            Box::new(Expr::Const(TruthConstant::False)),
            Box::new(Expr::Var(SymbolId(1))),
        );

        assert_eq!(
            evaluate_with_variable_count(&invalid, 1, &logic, &[TruthValueId(0)]),
            Err(FiniteEvaluationError::VariableOutOfRange {
                variable: SymbolId(1),
                variable_count: 1,
            })
        );
    }

    #[test]
    fn rejects_overdeep_ast_before_recursing() {
        let logic = artificial_logic();
        let mut expression = Expr::Const(TruthConstant::True);
        for _ in 0..MAX_EXPRESSION_DEPTH {
            expression = Expr::Not(Box::new(expression));
        }

        assert_eq!(
            evaluate(&expression, &logic, &[]),
            Err(FiniteEvaluationError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            })
        );
    }
}
