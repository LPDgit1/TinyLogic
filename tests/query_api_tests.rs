//! Direct tests for the presentation-neutral Query API.

use tinylogic::ast::{Expr, TruthConstant};
use tinylogic::compiler::compile;
use tinylogic::evaluator::{finite as finite_evaluator, scalar};
use tinylogic::ir::CompiledFormula;
use tinylogic::logic::{
    builtin_logics, k3, l3, lp, AssignmentEnumerationError, FiniteLogic, FiniteLogicDefinition,
    TruthValueId,
};
use tinylogic::parser::parse;
use tinylogic::query::{
    boolean as boolean_query, finite as finite_query, prepare_equivalence, EquivalenceResult,
    QueryBufferKind, QueryError, QueryPolicy, ValidityResult, DEFAULT_MAX_DISPLAY_ROWS,
    DEFAULT_MAX_EXHAUSTIVE_ROWS, DEFAULT_MAX_TABLE_PAGE_ROWS,
};
use tinylogic::symbols::{SymbolId, SymbolTable};

fn program(source: &str) -> CompiledFormula {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    compile(&expression, symbols.len()).expect("test formula should compile")
}

fn permissive_policy() -> QueryPolicy {
    QueryPolicy::new(usize::MAX, usize::MAX, usize::MAX)
}

fn one_valued_logic() -> FiniteLogic {
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: "one".to_owned(),
        name: "One-valued test logic".to_owned(),
        value_names: vec!["V".to_owned()],
        designated: vec![TruthValueId(0)],
        false_value: TruthValueId(0),
        true_value: TruthValueId(0),
        not: vec![TruthValueId(0)],
        and: vec![TruthValueId(0)],
        or: vec![TruthValueId(0)],
        implies: vec![TruthValueId(0)],
        iff: vec![TruthValueId(0)],
    })
    .expect("one-element tables are valid")
}

#[test]
fn default_policy_separates_exhaustive_page_and_display_limits() {
    assert_eq!(DEFAULT_MAX_EXHAUSTIVE_ROWS, 1_048_576);
    assert_eq!(DEFAULT_MAX_TABLE_PAGE_ROWS, 1_048_576);
    assert_eq!(DEFAULT_MAX_DISPLAY_ROWS, 1_000);
    assert_eq!(
        QueryPolicy::default(),
        QueryPolicy::new(
            DEFAULT_MAX_EXHAUSTIVE_ROWS,
            DEFAULT_MAX_TABLE_PAGE_ROWS,
            DEFAULT_MAX_DISPLAY_ROWS,
        )
    );
}

#[test]
fn boolean_validity_returns_structured_deterministic_witnesses() {
    assert_eq!(
        boolean_query::valid(&program("p | !p"), permissive_policy()),
        Ok(ValidityResult::Valid)
    );

    assert_eq!(
        boolean_query::valid(&program("p -> q"), permissive_policy()),
        Ok(ValidityResult::Invalid {
            assignment: vec![true, false],
            result: false,
        })
    );
}

#[test]
fn finite_validity_preserves_raw_counterexample_values() {
    assert_eq!(
        finite_query::valid(&program("p | true"), k3(), permissive_policy()),
        Ok(ValidityResult::Valid)
    );
    assert_eq!(
        finite_query::valid(&program("p | !p"), k3(), permissive_policy()),
        Ok(ValidityResult::Invalid {
            assignment: vec![TruthValueId(1)],
            result: TruthValueId(1),
        })
    );
}

#[test]
fn lp_validity_uses_all_designated_values() {
    // At p=B this formula returns B rather than T. It is nevertheless valid
    // because the LP built-in designates both B and T.
    assert_eq!(
        finite_query::valid(&program("p | !p"), lp(), permissive_policy()),
        Ok(ValidityResult::Valid)
    );
}

#[test]
fn equivalence_compares_raw_values_not_designated_status() {
    let prepared = prepare_equivalence("p | !p", "true").expect("shared preparation");
    assert_eq!(
        finite_query::equivalent(&prepared, lp(), permissive_policy()),
        Ok(EquivalenceResult::Different {
            assignment: vec![TruthValueId(1)],
            left: TruthValueId(1),
            right: TruthValueId(2),
        })
    );

    let prepared = prepare_equivalence("p", "p & p").expect("shared preparation");
    assert_eq!(
        finite_query::equivalent(&prepared, l3(), permissive_policy()),
        Ok(EquivalenceResult::Equivalent)
    );
}

#[test]
fn boolean_equivalence_returns_the_first_separating_assignment() {
    let prepared = prepare_equivalence("p", "q").expect("shared preparation");
    assert_eq!(
        boolean_query::equivalent(&prepared, permissive_policy()),
        Ok(EquivalenceResult::Different {
            assignment: vec![false, true],
            left: false,
            right: true,
        })
    );
}

