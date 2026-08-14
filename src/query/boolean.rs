//! Exhaustive queries under classical Boolean semantics.

use std::ops::Range;

use crate::evaluator::{bitparallel, scalar};
use crate::ir::CompiledFormula;
use crate::logic::{AssignmentOdometer, AssignmentSpace, TruthValueId};

use super::{
    default_display_range, plan_exhaustive_space, plan_table_space, try_filled_buffer,
    validate_equivalence_widths, validate_table_range, EquivalenceResult, PreparedEquivalence,
    QueryBufferKind, QueryError, QueryPolicy, TruthTableRow, ValidityResult,
};

const BOOLEAN_VALUE_COUNT: usize = 2;

/// Rows checked scalarly before automatic execution switches to word blocks.
///
/// Release benchmarks showed that complete scans favor bit-parallel execution
/// even for small spaces, while witnesses at row 0 or row 1 favor scalar
/// setup. Auto therefore probes exactly those two earliest rows.
pub const AUTO_SCALAR_PREFIX_ROWS: usize = 2;

/// Explicit Boolean exhaustive-query implementation choice.
///
/// This is independent of [`QueryPolicy`], which governs resource limits
/// rather than execution mechanics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanBackend {
    /// Evaluate one assignment at a time with reusable `bool` registers.
    Scalar,
    /// Evaluate up to 64 assignments at a time with reusable `u64` registers.
    BitParallel,
    /// Probe rows 0 and 1 scalarly, then scan any remainder in word blocks.
    Auto,
}

/// Checks whether `program` is true under every Boolean assignment.
///
/// The first variable is the most significant assignment digit, so any
/// counterexample is stable and reproducible.
pub fn valid(
    program: &CompiledFormula,
    policy: QueryPolicy,
) -> Result<ValidityResult<bool>, QueryError> {
    valid_with_backend(program, policy, BooleanBackend::Auto)
}

/// Checks validity using an explicit exhaustive Boolean backend.
pub fn valid_with_backend(
    program: &CompiledFormula,
    policy: QueryPolicy,
    backend: BooleanBackend,
) -> Result<ValidityResult<bool>, QueryError> {
    let space = plan_exhaustive_space(BOOLEAN_VALUE_COUNT, program.variable_count(), policy)?;
    match backend {
        BooleanBackend::Scalar => valid_scalar(program, space),
        BooleanBackend::BitParallel => valid_bitparallel(program, space),
        BooleanBackend::Auto => valid_auto(program, space),
    }
}

fn valid_scalar(
    program: &CompiledFormula,
    space: AssignmentSpace,
) -> Result<ValidityResult<bool>, QueryError> {
    Ok(find_invalid_scalar(program, space, 0, space.row_count())?.unwrap_or(ValidityResult::Valid))
}

fn find_invalid_scalar(
    program: &CompiledFormula,
    space: AssignmentSpace,
    start_row: usize,
    end_row: usize,
) -> Result<Option<ValidityResult<bool>>, QueryError> {
    debug_assert!(start_row < end_row);
    debug_assert!(end_row <= space.row_count());
    let mut buffers = BooleanBuffers::new(program)?;
    let mut odometer = AssignmentOdometer::new(space, start_row, &mut buffers.digits)?;

    for row_index in start_row..end_row {
        debug_assert_eq!(odometer.current_row(), row_index);
        buffers.sync_assignment();
        let result =
            scalar::evaluate_with_scratch(program, &buffers.assignment, &mut buffers.scratch)?;
        if !result {
            return Ok(Some(ValidityResult::Invalid {
                assignment: buffers.assignment,
                result,
            }));
        }
        if row_index != end_row - 1 {
            let advanced = odometer.advance(&mut buffers.digits);
            debug_assert!(advanced);
        }
    }

    Ok(None)
}

fn valid_auto(
    program: &CompiledFormula,
    space: AssignmentSpace,
) -> Result<ValidityResult<bool>, QueryError> {
    let scalar_end = space.row_count().min(AUTO_SCALAR_PREFIX_ROWS);
    if let Some(result) = find_invalid_scalar(program, space, 0, scalar_end)? {
        return Ok(result);
    }
    if scalar_end == space.row_count() {
        Ok(ValidityResult::Valid)
    } else {
        valid_bitparallel_from(program, space, scalar_end)
    }
}

/// Checks exact Boolean equivalence for a safely prepared formula pair.
pub fn equivalent(
    prepared: &PreparedEquivalence,
    policy: QueryPolicy,
) -> Result<EquivalenceResult<bool>, QueryError> {
    equivalent_with_backend(prepared, policy, BooleanBackend::Auto)
}

