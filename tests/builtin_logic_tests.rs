//! Full executable-table checks for every Phase 2 built-in. These expectations
//! are intentionally explicit so a single transcribed cell cannot silently
//! change a named logic.

use tinylogic::compiler::compile;
use tinylogic::evaluator::finite;
use tinylogic::logic::{
    builtin_logic, builtin_logics, builtins, FiniteLogic, TruthValueId, BUILTIN_LOGIC_IDS,
};
use tinylogic::parser::parse;
use tinylogic::symbols::SymbolTable;

fn ids(values: &[u8]) -> Vec<TruthValueId> {
    values.iter().copied().map(TruthValueId).collect()
}

fn truth_vector(logic: &FiniteLogic, source: &str) -> Vec<TruthValueId> {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");
    let row_count = (0..symbols.len())
        .try_fold(1usize, |rows, _| rows.checked_mul(logic.value_count()))
        .expect("small built-in truth table");
    let mut assignment = vec![TruthValueId(0); symbols.len()];
    let mut scratch = vec![logic.false_value(); program.register_count()];
    let mut results = Vec::with_capacity(row_count);

    for mut row in 0..row_count {
        for slot in assignment.iter_mut().rev() {
            *slot = TruthValueId(u8::try_from(row % logic.value_count()).expect("built-in ID"));
            row /= logic.value_count();
        }
        results.push(
            finite::evaluate_with_scratch(&program, logic, &assignment, &mut scratch)
                .expect("generated assignment should evaluate"),
        );
    }

    results
}

fn evaluate(logic: &FiniteLogic, source: &str, assignment: &[TruthValueId]) -> TruthValueId {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");
    finite::evaluate(&program, logic, assignment).expect("test assignment should evaluate")
}

#[allow(clippy::too_many_arguments)]
fn assert_complete_semantics(
    logic: &FiniteLogic,
    value_names: &[&str],
    designated: &[u8],
    false_value: u8,
    true_value: u8,
    not: &[u8],
    and: &[u8],
    or: &[u8],
    implies: &[u8],
    iff: &[u8],
) {
    assert_eq!(logic.value_count(), value_names.len());
    for (index, expected_name) in value_names.iter().copied().enumerate() {
        let value = TruthValueId(u8::try_from(index).expect("small built-in ID"));
        assert_eq!(logic.value_name(value), Some(expected_name));
        assert_eq!(logic.value_by_name(expected_name), Some(value));
        assert_eq!(logic.is_designated(value), designated.contains(&value.0));
    }

    assert_eq!(logic.false_value(), TruthValueId(false_value));
    assert_eq!(logic.true_value(), TruthValueId(true_value));
    assert_eq!(truth_vector(logic, "false"), ids(&[false_value]));
    assert_eq!(truth_vector(logic, "true"), ids(&[true_value]));
    assert_eq!(truth_vector(logic, "!p"), ids(not));
    assert_eq!(truth_vector(logic, "p & q"), ids(and));
    assert_eq!(truth_vector(logic, "p | q"), ids(or));
    assert_eq!(truth_vector(logic, "p -> q"), ids(implies));
    assert_eq!(truth_vector(logic, "p <-> q"), ids(iff));
}

#[test]
fn classical_builtin_matches_every_declared_table_entry() {
    assert_complete_semantics(
        builtins::classical(),
        &["F", "T"],
        &[1],
        0,
        1,
        &[1, 0],
        &[0, 0, 0, 1],
        &[0, 1, 1, 1],
        &[1, 1, 0, 1],
        &[1, 0, 0, 1],
    );
}

#[test]
fn builtin_registry_exposes_only_stable_exact_ids_in_documented_order() {
    assert_eq!(builtin_logics().map(FiniteLogic::id), BUILTIN_LOGIC_IDS);
    for logic_id in BUILTIN_LOGIC_IDS {
        assert_eq!(builtin_logic(logic_id).map(FiniteLogic::id), Some(logic_id));
    }
    assert!(builtin_logic("K3").is_none());
    assert!(builtin_logic("four").is_none());
    assert!(builtin_logic("").is_none());
}