#[test]
fn default_truth_table_cursor_applies_only_the_display_limit() {
    let compiled = program("p -> q");
    let policy = QueryPolicy::new(4, 4, 2);
    let mut cursor = boolean_query::truth_table(&compiled, policy).expect("four rows fit");

    assert_eq!(cursor.total_rows(), 4);
    assert_eq!(cursor.selected_range(), 0..2);
    assert_eq!(cursor.remaining_rows(), 2);
    assert!(cursor.is_truncated());

    let first = cursor.next_row().expect("row evaluation").expect("row 0");
    assert_eq!(first.row_index, 0);
    assert_eq!(first.assignment, [false, false]);
    assert!(first.result);

    let second = cursor.next_row().expect("row evaluation").expect("row 1");
    assert_eq!(second.row_index, 1);
    assert_eq!(second.assignment, [false, true]);
    assert!(second.result);
    assert_eq!(cursor.remaining_rows(), 0);
    assert!(cursor.next_row().expect("end is not an error").is_none());

    // The same small display default does not stop validity from computing all
    // four rows.
    assert_eq!(
        boolean_query::valid(&program("p | !p | q | !q"), policy),
        Ok(ValidityResult::Valid)
    );
}

#[test]
fn finite_truth_table_range_jumps_directly_to_a_page() {
    let program = program("p | q");
    let mut cursor =
        finite_query::truth_table_range(&program, k3(), QueryPolicy::new(9, 3, 1), 4..7)
            .expect("requested page is within the nine-row table");

    assert_eq!(cursor.total_rows(), 9);
    assert_eq!(cursor.selected_range(), 4..7);
    assert_eq!(cursor.remaining_rows(), 3);
    assert!(cursor.is_truncated());

    let mut observed = Vec::new();
    while let Some(row) = cursor.next_row().expect("trusted row should evaluate") {
        observed.push((row.row_index, row.assignment.to_vec(), row.result));
    }
    assert_eq!(
        observed,
        [
            (4, vec![TruthValueId(1), TruthValueId(1)], TruthValueId(1)),
            (5, vec![TruthValueId(1), TruthValueId(2)], TruthValueId(2)),
            (6, vec![TruthValueId(2), TruthValueId(0)], TruthValueId(2)),
        ]
    );
}

#[test]
fn row_ranges_are_checked_without_materializing_rows() {
    let program = program("p");
    let policy = QueryPolicy::new(2, 2, 1);
    let reversed = std::ops::Range { start: 2, end: 1 };
    assert_eq!(
        boolean_query::truth_table_range(&program, policy, reversed)
            .expect_err("reversed range must fail"),
        QueryError::RowRangeOutOfBounds {
            start: 2,
            end: 1,
            total_rows: 2,
        }
    );
    assert_eq!(
        boolean_query::truth_table_range(&program, policy, 1..3)
            .expect_err("range end must be bounded"),
        QueryError::RowRangeOutOfBounds {
            start: 1,
            end: 3,
            total_rows: 2,
        }
    );
}

#[test]
fn exhaustive_queries_enforce_the_compute_budget() {
    let boolean = program("p & q & r");
    assert_eq!(
        boolean_query::valid(&boolean, QueryPolicy::new(7, 7, 7)),
        Err(QueryError::ComputeBudgetExceeded {
            required_rows: 8,
            max_exhaustive_rows: 7,
        })
    );

    let finite = program("p & q");
    assert_eq!(
        finite_query::valid(&finite, k3(), QueryPolicy::new(8, 8, 8)),
        Err(QueryError::ComputeBudgetExceeded {
            required_rows: 9,
            max_exhaustive_rows: 8,
        })
    );
}

#[test]
fn impossible_query_buffers_return_structured_errors_without_panicking() {
    // A one-valued space has 1^n = 1 row for every n, so row-count overflow
    // and the compute budget cannot protect this independent dimension.
    let wide_constant = compile(&Expr::Const(TruthConstant::True), usize::MAX)
        .expect("a constant does not reference any of the declared slots");
    let logic = one_valued_logic();
    let expected = QueryError::BufferAllocation {
        buffer: QueryBufferKind::Assignment,
        requested: usize::MAX,
    };
    assert_eq!(
        expected.to_string(),
        format!(
            "could not allocate the assignment query buffer with {} elements",
            usize::MAX
        )
    );
    assert!(std::error::Error::source(&expected).is_none());

    assert_eq!(
        finite_query::valid(&wide_constant, &logic, permissive_policy()),
        Err(expected.clone())
    );
    assert_eq!(
        finite_query::truth_table(&wide_constant, &logic, permissive_policy())
            .expect_err("default cursor construction must be fallible"),
        expected.clone()
    );
    assert_eq!(
        finite_query::truth_table_range(&wide_constant, &logic, permissive_policy(), 0..1,)
            .expect_err("ranged cursor construction must be fallible"),
        expected
    );

    // Boolean planning rejects the same width even earlier because 2^n does
    // not fit usize; this path also remains a structured non-panic error.
    assert_eq!(
        boolean_query::valid(&wide_constant, permissive_policy()),
        Err(QueryError::AssignmentSpace(
            AssignmentEnumerationError::AssignmentCountOverflow {
                value_count: 2,
                variable_count: usize::MAX,
            }
        ))
    );
}

