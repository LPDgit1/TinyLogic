//! Validated, data-driven semantics for finite truth-functional logics.
//!
//! Syntax and compiled instructions remain independent of this module. A
//! [`FiniteLogic`] maps those structural operations to compact truth values
//! through validated dense lookup tables.

pub mod builtins;
pub mod enumeration;
pub mod finite;

pub use builtins::{builtin_logic, builtin_logics, classical, k3, l3, lp, BUILTIN_LOGIC_IDS};
pub(crate) use enumeration::AssignmentOdometer;
pub use enumeration::{
    checked_assignment_count, fill_assignment, AssignmentEnumerationError, AssignmentSpace,
};
pub use finite::{
    BinaryTable, FiniteLogic, FiniteLogicDefinition, FiniteLogicError, TruthTableCellLocation,
    TruthTableOperator, TruthValueId, UnaryTable, MAX_TRUTH_VALUES,
};
