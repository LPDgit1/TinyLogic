//! Core types for validated finite truth-functional semantics.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

use crate::ast::TruthConstant;

/// The largest truth-value domain representable by [`TruthValueId`].
pub const MAX_TRUTH_VALUES: usize = (u8::MAX as usize) + 1;

/// A compact index into a finite logic's ordered truth-value domain.
///
/// IDs are meaningful only together with the [`FiniteLogic`] that declares
/// them. Names and designation remain metadata on that logic rather than part
/// of the hot-path value representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TruthValueId(pub u8);

impl TruthValueId {
    /// Returns this ID as an index into dense metadata or operation tables.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl From<u8> for TruthValueId {
    fn from(value: u8) -> Self {
        Self(value)
    }
}

impl fmt::Display for TruthValueId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Stable identity of one of TinyLogic's primitive truth-table operators.
///
/// Validation errors use this enum instead of presentation strings so clients
/// can select the corresponding matrix directly. The operator set mirrors the
/// semantics-neutral compiled instruction set; it is not an editable or
/// GUI-specific signature model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TruthTableOperator {
    /// Unary negation (`!`).
    Not,
    /// Binary conjunction (`&`).
    And,
    /// Binary disjunction (`|`).
    Or,
    /// Binary implication (`->`).
    Implies,
    /// Binary biconditional (`<->`).
    Iff,
}

impl TruthTableOperator {
    /// All primitive operators in definition-validation order.
    pub const ALL: [Self; 5] = [Self::Not, Self::And, Self::Or, Self::Implies, Self::Iff];

    /// Returns the stable definition-field name used by diagnostics and APIs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Not => "not",
            Self::And => "and",
            Self::Or => "or",
            Self::Implies => "implies",
            Self::Iff => "iff",
        }
    }

    /// Returns the operator's fixed arity.
    #[must_use]
    pub const fn arity(self) -> usize {
        match self {
            Self::Not => 1,
            Self::And | Self::Or | Self::Implies | Self::Iff => 2,
        }
    }
}

impl fmt::Display for TruthTableOperator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Structured location of a result cell in an operator table.
///
/// `flat_index` is the dense runtime-table index. Unary `row` is the input
/// truth-value ID. Binary `row` and `column` are respectively the left and
/// right input truth-value IDs. Keeping both forms lets non-UI clients address
/// the dense table while a future matrix editor can highlight a cell directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TruthTableCellLocation {
    /// A cell in the unary negation table.
    Unary {
        /// Index in the contiguous unary table.
        flat_index: usize,
        /// Input truth-value row.
        row: usize,
    },
    /// A cell in a row-major binary table.
    Binary {
        /// Index in the contiguous row-major binary table.
        flat_index: usize,
        /// Left-input truth-value row.
        row: usize,
        /// Right-input truth-value column.
        column: usize,
    },
}

impl TruthTableCellLocation {
    /// Returns the cell's index in the contiguous runtime table.
    #[must_use]
    pub const fn flat_index(self) -> usize {
        match self {
            Self::Unary { flat_index, .. } | Self::Binary { flat_index, .. } => flat_index,
        }
    }

    /// Returns the input row index.
    #[must_use]
    pub const fn row(self) -> usize {
        match self {
            Self::Unary { row, .. } | Self::Binary { row, .. } => row,
        }
    }

    /// Returns the binary input column, or `None` for a unary table.
    #[must_use]
    pub const fn column(self) -> Option<usize> {
        match self {
            Self::Unary { .. } => None,
            Self::Binary { column, .. } => Some(column),
        }
    }
}

impl fmt::Display for TruthTableCellLocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unary { flat_index, row } => {
                write!(formatter, "entry {flat_index} (row {row})")
            }
            Self::Binary {
                flat_index,
                row,
                column,
            } => write!(formatter, "entry {flat_index} (row {row}, column {column})"),
        }
    }
}

