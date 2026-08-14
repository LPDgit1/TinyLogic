//! Deterministic bounded sampling of one- and two-dimensional fuzzy slices.

use std::error::Error;
use std::fmt;

use crate::evaluator::fuzzy::{
    evaluate_validated_assignment_with_scratch, validate_scratch, FuzzyEvaluationError,
};
use crate::fuzzy::{validate_fuzzy_value, FuzzyFamily, FuzzyValueError};
use crate::ir::CompiledFormula;
use crate::symbols::SymbolId;

/// Default inclusive endpoint sampling for a one-variable curve.
pub const DEFAULT_FUZZY_1D_RESOLUTION: usize = 201;

/// Default resolution of each axis in a two-variable heatmap.
pub const DEFAULT_FUZZY_2D_RESOLUTION: usize = 101;

/// Hard maximum resolution of each sampled axis.
pub const MAX_FUZZY_GRID_RESOLUTION: usize = 201;

/// Hard maximum number of points in one sampled grid.
pub const MAX_FUZZY_GRID_POINTS: usize = MAX_FUZZY_GRID_RESOLUTION * MAX_FUZZY_GRID_RESOLUTION;

/// The role of a grid-owned allocation that could not be reserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuzzySampleBufferKind {
    Assignment,
    RegisterScratch,
    Output,
}

impl fmt::Display for FuzzySampleBufferKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Assignment => "assignment",
            Self::RegisterScratch => "register-scratch",
            Self::Output => "sample-output",
        })
    }
}

/// A malformed, incompatible, or unrepresentable fuzzy sample request.
#[derive(Clone, Debug, PartialEq)]
pub enum FuzzySampleError {
    NoVariables,
    VariableOutOfRange {
        variable: SymbolId,
        variable_count: usize,
    },
    DuplicateAxes {
        variable: SymbolId,
    },
    ResolutionOutOfRange {
        actual: usize,
        minimum: usize,
        maximum: usize,
    },
    FixedValue(FuzzyValueError),
    ProgramVariableCount {
        expected: usize,
        actual: usize,
    },
    AssignmentBufferLength {
        expected: usize,
        actual: usize,
    },
    OutputLength {
        expected: usize,
        actual: usize,
    },
    PointOutOfRange {
        index: usize,
        point_count: usize,
    },
    BufferAllocation {
        buffer: FuzzySampleBufferKind,
        requested: usize,
    },
    Evaluation(FuzzyEvaluationError),
}

impl fmt::Display for FuzzySampleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVariables => write!(formatter, "a fuzzy sample grid requires at least one variable"),
            Self::VariableOutOfRange {
                variable,
                variable_count,
            } => write!(
                formatter,
                "sample axis variable {} is outside the assignment range 0..{variable_count}",
                variable.0
            ),
            Self::DuplicateAxes { variable } => write!(
                formatter,
                "fuzzy sample axes must be distinct; variable {} was selected twice",
                variable.0
            ),
            Self::ResolutionOutOfRange {
                actual,
                minimum,
                maximum,
            } => write!(
                formatter,
                "fuzzy grid resolution {actual} is outside the supported range {minimum}..={maximum}"
            ),
            Self::FixedValue(error) => write!(formatter, "invalid fixed fuzzy assignment: {error}"),
            Self::ProgramVariableCount { expected, actual } => write!(
                formatter,
                "sample grid has {expected} variable slots, but the compiled formula requires {actual}"
            ),
            Self::AssignmentBufferLength { expected, actual } => write!(
                formatter,
                "sample assignment buffer has {actual} slots; exactly {expected} are required"
            ),
            Self::OutputLength { expected, actual } => write!(
                formatter,
                "sample output has {actual} slots; exactly {expected} are required"
            ),
            Self::PointOutOfRange { index, point_count } => write!(
                formatter,
                "sample point {index} is outside the range 0..{point_count}"
            ),
            Self::BufferAllocation { buffer, requested } => write!(
                formatter,
                "could not allocate the {buffer} fuzzy sample buffer with {requested} elements"
            ),
            Self::Evaluation(error) => write!(formatter, "fuzzy sample evaluation failed: {error}"),
        }
    }
}

