//! Exact finite-logic isomorphism for deliberately small domains.

use std::error::Error;
use std::fmt;

use crate::logic::{FiniteLogic, TruthValueId};

/// Conservative Phase 5 limit for exact permutation enumeration.
pub const MAX_EXACT_ISOMORPHISM_VALUES: usize = 5;

/// Explicit bijection from the first logic's dense values to the second's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsomorphismCertificate {
    pub mapping: Vec<TruthValueId>,
}

/// Lexicographically minimum semantic encoding across every value relabeling.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalLogicFingerprint(pub String);

/// Exact permutation work was refused outside the reviewed small-domain bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsomorphismDomainTooLarge {
    pub value_count: usize,
    pub maximum: usize,
}

impl fmt::Display for IsomorphismDomainTooLarge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "exact isomorphism supports at most {} truth values in Phase 5; found {}",
            self.maximum, self.value_count
        )
    }
}

impl Error for IsomorphismDomainTooLarge {}

/// Finds the first lexicographic value bijection preserving the complete fixed
/// TinyLogic signature. IDs, names, and display labels are intentionally
/// excluded from the relation.
pub fn find_isomorphism(
    first: &FiniteLogic,
    second: &FiniteLogic,
) -> Result<Option<IsomorphismCertificate>, IsomorphismDomainTooLarge> {
    if first.value_count() != second.value_count() {
        return Ok(None);
    }
    ensure_small_domain(first.value_count())?;

    let mut permutation = (0..first.value_count()).collect::<Vec<_>>();
    loop {
        let mapping = permutation
            .iter()
            .copied()
            .map(dense_value)
            .collect::<Vec<_>>();
        if verify_isomorphism(first, second, &mapping) {
            return Ok(Some(IsomorphismCertificate { mapping }));
        }
        if !next_permutation(&mut permutation) {
            break;
        }
    }
    Ok(None)
}

/// Independently verifies a proposed certificate cell by cell.
#[must_use]
pub fn verify_isomorphism(
    first: &FiniteLogic,
    second: &FiniteLogic,
    mapping: &[TruthValueId],
) -> bool {
    let value_count = first.value_count();
    if second.value_count() != value_count || !is_bijection(mapping, value_count) {
        return false;
    }

    for (index, &second_value) in mapping.iter().enumerate().take(value_count) {
        let first_value = dense_value(index);
        if first.is_designated(first_value) != second.is_designated(second_value) {
            return false;
        }
    }
    if mapping[first.false_value().index()] != second.false_value()
        || mapping[first.true_value().index()] != second.true_value()
    {
        return false;
    }

    for (index, &second_input) in mapping.iter().enumerate().take(value_count) {
        let first_output = first.not_table().entries()[index];
        let second_output = second.not_table().entries()[second_input.index()];
        if mapping[first_output.index()] != second_output {
            return false;
        }
    }

    for (first_table, second_table) in [
        (first.and_table(), second.and_table()),
        (first.or_table(), second.or_table()),
        (first.implies_table(), second.implies_table()),
        (first.iff_table(), second.iff_table()),
    ] {
        for left in 0..value_count {
            for right in 0..value_count {
                let first_output = first_table.entries()[left * value_count + right];
                let mapped_left = mapping[left].index();
                let mapped_right = mapping[right].index();
                let second_output =
                    second_table.entries()[mapped_left * value_count + mapped_right];
                if mapping[first_output.index()] != second_output {
                    return false;
                }
            }
        }
    }
    true
}

/// Computes an ID/name-independent structural fingerprint.
pub fn canonical_fingerprint(
    logic: &FiniteLogic,
) -> Result<CanonicalLogicFingerprint, IsomorphismDomainTooLarge> {
    ensure_small_domain(logic.value_count())?;
    let mut permutation = (0..logic.value_count()).collect::<Vec<_>>();
    let mut minimum: Option<Vec<u8>> = None;
    loop {
        let representation = relabeled_representation(logic, &permutation);
        if minimum
            .as_ref()
            .map_or(true, |current| representation < *current)
        {
            minimum = Some(representation);
        }
        if !next_permutation(&mut permutation) {
            break;
        }
    }
    let bytes = minimum.expect("a nonempty finite logic has at least one permutation");
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(encoded, "{byte:02x}").expect("writing into an owned string cannot fail");
    }
    Ok(CanonicalLogicFingerprint(encoded))
}

fn ensure_small_domain(value_count: usize) -> Result<(), IsomorphismDomainTooLarge> {
    if value_count <= MAX_EXACT_ISOMORPHISM_VALUES {
        Ok(())
    } else {
        Err(IsomorphismDomainTooLarge {
            value_count,
            maximum: MAX_EXACT_ISOMORPHISM_VALUES,
        })
    }
}