/// An unvalidated, dependency-free description of a finite logic.
///
/// Unary entries are indexed by `value`. Binary entries are row-major and
/// indexed by `left * value_count + right`. Every vector is validated and
/// copied into an executable table by [`FiniteLogic::try_new`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteLogicDefinition {
    /// Stable machine-facing identifier, such as `k3`.
    pub id: String,
    /// Human-readable logic name.
    pub name: String,
    /// Ordered, case-sensitive truth-value names. Their positions define IDs.
    pub value_names: Vec<String>,
    /// Raw values that count as designated. The order is presentation order.
    pub designated: Vec<TruthValueId>,
    /// Interpretation of the syntax-level `false` constant.
    pub false_value: TruthValueId,
    /// Interpretation of the syntax-level `true` constant.
    pub true_value: TruthValueId,
    /// Dense negation table.
    pub not: Vec<TruthValueId>,
    /// Dense conjunction table.
    pub and: Vec<TruthValueId>,
    /// Dense disjunction table.
    pub or: Vec<TruthValueId>,
    /// Dense implication table.
    pub implies: Vec<TruthValueId>,
    /// Dense biconditional table.
    pub iff: Vec<TruthValueId>,
}

/// A validated dense unary truth table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnaryTable {
    entries: Vec<TruthValueId>,
}

impl UnaryTable {
    fn from_validated(entries: Vec<TruthValueId>) -> Self {
        Self { entries }
    }

    /// Returns the exact contiguous table used by the evaluator.
    #[must_use]
    pub fn entries(&self) -> &[TruthValueId] {
        &self.entries
    }

    /// Performs a checked lookup suitable for inspection and analysis code.
    #[must_use]
    pub fn get(&self, value: TruthValueId) -> Option<TruthValueId> {
        self.entries.get(value.index()).copied()
    }

    /// Performs a hot-path lookup for a value already checked against the
    /// owning logic's domain.
    #[inline]
    pub(crate) fn apply(&self, value: TruthValueId) -> TruthValueId {
        self.entries[value.index()]
    }
}

/// A validated dense row-major binary truth table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryTable {
    value_count: usize,
    entries: Vec<TruthValueId>,
}

impl BinaryTable {
    fn from_validated(value_count: usize, entries: Vec<TruthValueId>) -> Self {
        Self {
            value_count,
            entries,
        }
    }

    /// Returns the arity of each row and column in this square table.
    #[must_use]
    pub const fn value_count(&self) -> usize {
        self.value_count
    }

    /// Returns the exact contiguous row-major table used by the evaluator.
    #[must_use]
    pub fn entries(&self) -> &[TruthValueId] {
        &self.entries
    }

    /// Performs a checked lookup suitable for inspection and analysis code.
    #[must_use]
    pub fn get(&self, left: TruthValueId, right: TruthValueId) -> Option<TruthValueId> {
        if left.index() >= self.value_count || right.index() >= self.value_count {
            return None;
        }

        self.entries
            .get(left.index() * self.value_count + right.index())
            .copied()
    }

    /// Performs a hot-path lookup for values already checked against the
    /// owning logic's domain.
    #[inline]
    pub(crate) fn apply(&self, left: TruthValueId, right: TruthValueId) -> TruthValueId {
        self.entries[left.index() * self.value_count + right.index()]
    }
}

/// A fully validated finite truth-functional semantic system.
///
/// Construction validates every metadata reference and every table cell once.
/// Evaluation can then use compact IDs and direct dense-table indexing.
#[derive(Clone, Debug)]
pub struct FiniteLogic {
    id: String,
    name: String,
    value_names: Vec<String>,
    value_by_name: HashMap<String, TruthValueId>,
    designated: Vec<TruthValueId>,
    designated_flags: Vec<bool>,
    false_value: TruthValueId,
    true_value: TruthValueId,
    not: UnaryTable,
    and: BinaryTable,
    or: BinaryTable,
    implies: BinaryTable,
    iff: BinaryTable,
}

