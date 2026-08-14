//! Safe `u64` execution of compiled formulas over Boolean valuation blocks.
//!
//! Lane zero always represents the block's earliest global assignment row.
//! Intermediate words are intentionally not masked: ordinary bitwise Boolean
//! operations cannot move information between bit positions. Callers apply the
//! active mask only when interpreting an output word.

use std::error::Error;
use std::fmt;

use crate::ast::TruthConstant;
use crate::ir::{CompiledFormula, Instruction};
use crate::logic::AssignmentSpace;

/// Maximum number of Boolean valuations represented by one machine word.
pub const LANES_PER_WORD: usize = u64::BITS as usize;

/// A malformed Boolean valuation block or caller-owned word buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitParallelError {
    /// Only a base-two assignment space has Boolean lane semantics.
    NonBooleanAssignmentSpace { value_count: usize },
    /// One word can represent no more than 64 active rows.
    LaneCountTooLarge { actual: usize, maximum: usize },
    /// The requested global rows are not inside the assignment space.
    BlockOutOfRange {
        start_row: usize,
        active_lane_count: usize,
        total_rows: usize,
    },
    /// Variable words must have one entry per compiled assignment slot.
    VariableWordLength { expected: usize, actual: usize },
    /// Register words must have one entry per required register.
    ScratchLength { required: usize, actual: usize },
}

impl fmt::Display for BitParallelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonBooleanAssignmentSpace { value_count } => write!(
                formatter,
                "bit-parallel Boolean execution requires exactly 2 values, but the assignment space has {value_count}"
            ),
            Self::LaneCountTooLarge { actual, maximum } => write!(
                formatter,
                "a bit-parallel block has {actual} lanes, exceeding the maximum of {maximum}"
            ),
            Self::BlockOutOfRange {
                start_row,
                active_lane_count,
                total_rows,
            } => write!(
                formatter,
                "bit-parallel block {start_row}..{} is outside 0..{total_rows}",
                start_row.saturating_add(*active_lane_count)
            ),
            Self::VariableWordLength { expected, actual } => write!(
                formatter,
                "variable-word buffer has {actual} entries, but this block requires exactly {expected}"
            ),
            Self::ScratchLength { required, actual } => write!(
                formatter,
                "bit-parallel scratch has {actual} words, but evaluation requires at least {required}"
            ),
        }
    }
}

impl Error for BitParallelError {}

/// Returns a low-bit mask for `active_lane_count` lanes.
///
/// The 64-lane case is handled explicitly, avoiding an invalid `1 << 64`.
pub fn active_mask(active_lane_count: usize) -> Result<u64, BitParallelError> {
    if active_lane_count <= LANES_PER_WORD {
        Ok(low_lane_mask(active_lane_count))
    } else {
        Err(BitParallelError::LaneCountTooLarge {
            actual: active_lane_count,
            maximum: LANES_PER_WORD,
        })
    }
}

/// Fills one reusable word per variable for a contiguous assignment block.
///
/// Bit `lane` in each output word equals the scalar value of that variable at
/// global row `start_row + lane`. The first variable remains the most
/// significant binary assignment digit.
pub fn fill_variable_words(
    space: AssignmentSpace,
    start_row: usize,
    active_lane_count: usize,
    variable_words: &mut [u64],
) -> Result<u64, BitParallelError> {
    if space.value_count() != 2 {
        return Err(BitParallelError::NonBooleanAssignmentSpace {
            value_count: space.value_count(),
        });
    }
    if variable_words.len() != space.variable_count() {
        return Err(BitParallelError::VariableWordLength {
            expected: space.variable_count(),
            actual: variable_words.len(),
        });
    }
    let mask = active_mask(active_lane_count)?;
    let end_row =
        start_row
            .checked_add(active_lane_count)
            .ok_or(BitParallelError::BlockOutOfRange {
                start_row,
                active_lane_count,
                total_rows: space.row_count(),
            })?;
    if end_row > space.row_count() {
        return Err(BitParallelError::BlockOutOfRange {
            start_row,
            active_lane_count,
            total_rows: space.row_count(),
        });
    }

    variable_words.fill(0);
    for (variable_index, word) in variable_words.iter_mut().enumerate() {
        let shift = space.variable_count() - variable_index - 1;
        let run_length = 1usize << shift;
        let mut lane = 0;
        while lane < active_lane_count {
            let row = start_row + lane;
            let offset_in_run = row & (run_length - 1);
            let lanes_in_run = (run_length - offset_in_run).min(active_lane_count - lane);
            if (row >> shift) & 1 != 0 {
                *word |= low_lane_mask(lanes_in_run) << lane;
            }
            lane += lanes_in_run;
        }
    }

    Ok(mask)
}