#[test]
fn k3_builtin_matches_every_declared_table_entry() {
    assert_complete_semantics(
        builtins::k3(),
        &["F", "U", "T"],
        &[2],
        0,
        2,
        &[2, 1, 0],
        &[0, 0, 0, 0, 1, 1, 0, 1, 2],
        &[0, 1, 2, 1, 1, 2, 2, 2, 2],
        &[2, 2, 2, 1, 1, 2, 0, 1, 2],
        &[2, 1, 0, 1, 1, 1, 0, 1, 2],
    );
}

#[test]
fn lp_builtin_matches_every_declared_table_entry() {
    assert_complete_semantics(
        builtins::lp(),
        &["F", "B", "T"],
        &[1, 2],
        0,
        2,
        &[2, 1, 0],
        &[0, 0, 0, 0, 1, 1, 0, 1, 2],
        &[0, 1, 2, 1, 1, 2, 2, 2, 2],
        &[2, 2, 2, 1, 1, 2, 0, 1, 2],
        &[2, 1, 0, 1, 1, 1, 0, 1, 2],
    );
}

#[test]
fn l3_builtin_matches_every_declared_table_entry() {
    assert_complete_semantics(
        builtins::l3(),
        &["F", "M", "T"],
        &[2],
        0,
        2,
        &[2, 1, 0],
        &[0, 0, 0, 0, 1, 1, 0, 1, 2],
        &[0, 1, 2, 1, 1, 2, 2, 2, 2],
        &[2, 2, 2, 1, 2, 2, 0, 1, 2],
        &[2, 1, 0, 1, 2, 1, 0, 1, 2],
    );
}

#[test]
fn value_names_are_exact_and_case_sensitive() {
    for logic in [
        builtins::classical(),
        builtins::k3(),
        builtins::lp(),
        builtins::l3(),
    ] {
        assert_eq!(logic.value_by_name("unknown"), None);
        assert_eq!(logic.value_by_name("t"), None);
    }
    assert_eq!(builtins::k3().value_by_name("U"), Some(TruthValueId(1)));
    assert_eq!(builtins::lp().value_by_name("B"), Some(TruthValueId(1)));
    assert_eq!(builtins::l3().value_by_name("M"), Some(TruthValueId(1)));
}

#[test]
fn k3_excluded_middle_at_u_is_raw_u_and_not_designated() {
    let logic = builtins::k3();
    let result = evaluate(logic, "p | !p", &[TruthValueId(1)]);

    assert_eq!(result, TruthValueId(1));
    assert_eq!(logic.value_name(result), Some("U"));
    assert!(!logic.is_designated(result));

    let is_valid = (0..logic.value_count()).all(|value| {
        logic.is_designated(evaluate(
            logic,
            "p | !p",
            &[TruthValueId(u8::try_from(value).expect("K3 value ID"))],
        ))
    });
    assert!(!is_valid, "K3 excluded middle must fail at p=U");
}

#[test]
fn lp_inconsistent_value_and_its_negation_are_both_designated() {
    let logic = builtins::lp();
    let both = TruthValueId(1);

    assert_eq!(evaluate(logic, "p", &[both]), both);
    assert_eq!(evaluate(logic, "!p", &[both]), both);
    assert_eq!(evaluate(logic, "p & !p", &[both]), both);
    assert!(logic.is_designated(both));
    assert!(logic.is_designated(logic.true_value()));
    assert!(!logic.is_designated(logic.false_value()));
}

#[test]
fn l3_implication_and_iff_distinguish_middle_from_k3() {
    let middle = [TruthValueId(1)];

    assert_eq!(evaluate(builtins::l3(), "p -> p", &middle), TruthValueId(2));
    assert_eq!(evaluate(builtins::k3(), "p -> p", &middle), TruthValueId(1));
    assert_eq!(
        evaluate(builtins::l3(), "p <-> p", &middle),
        TruthValueId(2)
    );
    assert_eq!(
        evaluate(builtins::k3(), "p <-> p", &middle),
        TruthValueId(1)
    );
}
