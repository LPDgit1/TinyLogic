//! Continuous fuzzy semantics and bounded sampling utilities.
//!
//! This backend is deliberately separate from finite [`crate::logic`]. Fuzzy
//! degrees are checked `f64` values in `[0,1]`; they are never represented by
//! finite [`crate::logic::TruthValueId`] values and have no implicit
//! designation threshold.

mod batch;
mod family;
mod grid;

pub use batch::{
    evaluate_batch, evaluate_batch_with_scratch, FuzzyBatchError, MAX_FUZZY_BATCH_ASSIGNMENTS,
    MAX_FUZZY_BATCH_VALUES,
};
pub use family::{
    fuzzy_families, fuzzy_family, validate_fuzzy_value, FuzzyFamily, FuzzyFamilyDefinition,
    FuzzyValueError, FuzzyValueErrorKind, FUZZY_FAMILY_IDS,
};
pub use grid::{
    FuzzySampleBufferKind, FuzzySampleError, FuzzySampleGrid, DEFAULT_FUZZY_1D_RESOLUTION,
    DEFAULT_FUZZY_2D_RESOLUTION, MAX_FUZZY_GRID_POINTS, MAX_FUZZY_GRID_RESOLUTION,
};
