//! Compilation from the syntax tree to TinyLogic's register IR.
//!
//! The compiler hash-conses structural nodes while walking the tree. This
//! produces an implicit DAG with structural common-subexpression sharing,
//! without applying identities that might be invalid for future semantics.

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use crate::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};
use crate::ir::{CompiledFormula, Instruction, Register};
use crate::symbols::SymbolId;

/// A failure to represent a well-formed AST in the Phase 1 IR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompileError {
    /// An AST refers to a symbol outside the supplied symbol table.
    VariableOutOfRange {
        variable: SymbolId,
        variable_count: usize,
    },
    /// The AST is too deep for the recursive Phase 1 compiler to process
    /// safely.
    ExpressionTooDeep { maximum_depth: usize },
    /// The expression contains more nodes than the compact register format can
    /// address.
    ProgramTooLarge { maximum_registers: usize },
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
            Self::ProgramTooLarge { maximum_registers } => write!(
                formatter,
                "compiled formula exceeds the IR limit of {maximum_registers} registers"
            ),
        }
    }
}

impl Error for CompileError {}

/// Compiles an AST using `variable_count` compact assignment slots.
///
/// Traversal is deterministic and instructions are emitted in dependency
/// order. Repeated, structurally identical subexpressions share a register.
pub fn compile(expr: &Expr, variable_count: usize) -> Result<CompiledFormula, CompileError> {
    validate_expression(expr, variable_count)?;
    let mut compiler = Compiler::new(variable_count);
    let result = compiler.compile_expr(expr)?;
    Ok(CompiledFormula::new(
        compiler.instructions,
        result,
        variable_count,
    ))
}

/// Check caller-constructed ASTs iteratively before the compiler recurses.
/// Parsing already enforces the same depth and symbol invariants, but the AST
/// is public and can also be assembled directly.
fn validate_expression(expr: &Expr, variable_count: usize) -> Result<(), CompileError> {
    let mut pending = vec![(expr, 1usize)];

    while let Some((current, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(CompileError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            });
        }

        match current {
            Expr::Const(_) => {}
            Expr::Var(variable) => {
                if variable.index() >= variable_count {
                    return Err(CompileError::VariableOutOfRange {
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
                // Push right first so validation follows the AST's normal
                // deterministic left-to-right order.
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
        }
    }

    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum NodeKey {
    Const(TruthConstant),
    Var(SymbolId),
    Not(Register),
    And(Register, Register),
    Or(Register, Register),
    Implies(Register, Register),
    Iff(Register, Register),
}

struct Compiler {
    variable_count: usize,
    instructions: Vec<Instruction>,
    nodes: HashMap<NodeKey, Register>,
}

impl Compiler {
    fn new(variable_count: usize) -> Self {
        Self {
            variable_count,
            instructions: Vec::new(),
            nodes: HashMap::new(),
        }
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<Register, CompileError> {
        let key = match expr {
            Expr::Const(value) => NodeKey::Const(*value),
            Expr::Var(variable) => {
                if variable.0 as usize >= self.variable_count {
                    return Err(CompileError::VariableOutOfRange {
                        variable: *variable,
                        variable_count: self.variable_count,
                    });
                }
                NodeKey::Var(*variable)
            }
            Expr::Not(input) => NodeKey::Not(self.compile_expr(input)?),
            Expr::And(left, right) => {
                NodeKey::And(self.compile_expr(left)?, self.compile_expr(right)?)
            }
            Expr::Or(left, right) => {
                NodeKey::Or(self.compile_expr(left)?, self.compile_expr(right)?)
            }
            Expr::Implies(left, right) => {
                NodeKey::Implies(self.compile_expr(left)?, self.compile_expr(right)?)
            }
            Expr::Iff(left, right) => {
                NodeKey::Iff(self.compile_expr(left)?, self.compile_expr(right)?)
            }
        };

        self.intern(key)
    }

    fn intern(&mut self, key: NodeKey) -> Result<Register, CompileError> {
        if let Some(register) = self.nodes.get(&key) {
            return Ok(*register);
        }

        let register_index =
            u32::try_from(self.instructions.len()).map_err(|_| CompileError::ProgramTooLarge {
                maximum_registers: u32::MAX as usize,
            })?;
        let dst = Register(register_index);
        let instruction = match key {
            NodeKey::Const(value) => Instruction::Const { dst, value },
            NodeKey::Var(variable) => Instruction::Var { dst, variable },
            NodeKey::Not(input) => Instruction::Not { dst, input },
            NodeKey::And(left, right) => Instruction::And { dst, left, right },
            NodeKey::Or(left, right) => Instruction::Or { dst, left, right },
            NodeKey::Implies(left, right) => Instruction::Implies { dst, left, right },
            NodeKey::Iff(left, right) => Instruction::Iff { dst, left, right },
        };

        self.instructions.push(instruction);
        self.nodes.insert(key, dst);
        Ok(dst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_subexpressions_share_a_register() {
        let repeated = Expr::And(
            Box::new(Expr::Var(SymbolId(0))),
            Box::new(Expr::Var(SymbolId(1))),
        );
        let expr = Expr::Or(Box::new(repeated.clone()), Box::new(repeated));

        let program = compile(&expr, 2).expect("formula should compile");

        assert_eq!(
            program
                .instructions()
                .iter()
                .filter(|instruction| matches!(instruction, Instruction::And { .. }))
                .count(),
            1
        );
        assert!(matches!(
            program.instructions().last(),
            Some(Instruction::Or { left, right, .. }) if left == right
        ));
    }

    #[test]
    fn rejects_a_symbol_outside_the_assignment() {
        let error = compile(&Expr::Var(SymbolId(2)), 2).expect_err("id 2 is out of range");

        assert_eq!(
            error,
            CompileError::VariableOutOfRange {
                variable: SymbolId(2),
                variable_count: 2,
            }
        );
    }

    #[test]
    fn compilation_is_deterministic() {
        let expr = Expr::Implies(
            Box::new(Expr::Not(Box::new(Expr::Var(SymbolId(0))))),
            Box::new(Expr::Iff(
                Box::new(Expr::Var(SymbolId(1))),
                Box::new(Expr::Const(TruthConstant::True)),
            )),
        );

        assert_eq!(
            compile(&expr, 2).expect("first compilation"),
            compile(&expr, 2).expect("second compilation")
        );
    }

    #[test]
    fn rejects_overdeep_caller_constructed_ast_before_recursing() {
        let mut expr = Expr::Const(TruthConstant::True);
        for _ in 0..MAX_EXPRESSION_DEPTH {
            expr = Expr::Not(Box::new(expr));
        }

        assert_eq!(
            compile(&expr, 0),
            Err(CompileError::ExpressionTooDeep {
                maximum_depth: MAX_EXPRESSION_DEPTH,
            })
        );
    }
}
