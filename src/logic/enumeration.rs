//! Deterministic, overflow-safe enumeration of finite assignments.

use std::error::Error;
use std::fmt;

use super::finite::{TruthValueId, MAX_TRUTH_VALUES};

/// A failure to size or materialize a finite assignment space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssignmentEnumerationError {
    /// A base-zero assignment domain is undefined.
    NoTruthValues,
    /// The assignment domain cannot be represented by [`TruthValueId`].
    TooManyTruthValues { count: usize, maximum: usize },
    /// `value_count ^ variable_count` does not fit in `usize`.
    AssignmentCountOverflow {
        value_count: usize,
        variable_count: usize,
    },
    /// The caller-provided assignment buffer has the wrong number of slots.
    AssignmentLength { expected: usize, actual: usize },
    /// A requested row lies outside the assignment space.
    RowOutOfRange { row: usize, assignment_count: usize },
}

impl fmt::Display for AssignmentEnumerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTruthValues => write!(formatter, "cannot enumerate assignments over zero truth values"),
            Self::TooManyTruthValues { count, maximum } => write!(
                formatter,
                "cannot enumerate a domain of {count} truth values; compact IDs support at most {maximum}"
            ),
            Self::AssignmentCountOverflow {
                value_count,
                variable_count,
            } => write!(
                formatter,
                "assignment count {value_count}^{variable_count} does not fit this platform"
            ),
            Self::AssignmentLength { expected, actual } => write!(
                formatter,
                "assignment buffer has length {actual}; expected {expected}"
            ),
            Self::RowOutOfRange {
                row,
                assignment_count,
            } => write!(
                formatter,
                "assignment row {row} is outside the range 0..{assignment_count}"
            ),
        }
    }
}

impl Error for AssignmentEnumerationError {}

/// A validated finite assignment space with a precomputed row count.
///
/// Rows are numbered in deterministic base-`value_count` order. The first
/// variable is the most significant digit, so it changes slowest. Constructing
/// the space validates the truth-value cardinality and computes
/// `value_count ^ variable_count` with checked arithmetic exactly once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssignmentSpace {
    value_count: usize,
    variable_count: usize,
    row_count: usize,
}

impl AssignmentSpace {
    /// Creates a validated assignment space.
    pub fn new(
        value_count: usize,
        variable_count: usize,
    ) -> Result<Self, AssignmentEnumerationError> {
        validate_value_count(value_count)?;
        let row_count = checked_power(value_count, variable_count).ok_or(
            AssignmentEnumerationError::AssignmentCountOverflow {
                value_count,
                variable_count,
            },
        )?;

        Ok(Self {
            value_count,
            variable_count,
            row_count,
        })
    }

    /// Returns the number of available truth values.
    #[inline]
    pub const fn value_count(self) -> usize {
        self.value_count
    }

    /// Returns the number of variables in each assignment.
    #[inline]
    pub const fn variable_count(self) -> usize {
        self.variable_count
    }

    /// Returns the precomputed number of assignment rows.
    #[inline]
    pub const fn row_count(self) -> usize {
        self.row_count
    }

    /// Decodes one row into a caller-owned assignment buffer.
    ///
    /// The buffer must contain exactly [`Self::variable_count`] slots. All
    /// validation happens before the buffer is written, so errors leave it
    /// unchanged. Successful calls perform no allocation and do not recompute
    /// the size of the assignment space.
    pub fn fill_assignment(
        self,
        row: usize,
        assignment: &mut [TruthValueId],
    ) -> Result<(), AssignmentEnumerationError> {
        if assignment.len() != self.variable_count {
            return Err(AssignmentEnumerationError::AssignmentLength {
                expected: self.variable_count,
                actual: assignment.len(),
            });
        }
        if row >= self.row_count {
            return Err(AssignmentEnumerationError::RowOutOfRange {
                row,
                assignment_count: self.row_count,
            });
        }

        let mut remaining = row;
        for value in assignment.iter_mut().rev() {
            let digit = remaining % self.value_count;
            *value = TruthValueId(
                u8::try_from(digit).expect("validated assignment digit must fit in u8"),
            );
            remaining /= self.value_count;
        }
        Ok(())
    }
}

/// Sequential assignment state initialized by one random-access decode.
///
/// This crate-internal mechanism exists alongside [`AssignmentSpace`] rather
/// than replacing it. Queries can jump directly to an arbitrary page start,
/// then increment the caller-owned compact assignment in place without
/// division or per-row allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AssignmentOdometer {
    space: AssignmentSpace,
    current_row: usize,
}

impl AssignmentOdometer {
    pub(crate) fn new(
        space: AssignmentSpace,
        start_row: usize,
        assignment: &mut [TruthValueId],
    ) -> Result<Self, AssignmentEnumerationError> {
        space.fill_assignment(start_row, assignment)?;
        Ok(Self {
            space,
            current_row: start_row,
        })
    }

    pub(crate) const fn current_row(self) -> usize {
        self.current_row
    }