fn relabeled_representation(logic: &FiniteLogic, mapping: &[usize]) -> Vec<u8> {
    let value_count = logic.value_count();
    let mut inverse = vec![0usize; value_count];
    for (old, &new) in mapping.iter().enumerate() {
        inverse[new] = old;
    }

    let mut bytes = Vec::with_capacity(3 + value_count * (2 + 4 * value_count));
    bytes.push(u8::try_from(value_count).expect("small-domain count fits in u8"));
    for &old in &inverse {
        bytes.push(u8::from(logic.is_designated(dense_value(old))));
    }
    bytes.push(u8::try_from(mapping[logic.false_value().index()]).expect("value fits in u8"));
    bytes.push(u8::try_from(mapping[logic.true_value().index()]).expect("value fits in u8"));

    for &old_input in &inverse {
        let old_output = logic.not_table().entries()[old_input].index();
        bytes.push(u8::try_from(mapping[old_output]).expect("value fits in u8"));
    }
    for table in [
        logic.and_table(),
        logic.or_table(),
        logic.implies_table(),
        logic.iff_table(),
    ] {
        for &old_left in &inverse {
            for &old_right in &inverse {
                let old_output = table.entries()[old_left * value_count + old_right].index();
                bytes.push(u8::try_from(mapping[old_output]).expect("value fits in u8"));
            }
        }
    }
    bytes
}

fn is_bijection(mapping: &[TruthValueId], value_count: usize) -> bool {
    if mapping.len() != value_count {
        return false;
    }
    let mut seen = vec![false; value_count];
    for value in mapping {
        if value.index() >= value_count || seen[value.index()] {
            return false;
        }
        seen[value.index()] = true;
    }
    true
}

fn next_permutation(values: &mut [usize]) -> bool {
    let Some(pivot) = (0..values.len().saturating_sub(1))
        .rev()
        .find(|&index| values[index] < values[index + 1])
    else {
        return false;
    };
    let successor = (pivot + 1..values.len())
        .rev()
        .find(|&index| values[pivot] < values[index])
        .expect("a pivot has a larger suffix value");
    values.swap(pivot, successor);
    values[pivot + 1..].reverse();
    true
}

fn dense_value(index: usize) -> TruthValueId {
    TruthValueId(u8::try_from(index).expect("validated finite value index fits in u8"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::{classical, k3, l3, lp, FiniteLogicDefinition};

    fn relabel(logic: &FiniteLogic, mapping: &[usize], id: &str) -> FiniteLogic {
        let n = logic.value_count();
        let mut inverse = vec![0usize; n];
        for (old, &new) in mapping.iter().enumerate() {
            inverse[new] = old;
        }
        let names = inverse
            .iter()
            .map(|old| format!("renamed-{}", logic.value_names()[*old]))
            .collect();
        let unary = inverse
            .iter()
            .map(|&old| dense_value(mapping[logic.not_table().entries()[old].index()]))
            .collect();
        let binary = |entries: &[TruthValueId]| {
            inverse
                .iter()
                .flat_map(|&left| {
                    inverse
                        .iter()
                        .map(move |&right| dense_value(mapping[entries[left * n + right].index()]))
                })
                .collect()
        };
        FiniteLogic::try_new(FiniteLogicDefinition {
            id: id.to_owned(),
            name: format!("Relabeled {}", logic.name()),
            value_names: names,
            designated: logic
                .designated_values()
                .iter()
                .map(|value| dense_value(mapping[value.index()]))
                .collect(),
            false_value: dense_value(mapping[logic.false_value().index()]),
            true_value: dense_value(mapping[logic.true_value().index()]),
            not: unary,
            and: binary(logic.and_table().entries()),
            or: binary(logic.or_table().entries()),
            implies: binary(logic.implies_table().entries()),
            iff: binary(logic.iff_table().entries()),
        })
        .expect("relabeling preserves totality")
    }

    #[test]
    fn exact_certificates_cover_classical_and_k3_permutations() {
        for (logic, mapping) in [(classical(), vec![1, 0]), (k3(), vec![2, 0, 1])] {
            let permuted = relabel(logic, &mapping, "permuted");
            let certificate = find_isomorphism(logic, &permuted)
                .expect("small domain")
                .expect("structures are isomorphic");
            assert!(verify_isomorphism(logic, &permuted, &certificate.mapping));
            assert_eq!(
                canonical_fingerprint(logic).unwrap(),
                canonical_fingerprint(&permuted).unwrap()
            );
        }
    }

    #[test]
    fn designation_and_operator_differences_prevent_isomorphism() {
        assert_eq!(find_isomorphism(k3(), lp()).unwrap(), None);
        assert_eq!(find_isomorphism(k3(), l3()).unwrap(), None);

        let mut modified = relabel(k3(), &[0, 1, 2], "modified");
        let mut definition = FiniteLogicDefinition {
            id: "modified-cell".to_owned(),
            name: "Modified cell".to_owned(),
            value_names: modified.value_names().to_vec(),
            designated: modified.designated_values().to_vec(),
            false_value: modified.false_value(),
            true_value: modified.true_value(),
            not: modified.not_table().entries().to_vec(),
            and: modified.and_table().entries().to_vec(),
            or: modified.or_table().entries().to_vec(),
            implies: modified.implies_table().entries().to_vec(),
            iff: modified.iff_table().entries().to_vec(),
        };
        definition.and[0] = TruthValueId(2);
        modified = FiniteLogic::try_new(definition).expect("modified total logic");
        assert_eq!(find_isomorphism(k3(), &modified).unwrap(), None);
        assert_ne!(
            canonical_fingerprint(k3()).unwrap(),
            canonical_fingerprint(&modified).unwrap()
        );
    }

    #[test]
    fn malformed_mapping_is_not_a_certificate() {
        assert!(!verify_isomorphism(k3(), k3(), &[TruthValueId(0)]));
        assert!(!verify_isomorphism(
            k3(),
            k3(),
            &[TruthValueId(0), TruthValueId(0), TruthValueId(2)]
        ));
    }
}