/// Checks exact equivalence using an explicit exhaustive Boolean backend.
pub fn equivalent_with_backend(
    prepared: &PreparedEquivalence,
    policy: QueryPolicy,
    backend: BooleanBackend,
) -> Result<EquivalenceResult<bool>, QueryError> {
    let left = prepared.left_program();
    let right = prepared.right_program();
    match backend {
        BooleanBackend::Scalar => equivalent_aligned_slots(left, right, policy),
        BooleanBackend::BitParallel | BooleanBackend::Auto => {
            let variable_count =
                validate_equivalence_widths(left.variable_count(), right.variable_count())?;
            let space = plan_exhaustive_space(BOOLEAN_VALUE_COUNT, variable_count, policy)?;
            match backend {
                BooleanBackend::BitParallel => equivalent_bitparallel_from(left, right, space, 0),
                BooleanBackend::Auto => equivalent_auto(left, right, space),
                BooleanBackend::Scalar => unreachable!("scalar returned before query planning"),
            }
        }
    }
}

/// Low-level slot-aligned equivalence used only after shared-layout preparation.
pub(crate) fn equivalent_aligned_slots(
    left: &CompiledFormula,
    right: &CompiledFormula,
    policy: QueryPolicy,
) -> Result<EquivalenceResult<bool>, QueryError> {
    let variable_count =
        validate_equivalence_widths(left.variable_count(), right.variable_count())?;
    let space = plan_exhaustive_space(BOOLEAN_VALUE_COUNT, variable_count, policy)?;
    equivalent_scalar(left, right, space)
}

fn equivalent_scalar(
    left: &CompiledFormula,
    right: &CompiledFormula,
    space: AssignmentSpace,
) -> Result<EquivalenceResult<bool>, QueryError> {
    Ok(
        find_difference_scalar(left, right, space, 0, space.row_count())?
            .unwrap_or(EquivalenceResult::Equivalent),
    )
}

fn find_difference_scalar(
    left: &CompiledFormula,
    right: &CompiledFormula,
    space: AssignmentSpace,
    start_row: usize,
    end_row: usize,
) -> Result<Option<EquivalenceResult<bool>>, QueryError> {
    debug_assert!(start_row < end_row);
    debug_assert!(end_row <= space.row_count());
    let variable_count = space.variable_count();
    let mut assignment = BooleanAssignment::new(variable_count)?;
    let mut left_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        left.register_count(),
        false,
    )?;
    let mut right_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        right.register_count(),
        false,
    )?;
    let mut odometer = AssignmentOdometer::new(space, start_row, &mut assignment.digits)?;

    for row_index in start_row..end_row {
        debug_assert_eq!(odometer.current_row(), row_index);
        assignment.sync_values();
        let left_result =
            scalar::evaluate_with_scratch(left, &assignment.values, &mut left_scratch)?;
        let right_result =
            scalar::evaluate_with_scratch(right, &assignment.values, &mut right_scratch)?;
        if left_result != right_result {
            return Ok(Some(EquivalenceResult::Different {
                assignment: assignment.values,
                left: left_result,
                right: right_result,
            }));
        }
        if row_index != end_row - 1 {
            let advanced = odometer.advance(&mut assignment.digits);
            debug_assert!(advanced);
        }
    }

    Ok(None)
}

fn equivalent_auto(
    left: &CompiledFormula,
    right: &CompiledFormula,
    space: AssignmentSpace,
) -> Result<EquivalenceResult<bool>, QueryError> {
    let scalar_end = space.row_count().min(AUTO_SCALAR_PREFIX_ROWS);
    if let Some(result) = find_difference_scalar(left, right, space, 0, scalar_end)? {
        return Ok(result);
    }
    if scalar_end == space.row_count() {
        Ok(EquivalenceResult::Equivalent)
    } else {
        equivalent_bitparallel_from(left, right, space, scalar_end)
    }
}

fn valid_bitparallel(
    program: &CompiledFormula,
    space: AssignmentSpace,
) -> Result<ValidityResult<bool>, QueryError> {
    valid_bitparallel_from(program, space, 0)
}

