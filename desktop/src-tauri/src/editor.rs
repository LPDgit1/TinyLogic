//! Stable-identity draft model for the visual finite-logic matrix editor.
//!
//! Runtime [`TruthValueId`] values are dense positions. Editor values instead
//! use [`ValueKey`] identities so changing their visual order cannot change
//! the operation represented by any matrix cell.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};
use tinylogic::logic::{
    builtin_logic, FiniteLogic, FiniteLogicDefinition, FiniteLogicError, TruthTableOperator,
    TruthValueId, MAX_TRUTH_VALUES,
};

const BINARY_OPERATORS: [TruthTableOperator; 4] = [
    TruthTableOperator::And,
    TruthTableOperator::Or,
    TruthTableOperator::Implies,
    TruthTableOperator::Iff,
];

/// Stable identity of a truth value inside one editable logic.
///
/// A key is never reused by that draft. It remains unchanged by rename and
/// reorder operations and is intentionally distinct from dense runtime IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ValueKey(u64);

impl ValueKey {
    /// Reconstructs a stable key read from a validated local file.
    #[must_use]
    pub(crate) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the opaque numeric representation used at the DTO boundary.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ValueKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "value-{}", self.0)
    }
}

/// Editable presentation and designation metadata for one stable value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditableTruthValue {
    key: ValueKey,
    name: String,
    designated: bool,
}

impl EditableTruthValue {
    /// Returns the stable editor identity.
    #[must_use]
    pub const fn key(&self) -> ValueKey {
        self.key
    }

    /// Returns the current presentation name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether the value is currently designated.
    #[must_use]
    pub const fn is_designated(&self) -> bool {
        self.designated
    }
}

/// Syntax-level constant whose editor mapping is being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditableConstant {
    /// The `false` syntax constant.
    False,
    /// The `true` syntax constant.
    True,
}

impl fmt::Display for EditableConstant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::False => formatter.write_str("false"),
            Self::True => formatter.write_str("true"),
        }
    }
}

/// Stable matrix coordinate suitable for highlighting an invalid draft cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditableCellLocation {
    /// Primitive operator owning the cell.
    pub operator: TruthTableOperator,
    /// Unary input or binary left-input row.
    pub row: ValueKey,
    /// Binary right-input column, absent for negation.
    pub column: Option<ValueKey>,
}

impl EditableCellLocation {
    fn unary(row: ValueKey) -> Self {
        Self {
            operator: TruthTableOperator::Not,
            row,
            column: None,
        }
    }

    fn binary(operator: TruthTableOperator, row: ValueKey, column: ValueKey) -> Self {
        Self {
            operator,
            row,
            column: Some(column),
        }
    }
}

/// A structured editing or draft-compilation failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditableLogicError {
    /// The draft cannot add another compact runtime value.
    TooManyTruthValues { maximum: usize },
    /// The monotonic stable-key counter has been exhausted.
    KeySpaceExhausted,
    /// A persisted draft repeats one stable value identity.
    DuplicateValueKey { key: ValueKey },
    /// A persisted monotonic key counter would permit a key to be reused.
    InvalidNextKey { next_key: u64, existing: ValueKey },
    /// An operation referenced a key not present in the draft.
    UnknownValue { key: ValueKey },
    /// A reorder destination lies outside the current display order.
    InvalidPosition {
        requested: usize,
        value_count: usize,
    },
    /// A unary API received a binary operator or conversely.
    WrongOperatorArity {
        operator: TruthTableOperator,
        expected: usize,
    },
    /// A draft has no truth values and therefore cannot be compiled.
    NoTruthValues,
    /// A candidate cannot be projected onto a differently sized stable domain.
    DomainSizeMismatch { expected: usize, actual: usize },
    /// A syntax-level constant has no selected output.
    IncompleteConstant { constant: EditableConstant },
    /// A required stable-key table coordinate is absent.
    MissingCell { location: EditableCellLocation },
    /// A persisted stable-key table coordinate occurs more than once.
    DuplicateCell { location: EditableCellLocation },
    /// A matrix coordinate exists but has no selected result.
    IncompleteCell { location: EditableCellLocation },
    /// A matrix output references a key no longer present in the draft.
    DanglingCellResult {
        location: EditableCellLocation,
        result: ValueKey,
    },
    /// The fully populated dense definition failed core validation.
    Core(FiniteLogicError),
}

