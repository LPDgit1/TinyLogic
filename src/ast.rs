//! The syntax tree shared by every TinyLogic semantic backend.

use crate::symbols::SymbolId;

/// Maximum tree depth accepted by TinyLogic's recursive Phase 1 backends.
///
/// The parser and compiler enforce this conservative bound before recursive
/// execution. It prevents adversarial or accidental formulas from exhausting
/// the process stack while leaving ample room for ordinary formulas.
pub const MAX_EXPRESSION_DEPTH: usize = 256;

/// A truth constant written directly in the formula language.
///
/// This is syntax, not a backend truth-value representation. Semantic
/// backends decide how `False` and `True` map into their own value domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TruthConstant {
    /// The language-level `false` constant.
    False,
    /// The language-level `true` constant.
    True,
}

/// A parsed propositional expression.
///
/// Variables are represented by compact, interned identifiers. Operator
/// meanings are deliberately absent from this type: the compiler preserves
/// each connective structurally, and the selected semantic backend decides
/// how it is evaluated.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Expr {
    Const(TruthConstant),
    Var(SymbolId),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Implies(Box<Expr>, Box<Expr>),
    Iff(Box<Expr>, Box<Expr>),
}