fn valid_bitparallel_from(
    program: &CompiledFormula,
    space: AssignmentSpace,
    mut block_start: usize,
) -> Result<ValidityResult<bool>, QueryError> {
    let mut buffers = BooleanBitParallelBuffers::new(program)?;

    while block_start < space.row_count() {
        let active_lane_count = (space.row_count() - block_start).min(bitparallel::LANES_PER_WORD);
        let active_mask = bitparallel::fill_variable_words(
            space,
            block_start,
            active_lane_count,
            &mut buffers.variable_words,
        )?;
        let result_word = bitparallel::evaluate_with_scratch(
            program,
            &buffers.variable_words,
            &mut buffers.scratch,
        )?;
        let false_lanes = !result_word & active_mask;
        if false_lanes != 0 {
            let lane = false_lanes.trailing_zeros() as usize;
            let row_index = block_start + lane;
            let mut witness = BooleanAssignment::new(space.variable_count())?;
            witness.fill(space, row_index)?;
            return Ok(ValidityResult::Invalid {
                assignment: witness.values,
                result: false,
            });
        }
        block_start += active_lane_count;
    }

    Ok(ValidityResult::Valid)
}

fn equivalent_bitparallel_from(
    left: &CompiledFormula,
    right: &CompiledFormula,
    space: AssignmentSpace,
    mut block_start: usize,
) -> Result<EquivalenceResult<bool>, QueryError> {
    let variable_count = space.variable_count();
    let mut variable_words =
        try_filled_buffer(QueryBufferKind::VariableWords, variable_count, 0u64)?;
    let mut left_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        left.register_count(),
        0u64,
    )?;
    let mut right_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        right.register_count(),
        0u64,
    )?;
    while block_start < space.row_count() {
        let active_lane_count = (space.row_count() - block_start).min(bitparallel::LANES_PER_WORD);
        let active_mask = bitparallel::fill_variable_words(
            space,
            block_start,
            active_lane_count,
            &mut variable_words,
        )?;
        let left_word =
            bitparallel::evaluate_with_scratch(left, &variable_words, &mut left_scratch)?;
        let right_word =
            bitparallel::evaluate_with_scratch(right, &variable_words, &mut right_scratch)?;
        let differing_lanes = (left_word ^ right_word) & active_mask;
        if differing_lanes != 0 {
            let lane = differing_lanes.trailing_zeros() as usize;
            let row_index = block_start + lane;
            let mut witness = BooleanAssignment::new(variable_count)?;
            witness.fill(space, row_index)?;
            return Ok(EquivalenceResult::Different {
                assignment: witness.values,
                left: bit_at(left_word, lane),
                right: bit_at(right_word, lane),
            });
        }
        block_start += active_lane_count;
    }

    Ok(EquivalenceResult::Equivalent)
}

const fn bit_at(word: u64, lane: usize) -> bool {
    (word >> lane) & 1 != 0
}

/// Creates a lazy cursor over the policy's default display range.
///
/// The cursor exposes the complete `total_rows()` separately, so presentation
/// clients can report truncation explicitly and request additional pages.
pub fn truth_table(
    program: &CompiledFormula,
    policy: QueryPolicy,
) -> Result<BooleanTruthTableCursor<'_>, QueryError> {
    BooleanTruthTableCursor::new(program, policy)
}

/// Creates a lazy cursor for an explicit half-open range of complete-table rows.
pub fn truth_table_range(
    program: &CompiledFormula,
    policy: QueryPolicy,
    range: Range<usize>,
) -> Result<BooleanTruthTableCursor<'_>, QueryError> {
    BooleanTruthTableCursor::for_range(program, policy, range)
}

/// Allocation-bounded, pagination-friendly Boolean truth-table traversal.
///
/// Construction allocates one assignment buffer, one base-two digit buffer,
/// and one evaluator register file. [`Self::next_row`] reuses all three and
/// never builds a vector of table rows.
#[derive(Debug)]
pub struct BooleanTruthTableCursor<'program> {
    program: &'program CompiledFormula,
    space: AssignmentSpace,
    selected_start: usize,
    next_row_index: usize,
    end_row_index: usize,
    buffers: BooleanBuffers,
    odometer: Option<AssignmentOdometer>,
}

impl<'program> BooleanTruthTableCursor<'program> {
    /// Creates a cursor spanning at most `policy.default_display_rows` rows.
    pub fn new(
        program: &'program CompiledFormula,
        policy: QueryPolicy,
    ) -> Result<Self, QueryError> {
        let space = plan_table_space(BOOLEAN_VALUE_COUNT, program.variable_count())?;
        let range = default_display_range(space, policy)?;
        Self::from_plan(program, space, range)
    }

    /// Creates a cursor that jumps directly to an explicit row range.
    pub fn for_range(
        program: &'program CompiledFormula,
        policy: QueryPolicy,
        range: Range<usize>,
    ) -> Result<Self, QueryError> {
        let space = plan_table_space(BOOLEAN_VALUE_COUNT, program.variable_count())?;
        let range = validate_table_range(range, space.row_count(), policy)?;
        Self::from_plan(program, space, range)
    }