impl FiniteLogic {
    /// Validates a raw definition and constructs executable dense tables.
    pub fn try_new(definition: FiniteLogicDefinition) -> Result<Self, FiniteLogicError> {
        validate_nonempty_metadata(&definition)?;

        let value_count = definition.value_names.len();
        if value_count == 0 {
            return Err(FiniteLogicError::NoTruthValues);
        }
        if value_count > MAX_TRUTH_VALUES {
            return Err(FiniteLogicError::TooManyTruthValues {
                count: value_count,
                maximum: MAX_TRUTH_VALUES,
            });
        }

        validate_value_names(&definition.value_names)?;
        validate_designated(&definition.designated, value_count)?;
        validate_constant(TruthConstant::False, definition.false_value, value_count)?;
        validate_constant(TruthConstant::True, definition.true_value, value_count)?;

        validate_table(TruthTableOperator::Not, &definition.not, value_count)?;
        validate_table(TruthTableOperator::And, &definition.and, value_count)?;
        validate_table(TruthTableOperator::Or, &definition.or, value_count)?;
        validate_table(
            TruthTableOperator::Implies,
            &definition.implies,
            value_count,
        )?;
        validate_table(TruthTableOperator::Iff, &definition.iff, value_count)?;

        let value_by_name = definition
            .value_names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let id = u8::try_from(index)
                    .map(TruthValueId)
                    .expect("validated truth-value index must fit in u8");
                (name.clone(), id)
            })
            .collect();

        let mut designated_flags = vec![false; value_count];
        for value in &definition.designated {
            designated_flags[value.index()] = true;
        }

        Ok(Self {
            id: definition.id,
            name: definition.name,
            value_names: definition.value_names,
            value_by_name,
            designated: definition.designated,
            designated_flags,
            false_value: definition.false_value,
            true_value: definition.true_value,
            not: UnaryTable::from_validated(definition.not),
            and: BinaryTable::from_validated(value_count, definition.and),
            or: BinaryTable::from_validated(value_count, definition.or),
            implies: BinaryTable::from_validated(value_count, definition.implies),
            iff: BinaryTable::from_validated(value_count, definition.iff),
        })
    }

    /// Returns the stable machine-facing identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the human-readable logic name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the size of the finite truth-value domain.
    #[must_use]
    pub fn value_count(&self) -> usize {
        self.value_names.len()
    }

    /// Returns all truth-value names in ID order.
    #[must_use]
    pub fn value_names(&self) -> &[String] {
        &self.value_names
    }

    /// Resolves a truth-value ID to its presentation name.
    #[must_use]
    pub fn value_name(&self, value: TruthValueId) -> Option<&str> {
        self.value_names.get(value.index()).map(String::as_str)
    }

    /// Resolves an exact, case-sensitive presentation name to its compact ID.
    #[must_use]
    pub fn value_by_name(&self, name: &str) -> Option<TruthValueId> {
        self.value_by_name.get(name).copied()
    }

    /// Returns whether an ID belongs to this logic's value domain.
    #[must_use]
    pub fn contains_value(&self, value: TruthValueId) -> bool {
        value.index() < self.value_count()
    }

    /// Returns designated values in the definition's presentation order.
    #[must_use]
    pub fn designated_values(&self) -> &[TruthValueId] {
        &self.designated
    }

    /// Returns whether a raw value is designated under this logic.
    ///
    /// An out-of-domain ID is never designated.
    #[must_use]
    pub fn is_designated(&self, value: TruthValueId) -> bool {
        self.designated_flags
            .get(value.index())
            .copied()
            .unwrap_or(false)
    }

    /// Returns the logic-specific interpretation of syntactic `false`.
    #[must_use]
    pub const fn false_value(&self) -> TruthValueId {
        self.false_value
    }

    /// Returns the logic-specific interpretation of syntactic `true`.
    #[must_use]
    pub const fn true_value(&self) -> TruthValueId {
        self.true_value
    }

    /// Interprets a backend-neutral syntax-level truth constant.
    #[must_use]
    pub const fn constant(&self, constant: TruthConstant) -> TruthValueId {
        match constant {
            TruthConstant::False => self.false_value,
            TruthConstant::True => self.true_value,
        }
    }

    /// Returns the exact validated negation table.
    #[must_use]
    pub const fn not_table(&self) -> &UnaryTable {
        &self.not
    }

    /// Returns the exact validated conjunction table.
    #[must_use]
    pub const fn and_table(&self) -> &BinaryTable {
        &self.and
    }

    /// Returns the exact validated disjunction table.
    #[must_use]
    pub const fn or_table(&self) -> &BinaryTable {
        &self.or
    }

    /// Returns the exact validated implication table.
    #[must_use]
    pub const fn implies_table(&self) -> &BinaryTable {
        &self.implies
    }

    /// Returns the exact validated biconditional table.
    #[must_use]
    pub const fn iff_table(&self) -> &BinaryTable {
        &self.iff
    }

    #[inline]
    pub(crate) fn apply_not(&self, value: TruthValueId) -> TruthValueId {
        self.not.apply(value)
    }

    #[inline]
    pub(crate) fn apply_and(&self, left: TruthValueId, right: TruthValueId) -> TruthValueId {
        self.and.apply(left, right)
    }

    #[inline]
    pub(crate) fn apply_or(&self, left: TruthValueId, right: TruthValueId) -> TruthValueId {
        self.or.apply(left, right)
    }

    #[inline]
    pub(crate) fn apply_implies(&self, left: TruthValueId, right: TruthValueId) -> TruthValueId {
        self.implies.apply(left, right)
    }

    #[inline]
    pub(crate) fn apply_iff(&self, left: TruthValueId, right: TruthValueId) -> TruthValueId {
        self.iff.apply(left, right)
    }
}