    /// Advances to the next row, returning `false` at the final assignment.
    pub(crate) fn advance(&mut self, assignment: &mut [TruthValueId]) -> bool {
        debug_assert_eq!(assignment.len(), self.space.variable_count());
        if self.current_row == self.space.row_count() - 1 {
            return false;
        }

        for value in assignment.iter_mut().rev() {
            debug_assert!(value.index() < self.space.value_count());
            let next = value.index() + 1;
            if next < self.space.value_count() {
                value.0 =
                    u8::try_from(next).expect("validated compact assignment value must fit in u8");
                self.current_row += 1;
                return true;
            }
            value.0 = 0;
        }

        unreachable!("a non-final assignment must have a digit that can advance")
    }
}

/// Computes `value_count ^ variable_count` without overflow.
///
/// This function imposes no query-policy budget. Callers such as the CLI can
/// compare the returned count with their own maximum before enumeration.
pub fn checked_assignment_count(
    value_count: usize,
    variable_count: usize,
) -> Result<usize, AssignmentEnumerationError> {
    AssignmentSpace::new(value_count, variable_count).map(AssignmentSpace::row_count)
}

/// Fills `assignment` with one deterministic base-`value_count` valuation.
///
/// The first slot is the most significant digit and the final slot changes
/// fastest. Thus a three-valued, two-variable space is enumerated as `00`,
/// `01`, `02`, `10`, ..., `22`.
///
/// This compatibility helper constructs a space for one conversion. Repeated
/// callers should retain an [`AssignmentSpace`] so the checked row count is
/// computed only once.
pub fn fill_assignment(
    row: usize,
    value_count: usize,
    assignment: &mut [TruthValueId],
) -> Result<(), AssignmentEnumerationError> {
    AssignmentSpace::new(value_count, assignment.len())?.fill_assignment(row, assignment)
}

fn validate_value_count(value_count: usize) -> Result<(), AssignmentEnumerationError> {
    if value_count == 0 {
        Err(AssignmentEnumerationError::NoTruthValues)
    } else if value_count > MAX_TRUTH_VALUES {
        Err(AssignmentEnumerationError::TooManyTruthValues {
            count: value_count,
            maximum: MAX_TRUTH_VALUES,
        })
    } else {
        Ok(())
    }
}