impl fmt::Display for EditableLogicError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyTruthValues { maximum } => {
                write!(
                    formatter,
                    "an editable logic supports at most {maximum} truth values"
                )
            }
            Self::KeySpaceExhausted => formatter.write_str("stable truth-value keys are exhausted"),
            Self::DuplicateValueKey { key } => {
                write!(formatter, "stable truth value {key} occurs more than once")
            }
            Self::InvalidNextKey { next_key, existing } => write!(
                formatter,
                "next stable key {next_key} would reuse existing truth value {existing}"
            ),
            Self::UnknownValue { key } => write!(formatter, "unknown truth value {key}"),
            Self::InvalidPosition {
                requested,
                value_count,
            } => write!(
                formatter,
                "display position {requested} is outside 0..{value_count}"
            ),
            Self::WrongOperatorArity { operator, expected } => write!(
                formatter,
                "operator '{operator}' does not have the expected arity {expected}"
            ),
            Self::NoTruthValues => formatter.write_str("the draft has no truth values"),
            Self::DomainSizeMismatch { expected, actual } => write!(
                formatter,
                "candidate domain has {actual} values, but the stable editor domain has {expected}"
            ),
            Self::IncompleteConstant { constant } => {
                write!(
                    formatter,
                    "the {constant} constant has no selected truth value"
                )
            }
            Self::MissingCell { location } => {
                write!(
                    formatter,
                    "matrix cell {location:?} is missing from the draft"
                )
            }
            Self::DuplicateCell { location } => {
                write!(formatter, "matrix cell {location:?} occurs more than once")
            }
            Self::IncompleteCell { location } => {
                write!(formatter, "matrix cell {location:?} has no selected result")
            }
            Self::DanglingCellResult { location, result } => write!(
                formatter,
                "matrix cell {location:?} references removed result {result}"
            ),
            Self::Core(error) => write!(formatter, "finite-logic validation failed: {error}"),
        }
    }
}

impl Error for EditableLogicError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Core(error) => Some(error),
            _ => None,
        }
    }
}

impl From<FiniteLogicError> for EditableLogicError {
    fn from(error: FiniteLogicError) -> Self {
        Self::Core(error)
    }
}

type UnaryDraftTable = BTreeMap<ValueKey, Option<ValueKey>>;
type BinaryDraftTable = BTreeMap<(ValueKey, ValueKey), Option<ValueKey>>;

/// In-memory finite-logic definition used by the desktop matrix editor.
///
/// All semantic references are keyed by stable [`ValueKey`] identities. The
/// vector order controls presentation and the dense IDs emitted by
/// [`Self::compile`], but never rewrites a table's mathematical inputs or
/// outputs.
#[derive(Clone, Debug)]
pub struct EditableLogic {
    id: String,
    name: String,
    values: Vec<EditableTruthValue>,
    false_value: Option<ValueKey>,
    true_value: Option<ValueKey>,
    not: UnaryDraftTable,
    and: BinaryDraftTable,
    or: BinaryDraftTable,
    implies: BinaryDraftTable,
    iff: BinaryDraftTable,
    next_key: u64,
}