impl TryFrom<FiniteLogicDefinition> for FiniteLogic {
    type Error = FiniteLogicError;

    fn try_from(definition: FiniteLogicDefinition) -> Result<Self, Self::Error> {
        Self::try_new(definition)
    }
}

/// A precise validation failure in a raw finite-logic definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FiniteLogicError {
    /// The stable machine ID is empty or only whitespace.
    EmptyId,
    /// The human-readable logic name is empty or only whitespace.
    EmptyName,
    /// No truth values were declared.
    NoTruthValues,
    /// The declared domain cannot be represented by compact IDs.
    TooManyTruthValues { count: usize, maximum: usize },
    /// A truth-value presentation name is empty or only whitespace.
    EmptyTruthValueName { index: usize },
    /// Two truth values use the same case-sensitive presentation name.
    DuplicateTruthValueName { name: String },
    /// A designated ID lies outside the declared value domain.
    DesignatedValueOutOfRange {
        value: TruthValueId,
        value_count: usize,
    },
    /// The designated list repeats a value.
    DuplicateDesignatedValue { value: TruthValueId },
    /// A syntax-level constant maps outside the declared value domain.
    ConstantOutOfRange {
        constant: TruthConstant,
        value: TruthValueId,
        value_count: usize,
    },
    /// A unary or binary table has the wrong number of cells.
    TableLength {
        operator: TruthTableOperator,
        expected: usize,
        actual: usize,
    },
    /// A table cell returns an ID outside the declared value domain.
    TableResultOutOfRange {
        operator: TruthTableOperator,
        location: TruthTableCellLocation,
        value: TruthValueId,
        value_count: usize,
    },
}