impl Error for FuzzySampleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::FixedValue(error) => Some(error),
            Self::Evaluation(error) => Some(error),
            Self::NoVariables
            | Self::VariableOutOfRange { .. }
            | Self::DuplicateAxes { .. }
            | Self::ResolutionOutOfRange { .. }
            | Self::ProgramVariableCount { .. }
            | Self::AssignmentBufferLength { .. }
            | Self::OutputLength { .. }
            | Self::PointOutOfRange { .. }
            | Self::BufferAllocation { .. } => None,
        }
    }
}

impl From<FuzzyEvaluationError> for FuzzySampleError {
    fn from(error: FuzzyEvaluationError) -> Self {
        Self::Evaluation(error)
    }
}

/// A validated finite sample of a one- or two-dimensional fuzzy slice.
///
/// This type describes sampled exploration only. It does not claim exhaustive
/// truth over the continuous domain `[0,1]`.
#[derive(Clone, Debug, PartialEq)]
pub struct FuzzySampleGrid {
    x_variable: SymbolId,
    y_variable: Option<SymbolId>,
    fixed_assignment: Vec<f64>,
    resolution: usize,
}

impl FuzzySampleGrid {
    /// Creates a checked grid with one shared per-axis resolution.
    pub fn new(
        x_variable: SymbolId,
        y_variable: Option<SymbolId>,
        fixed_assignment: Vec<f64>,
        resolution: usize,
    ) -> Result<Self, FuzzySampleError> {
        let variable_count = fixed_assignment.len();
        if variable_count == 0 {
            return Err(FuzzySampleError::NoVariables);
        }
        validate_axis(x_variable, variable_count)?;
        if let Some(y_variable) = y_variable {
            validate_axis(y_variable, variable_count)?;
            if y_variable == x_variable {
                return Err(FuzzySampleError::DuplicateAxes {
                    variable: x_variable,
                });
            }
        }
        if !(2..=MAX_FUZZY_GRID_RESOLUTION).contains(&resolution) {
            return Err(FuzzySampleError::ResolutionOutOfRange {
                actual: resolution,
                minimum: 2,
                maximum: MAX_FUZZY_GRID_RESOLUTION,
            });
        }
        for (index, value) in fixed_assignment.iter().copied().enumerate() {
            validate_fuzzy_value(index, value).map_err(FuzzySampleError::FixedValue)?;
        }
        Ok(Self {
            x_variable,
            y_variable,
            fixed_assignment,
            resolution,
        })
    }

    /// Creates the default 201-point one-dimensional sample.
    pub fn one_dimensional(
        x_variable: SymbolId,
        fixed_assignment: Vec<f64>,
    ) -> Result<Self, FuzzySampleError> {
        Self::new(
            x_variable,
            None,
            fixed_assignment,
            DEFAULT_FUZZY_1D_RESOLUTION,
        )
    }

    /// Creates the default 101 by 101 two-dimensional sample.
    pub fn two_dimensional(
        x_variable: SymbolId,
        y_variable: SymbolId,
        fixed_assignment: Vec<f64>,
    ) -> Result<Self, FuzzySampleError> {
        Self::new(
            x_variable,
            Some(y_variable),
            fixed_assignment,
            DEFAULT_FUZZY_2D_RESOLUTION,
        )
    }

    #[must_use]
    pub const fn x_variable(&self) -> SymbolId {
        self.x_variable
    }

    #[must_use]
    pub const fn y_variable(&self) -> Option<SymbolId> {
        self.y_variable
    }

    #[must_use]
    pub fn fixed_assignment(&self) -> &[f64] {
        &self.fixed_assignment
    }

    #[must_use]
    pub const fn resolution(&self) -> usize {
        self.resolution
    }

    #[must_use]
    pub const fn dimension(&self) -> usize {
        if self.y_variable.is_some() {
            2
        } else {
            1
        }
    }

    #[must_use]
    pub const fn point_count(&self) -> usize {
        if self.y_variable.is_some() {
            self.resolution * self.resolution
        } else {
            self.resolution
        }
    }

