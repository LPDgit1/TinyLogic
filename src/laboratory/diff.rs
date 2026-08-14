//! Structured finite-logic comparison under an explicit value mapping.

use std::error::Error;
use std::fmt;

use crate::logic::{FiniteLogic, TruthTableOperator, TruthValueId};

/// Evidence explaining why two value domains may be cell-aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueMappingSource {
    SharedEditorIdentity,
    Explicit,
    CertifiedIsomorphism,
    KnownCorrespondence,
}

/// A bijection from the first logic's dense domain to the second's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicValueMapping {
    pub source: ValueMappingSource,
    pub first_to_second: Vec<TruthValueId>,
}

impl LogicValueMapping {
    pub fn try_new(
        source: ValueMappingSource,
        first_to_second: Vec<TruthValueId>,
        first_value_count: usize,
        second_value_count: usize,
    ) -> Result<Self, LogicDiffError> {
        if first_value_count != second_value_count || first_to_second.len() != first_value_count {
            return Err(LogicDiffError::MappingDimension {
                first_value_count,
                second_value_count,
                mapping_length: first_to_second.len(),
            });
        }
        let mut seen = vec![false; second_value_count];
        for &value in &first_to_second {
            if value.index() >= second_value_count {
                return Err(LogicDiffError::MappedValueOutOfRange {
                    value,
                    second_value_count,
                });
            }
            if seen[value.index()] {
                return Err(LogicDiffError::DuplicateMappedValue { value });
            }
            seen[value.index()] = true;
        }
        Ok(Self {
            source,
            first_to_second,
        })
    }

    pub fn identity(
        source: ValueMappingSource,
        value_count: usize,
    ) -> Result<Self, LogicDiffError> {
        Self::try_new(
            source,
            (0..value_count).map(dense_value).collect(),
            value_count,
            value_count,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogicDiffError {
    MappingDimension {
        first_value_count: usize,
        second_value_count: usize,
        mapping_length: usize,
    },
    MappedValueOutOfRange {
        value: TruthValueId,
        second_value_count: usize,
    },
    DuplicateMappedValue {
        value: TruthValueId,
    },
}

impl fmt::Display for LogicDiffError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MappingDimension {
                first_value_count,
                second_value_count,
                mapping_length,
            } => write!(
                formatter,
                "value mapping length {mapping_length} cannot biject domains of sizes {first_value_count} and {second_value_count}"
            ),
            Self::MappedValueOutOfRange {
                value,
                second_value_count,
            } => write!(
                formatter,
                "mapped value ID {value} is outside the second domain 0..{second_value_count}"
            ),
            Self::DuplicateMappedValue { value } => {
                write!(formatter, "mapped value ID {value} occurs more than once")
            }
        }
    }
}