impl EditableLogic {
    /// Creates an empty draft. Values and every matrix cell can then be added
    /// incrementally and remain visibly incomplete until populated.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            values: Vec::new(),
            false_value: None,
            true_value: None,
            not: BTreeMap::new(),
            and: BTreeMap::new(),
            or: BTreeMap::new(),
            implies: BTreeMap::new(),
            iff: BTreeMap::new(),
            next_key: 0,
        }
    }

    /// Clones a validated runtime logic into stable-key editor tables.
    #[must_use]
    pub fn from_logic(logic: &FiniteLogic) -> Self {
        let keys: Vec<_> = (0..logic.value_count())
            .map(|index| ValueKey(u64::try_from(index).expect("finite value index fits in u64")))
            .collect();

        let values = logic
            .value_names()
            .iter()
            .enumerate()
            .map(|(index, name)| EditableTruthValue {
                key: keys[index],
                name: name.clone(),
                designated: logic.is_designated(dense_id(index)),
            })
            .collect();

        let not = keys
            .iter()
            .copied()
            .zip(logic.not_table().entries().iter().copied())
            .map(|(input, output)| (input, Some(keys[output.index()])))
            .collect();

        Self {
            id: logic.id().to_owned(),
            name: logic.name().to_owned(),
            values,
            false_value: Some(keys[logic.false_value().index()]),
            true_value: Some(keys[logic.true_value().index()]),
            not,
            and: binary_from_logic(&keys, logic.and_table().entries()),
            or: binary_from_logic(&keys, logic.or_table().entries()),
            implies: binary_from_logic(&keys, logic.implies_table().entries()),
            iff: binary_from_logic(&keys, logic.iff_table().entries()),
            next_key: u64::try_from(logic.value_count()).expect("finite value count fits in u64"),
        }
    }

    /// Clones one immutable built-in by its exact stable ID.
    #[must_use]
    pub fn from_builtin(logic_id: &str) -> Option<Self> {
        builtin_logic(logic_id).map(Self::from_logic)
    }

    /// Returns the editable machine-facing logic ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Replaces the machine-facing logic ID without hiding transient invalidity.
    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    /// Returns the editable display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Replaces the display name without hiding transient invalidity.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Returns truth values in their current visual and dense-compilation order.
    #[must_use]
    pub fn values(&self) -> &[EditableTruthValue] {
        &self.values
    }

    /// Returns the next never-used stable key. Persistence retains this value
    /// so deleting, saving, and reopening cannot cause identity reuse.
    #[must_use]
    pub(crate) const fn next_key(&self) -> u64 {
        self.next_key
    }

    /// Reconstructs an editor from an intentional persistence representation.
    ///
    /// This validates stable identity, counter monotonicity, exact matrix
    /// coordinates, and every reference. Runtime completeness is deliberately
    /// left to [`Self::compile`] because a workspace draft may be incomplete.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_persistence_parts(
        id: String,
        name: String,
        values: Vec<(ValueKey, String, bool)>,
        next_key: u64,
        false_value: Option<ValueKey>,
        true_value: Option<ValueKey>,
        not_entries: Vec<(ValueKey, Option<ValueKey>)>,
        and_entries: Vec<((ValueKey, ValueKey), Option<ValueKey>)>,
        or_entries: Vec<((ValueKey, ValueKey), Option<ValueKey>)>,
        implies_entries: Vec<((ValueKey, ValueKey), Option<ValueKey>)>,
        iff_entries: Vec<((ValueKey, ValueKey), Option<ValueKey>)>,
    ) -> Result<Self, EditableLogicError> {
        if values.len() > MAX_TRUTH_VALUES {
            return Err(EditableLogicError::TooManyTruthValues {
                maximum: MAX_TRUTH_VALUES,
            });
        }

        let mut keys = BTreeSet::new();
        for (key, _, _) in &values {
            if !keys.insert(*key) {
                return Err(EditableLogicError::DuplicateValueKey { key: *key });
            }
            if key.raw() >= next_key {
                return Err(EditableLogicError::InvalidNextKey {
                    next_key,
                    existing: *key,
                });
            }
        }

        let ensure_key = |key: ValueKey| {
            keys.contains(&key)
                .then_some(())
                .ok_or(EditableLogicError::UnknownValue { key })
        };
        if let Some(key) = false_value {
            ensure_key(key)?;
        }
        if let Some(key) = true_value {
            ensure_key(key)?;
        }

        let mut not = BTreeMap::new();
        for (row, output) in not_entries {
            ensure_key(row)?;
            if let Some(key) = output {
                ensure_key(key).map_err(|_| EditableLogicError::DanglingCellResult {
                    location: EditableCellLocation::unary(row),
                    result: key,
                })?;
            }
            if not.insert(row, output).is_some() {
                return Err(EditableLogicError::DuplicateCell {
                    location: EditableCellLocation::unary(row),
                });
            }
        }
        for key in &keys {
            if !not.contains_key(key) {
                return Err(EditableLogicError::MissingCell {
                    location: EditableCellLocation::unary(*key),
                });
            }
        }

        let restore_binary = |operator, entries: Vec<_>| {
            let mut table = BTreeMap::new();
            for ((row, column), output) in entries {
                ensure_key(row)?;
                ensure_key(column)?;
                if let Some(key) = output {
                    ensure_key(key).map_err(|_| EditableLogicError::DanglingCellResult {
                        location: EditableCellLocation::binary(operator, row, column),
                        result: key,
                    })?;
                }
                if table.insert((row, column), output).is_some() {
                    return Err(EditableLogicError::DuplicateCell {
                        location: EditableCellLocation::binary(operator, row, column),
                    });
                }
            }
            for row in &keys {
                for column in &keys {
                    if !table.contains_key(&(*row, *column)) {
                        return Err(EditableLogicError::MissingCell {
                            location: EditableCellLocation::binary(operator, *row, *column),
                        });
                    }
                }
            }
            Ok(table)
        };

        Ok(Self {
            id,
            name,
            values: values
                .into_iter()
                .map(|(key, name, designated)| EditableTruthValue {
                    key,
                    name,
                    designated,
                })
                .collect(),
            false_value,
            true_value,
            not,
            and: restore_binary(TruthTableOperator::And, and_entries)?,
            or: restore_binary(TruthTableOperator::Or, or_entries)?,
            implies: restore_binary(TruthTableOperator::Implies, implies_entries)?,
            iff: restore_binary(TruthTableOperator::Iff, iff_entries)?,
            next_key,
        })
    }

    /// Returns one value by stable key.
    #[must_use]
    pub fn value(&self, key: ValueKey) -> Option<&EditableTruthValue> {
        self.values.iter().find(|value| value.key == key)
    }

    /// Returns the selected `false` value, or `None` while incomplete.
    #[must_use]
    pub const fn false_value(&self) -> Option<ValueKey> {
        self.false_value
    }

    /// Returns the selected `true` value, or `None` while incomplete.
    #[must_use]
    pub const fn true_value(&self) -> Option<ValueKey> {
        self.true_value
    }

    /// Adds a stable value and expands every newly introduced matrix cell as
    /// explicitly incomplete while preserving all existing cells.
    pub fn add_value(&mut self, name: impl Into<String>) -> Result<ValueKey, EditableLogicError> {
        if self.values.len() >= MAX_TRUTH_VALUES {
            return Err(EditableLogicError::TooManyTruthValues {
                maximum: MAX_TRUTH_VALUES,
            });
        }

        let key = ValueKey(self.next_key);
        self.next_key = self
            .next_key
            .checked_add(1)
            .ok_or(EditableLogicError::KeySpaceExhausted)?;
        self.values.push(EditableTruthValue {
            key,
            name: name.into(),
            designated: false,
        });
        self.not.insert(key, None);

        let keys: Vec<_> = self.values.iter().map(EditableTruthValue::key).collect();
        for operator in BINARY_OPERATORS {
            let table = self.binary_table_mut(operator);
            for row in &keys {
                for column in &keys {
                    table.entry((*row, *column)).or_insert(None);
                }
            }
        }

        Ok(key)
    }

    /// Removes a value, its input row/column, designation, and constant
    /// mappings. Remaining cells that returned the removed value become
    /// explicitly incomplete rather than being silently redirected.
    pub fn remove_value(&mut self, key: ValueKey) -> Result<(), EditableLogicError> {
        let index = self.position_of(key)?;
        self.values.remove(index);
        self.not.remove(&key);
        for operator in BINARY_OPERATORS {
            self.binary_table_mut(operator)
                .retain(|(row, column), _| *row != key && *column != key);
        }

        if self.false_value == Some(key) {
            self.false_value = None;
        }
        if self.true_value == Some(key) {
            self.true_value = None;
        }

        clear_result(&mut self.not, key);
        for operator in BINARY_OPERATORS {
            clear_result(self.binary_table_mut(operator), key);
        }
        Ok(())
    }

    /// Renames a value without changing any semantic reference.
    pub fn rename_value(
        &mut self,
        key: ValueKey,
        name: impl Into<String>,
    ) -> Result<(), EditableLogicError> {
        self.value_mut(key)?.name = name.into();
        Ok(())
    }

    /// Moves a value in visual/dense order without rewriting keyed matrices.
    pub fn reorder_value(
        &mut self,
        key: ValueKey,
        new_position: usize,
    ) -> Result<(), EditableLogicError> {
        let value_count = self.values.len();
        if new_position >= value_count {
            return Err(EditableLogicError::InvalidPosition {
                requested: new_position,
                value_count,
            });
        }
        let old_position = self.position_of(key)?;
        if old_position != new_position {
            let value = self.values.remove(old_position);
            self.values.insert(new_position, value);
        }
        Ok(())
    }

    /// Changes designation metadata for a stable value.
    pub fn set_designated(
        &mut self,
        key: ValueKey,
        designated: bool,
    ) -> Result<(), EditableLogicError> {
        self.value_mut(key)?.designated = designated;
        Ok(())
    }

    /// Selects or clears the truth value assigned to a syntax constant.
    pub fn set_constant(
        &mut self,
        constant: EditableConstant,
        value: Option<ValueKey>,
    ) -> Result<(), EditableLogicError> {
        if let Some(key) = value {
            self.ensure_key(key)?;
        }
        match constant {
            EditableConstant::False => self.false_value = value,
            EditableConstant::True => self.true_value = value,
        }
        Ok(())
    }

    /// Returns a negation result. Outer `None` means the input is unknown;
    /// inner `None` means the existing cell is incomplete.
    #[must_use]
    pub fn unary_output(&self, input: ValueKey) -> Option<Option<ValueKey>> {
        self.not.get(&input).copied()
    }

    /// Sets or clears one negation result.
    pub fn set_unary_output(
        &mut self,
        operator: TruthTableOperator,
        input: ValueKey,
        output: Option<ValueKey>,
    ) -> Result<(), EditableLogicError> {
        if operator != TruthTableOperator::Not {
            return Err(EditableLogicError::WrongOperatorArity {
                operator,
                expected: 1,
            });
        }
        self.ensure_key(input)?;
        if let Some(key) = output {
            self.ensure_key(key)?;
        }
        self.not.insert(input, output);
        Ok(())
    }

    /// Returns a binary result. Outer `None` means an input/operator is
    /// unknown; inner `None` means the existing cell is incomplete.
    #[must_use]
    pub fn binary_output(
        &self,
        operator: TruthTableOperator,
        row: ValueKey,
        column: ValueKey,
    ) -> Option<Option<ValueKey>> {
        self.binary_table(operator)
            .and_then(|table| table.get(&(row, column)).copied())
    }

    /// Sets or clears one stable-key binary matrix result.
    pub fn set_binary_output(
        &mut self,
        operator: TruthTableOperator,
        row: ValueKey,
        column: ValueKey,
        output: Option<ValueKey>,
    ) -> Result<(), EditableLogicError> {
        if operator == TruthTableOperator::Not {
            return Err(EditableLogicError::WrongOperatorArity {
                operator,
                expected: 2,
            });
        }
        self.ensure_key(row)?;
        self.ensure_key(column)?;
        if let Some(key) = output {
            self.ensure_key(key)?;
        }
        self.binary_table_mut(operator)
            .insert((row, column), output);
        Ok(())
    }

    /// Compiles the current draft order into a validated dense runtime logic.
    ///
    /// No incomplete or dangling reference is silently repaired. The first
    /// deterministic error is returned in constant, operator, row, and column
    /// order so the UI can highlight it reproducibly.
    pub fn compile(&self) -> Result<FiniteLogic, EditableLogicError> {
        if self.values.is_empty() {
            return Err(EditableLogicError::NoTruthValues);
        }

        let dense_ids: BTreeMap<_, _> = self
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| (value.key, dense_id(index)))
            .collect();

        let false_value =
            self.compile_constant(EditableConstant::False, self.false_value, &dense_ids)?;
        let true_value =
            self.compile_constant(EditableConstant::True, self.true_value, &dense_ids)?;

        let definition = FiniteLogicDefinition {
            id: self.id.clone(),
            name: self.name.clone(),
            value_names: self.values.iter().map(|value| value.name.clone()).collect(),
            designated: self
                .values
                .iter()
                .filter(|value| value.designated)
                .map(|value| dense_ids[&value.key])
                .collect(),
            false_value,
            true_value,
            not: self.compile_unary(&dense_ids)?,
            and: self.compile_binary(TruthTableOperator::And, &dense_ids)?,
            or: self.compile_binary(TruthTableOperator::Or, &dense_ids)?,
            implies: self.compile_binary(TruthTableOperator::Implies, &dense_ids)?,
            iff: self.compile_binary(TruthTableOperator::Iff, &dense_ids)?,
        };

        FiniteLogic::try_new(definition).map_err(EditableLogicError::Core)
    }

    /// Replaces complete semantics while preserving every current stable key
    /// and visual position. Dense candidate IDs are interpreted in the
    /// editor's current value order.
    pub fn load_logic_preserving_keys(
        &mut self,
        logic: &FiniteLogic,
    ) -> Result<(), EditableLogicError> {
        if logic.value_count() != self.values.len() {
            return Err(EditableLogicError::DomainSizeMismatch {
                expected: self.values.len(),
                actual: logic.value_count(),
            });
        }
        let keys = self
            .values
            .iter()
            .map(EditableTruthValue::key)
            .collect::<Vec<_>>();
        self.id = logic.id().to_owned();
        self.name = logic.name().to_owned();
        for (index, value) in self.values.iter_mut().enumerate() {
            value.name = logic.value_names()[index].clone();
            value.designated = logic.is_designated(dense_id(index));
        }
        self.false_value = Some(keys[logic.false_value().index()]);
        self.true_value = Some(keys[logic.true_value().index()]);
        self.not = keys
            .iter()
            .copied()
            .zip(logic.not_table().entries().iter().copied())
            .map(|(input, output)| (input, Some(keys[output.index()])))
            .collect();
        self.and = binary_from_logic(&keys, logic.and_table().entries());
        self.or = binary_from_logic(&keys, logic.or_table().entries());
        self.implies = binary_from_logic(&keys, logic.implies_table().entries());
        self.iff = binary_from_logic(&keys, logic.iff_table().entries());
        Ok(())
    }

    fn value_mut(&mut self, key: ValueKey) -> Result<&mut EditableTruthValue, EditableLogicError> {
        self.values
            .iter_mut()
            .find(|value| value.key == key)
            .ok_or(EditableLogicError::UnknownValue { key })
    }

    fn ensure_key(&self, key: ValueKey) -> Result<(), EditableLogicError> {
        self.value(key)
            .map(|_| ())
            .ok_or(EditableLogicError::UnknownValue { key })
    }

    fn position_of(&self, key: ValueKey) -> Result<usize, EditableLogicError> {
        self.values
            .iter()
            .position(|value| value.key == key)
            .ok_or(EditableLogicError::UnknownValue { key })
    }

    fn binary_table(&self, operator: TruthTableOperator) -> Option<&BinaryDraftTable> {
        match operator {
            TruthTableOperator::Not => None,
            TruthTableOperator::And => Some(&self.and),
            TruthTableOperator::Or => Some(&self.or),
            TruthTableOperator::Implies => Some(&self.implies),
            TruthTableOperator::Iff => Some(&self.iff),
        }
    }

    fn binary_table_mut(&mut self, operator: TruthTableOperator) -> &mut BinaryDraftTable {
        match operator {
            TruthTableOperator::Not => {
                unreachable!("the caller must provide a binary truth-table operator")
            }
            TruthTableOperator::And => &mut self.and,
            TruthTableOperator::Or => &mut self.or,
            TruthTableOperator::Implies => &mut self.implies,
            TruthTableOperator::Iff => &mut self.iff,
        }
    }

    fn compile_constant(
        &self,
        constant: EditableConstant,
        key: Option<ValueKey>,
        dense_ids: &BTreeMap<ValueKey, TruthValueId>,
    ) -> Result<TruthValueId, EditableLogicError> {
        let key = key.ok_or(EditableLogicError::IncompleteConstant { constant })?;
        dense_ids
            .get(&key)
            .copied()
            .ok_or(EditableLogicError::UnknownValue { key })
    }

    fn compile_unary(
        &self,
        dense_ids: &BTreeMap<ValueKey, TruthValueId>,
    ) -> Result<Vec<TruthValueId>, EditableLogicError> {
        self.values
            .iter()
            .map(|value| {
                let location = EditableCellLocation::unary(value.key);
                let output = self
                    .not
                    .get(&value.key)
                    .ok_or(EditableLogicError::MissingCell { location })?
                    .ok_or(EditableLogicError::IncompleteCell { location })?;
                dense_ids
                    .get(&output)
                    .copied()
                    .ok_or(EditableLogicError::DanglingCellResult {
                        location,
                        result: output,
                    })
            })
            .collect()
    }

    fn compile_binary(
        &self,
        operator: TruthTableOperator,
        dense_ids: &BTreeMap<ValueKey, TruthValueId>,
    ) -> Result<Vec<TruthValueId>, EditableLogicError> {
        let table = self
            .binary_table(operator)
            .expect("compile_binary receives only binary operators");
        let mut entries = Vec::with_capacity(self.values.len() * self.values.len());
        for row in &self.values {
            for column in &self.values {
                let location = EditableCellLocation::binary(operator, row.key, column.key);
                let output = table
                    .get(&(row.key, column.key))
                    .ok_or(EditableLogicError::MissingCell { location })?
                    .ok_or(EditableLogicError::IncompleteCell { location })?;
                entries.push(dense_ids.get(&output).copied().ok_or(
                    EditableLogicError::DanglingCellResult {
                        location,
                        result: output,
                    },
                )?);
            }
        }
        Ok(entries)
    }
}