impl fmt::Display for FiniteLogicError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId => write!(formatter, "logic ID must not be empty"),
            Self::EmptyName => write!(formatter, "logic name must not be empty"),
            Self::NoTruthValues => write!(formatter, "finite logic must declare at least one truth value"),
            Self::TooManyTruthValues { count, maximum } => write!(
                formatter,
                "finite logic declares {count} truth values, but compact IDs support at most {maximum}"
            ),
            Self::EmptyTruthValueName { index } => {
                write!(formatter, "truth value at ID {index} must have a nonempty name")
            }
            Self::DuplicateTruthValueName { name } => {
                write!(formatter, "duplicate truth-value name '{name}'")
            }
            Self::DesignatedValueOutOfRange { value, value_count } => write!(
                formatter,
                "designated truth-value ID {value} is outside the declared range 0..{value_count}"
            ),
            Self::DuplicateDesignatedValue { value } => {
                write!(formatter, "duplicate designated truth-value ID {value}")
            }
            Self::ConstantOutOfRange {
                constant,
                value,
                value_count,
            } => {
                let constant_name = match constant {
                    TruthConstant::False => "false",
                    TruthConstant::True => "true",
                };
                write!(
                    formatter,
                    "{constant_name} maps to truth-value ID {value}, outside the declared range 0..{value_count}"
                )
            }
            Self::TableLength {
                operator,
                expected,
                actual,
            } => write!(
                formatter,
                "truth table '{operator}' requires {expected} entries, found {actual}"
            ),
            Self::TableResultOutOfRange {
                operator,
                location,
                value,
                value_count,
            } => write!(
                formatter,
                "truth table '{operator}' {location} has result ID {value}, outside the declared range 0..{value_count}"
            ),
        }
    }
}

impl Error for FiniteLogicError {}

fn validate_nonempty_metadata(definition: &FiniteLogicDefinition) -> Result<(), FiniteLogicError> {
    if definition.id.trim().is_empty() {
        return Err(FiniteLogicError::EmptyId);
    }
    if definition.name.trim().is_empty() {
        return Err(FiniteLogicError::EmptyName);
    }
    Ok(())
}

fn validate_value_names(value_names: &[String]) -> Result<(), FiniteLogicError> {
    let mut unique = HashSet::with_capacity(value_names.len());
    for (index, name) in value_names.iter().enumerate() {
        if name.trim().is_empty() {
            return Err(FiniteLogicError::EmptyTruthValueName { index });
        }
        if !unique.insert(name.as_str()) {
            return Err(FiniteLogicError::DuplicateTruthValueName { name: name.clone() });
        }
    }
    Ok(())
}

fn validate_designated(
    designated: &[TruthValueId],
    value_count: usize,
) -> Result<(), FiniteLogicError> {
    let mut unique = HashSet::with_capacity(designated.len());
    for &value in designated {
        if value.index() >= value_count {
            return Err(FiniteLogicError::DesignatedValueOutOfRange { value, value_count });
        }
        if !unique.insert(value) {
            return Err(FiniteLogicError::DuplicateDesignatedValue { value });
        }
    }
    Ok(())
}

fn validate_constant(
    constant: TruthConstant,
    value: TruthValueId,
    value_count: usize,
) -> Result<(), FiniteLogicError> {
    if value.index() < value_count {
        Ok(())
    } else {
        Err(FiniteLogicError::ConstantOutOfRange {
            constant,
            value,
            value_count,
        })
    }
}

fn validate_table(
    operator: TruthTableOperator,
    entries: &[TruthValueId],
    value_count: usize,
) -> Result<(), FiniteLogicError> {
    let expected = match operator {
        TruthTableOperator::Not => value_count,
        // `value_count` is at most 256 after validation, so this multiplication
        // is representable on every target currently supported by TinyLogic.
        TruthTableOperator::And
        | TruthTableOperator::Or
        | TruthTableOperator::Implies
        | TruthTableOperator::Iff => value_count * value_count,
    };
    validate_table_length(operator, entries.len(), expected)?;
    validate_table_results(operator, entries, value_count)
}

fn validate_table_length(
    operator: TruthTableOperator,
    actual: usize,
    expected: usize,
) -> Result<(), FiniteLogicError> {
    if actual == expected {
        Ok(())
    } else {
        Err(FiniteLogicError::TableLength {
            operator,
            expected,
            actual,
        })
    }
}