impl Error for LogicDiffError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicIdentity {
    pub id: String,
    pub name: String,
    pub value_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueAlignmentDiff {
    pub first: TruthValueId,
    pub second: TruthValueId,
    pub first_label: String,
    pub second_label: String,
    pub label_differs: bool,
    pub first_designated: bool,
    pub second_designated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstantDiff {
    pub first: TruthValueId,
    pub mapped_first: TruthValueId,
    pub second: TruthValueId,
    pub differs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperatorCellDiff {
    pub first_row: TruthValueId,
    pub first_column: Option<TruthValueId>,
    pub second_row: TruthValueId,
    pub second_column: Option<TruthValueId>,
    pub first_output: TruthValueId,
    pub mapped_first_output: TruthValueId,
    pub second_output: TruthValueId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorDiff {
    pub operator: TruthTableOperator,
    pub differing_cells: Vec<OperatorCellDiff>,
}

impl OperatorDiff {
    #[must_use]
    pub fn differing_cell_count(&self) -> usize {
        self.differing_cells.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlignedLogicDiff {
    pub mapping: LogicValueMapping,
    pub values: Vec<ValueAlignmentDiff>,
    pub false_constant: ConstantDiff,
    pub true_constant: ConstantDiff,
    pub operators: Vec<OperatorDiff>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicDiff {
    pub first: LogicIdentity,
    pub second: LogicIdentity,
    pub ids_differ: bool,
    pub names_differ: bool,
    pub value_counts_differ: bool,
    pub aligned: Option<AlignedLogicDiff>,
    pub unaligned_reason: Option<String>,
}

/// Compares metadata unconditionally and semantic cells only when the caller
/// supplies an independently justified domain bijection.
pub fn diff_logics(
    first: &FiniteLogic,
    second: &FiniteLogic,
    mapping: Option<LogicValueMapping>,
) -> Result<LogicDiff, LogicDiffError> {
    let first_identity = identity(first);
    let second_identity = identity(second);
    let aligned = mapping
        .map(|mapping| aligned_diff(first, second, mapping))
        .transpose()?;
    let unaligned_reason = if aligned.is_none() {
        Some(if first.value_count() != second.value_count() {
            format!(
                "domains have different sizes ({} and {}); no bijective cell alignment exists",
                first.value_count(),
                second.value_count()
            )
        } else {
            "no shared identity, explicit correspondence, or certified isomorphism mapping was supplied"
                .to_owned()
        })
    } else {
        None
    };
    Ok(LogicDiff {
        ids_differ: first.id() != second.id(),
        names_differ: first.name() != second.name(),
        value_counts_differ: first.value_count() != second.value_count(),
        first: first_identity,
        second: second_identity,
        aligned,
        unaligned_reason,
    })
}

fn aligned_diff(
    first: &FiniteLogic,
    second: &FiniteLogic,
    mapping: LogicValueMapping,
) -> Result<AlignedLogicDiff, LogicDiffError> {
    // Revalidate even if a caller constructed this value in another context.
    let mapping = LogicValueMapping::try_new(
        mapping.source,
        mapping.first_to_second,
        first.value_count(),
        second.value_count(),
    )?;
    let values = (0..first.value_count())
        .map(|index| {
            let first_value = dense_value(index);
            let second_value = mapping.first_to_second[index];
            let first_label = first.value_names()[index].clone();
            let second_label = second.value_names()[second_value.index()].clone();
            ValueAlignmentDiff {
                first: first_value,
                second: second_value,
                label_differs: first_label != second_label,
                first_label,
                second_label,
                first_designated: first.is_designated(first_value),
                second_designated: second.is_designated(second_value),
            }
        })
        .collect();
    let false_constant = constant_diff(
        first.false_value(),
        second.false_value(),
        &mapping.first_to_second,
    );
    let true_constant = constant_diff(
        first.true_value(),
        second.true_value(),
        &mapping.first_to_second,
    );
    let operators = [
        TruthTableOperator::Not,
        TruthTableOperator::And,
        TruthTableOperator::Or,
        TruthTableOperator::Implies,
        TruthTableOperator::Iff,
    ]
    .into_iter()
    .map(|operator| operator_diff(first, second, &mapping.first_to_second, operator))
    .collect();
    Ok(AlignedLogicDiff {
        mapping,
        values,
        false_constant,
        true_constant,
        operators,
    })
}

fn constant_diff(
    first: TruthValueId,
    second: TruthValueId,
    mapping: &[TruthValueId],
) -> ConstantDiff {
    let mapped_first = mapping[first.index()];
    ConstantDiff {
        first,
        mapped_first,
        second,
        differs: mapped_first != second,
    }
}

fn operator_diff(
    first: &FiniteLogic,
    second: &FiniteLogic,
    mapping: &[TruthValueId],
    operator: TruthTableOperator,
) -> OperatorDiff {
    let value_count = first.value_count();
    let mut differing_cells = Vec::new();
    if operator == TruthTableOperator::Not {
        for row in 0..value_count {
            let first_output = first.not_table().entries()[row];
            let second_row = mapping[row];
            let second_output = second.not_table().entries()[second_row.index()];
            let mapped_first_output = mapping[first_output.index()];
            if mapped_first_output != second_output {
                differing_cells.push(OperatorCellDiff {
                    first_row: dense_value(row),
                    first_column: None,
                    second_row,
                    second_column: None,
                    first_output,
                    mapped_first_output,
                    second_output,
                });
            }
        }
    } else {
        let first_entries = table_entries(first, operator);
        let second_entries = table_entries(second, operator);
        for row in 0..value_count {
            for column in 0..value_count {
                let first_output = first_entries[row * value_count + column];
                let second_row = mapping[row];
                let second_column = mapping[column];
                let second_output =
                    second_entries[second_row.index() * value_count + second_column.index()];
                let mapped_first_output = mapping[first_output.index()];
                if mapped_first_output != second_output {
                    differing_cells.push(OperatorCellDiff {
                        first_row: dense_value(row),
                        first_column: Some(dense_value(column)),
                        second_row,
                        second_column: Some(second_column),
                        first_output,
                        mapped_first_output,
                        second_output,
                    });
                }
            }
        }
    }
    OperatorDiff {
        operator,
        differing_cells,
    }
}

fn table_entries(logic: &FiniteLogic, operator: TruthTableOperator) -> &[TruthValueId] {
    match operator {
        TruthTableOperator::Not => logic.not_table().entries(),
        TruthTableOperator::And => logic.and_table().entries(),
        TruthTableOperator::Or => logic.or_table().entries(),
        TruthTableOperator::Implies => logic.implies_table().entries(),
        TruthTableOperator::Iff => logic.iff_table().entries(),
    }
}

fn identity(logic: &FiniteLogic) -> LogicIdentity {
    LogicIdentity {
        id: logic.id().to_owned(),
        name: logic.name().to_owned(),
        value_count: logic.value_count(),
    }
}

fn dense_value(index: usize) -> TruthValueId {
    TruthValueId(u8::try_from(index).expect("validated finite value index fits in u8"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laboratory::{find_isomorphism, ValueMappingSource};
    use crate::logic::{k3, lp};

    #[test]
    fn unaligned_domains_never_compare_raw_value_ids_silently() {
        let diff = diff_logics(k3(), lp(), None).expect("metadata comparison");
        assert!(diff.aligned.is_none());
        assert!(diff
            .unaligned_reason
            .unwrap()
            .contains("no shared identity"));
    }

    #[test]
    fn known_k3_lp_correspondence_exposes_designation_not_fake_table_changes() {
        let mapping = LogicValueMapping::identity(ValueMappingSource::KnownCorrespondence, 3)
            .expect("identity bijection");
        let diff = diff_logics(k3(), lp(), Some(mapping)).expect("aligned comparison");
        let aligned = diff.aligned.expect("explicit mapping permits alignment");
        let middle = &aligned.values[1];
        assert!(!middle.first_designated);
        assert!(middle.second_designated);
        assert!(middle.label_differs);
        assert!(aligned
            .operators
            .iter()
            .all(|operator| operator.differing_cells.is_empty()));
    }

    #[test]
    fn certified_mapping_aligns_permuted_cells() {
        let certificate = find_isomorphism(k3(), k3())
            .unwrap()
            .expect("identity certificate");
        let mapping = LogicValueMapping::try_new(
            ValueMappingSource::CertifiedIsomorphism,
            certificate.mapping,
            3,
            3,
        )
        .unwrap();
        let aligned = diff_logics(k3(), k3(), Some(mapping))
            .unwrap()
            .aligned
            .unwrap();
        assert!(aligned.values.iter().all(|value| !value.label_differs));
        assert!(aligned
            .operators
            .iter()
            .all(|operator| operator.differing_cell_count() == 0));
    }

    #[test]
    fn non_bijections_are_structured_errors() {
        assert!(matches!(
            LogicValueMapping::try_new(
                ValueMappingSource::Explicit,
                vec![TruthValueId(0), TruthValueId(0), TruthValueId(2)],
                3,
                3,
            ),
            Err(LogicDiffError::DuplicateMappedValue { .. })
        ));
    }
}
