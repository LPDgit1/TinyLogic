//! Regression tests for the public shared-layout equivalence boundary.

use tinylogic::logic::{lp, TruthValueId};
use tinylogic::query::{
    boolean, finite, prepare_equivalence, EquivalencePreparationError, EquivalenceResult,
    FormulaSide, QueryPolicy,
};

#[test]
fn independently_named_variables_cannot_collapse_to_the_same_slot() {
    let prepared = prepare_equivalence("p", "q").expect("both formulas should prepare");

    assert_eq!(prepared.variable_layout().names(), ["p", "q"]);
    assert_eq!(prepared.variable_count(), 2);
    assert_eq!(
        boolean::equivalent(&prepared, QueryPolicy::default()),
        Ok(EquivalenceResult::Different {
            assignment: vec![false, true],
            left: false,
            right: true,
        })
    );
}

#[test]
fn shared_names_retain_their_identity() {
    let prepared = prepare_equivalence("p", "p").expect("both formulas should prepare");

    assert_eq!(prepared.variable_layout().names(), ["p"]);
    assert_eq!(
        boolean::equivalent(&prepared, QueryPolicy::default()),
        Ok(EquivalenceResult::Equivalent)
    );
}

#[test]
fn right_only_names_extend_the_left_layout_deterministically() {
    let prepared = prepare_equivalence("p", "p | q").expect("both formulas should prepare");

    assert_eq!(prepared.variable_layout().names(), ["p", "q"]);
    assert_eq!(
        boolean::equivalent(&prepared, QueryPolicy::default()),
        Ok(EquivalenceResult::Different {
            assignment: vec![false, true],
            left: false,
            right: true,
        })
    );
}

#[test]
fn witnesses_follow_the_shared_first_appearance_order() {
    let prepared = prepare_equivalence("q -> p", "p -> q").expect("both formulas should prepare");

    assert_eq!(prepared.variable_layout().names(), ["q", "p"]);
    assert_eq!(
        boolean::equivalent(&prepared, QueryPolicy::default()),
        Ok(EquivalenceResult::Different {
            assignment: vec![false, true],
            left: true,
            right: false,
        })
    );
}

#[test]
fn constant_only_pairs_use_the_empty_layout() {
    let prepared = prepare_equivalence("true", "false").expect("constants should prepare");

    assert!(prepared.variable_layout().is_empty());
    assert_eq!(
        boolean::equivalent(&prepared, QueryPolicy::default()),
        Ok(EquivalenceResult::Different {
            assignment: Vec::new(),
            left: true,
            right: false,
        })
    );
}

#[test]
fn finite_queries_use_the_same_safe_layout_contract() {
    let prepared = prepare_equivalence("p", "q").expect("both formulas should prepare");

    assert_eq!(
        finite::equivalent(&prepared, lp(), QueryPolicy::default()),
        Ok(EquivalenceResult::Different {
            assignment: vec![TruthValueId(0), TruthValueId(1)],
            left: TruthValueId(0),
            right: TruthValueId(1),
        })
    );
}

#[test]
fn preparation_errors_identify_the_failing_side() {
    assert!(matches!(
        prepare_equivalence("p", "("),
        Err(EquivalencePreparationError::Parse {
            side: FormulaSide::Right,
            ..
        })
    ));
}
