//! Dependency-free built-in finite logics with stable machine IDs.
//!
//! All connectives, including implication and biconditional, are materialized
//! as explicit validated tables. K3 and LP use the same strong-Kleene truth
//! functions but different middle-value names and designated sets. L3 uses
//! the three-element Łukasiewicz operations described below. Belnap-style FOUR
//! is deliberately deferred because implication and biconditional have no
//! single unambiguous convention.

use std::sync::OnceLock;

use super::finite::{FiniteLogic, FiniteLogicDefinition, TruthValueId};

/// Built-in IDs in stable inspection and help-text order.
pub const BUILTIN_LOGIC_IDS: [&str; 4] = ["classical", "k3", "lp", "l3"];

static CLASSICAL: OnceLock<FiniteLogic> = OnceLock::new();
static K3: OnceLock<FiniteLogic> = OnceLock::new();
static LP: OnceLock<FiniteLogic> = OnceLock::new();
static L3: OnceLock<FiniteLogic> = OnceLock::new();

/// Returns two-valued classical propositional semantics.
#[must_use]
pub fn classical() -> &'static FiniteLogic {
    CLASSICAL.get_or_init(|| {
        validated(FiniteLogicDefinition {
            id: "classical".to_owned(),
            name: "Classical propositional logic".to_owned(),
            value_names: names(&["F", "T"]),
            designated: ids(&[1]),
            false_value: id(0),
            true_value: id(1),
            not: ids(&[1, 0]),
            and: ids(&[0, 0, 0, 1]),
            or: ids(&[0, 1, 1, 1]),
            implies: ids(&[1, 1, 0, 1]),
            iff: ids(&[1, 0, 0, 1]),
        })
    })
}

/// Returns Kleene K3 with values `F < U < T`.
///
/// Negation fixes `U`; conjunction and disjunction are lattice minimum and
/// maximum; implication is material (`not(a) or b`); and biconditional is the
/// conjunction of both material implications. Only `T` is designated.
#[must_use]
pub fn k3() -> &'static FiniteLogic {
    K3.get_or_init(|| {
        validated(FiniteLogicDefinition {
            id: "k3".to_owned(),
            name: "Kleene K3".to_owned(),
            value_names: names(&["F", "U", "T"]),
            designated: ids(&[2]),
            false_value: id(0),
            true_value: id(2),
            not: ids(&[2, 1, 0]),
            and: ids(&[0, 0, 0, 0, 1, 1, 0, 1, 2]),
            or: ids(&[0, 1, 2, 1, 1, 2, 2, 2, 2]),
            implies: ids(&[2, 2, 2, 1, 1, 2, 0, 1, 2]),
            iff: ids(&[2, 1, 0, 1, 1, 1, 0, 1, 2]),
        })
    })
}

/// Returns Priest LP with values `F < B < T`.
///
/// `B` represents both true and false. The truth functions are the same
/// strong-Kleene matrices used by this module's K3 definition (with `B` in the
/// middle position), including material implication and its induced
/// biconditional. Both `B` and `T` are designated.
#[must_use]
pub fn lp() -> &'static FiniteLogic {
    LP.get_or_init(|| {
        validated(FiniteLogicDefinition {
            id: "lp".to_owned(),
            name: "Priest LP".to_owned(),
            value_names: names(&["F", "B", "T"]),
            designated: ids(&[1, 2]),
            false_value: id(0),
            true_value: id(2),
            not: ids(&[2, 1, 0]),
            and: ids(&[0, 0, 0, 0, 1, 1, 0, 1, 2]),
            or: ids(&[0, 1, 2, 1, 1, 2, 2, 2, 2]),
            implies: ids(&[2, 2, 2, 1, 1, 2, 0, 1, 2]),
            iff: ids(&[2, 1, 0, 1, 1, 1, 0, 1, 2]),
        })
    })
}

/// Returns Łukasiewicz L3 with numeric values `F=0`, `M=1/2`, and `T=1`.
///
/// Negation is `1-a`; conjunction and disjunction are lattice minimum and
/// maximum; implication is `min(1, 1-a+b)`; and biconditional is the minimum
/// of the two directed implications. Only `T` is designated.
#[must_use]
pub fn l3() -> &'static FiniteLogic {
    L3.get_or_init(|| {
        validated(FiniteLogicDefinition {
            id: "l3".to_owned(),
            name: "Łukasiewicz L3".to_owned(),
            value_names: names(&["F", "M", "T"]),
            designated: ids(&[2]),
            false_value: id(0),
            true_value: id(2),
            not: ids(&[2, 1, 0]),
            and: ids(&[0, 0, 0, 0, 1, 1, 0, 1, 2]),
            or: ids(&[0, 1, 2, 1, 1, 2, 2, 2, 2]),
            implies: ids(&[2, 2, 2, 1, 2, 2, 0, 1, 2]),
            iff: ids(&[2, 1, 0, 1, 2, 1, 0, 1, 2]),
        })
    })
}

/// Looks up a built-in by its exact, case-sensitive stable ID.
#[must_use]
pub fn builtin_logic(logic_id: &str) -> Option<&'static FiniteLogic> {
    match logic_id {
        "classical" => Some(classical()),
        "k3" => Some(k3()),
        "lp" => Some(lp()),
        "l3" => Some(l3()),
        _ => None,
    }
}