fn validate_table_results(
    operator: TruthTableOperator,
    entries: &[TruthValueId],
    value_count: usize,
) -> Result<(), FiniteLogicError> {
    for (index, &value) in entries.iter().enumerate() {
        if value.index() >= value_count {
            let location = match operator {
                TruthTableOperator::Not => TruthTableCellLocation::Unary {
                    flat_index: index,
                    row: index,
                },
                TruthTableOperator::And
                | TruthTableOperator::Or
                | TruthTableOperator::Implies
                | TruthTableOperator::Iff => TruthTableCellLocation::Binary {
                    flat_index: index,
                    row: index / value_count,
                    column: index % value_count,
                },
            };
            return Err(FiniteLogicError::TableResultOutOfRange {
                operator,
                location,
                value,
                value_count,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u8) -> TruthValueId {
        TruthValueId(value)
    }

    fn valid_definition() -> FiniteLogicDefinition {
        FiniteLogicDefinition {
            id: "test".to_owned(),
            name: "Test logic".to_owned(),
            value_names: vec!["A".to_owned(), "B".to_owned()],
            designated: vec![id(0), id(1)],
            false_value: id(1),
            true_value: id(0),
            not: vec![id(1), id(0)],
            and: vec![id(0), id(1), id(1), id(0)],
            or: vec![id(1), id(0), id(0), id(1)],
            implies: vec![id(0), id(0), id(1), id(0)],
            iff: vec![id(0), id(1), id(1), id(0)],
        }
    }

    #[test]
    fn validated_logic_exposes_metadata_and_dense_tables() {
        let logic = FiniteLogic::try_new(valid_definition()).expect("valid definition");

        assert_eq!(logic.id(), "test");
        assert_eq!(logic.name(), "Test logic");
        assert_eq!(logic.value_count(), 2);
        assert_eq!(logic.value_names(), ["A", "B"]);
        assert_eq!(logic.value_name(id(0)), Some("A"));
        assert_eq!(logic.value_name(id(2)), None);
        assert_eq!(logic.value_by_name("B"), Some(id(1)));
        assert_eq!(logic.value_by_name("b"), None);
        assert!(logic.contains_value(id(1)));
        assert!(!logic.contains_value(id(2)));
        assert_eq!(logic.designated_values(), [id(0), id(1)]);
        assert!(logic.is_designated(id(0)));
        assert!(logic.is_designated(id(1)));
        assert!(!logic.is_designated(id(2)));
        assert_eq!(logic.false_value(), id(1));
        assert_eq!(logic.true_value(), id(0));
        assert_eq!(logic.constant(TruthConstant::False), id(1));
        assert_eq!(logic.constant(TruthConstant::True), id(0));
        assert_eq!(logic.not_table().entries(), [id(1), id(0)]);
        assert_eq!(logic.not_table().get(id(1)), Some(id(0)));
        assert_eq!(logic.not_table().get(id(2)), None);
        assert_eq!(logic.and_table().value_count(), 2);
        assert_eq!(logic.and_table().get(id(1), id(0)), Some(id(1)));
        assert_eq!(logic.and_table().get(id(2), id(0)), None);
    }

    #[test]
    fn empty_designated_set_is_valid_but_duplicates_are_not() {
        let mut definition = valid_definition();
        definition.designated.clear();
        let logic = FiniteLogic::try_new(definition).expect("empty designation is supported");
        assert!(logic.designated_values().is_empty());
        assert!(!logic.is_designated(id(0)));

        let mut definition = valid_definition();
        definition.designated = vec![id(1), id(1)];
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("duplicates must fail"),
            FiniteLogicError::DuplicateDesignatedValue { value: id(1) }
        );
    }

    #[test]
    fn rejects_empty_and_oversized_domains() {
        let mut definition = valid_definition();
        definition.value_names.clear();
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("empty domain must fail"),
            FiniteLogicError::NoTruthValues
        );

        let mut definition = valid_definition();
        definition.value_names = (0..=u8::MAX)
            .map(|value| format!("v{value}"))
            .chain(std::iter::once("overflow".to_owned()))
            .collect();
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("oversized domain must fail"),
            FiniteLogicError::TooManyTruthValues {
                count: MAX_TRUTH_VALUES + 1,
                maximum: MAX_TRUTH_VALUES,
            }
        );
    }

    #[test]
    fn rejects_empty_or_duplicate_metadata() {
        for mutate in [
            |definition: &mut FiniteLogicDefinition| definition.id.clear(),
            |definition: &mut FiniteLogicDefinition| definition.name = "  ".to_owned(),
        ] {
            let mut definition = valid_definition();
            mutate(&mut definition);
            assert!(FiniteLogic::try_new(definition).is_err());
        }

        let mut definition = valid_definition();
        definition.value_names[1].clear();
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("empty value name must fail"),
            FiniteLogicError::EmptyTruthValueName { index: 1 }
        );

        let mut definition = valid_definition();
        definition.value_names[1] = "A".to_owned();
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("duplicate value name must fail"),
            FiniteLogicError::DuplicateTruthValueName {
                name: "A".to_owned()
            }
        );
    }

    #[test]
    fn rejects_out_of_range_metadata_ids() {
        let mut definition = valid_definition();
        definition.designated = vec![id(2)];
        assert_eq!(
            FiniteLogic::try_new(definition).expect_err("invalid designated ID must fail"),
            FiniteLogicError::DesignatedValueOutOfRange {
                value: id(2),
                value_count: 2,
            }
        );

        for constant in [TruthConstant::False, TruthConstant::True] {
            let mut definition = valid_definition();
            match constant {
                TruthConstant::False => definition.false_value = id(2),
                TruthConstant::True => definition.true_value = id(2),
            }
            assert_eq!(
                FiniteLogic::try_new(definition).expect_err("invalid constant ID must fail"),
                FiniteLogicError::ConstantOutOfRange {
                    constant,
                    value: id(2),
                    value_count: 2,
                }
            );
        }
    }

    #[test]
    fn rejects_short_and_long_tables() {
        let mut short_unary = valid_definition();
        short_unary.not.pop();
        assert_eq!(
            FiniteLogic::try_new(short_unary).expect_err("short unary table must fail"),
            FiniteLogicError::TableLength {
                operator: TruthTableOperator::Not,
                expected: 2,
                actual: 1,
            }
        );

        let mut long_unary = valid_definition();
        long_unary.not.push(id(0));
        assert_eq!(
            FiniteLogic::try_new(long_unary).expect_err("long unary table must fail"),
            FiniteLogicError::TableLength {
                operator: TruthTableOperator::Not,
                expected: 2,
                actual: 3,
            }
        );

        let mut short_binary = valid_definition();
        short_binary.and.pop();
        assert_eq!(
            FiniteLogic::try_new(short_binary).expect_err("short binary table must fail"),
            FiniteLogicError::TableLength {
                operator: TruthTableOperator::And,
                expected: 4,
                actual: 3,
            }
        );

        let mut long_binary = valid_definition();
        long_binary.or.push(id(0));
        assert_eq!(
            FiniteLogic::try_new(long_binary).expect_err("long binary table must fail"),
            FiniteLogicError::TableLength {
                operator: TruthTableOperator::Or,
                expected: 4,
                actual: 5,
            }
        );
    }

    #[test]
    fn rejects_out_of_range_table_results() {
        let mut unary = valid_definition();
        unary.not[1] = id(2);
        assert_eq!(
            FiniteLogic::try_new(unary).expect_err("invalid unary result must fail"),
            FiniteLogicError::TableResultOutOfRange {
                operator: TruthTableOperator::Not,
                location: TruthTableCellLocation::Unary {
                    flat_index: 1,
                    row: 1,
                },
                value: id(2),
                value_count: 2,
            }
        );

        let mut binary = valid_definition();
        binary.iff[3] = id(2);
        assert_eq!(
            FiniteLogic::try_new(binary).expect_err("invalid binary result must fail"),
            FiniteLogicError::TableResultOutOfRange {
                operator: TruthTableOperator::Iff,
                location: TruthTableCellLocation::Binary {
                    flat_index: 3,
                    row: 1,
                    column: 1,
                },
                value: id(2),
                value_count: 2,
            }
        );
    }
}