#[test]
fn direct_evaluation_remains_independent_of_query_budgets() {
    let program = compile(&Expr::Var(SymbolId(20)), 21).expect("dense variable is in range");
    let mut assignment = vec![false; 21];
    assignment[20] = true;
    assert_eq!(scalar::evaluate(&program, &assignment), Ok(true));
    assert_eq!(
        boolean_query::valid(&program, QueryPolicy::default()),
        Err(QueryError::ComputeBudgetExceeded {
            required_rows: 2_097_152,
            max_exhaustive_rows: DEFAULT_MAX_EXHAUSTIVE_ROWS,
        })
    );
}

#[test]
fn large_truth_tables_are_pageable_even_when_exhaustive_queries_are_rejected() {
    let program =
        compile(&Expr::Var(SymbolId(24)), 25).expect("the referenced variable is in range");
    let policy = QueryPolicy::default();

    assert_eq!(
        boolean_query::valid(&program, policy),
        Err(QueryError::ComputeBudgetExceeded {
            required_rows: 33_554_432,
            max_exhaustive_rows: DEFAULT_MAX_EXHAUSTIVE_ROWS,
        })
    );

    let mut default_page = boolean_query::truth_table(&program, policy)
        .expect("the default bounded page must not inherit the exhaustive limit");
    assert_eq!(default_page.total_rows(), 33_554_432);
    assert_eq!(default_page.selected_range(), 0..DEFAULT_MAX_DISPLAY_ROWS);
    assert!(default_page.is_truncated());
    assert_eq!(
        default_page
            .next_row()
            .expect("the first row should evaluate")
            .expect("the page is non-empty")
            .row_index,
        0
    );

    let mut later_page = boolean_query::truth_table_range(&program, policy, 10_000_000..10_000_100)
        .expect("a bounded later page should jump directly into the table");
    let first_later_row = later_page
        .next_row()
        .expect("the later row should evaluate")
        .expect("the requested page is non-empty");
    assert_eq!(first_later_row.row_index, 10_000_000);
    assert!(!first_later_row.result);
}

#[test]
fn truth_table_page_budget_is_independent_and_explicit() {
    let program =
        compile(&Expr::Var(SymbolId(24)), 25).expect("the referenced variable is in range");
    let policy = QueryPolicy::default();
    let requested_rows = DEFAULT_MAX_TABLE_PAGE_ROWS + 1;

    assert_eq!(
        boolean_query::truth_table_range(&program, policy, 0..requested_rows)
            .expect_err("one page cannot exceed its own limit"),
        QueryError::TablePageBudgetExceeded {
            requested_rows,
            max_table_page_rows: DEFAULT_MAX_TABLE_PAGE_ROWS,
        }
    );
}

#[test]
fn trusted_query_evaluation_matches_the_checked_public_evaluator() {
    let program = program("(p -> q) <-> (!q -> !p) & (p | q)");

    for logic in builtin_logics() {
        let row_count = logic.value_count().pow(2);
        let mut cursor =
            finite_query::truth_table_range(&program, logic, permissive_policy(), 0..row_count)
                .expect("small built-in table should fit");

        while let Some(row) = cursor.next_row().expect("query evaluation should succeed") {
            let checked = finite_evaluator::evaluate(&program, logic, row.assignment)
                .expect("cursor assignments satisfy the public evaluator");
            assert_eq!(
                row.result,
                checked,
                "trusted and checked paths differ for {} row {}",
                logic.id(),
                row.row_index
            );
        }
    }
}

#[test]
fn truth_table_cursor_reuses_its_assignment_buffer() {
    let program = program("p | q");
    let mut cursor = finite_query::truth_table_range(&program, k3(), permissive_policy(), 0..2)
        .expect("small range");

    let first_pointer = cursor
        .next_row()
        .expect("row evaluation")
        .expect("first row")
        .assignment
        .as_ptr();
    let second_pointer = cursor
        .next_row()
        .expect("row evaluation")
        .expect("second row")
        .assignment
        .as_ptr();
    assert_eq!(first_pointer, second_pointer);
}