    fn from_plan(
        program: &'program CompiledFormula,
        space: AssignmentSpace,
        range: Range<usize>,
    ) -> Result<Self, QueryError> {
        let mut buffers = BooleanBuffers::new(program)?;
        let odometer = if range.start < range.end {
            Some(AssignmentOdometer::new(
                space,
                range.start,
                &mut buffers.digits,
            )?)
        } else {
            None
        };
        Ok(Self {
            program,
            space,
            selected_start: range.start,
            next_row_index: range.start,
            end_row_index: range.end,
            buffers,
            odometer,
        })
    }

    /// Returns the row count of the complete truth table.
    #[must_use]
    pub const fn total_rows(&self) -> usize {
        self.space.row_count()
    }

    /// Returns the selected half-open page range.
    #[must_use]
    pub fn selected_range(&self) -> Range<usize> {
        self.selected_start..self.end_row_index
    }

    /// Returns the number of selected rows not yet evaluated.
    #[must_use]
    pub const fn remaining_rows(&self) -> usize {
        self.end_row_index - self.next_row_index
    }

    /// Returns whether rows exist outside the selected range.
    #[must_use]
    pub const fn is_truncated(&self) -> bool {
        self.selected_start != 0 || self.end_row_index != self.space.row_count()
    }

    /// Evaluates and borrows the next row, or returns `None` at page end.
    ///
    /// The returned assignment is backed by a reusable cursor buffer. Drop or
    /// copy the row before calling this method again.
    pub fn next_row(&mut self) -> Result<Option<TruthTableRow<'_, bool>>, QueryError> {
        if self.next_row_index == self.end_row_index {
            return Ok(None);
        }

        let row_index = self.next_row_index;
        let odometer = self
            .odometer
            .as_mut()
            .expect("a non-empty cursor must have sequential assignment state");
        if row_index != self.selected_start {
            let advanced = odometer.advance(&mut self.buffers.digits);
            debug_assert!(advanced);
        }
        debug_assert_eq!(odometer.current_row(), row_index);
        self.buffers.sync_assignment();
        let result = scalar::evaluate_with_scratch(
            self.program,
            &self.buffers.assignment,
            &mut self.buffers.scratch,
        )?;
        self.next_row_index += 1;

        Ok(Some(TruthTableRow {
            row_index,
            assignment: &self.buffers.assignment,
            result,
        }))
    }
}

#[derive(Debug)]
struct BooleanBuffers {
    digits: Vec<TruthValueId>,
    assignment: Vec<bool>,
    scratch: Vec<bool>,
}

impl BooleanBuffers {
    fn new(program: &CompiledFormula) -> Result<Self, QueryError> {
        Ok(Self {
            digits: try_filled_buffer(
                QueryBufferKind::AssignmentDigits,
                program.variable_count(),
                TruthValueId(0),
            )?,
            assignment: try_filled_buffer(
                QueryBufferKind::Assignment,
                program.variable_count(),
                false,
            )?,
            scratch: try_filled_buffer(
                QueryBufferKind::RegisterScratch,
                program.register_count(),
                false,
            )?,
        })
    }

    fn sync_assignment(&mut self) {
        for (target, digit) in self.assignment.iter_mut().zip(&self.digits) {
            *target = digit.0 != 0;
        }
    }
}

#[derive(Debug)]
struct BooleanBitParallelBuffers {
    variable_words: Vec<u64>,
    scratch: Vec<u64>,
}

impl BooleanBitParallelBuffers {
    fn new(program: &CompiledFormula) -> Result<Self, QueryError> {
        Ok(Self {
            variable_words: try_filled_buffer(
                QueryBufferKind::VariableWords,
                program.variable_count(),
                0u64,
            )?,
            scratch: try_filled_buffer(
                QueryBufferKind::RegisterScratch,
                program.register_count(),
                0u64,
            )?,
        })
    }
}

struct BooleanAssignment {
    digits: Vec<TruthValueId>,
    values: Vec<bool>,
}

impl BooleanAssignment {
    fn new(variable_count: usize) -> Result<Self, QueryError> {
        Ok(Self {
            digits: try_filled_buffer(
                QueryBufferKind::AssignmentDigits,
                variable_count,
                TruthValueId(0),
            )?,
            values: try_filled_buffer(QueryBufferKind::Assignment, variable_count, false)?,
        })
    }

    fn fill(&mut self, space: AssignmentSpace, row_index: usize) -> Result<(), QueryError> {
        space.fill_assignment(row_index, &mut self.digits)?;
        self.sync_values();
        Ok(())
    }

    fn sync_values(&mut self) {
        for (target, digit) in self.values.iter_mut().zip(&self.digits) {
            *target = digit.0 != 0;
        }
    }
}
