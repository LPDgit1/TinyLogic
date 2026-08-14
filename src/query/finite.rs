//! Exhaustive queries under any validated finite truth-functional logic.

use std::ops::Range;

use crate::evaluator::finite::evaluate_validated_assignment_with_scratch;
use crate::ir::CompiledFormula;
use crate::logic::{AssignmentOdometer, AssignmentSpace, FiniteLogic, TruthValueId};

use super::{
    default_display_range, plan_exhaustive_space, plan_table_space, try_filled_buffer,
    validate_equivalence_widths, validate_table_range, EquivalenceResult, PreparedEquivalence,
    QueryBufferKind, QueryError, QueryPolicy, TruthTableRow, ValidityResult,
};

/// Checks whether every valuation yields one of `logic`'s designated values.
///
/// An invalid result retains both the raw value and the first deterministic
/// witness assignment. This is significant for many-valued logics where a
/// non-designated value is not necessarily the logic's `false` constant.
pub fn valid(
    program: &CompiledFormula,
    logic: &FiniteLogic,
    policy: QueryPolicy,
) -> Result<ValidityResult<TruthValueId>, QueryError> {
    let space = plan_exhaustive_space(logic.value_count(), program.variable_count(), policy)?;
    let mut assignment = try_filled_buffer(
        QueryBufferKind::Assignment,
        program.variable_count(),
        logic.false_value(),
    )?;
    let mut scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        program.register_count(),
        logic.false_value(),
    )?;
    let mut odometer = AssignmentOdometer::new(space, 0, &mut assignment)?;

    for row_index in 0..space.row_count() {
        debug_assert_eq!(odometer.current_row(), row_index);
        let result =
            evaluate_validated_assignment_with_scratch(program, logic, &assignment, &mut scratch);
        if !logic.is_designated(result) {
            return Ok(ValidityResult::Invalid { assignment, result });
        }
        if row_index != space.row_count() - 1 {
            let advanced = odometer.advance(&mut assignment);
            debug_assert!(advanced);
        }
    }

    Ok(ValidityResult::Valid)
}

/// Checks exact raw-value equivalence for a safely prepared formula pair.
pub fn equivalent(
    prepared: &PreparedEquivalence,
    logic: &FiniteLogic,
    policy: QueryPolicy,
) -> Result<EquivalenceResult<TruthValueId>, QueryError> {
    equivalent_aligned_slots(
        prepared.left_program(),
        prepared.right_program(),
        logic,
        policy,
    )
}

/// Low-level slot-aligned equivalence used only after shared-layout preparation.
pub(crate) fn equivalent_aligned_slots(
    left: &CompiledFormula,
    right: &CompiledFormula,
    logic: &FiniteLogic,
    policy: QueryPolicy,
) -> Result<EquivalenceResult<TruthValueId>, QueryError> {
    let variable_count =
        validate_equivalence_widths(left.variable_count(), right.variable_count())?;
    let space = plan_exhaustive_space(logic.value_count(), variable_count, policy)?;
    let mut assignment = try_filled_buffer(
        QueryBufferKind::Assignment,
        variable_count,
        logic.false_value(),
    )?;
    let mut left_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        left.register_count(),
        logic.false_value(),
    )?;
    let mut right_scratch = try_filled_buffer(
        QueryBufferKind::RegisterScratch,
        right.register_count(),
        logic.false_value(),
    )?;
    let mut odometer = AssignmentOdometer::new(space, 0, &mut assignment)?;

    for row_index in 0..space.row_count() {
        debug_assert_eq!(odometer.current_row(), row_index);
        let left_result =
            evaluate_validated_assignment_with_scratch(left, logic, &assignment, &mut left_scratch);
        let right_result = evaluate_validated_assignment_with_scratch(
            right,
            logic,
            &assignment,
            &mut right_scratch,
        );
        if left_result != right_result {
            return Ok(EquivalenceResult::Different {
                assignment,
                left: left_result,
                right: right_result,
            });
        }
        if row_index != space.row_count() - 1 {
            let advanced = odometer.advance(&mut assignment);
            debug_assert!(advanced);
        }
    }

    Ok(EquivalenceResult::Equivalent)
}