fn checked_power(mut base: usize, mut exponent: usize) -> Option<usize> {
    let mut result = 1usize;
    while exponent != 0 {
        if exponent & 1 == 1 {
            result = result.checked_mul(base)?;
        }
        exponent >>= 1;
        if exponent != 0 {
            base = base.checked_mul(base)?;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignment_counts_are_checked_without_a_policy_limit() {
        assert_eq!(checked_assignment_count(2, 0), Ok(1));
        assert_eq!(checked_assignment_count(3, 4), Ok(81));
        assert_eq!(checked_assignment_count(4, 5), Ok(1_024));
        assert_eq!(checked_assignment_count(1, usize::MAX), Ok(1));
        assert_eq!(
            checked_assignment_count(0, 3),
            Err(AssignmentEnumerationError::NoTruthValues)
        );
        assert_eq!(
            checked_assignment_count(MAX_TRUTH_VALUES + 1, 1),
            Err(AssignmentEnumerationError::TooManyTruthValues {
                count: MAX_TRUTH_VALUES + 1,
                maximum: MAX_TRUTH_VALUES,
            })
        );
        assert_eq!(
            checked_assignment_count(2, usize::BITS as usize),
            Err(AssignmentEnumerationError::AssignmentCountOverflow {
                value_count: 2,
                variable_count: usize::BITS as usize,
            })
        );
    }

    #[test]
    fn assignment_space_exposes_its_validated_dimensions() {
        let space = AssignmentSpace::new(3, 4).expect("3^4 is representable");
        assert_eq!(space.value_count(), 3);
        assert_eq!(space.variable_count(), 4);
        assert_eq!(space.row_count(), 81);
    }

    #[test]
    fn base_three_rows_are_deterministic_and_most_significant_first() {
        let expected = [
            [0, 0],
            [0, 1],
            [0, 2],
            [1, 0],
            [1, 1],
            [1, 2],
            [2, 0],
            [2, 1],
            [2, 2],
        ];
        let mut assignment = [TruthValueId(99); 2];

        for (row, expected_digits) in expected.into_iter().enumerate() {
            fill_assignment(row, 3, &mut assignment).expect("row is in range");
            assert_eq!(
                assignment,
                expected_digits.map(TruthValueId),
                "unexpected assignment at row {row}"
            );
        }
    }

    #[test]
    fn assignment_space_preserves_most_significant_first_order() {
        let space = AssignmentSpace::new(3, 2).expect("small assignment space");
        let expected = [
            [0, 0],
            [0, 1],
            [0, 2],
            [1, 0],
            [1, 1],
            [1, 2],
            [2, 0],
            [2, 1],
            [2, 2],
        ];
        let mut assignment = [TruthValueId(99); 2];

        for (row, expected_digits) in expected.into_iter().enumerate() {
            space
                .fill_assignment(row, &mut assignment)
                .expect("row is in range");
            assert_eq!(assignment, expected_digits.map(TruthValueId));
        }
    }

    #[test]
    fn zero_variable_space_has_exactly_one_empty_assignment() {
        let mut assignment = [];
        assert_eq!(fill_assignment(0, 3, &mut assignment), Ok(()));
        assert_eq!(
            fill_assignment(1, 3, &mut assignment),
            Err(AssignmentEnumerationError::RowOutOfRange {
                row: 1,
                assignment_count: 1,
            })
        );
    }

    #[test]
    fn assignment_space_supports_zero_variables() {
        let space = AssignmentSpace::new(256, 0).expect("every nonempty base has one empty row");
        assert_eq!(space.row_count(), 1);

        let mut assignment = [];
        assert_eq!(space.fill_assignment(0, &mut assignment), Ok(()));
        assert_eq!(
            space.fill_assignment(1, &mut assignment),
            Err(AssignmentEnumerationError::RowOutOfRange {
                row: 1,
                assignment_count: 1,
            })
        );
    }

    #[test]
    fn assignment_space_supports_all_256_compact_values() {
        let space = AssignmentSpace::new(256, 1).expect("maximum compact domain");
        assert_eq!(space.row_count(), 256);

        let mut assignment = [TruthValueId(0)];
        space
            .fill_assignment(255, &mut assignment)
            .expect("last compact value is in range");
        assert_eq!(assignment, [TruthValueId(255)]);
    }

    #[test]
    fn assignment_space_rejects_invalid_bases_and_overflow() {
        assert_eq!(
            AssignmentSpace::new(0, 0),
            Err(AssignmentEnumerationError::NoTruthValues)
        );
        assert_eq!(
            AssignmentSpace::new(MAX_TRUTH_VALUES + 1, 0),
            Err(AssignmentEnumerationError::TooManyTruthValues {
                count: MAX_TRUTH_VALUES + 1,
                maximum: MAX_TRUTH_VALUES,
            })
        );
        assert_eq!(
            AssignmentSpace::new(2, usize::BITS as usize),
            Err(AssignmentEnumerationError::AssignmentCountOverflow {
                value_count: 2,
                variable_count: usize::BITS as usize,
            })
        );
    }

    #[test]
    fn assignment_space_rejects_wrong_buffer_length_without_mutation() {
        let space = AssignmentSpace::new(3, 2).expect("small assignment space");
        let mut assignment = [TruthValueId(77); 3];

        assert_eq!(
            space.fill_assignment(0, &mut assignment),
            Err(AssignmentEnumerationError::AssignmentLength {
                expected: 2,
                actual: 3,
            })
        );
        assert_eq!(assignment, [TruthValueId(77); 3]);
    }

    #[test]
    fn assignment_space_rejects_out_of_range_rows_without_mutation() {
        let space = AssignmentSpace::new(3, 2).expect("small assignment space");
        let mut assignment = [TruthValueId(77); 2];

        assert_eq!(
            space.fill_assignment(space.row_count(), &mut assignment),
            Err(AssignmentEnumerationError::RowOutOfRange {
                row: 9,
                assignment_count: 9,
            })
        );
        assert_eq!(assignment, [TruthValueId(77); 2]);
    }

    #[test]
    fn odometer_matches_random_access_rows_from_an_arbitrary_start() {
        for (value_count, variable_count, start_row) in [(2, 10, 517), (3, 7, 1_003), (4, 4, 127)] {
            let space = AssignmentSpace::new(value_count, variable_count)
                .expect("test assignment space should fit");
            let mut sequential = vec![TruthValueId(0); variable_count];
            let mut expected = vec![TruthValueId(0); variable_count];
            let mut odometer = AssignmentOdometer::new(space, start_row, &mut sequential)
                .expect("arbitrary start row should decode directly");

            for row in start_row..space.row_count() {
                space
                    .fill_assignment(row, &mut expected)
                    .expect("comparison row should decode");
                assert_eq!(odometer.current_row(), row);
                assert_eq!(sequential, expected, "base {value_count}, row {row}");
                assert_eq!(
                    odometer.advance(&mut sequential),
                    row + 1 < space.row_count()
                );
            }
        }
    }

    #[test]
    fn zero_variable_odometer_has_one_empty_row() {
        let space = AssignmentSpace::new(3, 0).expect("empty assignment space should fit");
        let mut assignment = [];
        let mut odometer = AssignmentOdometer::new(space, 0, &mut assignment)
            .expect("the empty row should initialize");

        assert_eq!(odometer.current_row(), 0);
        assert!(!odometer.advance(&mut assignment));
        assert!(assignment.is_empty());
    }

    #[test]
    fn row_bounds_are_reported_before_mutation() {
        let mut assignment = [TruthValueId(7); 2];
        assert_eq!(
            fill_assignment(9, 3, &mut assignment),
            Err(AssignmentEnumerationError::RowOutOfRange {
                row: 9,
                assignment_count: 9,
            })
        );
        assert_eq!(assignment, [TruthValueId(7); 2]);
    }
}