    /// Returns the unit-interval coordinates for one row-major sample point.
    ///
    /// In two dimensions x changes fastest and y changes slowest.
    pub fn coordinates(&self, index: usize) -> Result<(f64, Option<f64>), FuzzySampleError> {
        if index >= self.point_count() {
            return Err(FuzzySampleError::PointOutOfRange {
                index,
                point_count: self.point_count(),
            });
        }
        Ok(self.coordinates_unchecked(index))
    }

    /// Samples into newly allocated contiguous result storage.
    pub fn sample(
        &self,
        program: &CompiledFormula,
        family: FuzzyFamily,
    ) -> Result<Vec<f64>, FuzzySampleError> {
        validate_program_width(self, program)?;
        let mut assignment = try_filled(
            FuzzySampleBufferKind::Assignment,
            self.fixed_assignment.len(),
            0.0,
        )?;
        let mut scratch = try_filled(
            FuzzySampleBufferKind::RegisterScratch,
            program.register_count(),
            0.0,
        )?;
        let mut output = try_filled(FuzzySampleBufferKind::Output, self.point_count(), 0.0)?;
        self.sample_into(program, family, &mut assignment, &mut scratch, &mut output)?;
        Ok(output)
    }

    /// Samples with caller-owned assignment, register, and output buffers.
    ///
    /// All validation precedes output mutation. The point loop allocates
    /// nothing and reuses both working buffers.
    pub fn sample_into(
        &self,
        program: &CompiledFormula,
        family: FuzzyFamily,
        assignment: &mut [f64],
        scratch: &mut [f64],
        output: &mut [f64],
    ) -> Result<(), FuzzySampleError> {
        validate_program_width(self, program)?;
        if assignment.len() != self.fixed_assignment.len() {
            return Err(FuzzySampleError::AssignmentBufferLength {
                expected: self.fixed_assignment.len(),
                actual: assignment.len(),
            });
        }
        if output.len() != self.point_count() {
            return Err(FuzzySampleError::OutputLength {
                expected: self.point_count(),
                actual: output.len(),
            });
        }
        validate_scratch(scratch, program.register_count())?;

        assignment.copy_from_slice(&self.fixed_assignment);
        for (index, result) in output.iter_mut().enumerate() {
            let (x, y) = self.coordinates_unchecked(index);
            assignment[self.x_variable.index()] = x;
            if let (Some(y_variable), Some(y)) = (self.y_variable, y) {
                assignment[y_variable.index()] = y;
            }
            *result =
                evaluate_validated_assignment_with_scratch(program, family, assignment, scratch);
        }
        Ok(())
    }

    fn coordinates_unchecked(&self, index: usize) -> (f64, Option<f64>) {
        let denominator = (self.resolution - 1) as f64;
        if self.y_variable.is_some() {
            let x_index = index % self.resolution;
            let y_index = index / self.resolution;
            (
                x_index as f64 / denominator,
                Some(y_index as f64 / denominator),
            )
        } else {
            (index as f64 / denominator, None)
        }
    }
}

fn validate_axis(variable: SymbolId, variable_count: usize) -> Result<(), FuzzySampleError> {
    if variable.index() < variable_count {
        Ok(())
    } else {
        Err(FuzzySampleError::VariableOutOfRange {
            variable,
            variable_count,
        })
    }
}

fn validate_program_width(
    grid: &FuzzySampleGrid,
    program: &CompiledFormula,
) -> Result<(), FuzzySampleError> {
    if program.variable_count() == grid.fixed_assignment.len() {
        Ok(())
    } else {
        Err(FuzzySampleError::ProgramVariableCount {
            expected: grid.fixed_assignment.len(),
            actual: program.variable_count(),
        })
    }
}

fn try_filled<T: Clone>(
    buffer: FuzzySampleBufferKind,
    requested: usize,
    value: T,
) -> Result<Vec<T>, FuzzySampleError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(requested)
        .map_err(|_| FuzzySampleError::BufferAllocation { buffer, requested })?;
    values.resize(requested, value);
    Ok(values)
}