/// Creates a lazy cursor over the policy's default display range.
pub fn truth_table<'a>(
    program: &'a CompiledFormula,
    logic: &'a FiniteLogic,
    policy: QueryPolicy,
) -> Result<FiniteTruthTableCursor<'a>, QueryError> {
    FiniteTruthTableCursor::new(program, logic, policy)
}

/// Creates a lazy cursor for an explicit half-open range of complete-table rows.
pub fn truth_table_range<'a>(
    program: &'a CompiledFormula,
    logic: &'a FiniteLogic,
    policy: QueryPolicy,
    range: Range<usize>,
) -> Result<FiniteTruthTableCursor<'a>, QueryError> {
    FiniteTruthTableCursor::for_range(program, logic, policy, range)
}

/// Allocation-bounded, pagination-friendly finite truth-table traversal.
///
/// One compact assignment and one register file are allocated at construction
/// and reused for every [`Self::next_row`] call. Evaluation uses a crate-only
/// trusted path because `AssignmentSpace` guarantees assignment length and
/// value-domain membership. Public evaluator entry points remain fully checked.
#[derive(Debug)]
pub struct FiniteTruthTableCursor<'query> {
    program: &'query CompiledFormula,
    logic: &'query FiniteLogic,
    space: AssignmentSpace,
    selected_start: usize,
    next_row_index: usize,
    end_row_index: usize,
    assignment: Vec<TruthValueId>,
    scratch: Vec<TruthValueId>,
    odometer: Option<AssignmentOdometer>,
}

impl<'query> FiniteTruthTableCursor<'query> {
    /// Creates a cursor spanning at most `policy.default_display_rows` rows.
    pub fn new(
        program: &'query CompiledFormula,
        logic: &'query FiniteLogic,
        policy: QueryPolicy,
    ) -> Result<Self, QueryError> {
        let space = plan_table_space(logic.value_count(), program.variable_count())?;
        let range = default_display_range(space, policy)?;
        Self::from_plan(program, logic, space, range)
    }

    /// Creates a cursor that jumps directly to an explicit row range.
    pub fn for_range(
        program: &'query CompiledFormula,
        logic: &'query FiniteLogic,
        policy: QueryPolicy,
        range: Range<usize>,
    ) -> Result<Self, QueryError> {
        let space = plan_table_space(logic.value_count(), program.variable_count())?;
        let range = validate_table_range(range, space.row_count(), policy)?;
        Self::from_plan(program, logic, space, range)
    }

    fn from_plan(
        program: &'query CompiledFormula,
        logic: &'query FiniteLogic,
        space: AssignmentSpace,
        range: Range<usize>,
    ) -> Result<Self, QueryError> {
        let mut assignment = try_filled_buffer(
            QueryBufferKind::Assignment,
            program.variable_count(),
            logic.false_value(),
        )?;
        let odometer = if range.start < range.end {
            Some(AssignmentOdometer::new(
                space,
                range.start,
                &mut assignment,
            )?)
        } else {
            None
        };
        Ok(Self {
            program,
            logic,
            space,
            selected_start: range.start,
            next_row_index: range.start,
            end_row_index: range.end,
            assignment,
            scratch: try_filled_buffer(
                QueryBufferKind::RegisterScratch,
                program.register_count(),
                logic.false_value(),
            )?,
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
    pub fn next_row(&mut self) -> Result<Option<TruthTableRow<'_, TruthValueId>>, QueryError> {
        if self.next_row_index == self.end_row_index {
            return Ok(None);
        }

        let row_index = self.next_row_index;
        let odometer = self
            .odometer
            .as_mut()
            .expect("a non-empty cursor must have sequential assignment state");
        if row_index != self.selected_start {
            let advanced = odometer.advance(&mut self.assignment);
            debug_assert!(advanced);
        }
        debug_assert_eq!(odometer.current_row(), row_index);
        let result = evaluate_validated_assignment_with_scratch(
            self.program,
            self.logic,
            &self.assignment,
            &mut self.scratch,
        );
        self.next_row_index += 1;

        Ok(Some(TruthTableRow {
            row_index,
            assignment: &self.assignment,
            result,
        }))
    }
}