const fn low_lane_mask(lane_count: usize) -> u64 {
    if lane_count == LANES_PER_WORD {
        u64::MAX
    } else {
        (1u64 << lane_count) - 1
    }
}

/// Executes a compiled formula over caller-provided variable and register words.
///
/// This function performs no allocation. Reuse both buffers across blocks.
/// Constants and operations deliberately produce full words; apply the active
/// block mask only to the returned output when inspecting live lanes.
pub fn evaluate_with_scratch(
    program: &CompiledFormula,
    variable_words: &[u64],
    scratch: &mut [u64],
) -> Result<u64, BitParallelError> {
    if variable_words.len() != program.variable_count() {
        return Err(BitParallelError::VariableWordLength {
            expected: program.variable_count(),
            actual: variable_words.len(),
        });
    }
    if scratch.len() < program.register_count() {
        return Err(BitParallelError::ScratchLength {
            required: program.register_count(),
            actual: scratch.len(),
        });
    }

    for instruction in program.instructions() {
        match *instruction {
            Instruction::Const { dst, value } => {
                scratch[dst.index()] = match value {
                    TruthConstant::False => 0,
                    TruthConstant::True => u64::MAX,
                };
            }
            Instruction::Var { dst, variable } => {
                scratch[dst.index()] = variable_words[variable.index()];
            }
            Instruction::Not { dst, input } => {
                scratch[dst.index()] = !scratch[input.index()];
            }
            Instruction::And { dst, left, right } => {
                scratch[dst.index()] = scratch[left.index()] & scratch[right.index()];
            }
            Instruction::Or { dst, left, right } => {
                scratch[dst.index()] = scratch[left.index()] | scratch[right.index()];
            }
            Instruction::Implies { dst, left, right } => {
                scratch[dst.index()] = !scratch[left.index()] | scratch[right.index()];
            }
            Instruction::Iff { dst, left, right } => {
                scratch[dst.index()] = !(scratch[left.index()] ^ scratch[right.index()]);
            }
        }
    }

    Ok(scratch[program.result().index()])
}

#[cfg(test)]
mod tests {
    use crate::compiler::compile;
    use crate::parser::parse;
    use crate::symbols::SymbolTable;

    use super::*;

    fn program(source: &str) -> CompiledFormula {
        let mut symbols = SymbolTable::new();
        let expression = parse(source, &mut symbols).expect("test formula should parse");
        compile(&expression, symbols.len()).expect("test formula should compile")
    }

    fn result_word(source: &str, variable_words: &[u64]) -> u64 {
        let program = program(source);
        let mut scratch = vec![0; program.register_count()];
        evaluate_with_scratch(&program, variable_words, &mut scratch)
            .expect("test buffers should fit")
    }

    #[test]
    fn masks_cover_every_boundary_without_shifting_by_64() {
        for lanes in [0, 1, 2, 31, 32, 63, 64] {
            let expected = if lanes == 64 {
                u64::MAX
            } else {
                (1u64 << lanes) - 1
            };
            assert_eq!(active_mask(lanes), Ok(expected));
        }
        assert_eq!(
            active_mask(65),
            Err(BitParallelError::LaneCountTooLarge {
                actual: 65,
                maximum: 64,
            })
        );
    }

    #[test]
    fn executes_every_primitive_instruction_as_a_word_operation() {
        let p = 0b1100u64;
        let q = 0b1010u64;

        assert_eq!(result_word("false", &[]), 0);
        assert_eq!(result_word("true", &[]), u64::MAX);
        assert_eq!(result_word("p", &[p]), p);
        assert_eq!(result_word("!p", &[p]), !p);
        assert_eq!(result_word("p & q", &[p, q]), p & q);
        assert_eq!(result_word("p | q", &[p, q]), p | q);
        assert_eq!(result_word("p -> q", &[p, q]), !p | q);
        assert_eq!(result_word("p <-> q", &[p, q]), !(p ^ q));
    }

    #[test]
    fn variable_words_match_big_endian_scalar_rows_across_blocks() {
        let space = AssignmentSpace::new(2, 8).expect("256 rows fit");
        let mut words = vec![0; 8];

        for (start, lanes) in [
            (0, 31),
            (31, 1),
            (32, 32),
            (63, 64),
            (127, 64),
            (191, 64),
            (255, 1),
        ] {
            let mask = fill_variable_words(space, start, lanes, &mut words)
                .expect("block is within the assignment space");
            assert_eq!(mask, active_mask(lanes).expect("lane count is valid"));

            for lane in 0..lanes {
                let row = start + lane;
                for (variable, word) in words.iter().copied().enumerate() {
                    let shift = space.variable_count() - variable - 1;
                    assert_eq!((word >> lane) & 1, ((row >> shift) & 1) as u64);
                }
            }
        }
    }
}
