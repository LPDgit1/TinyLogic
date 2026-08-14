//! Compact register-based intermediate representation.
//!
//! Every instruction writes exactly one register. Compilers must emit
//! instructions in dependency order, so evaluators can execute the vector in
//! one forward pass.

use crate::ast::TruthConstant;
use crate::symbols::SymbolId;

/// The index of a value in an evaluator's contiguous scratch space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Register(pub u32);

impl Register {
    /// Returns this register as an index into a register file.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// One operation in a compiled formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instruction {
    /// Load a truth constant from the formula language.
    Const { dst: Register, value: TruthConstant },
    /// Load a value from the compact variable assignment.
    Var { dst: Register, variable: SymbolId },
    /// Negation connective.
    Not { dst: Register, input: Register },
    /// Conjunction connective.
    And {
        dst: Register,
        left: Register,
        right: Register,
    },
    /// Disjunction connective.
    Or {
        dst: Register,
        left: Register,
        right: Register,
    },
    /// Implication connective.
    Implies {
        dst: Register,
        left: Register,
        right: Register,
    },
    /// Equivalence/biconditional connective.
    Iff {
        dst: Register,
        left: Register,
        right: Register,
    },
}

impl Instruction {
    /// Returns the register written by this instruction.
    #[inline]
    #[must_use]
    pub const fn destination(self) -> Register {
        match self {
            Self::Const { dst, .. }
            | Self::Var { dst, .. }
            | Self::Not { dst, .. }
            | Self::And { dst, .. }
            | Self::Or { dst, .. }
            | Self::Implies { dst, .. }
            | Self::Iff { dst, .. } => dst,
        }
    }
}

/// An expression compiled into a deterministic, topologically ordered program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledFormula {
    instructions: Vec<Instruction>,
    result: Register,
    register_count: usize,
    variable_count: usize,
}

impl CompiledFormula {
    pub(crate) fn new(
        instructions: Vec<Instruction>,
        result: Register,
        variable_count: usize,
    ) -> Self {
        // Phase 1/1.5 invariant: compilation emits one fresh destination
        // register per instruction. Future register reuse may make the
        // required register count independent of the instruction count.
        let register_count = instructions.len();
        Self {
            instructions,
            result,
            register_count,
            variable_count,
        }
    }

    /// Returns the operations in execution order.
    #[must_use]
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions
    }

    /// Returns the register containing the formula's final value.
    #[must_use]
    pub const fn result(&self) -> Register {
        self.result
    }

    /// Returns the number of registers required to evaluate this program.
    #[must_use]
    pub const fn register_count(&self) -> usize {
        self.register_count
    }

    /// Returns the exact number of values expected in an assignment.
    #[must_use]
    pub const fn variable_count(&self) -> usize {
        self.variable_count
    }

    /// Returns whether the compiled program contains exactly one instruction.
    #[must_use]
    pub fn is_single_instruction(&self) -> bool {
        self.instructions.len() == 1
    }
}
