//! Derived formula operators built solely from TinyLogic's fixed primitive IR.
//!
//! These helpers are presentation conveniences. They deliberately return
//! ordinary [`Expr`] trees containing only NOT/AND/OR/IMPLIES/IFF; no runtime
//! matrix or instruction is added for NAND, NOR, XOR, or XNOR.

use crate::ast::Expr;

/// GUI-facing binary macro with one exact primitive expansion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DerivedBinaryOperator {
    Nand,
    Nor,
    Xor,
    Xnor,
}

impl DerivedBinaryOperator {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Nand => "NAND",
            Self::Nor => "NOR",
            Self::Xor => "XOR",
            Self::Xnor => "XNOR",
        }
    }

    /// Human-readable expansion shown by clients before semantic evaluation.
    #[must_use]
    pub const fn expansion_pattern(self) -> &'static str {
        match self {
            Self::Nand => "!(a & b)",
            Self::Nor => "!(a | b)",
            Self::Xor => "!(a <-> b)",
            Self::Xnor => "a <-> b",
        }
    }

    /// Expands the macro to the existing semantics-neutral syntax tree.
    #[must_use]
    pub fn expand(self, left: Expr, right: Expr) -> Expr {
        match self {
            Self::Nand => Expr::Not(Box::new(Expr::And(Box::new(left), Box::new(right)))),
            Self::Nor => Expr::Not(Box::new(Expr::Or(Box::new(left), Box::new(right)))),
            Self::Xor => Expr::Not(Box::new(Expr::Iff(Box::new(left), Box::new(right)))),
            Self::Xnor => Expr::Iff(Box::new(left), Box::new(right)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Instruction;
    use crate::laboratory::render_formula;
    use crate::symbols::SymbolId;

    #[test]
    fn every_macro_has_the_documented_primitive_expansion() {
        let left = Expr::Var(SymbolId(0));
        let right = Expr::Var(SymbolId(1));
        for (operator, expected) in [
            (DerivedBinaryOperator::Nand, "(!(p & q))"),
            (DerivedBinaryOperator::Nor, "(!(p | q))"),
            (DerivedBinaryOperator::Xor, "(!(p <-> q))"),
            (DerivedBinaryOperator::Xnor, "(p <-> q)"),
        ] {
            assert_eq!(
                render_formula(&operator.expand(left.clone(), right.clone())),
                expected
            );
        }
    }

    #[test]
    fn derived_macros_compile_only_to_the_fixed_primitive_instruction_set() {
        for operator in [
            DerivedBinaryOperator::Nand,
            DerivedBinaryOperator::Nor,
            DerivedBinaryOperator::Xor,
            DerivedBinaryOperator::Xnor,
        ] {
            let expression = operator.expand(Expr::Var(SymbolId(0)), Expr::Var(SymbolId(1)));
            let program = crate::compiler::compile(&expression, 2).expect("macro compiles");
            match operator {
                DerivedBinaryOperator::Nand => {
                    assert!(program
                        .instructions()
                        .iter()
                        .any(|instruction| matches!(instruction, Instruction::And { .. })));
                    assert!(matches!(
                        program.instructions().last(),
                        Some(Instruction::Not { .. })
                    ));
                }
                DerivedBinaryOperator::Nor => {
                    assert!(program
                        .instructions()
                        .iter()
                        .any(|instruction| matches!(instruction, Instruction::Or { .. })));
                    assert!(matches!(
                        program.instructions().last(),
                        Some(Instruction::Not { .. })
                    ));
                }
                DerivedBinaryOperator::Xor => {
                    assert!(program
                        .instructions()
                        .iter()
                        .any(|instruction| matches!(instruction, Instruction::Iff { .. })));
                    assert!(matches!(
                        program.instructions().last(),
                        Some(Instruction::Not { .. })
                    ));
                }
                DerivedBinaryOperator::Xnor => assert!(matches!(
                    program.instructions().last(),
                    Some(Instruction::Iff { .. })
                )),
            }
        }
    }
}