fn dense_id(index: usize) -> TruthValueId {
    TruthValueId(u8::try_from(index).expect("validated finite value index fits in u8"))
}

fn binary_from_logic(keys: &[ValueKey], entries: &[TruthValueId]) -> BinaryDraftTable {
    let value_count = keys.len();
    entries
        .iter()
        .copied()
        .enumerate()
        .map(|(index, output)| {
            (
                (keys[index / value_count], keys[index % value_count]),
                Some(keys[output.index()]),
            )
        })
        .collect()
}

fn clear_result<K: Ord>(table: &mut BTreeMap<K, Option<ValueKey>>, removed: ValueKey) {
    for result in table.values_mut() {
        if *result == Some(removed) {
            *result = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tinylogic::logic::{builtin_logics, k3};

    fn assert_same_logic(expected: &FiniteLogic, actual: &FiniteLogic) {
        assert_eq!(actual.id(), expected.id());
        assert_eq!(actual.name(), expected.name());
        assert_eq!(actual.value_names(), expected.value_names());
        assert_eq!(actual.designated_values(), expected.designated_values());
        assert_eq!(actual.false_value(), expected.false_value());
        assert_eq!(actual.true_value(), expected.true_value());
        assert_eq!(actual.not_table().entries(), expected.not_table().entries());
        assert_eq!(actual.and_table().entries(), expected.and_table().entries());
        assert_eq!(actual.or_table().entries(), expected.or_table().entries());
        assert_eq!(
            actual.implies_table().entries(),
            expected.implies_table().entries()
        );
        assert_eq!(actual.iff_table().entries(), expected.iff_table().entries());
    }

    fn key_named(editor: &EditableLogic, name: &str) -> ValueKey {
        editor
            .values()
            .iter()
            .find(|value| value.name() == name)
            .expect("test value exists")
            .key()
    }

    fn dense_for(editor: &EditableLogic, key: ValueKey) -> TruthValueId {
        dense_id(
            editor
                .values()
                .iter()
                .position(|value| value.key() == key)
                .expect("stable key remains present"),
        )
    }

    fn stable_for(editor: &EditableLogic, value: TruthValueId) -> ValueKey {
        editor.values()[value.index()].key()
    }

    fn binary_result(
        logic: &FiniteLogic,
        operator: TruthTableOperator,
        left: TruthValueId,
        right: TruthValueId,
    ) -> TruthValueId {
        match operator {
            TruthTableOperator::Not => panic!("binary_result requires a binary operator"),
            TruthTableOperator::And => logic.and_table().get(left, right),
            TruthTableOperator::Or => logic.or_table().get(left, right),
            TruthTableOperator::Implies => logic.implies_table().get(left, right),
            TruthTableOperator::Iff => logic.iff_table().get(left, right),
        }
        .expect("test inputs are in range")
    }

    #[test]
    fn built_in_clone_preserves_all_runtime_tables() {
        for builtin in builtin_logics() {
            let editor = EditableLogic::from_builtin(builtin.id()).expect("registered built-in");
            let compiled = editor.compile().expect("complete built-in draft");
            assert_same_logic(builtin, &compiled);
        }
    }

    #[test]
    fn adding_values_expands_every_table_without_overwriting_existing_cells() {
        let mut editor = EditableLogic::new("draft", "Draft");
        let first = editor.add_value("F").expect("first value");
        editor
            .set_unary_output(TruthTableOperator::Not, first, Some(first))
            .expect("known unary cell");
        editor
            .set_binary_output(TruthTableOperator::And, first, first, Some(first))
            .expect("known binary cell");

        let second = editor.add_value("T").expect("second value");

        assert_eq!(editor.unary_output(first), Some(Some(first)));
        assert_eq!(editor.unary_output(second), Some(None));
        assert_eq!(
            editor.binary_output(TruthTableOperator::And, first, first),
            Some(Some(first))
        );
        for operator in BINARY_OPERATORS {
            assert!(editor.binary_output(operator, first, second).is_some());
            assert!(editor.binary_output(operator, second, first).is_some());
            assert!(editor.binary_output(operator, second, second).is_some());
        }
    }

    #[test]
    fn rename_designation_and_constants_follow_stable_keys() {
        let mut editor = EditableLogic::from_logic(k3());
        let middle = key_named(&editor, "U");
        editor.rename_value(middle, "X").expect("known value");
        editor
            .set_designated(middle, true)
            .expect("known designation");
        editor
            .set_constant(EditableConstant::True, Some(middle))
            .expect("known constant target");
        editor
            .reorder_value(middle, 2)
            .expect("valid display destination");

        assert_eq!(editor.value(middle).expect("stable value").name(), "X");
        assert!(editor.value(middle).expect("stable value").is_designated());
        assert_eq!(editor.true_value(), Some(middle));
        assert_eq!(editor.values()[2].key(), middle);
    }

    #[test]
    fn deleting_a_value_surfaces_constants_and_dangling_outputs() {
        let mut editor = EditableLogic::from_logic(k3());
        let false_key = key_named(&editor, "F");
        let middle = key_named(&editor, "U");
        let true_key = key_named(&editor, "T");
        editor
            .set_binary_output(TruthTableOperator::And, false_key, false_key, Some(middle))
            .expect("known cell");
        editor
            .set_constant(EditableConstant::True, Some(middle))
            .expect("known constant target");

        editor.remove_value(middle).expect("known value");

        assert_eq!(editor.true_value(), None);
        assert_eq!(
            editor.binary_output(TruthTableOperator::And, false_key, false_key),
            Some(None)
        );
        assert_eq!(
            editor.compile().expect_err("missing true constant"),
            EditableLogicError::IncompleteConstant {
                constant: EditableConstant::True
            }
        );

        editor
            .set_constant(EditableConstant::True, Some(true_key))
            .expect("remaining value");
        assert_eq!(
            editor.compile().expect_err("dangling output was cleared"),
            EditableLogicError::IncompleteCell {
                location: EditableCellLocation {
                    operator: TruthTableOperator::And,
                    row: false_key,
                    column: Some(false_key),
                }
            }
        );
    }

    #[test]
    fn three_value_reorder_does_not_change_stable_semantics() {
        let mut editor = EditableLogic::from_logic(k3());
        let keys: Vec<_> = editor
            .values()
            .iter()
            .map(EditableTruthValue::key)
            .collect();
        let before = editor.compile().expect("original complete draft");
        let before_false = stable_for(&editor, before.false_value());
        let before_true = stable_for(&editor, before.true_value());
        let before_designated: Vec<_> = before
            .designated_values()
            .iter()
            .copied()
            .map(|value| stable_for(&editor, value))
            .collect();
        let before_not: BTreeMap<_, _> = keys
            .iter()
            .copied()
            .map(|key| {
                let output = before
                    .not_table()
                    .get(dense_for(&editor, key))
                    .expect("known input");
                (key, stable_for(&editor, output))
            })
            .collect();
        let mut before_binary = BTreeMap::new();
        for operator in BINARY_OPERATORS {
            for left in &keys {
                for right in &keys {
                    let output = binary_result(
                        &before,
                        operator,
                        dense_for(&editor, *left),
                        dense_for(&editor, *right),
                    );
                    before_binary.insert((operator, *left, *right), stable_for(&editor, output));
                }
            }
        }

        let middle = key_named(&editor, "U");
        editor.reorder_value(middle, 2).expect("move U after T");
        let after = editor.compile().expect("reordered complete draft");

        assert_eq!(stable_for(&editor, after.false_value()), before_false);
        assert_eq!(stable_for(&editor, after.true_value()), before_true);
        assert_eq!(
            after
                .designated_values()
                .iter()
                .copied()
                .map(|value| stable_for(&editor, value))
                .collect::<Vec<_>>(),
            before_designated
        );
        for key in &keys {
            let output = after
                .not_table()
                .get(dense_for(&editor, *key))
                .expect("known input");
            assert_eq!(stable_for(&editor, output), before_not[key]);
        }
        for operator in BINARY_OPERATORS {
            for left in &keys {
                for right in &keys {
                    let output = binary_result(
                        &after,
                        operator,
                        dense_for(&editor, *left),
                        dense_for(&editor, *right),
                    );
                    assert_eq!(
                        stable_for(&editor, output),
                        before_binary[&(operator, *left, *right)]
                    );
                }
            }
        }
    }

    #[test]
    fn candidate_projection_preserves_reordered_stable_keys() {
        let mut editor = EditableLogic::from_logic(k3());
        let middle = key_named(&editor, "U");
        editor
            .reorder_value(middle, 2)
            .expect("reorder stable value");
        let keys_before = editor
            .values()
            .iter()
            .map(EditableTruthValue::key)
            .collect::<Vec<_>>();
        let candidate = editor.compile().expect("reordered logic compiles");
        editor
            .load_logic_preserving_keys(&candidate)
            .expect("same domain projects");
        assert_eq!(
            editor
                .values()
                .iter()
                .map(EditableTruthValue::key)
                .collect::<Vec<_>>(),
            keys_before
        );
        assert_same_logic(&candidate, &editor.compile().expect("round trip"));
    }

    #[test]
    fn first_incomplete_cell_reports_exact_stable_visual_coordinate() {
        let mut editor = EditableLogic::from_logic(k3());
        let row = key_named(&editor, "U");
        let column = key_named(&editor, "T");
        editor
            .set_binary_output(TruthTableOperator::Implies, row, column, None)
            .expect("known matrix coordinate");

        assert_eq!(
            editor.compile().expect_err("explicitly incomplete cell"),
            EditableLogicError::IncompleteCell {
                location: EditableCellLocation {
                    operator: TruthTableOperator::Implies,
                    row,
                    column: Some(column),
                }
            }
        );
    }

    #[test]
    fn invalid_mutations_are_rejected_without_changing_the_draft() {
        let mut editor = EditableLogic::from_logic(k3());
        let existing_order: Vec<_> = editor
            .values()
            .iter()
            .map(EditableTruthValue::key)
            .collect();
        let unknown = ValueKey(u64::MAX);

        assert_eq!(
            editor.rename_value(unknown, "missing"),
            Err(EditableLogicError::UnknownValue { key: unknown })
        );
        assert_eq!(
            editor.reorder_value(existing_order[0], editor.values().len()),
            Err(EditableLogicError::InvalidPosition {
                requested: existing_order.len(),
                value_count: existing_order.len(),
            })
        );
        assert_eq!(
            editor.set_unary_output(
                TruthTableOperator::And,
                existing_order[0],
                Some(existing_order[0]),
            ),
            Err(EditableLogicError::WrongOperatorArity {
                operator: TruthTableOperator::And,
                expected: 1,
            })
        );
        assert_eq!(
            editor
                .values()
                .iter()
                .map(EditableTruthValue::key)
                .collect::<Vec<_>>(),
            existing_order
        );
    }

    #[test]
    fn core_validation_errors_remain_structured_after_editor_compilation() {
        let mut editor = EditableLogic::from_logic(k3());
        let middle = key_named(&editor, "U");
        editor.rename_value(middle, "F").expect("known value");

        assert_eq!(
            editor
                .compile()
                .expect_err("duplicate names reach core validation"),
            EditableLogicError::Core(FiniteLogicError::DuplicateTruthValueName {
                name: "F".to_owned()
            })
        );
    }
}
