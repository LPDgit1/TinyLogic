//! Deterministic execution-trace data shared by scalar evaluators.

use crate::ast::TruthConstant;
use crate::ir::{Instruction, Register};
use crate::logic::{TruthTableOperator, TruthValueId};
use crate::symbols::SymbolId;

/// The fixed primitive instruction represented by one trace step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TraceOperation {
    Constant(TruthConstant),
    Variable(SymbolId),
    Not,
    And,
    Or,
    Implies,
    Iff,
}

impl TraceOperation {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Constant(TruthConstant::False) => "false",
            Self::Constant(TruthConstant::True) => "true",
            Self::Variable(_) => "variable",
            Self::Not => "not",
            Self::And => "and",
            Self::Or => "or",
            Self::Implies => "implies",
            Self::Iff => "iff",
        }
    }
}

/// One already-computed producer register used by a trace step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceInput<T> {
    pub register: Register,
    pub value: T,
}

/// Exact dense truth-table cell consulted by a finite execution step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DenseTraceMatrixCoordinate {
    pub operator: TruthTableOperator,
    pub row: TruthValueId,
    pub column: Option<TruthValueId>,
    pub flat_index: usize,
}

/// One topologically ordered compiled-instruction result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationTraceStep<T> {
    pub instruction_index: usize,
    pub operation: TraceOperation,
    pub destination: Register,
    pub inputs: Vec<TraceInput<T>>,
    pub result: T,
    pub matrix_coordinate: Option<DenseTraceMatrixCoordinate>,
}

/// Complete trace for one assignment. `result` is the program result register.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationTrace<T> {
    pub steps: Vec<EvaluationTraceStep<T>>,
    pub result: T,
}

pub(crate) const fn operation(instruction: Instruction) -> TraceOperation {
    match instruction {
        Instruction::Const { value, .. } => TraceOperation::Constant(value),
        Instruction::Var { variable, .. } => TraceOperation::Variable(variable),
        Instruction::Not { .. } => TraceOperation::Not,
        Instruction::And { .. } => TraceOperation::And,
        Instruction::Or { .. } => TraceOperation::Or,
        Instruction::Implies { .. } => TraceOperation::Implies,
        Instruction::Iff { .. } => TraceOperation::Iff,
    }
}

pub(crate) fn inputs<T: Copy>(instruction: Instruction, scratch: &[T]) -> Vec<TraceInput<T>> {
    match instruction {
        Instruction::Const { .. } | Instruction::Var { .. } => Vec::new(),
        Instruction::Not { input, .. } => vec![TraceInput {
            register: input,
            value: scratch[input.index()],
        }],
        Instruction::And { left, right, .. }
        | Instruction::Or { left, right, .. }
        | Instruction::Implies { left, right, .. }
        | Instruction::Iff { left, right, .. } => vec![
            TraceInput {
                register: left,
                value: scratch[left.index()],
            },
            TraceInput {
                register: right,
                value: scratch[right.index()],
            },
        ],
    }
}