/// Returns all built-ins in [`BUILTIN_LOGIC_IDS`] order.
#[must_use]
pub fn builtin_logics() -> [&'static FiniteLogic; 4] {
    [classical(), k3(), lp(), l3()]
}

fn id(value: u8) -> TruthValueId {
    TruthValueId(value)
}

fn ids(values: &[u8]) -> Vec<TruthValueId> {
    values.iter().copied().map(id).collect()
}

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn validated(definition: FiniteLogicDefinition) -> FiniteLogic {
    FiniteLogic::try_new(definition)
        .expect("TinyLogic's statically defined built-in tables must be valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_tables(
        logic: &FiniteLogic,
        not: &[u8],
        and: &[u8],
        or: &[u8],
        implies: &[u8],
        iff: &[u8],
    ) {
        assert_eq!(logic.not_table().entries(), ids(not));
        assert_eq!(logic.and_table().entries(), ids(and));
        assert_eq!(logic.or_table().entries(), ids(or));
        assert_eq!(logic.implies_table().entries(), ids(implies));
        assert_eq!(logic.iff_table().entries(), ids(iff));

        let value_count = logic.value_count();
        for left in 0..value_count {
            for right in 0..value_count {
                let left = id(u8::try_from(left).expect("small test domain"));
                let right = id(u8::try_from(right).expect("small test domain"));
                let index = left.index() * value_count + right.index();
                assert_eq!(logic.and_table().get(left, right), Some(ids(and)[index]));
                assert_eq!(logic.or_table().get(left, right), Some(ids(or)[index]));
                assert_eq!(
                    logic.implies_table().get(left, right),
                    Some(ids(implies)[index])
                );
                assert_eq!(logic.iff_table().get(left, right), Some(ids(iff)[index]));
            }
        }
    }

    #[test]
    fn registry_uses_only_the_four_stable_exact_ids() {
        assert_eq!(builtin_logics().map(FiniteLogic::id), BUILTIN_LOGIC_IDS);
        for logic_id in BUILTIN_LOGIC_IDS {
            let first = builtin_logic(logic_id).expect("registered ID");
            let second = builtin_logic(logic_id).expect("registered ID");
            assert!(
                std::ptr::eq(first, second),
                "OnceLock should return one instance"
            );
        }
        assert!(builtin_logic("K3").is_none());
        assert!(builtin_logic("four").is_none());
    }

    #[test]
    fn classical_definition_matches_every_truth_function_cell() {
        let logic = classical();
        assert_eq!(logic.value_names(), ["F", "T"]);
        assert_eq!(logic.designated_values(), [id(1)]);
        assert_eq!(logic.false_value(), id(0));
        assert_eq!(logic.true_value(), id(1));
        assert_tables(
            logic,
            &[1, 0],
            &[0, 0, 0, 1],
            &[0, 1, 1, 1],
            &[1, 1, 0, 1],
            &[1, 0, 0, 1],
        );
    }

    #[test]
    fn k3_definition_matches_every_strong_kleene_cell() {
        let logic = k3();
        assert_eq!(logic.value_names(), ["F", "U", "T"]);
        assert_eq!(logic.designated_values(), [id(2)]);
        assert_tables(
            logic,
            &[2, 1, 0],
            &[0, 0, 0, 0, 1, 1, 0, 1, 2],
            &[0, 1, 2, 1, 1, 2, 2, 2, 2],
            &[2, 2, 2, 1, 1, 2, 0, 1, 2],
            &[2, 1, 0, 1, 1, 1, 0, 1, 2],
        );

        let excluded_middle = logic
            .or_table()
            .get(id(1), logic.not_table().get(id(1)).expect("U is in range"));
        assert_eq!(excluded_middle, Some(id(1)));
        assert!(!logic.is_designated(id(1)));
    }

    #[test]
    fn lp_definition_matches_every_cell_and_designates_both_and_true() {
        let logic = lp();
        assert_eq!(logic.value_names(), ["F", "B", "T"]);
        assert_eq!(logic.designated_values(), [id(1), id(2)]);
        assert_tables(
            logic,
            &[2, 1, 0],
            &[0, 0, 0, 0, 1, 1, 0, 1, 2],
            &[0, 1, 2, 1, 1, 2, 2, 2, 2],
            &[2, 2, 2, 1, 1, 2, 0, 1, 2],
            &[2, 1, 0, 1, 1, 1, 0, 1, 2],
        );

        let contradiction = logic
            .and_table()
            .get(id(1), logic.not_table().get(id(1)).expect("B is in range"));
        assert_eq!(contradiction, Some(id(1)));
        assert!(logic.is_designated(id(1)));
    }

    #[test]
    fn l3_definition_matches_every_lukasiewicz_cell() {
        let logic = l3();
        assert_eq!(logic.value_names(), ["F", "M", "T"]);
        assert_eq!(logic.designated_values(), [id(2)]);
        assert_tables(
            logic,
            &[2, 1, 0],
            &[0, 0, 0, 0, 1, 1, 0, 1, 2],
            &[0, 1, 2, 1, 1, 2, 2, 2, 2],
            &[2, 2, 2, 1, 2, 2, 0, 1, 2],
            &[2, 1, 0, 1, 2, 1, 0, 1, 2],
        );

        assert_eq!(logic.implies_table().get(id(1), id(1)), Some(id(2)));
        assert_eq!(k3().implies_table().get(id(1), id(1)), Some(id(1)));
    }
}
