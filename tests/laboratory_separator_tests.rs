use tinylogic::laboratory::{
    find_validity_separator, SeparatorSearchOptions, SeparatorSearchResult,
};
use tinylogic::logic::{k3, lp};
use tinylogic::query::QueryPolicy;

fn options(max_formula_size: usize, candidate_budget: usize) -> SeparatorSearchOptions {
    SeparatorSearchOptions {
        variable_count: 1,
        max_formula_size,
        candidate_budget,
        max_semantic_rows: 1_000_000,
        query_policy: QueryPolicy::DEFAULT,
    }
}

#[test]
fn finds_a_deterministic_minimum_size_k3_lp_separator() {
    let first =
        find_validity_separator(k3(), lp(), options(3, 1_000)).expect("bounded search succeeds");
    let second = find_validity_separator(k3(), lp(), options(3, 1_000)).expect("repeat succeeds");
    assert_eq!(first, second);

    let SeparatorSearchResult::Found {
        separator,
        candidates_checked,
        budget,
        semantic_rows_charged,
        semantic_row_budget,
    } = first
    else {
        panic!("K3 and LP have a small validity separator");
    };
    assert_eq!(separator.size, 3);
    assert_eq!(separator.formula, "(p -> p)");
    assert_ne!(
        separator.logic_a.validity.is_valid(),
        separator.logic_b.validity.is_valid()
    );
    assert!(candidates_checked <= budget);
    assert!(semantic_rows_charged <= semantic_row_budget);

    assert!(matches!(
        find_validity_separator(k3(), lp(), options(2, 1_000)).expect("smaller search succeeds"),
        SeparatorSearchResult::NoSeparatorWithinBounds { .. }
    ));
}

#[test]
fn bounded_negative_results_never_claim_nonexistence() {
    assert_eq!(
        find_validity_separator(k3(), k3(), options(3, 1_000)).expect("same-logic search succeeds"),
        SeparatorSearchResult::NoSeparatorWithinBounds {
            candidates_checked: 45,
            max_size: 3,
            budget: 1_000,
            semantic_rows_charged: 270,
            semantic_row_budget: 1_000_000,
        }
    );

    assert_eq!(
        find_validity_separator(k3(), lp(), options(3, 0)).expect("zero budget is structured"),
        SeparatorSearchResult::CandidateBudgetExhausted {
            candidates_checked: 0,
            largest_complete_size: 0,
            budget: 0,
            semantic_rows_charged: 0,
            semantic_row_budget: 1_000_000,
        }
    );
}

#[test]
fn zero_formula_size_is_a_completed_empty_bound() {
    assert_eq!(
        find_validity_separator(k3(), lp(), options(0, 100)).expect("empty bound succeeds"),
        SeparatorSearchResult::NoSeparatorWithinBounds {
            candidates_checked: 0,
            max_size: 0,
            budget: 100,
            semantic_rows_charged: 0,
            semantic_row_budget: 1_000_000,
        }
    );
}

#[test]
fn aggregate_semantic_budget_is_enforced_across_candidates() {
    let mut bounded = options(3, 1_000);
    // K3 and LP each have three rows for one variable, so a candidate is
    // conservatively charged six rows. Two candidates fit; the third does not.
    bounded.max_semantic_rows = 12;
    assert_eq!(
        find_validity_separator(k3(), lp(), bounded).expect("budget exhaustion is an outcome"),
        SeparatorSearchResult::SemanticWorkBudgetExhausted {
            candidates_checked: 2,
            largest_complete_size: 0,
            semantic_rows_charged: 12,
            next_candidate_rows: 6,
            semantic_row_budget: 12,
        }
    );
}
