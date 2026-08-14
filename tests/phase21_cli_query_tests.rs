use std::ffi::OsStr;
use std::process::{Command, Output};

use tinylogic::compiler::compile;
use tinylogic::ir::CompiledFormula;
use tinylogic::logic::{k3, l3, FiniteLogic, TruthValueId};
use tinylogic::parser::parse;
use tinylogic::query::{
    boolean, finite, prepare_equivalence, EquivalenceResult, QueryPolicy, ValidityResult,
    VariableLayout,
};
use tinylogic::symbols::SymbolTable;

fn run<S: AsRef<OsStr>>(args: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tinylogic"))
        .args(args)
        .output()
        .expect("tinylogic executable should start")
}

fn stdout(output: &Output) -> String {
    std::str::from_utf8(&output.stdout)
        .expect("stdout should be UTF-8")
        .replace("\r\n", "\n")
}

fn stderr(output: &Output) -> String {
    std::str::from_utf8(&output.stderr)
        .expect("stderr should be UTF-8")
        .replace("\r\n", "\n")
}

fn compile_one(source: &str) -> (CompiledFormula, SymbolTable) {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");
    (program, symbols)
}

fn boolean_validity_text(result: ValidityResult<bool>, symbols: &SymbolTable) -> String {
    match result {
        ValidityResult::Valid => "VALID\n".to_owned(),
        ValidityResult::Invalid { assignment, result } => {
            assert!(!result, "a Boolean counterexample must evaluate to false");
            let mut text = "NOT VALID\n\nCounterexample:\n".to_owned();
            if assignment.is_empty() {
                text.push_str("(empty valuation)\n");
            } else {
                for ((_, name), value) in symbols.iter().zip(assignment) {
                    text.push_str(&format!("{name} = {value}\n"));
                }
            }
            text
        }
    }
}

fn finite_validity_text(
    result: ValidityResult<TruthValueId>,
    symbols: &SymbolTable,
    logic: &FiniteLogic,
) -> String {
    match result {
        ValidityResult::Valid => "VALID\n".to_owned(),
        ValidityResult::Invalid { assignment, result } => {
            let mut text = "NOT VALID\n\nCounterexample:\n".to_owned();
            if assignment.is_empty() {
                text.push_str("(empty valuation)\n");
            } else {
                for ((_, name), value) in symbols.iter().zip(assignment) {
                    let value = logic
                        .value_name(value)
                        .expect("query result should stay inside the logic domain");
                    text.push_str(&format!("{name} = {value}\n"));
                }
            }
            let result = logic
                .value_name(result)
                .expect("query result should stay inside the logic domain");
            text.push_str(&format!("\nResult: {result}\nDesignated: no\n"));
            text
        }
    }
}

fn finite_equivalence_text(
    result: EquivalenceResult<TruthValueId>,
    layout: &VariableLayout,
    logic: &FiniteLogic,
) -> String {
    match result {
        EquivalenceResult::Equivalent => "EQUIVALENT\n".to_owned(),
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => {
            let mut text = "NOT EQUIVALENT\n\nWitness:\n".to_owned();
            if assignment.is_empty() {
                text.push_str("(empty valuation)\n");
            } else {
                for (name, value) in layout.iter().zip(assignment) {
                    let value = logic
                        .value_name(value)
                        .expect("query result should stay inside the logic domain");
                    text.push_str(&format!("{name} = {value}\n"));
                }
            }
            let left = logic
                .value_name(left)
                .expect("left result should stay inside the logic domain");
            let right = logic
                .value_name(right)
                .expect("right result should stay inside the logic domain");
            text.push_str(&format!("\nleft  = {left}\nright = {right}\n"));
            text
        }
    }
}

#[test]
fn boolean_cli_validity_matches_the_structured_query_result() {
    let formula = "p -> q";
    let (program, symbols) = compile_one(formula);
    let result = boolean::valid(&program, QueryPolicy::default())
        .expect("small Boolean validity query should succeed");
    let expected = boolean_validity_text(result, &symbols);

    let output = run(&["valid", formula]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), expected);
}

#[test]
fn finite_cli_validity_matches_the_structured_query_result() {
    let formula = "p | !p";
    let (program, symbols) = compile_one(formula);
    let result = finite::valid(&program, k3(), QueryPolicy::default())
        .expect("small K3 validity query should succeed");
    let expected = finite_validity_text(result, &symbols, k3());

    let output = run(&["valid", formula, "--logic", "k3"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), expected);
}

#[test]
fn finite_cli_equivalence_matches_the_structured_query_result() {
    let left = "p -> q";
    let right = "!p | q";
    let prepared = prepare_equivalence(left, right).expect("test pair should prepare");
    let result = finite::equivalent(&prepared, l3(), QueryPolicy::default())
        .expect("small L3 equivalence query should succeed");
    let expected = finite_equivalence_text(result, prepared.variable_layout(), l3());

    let output = run(&["equivalent", left, right, "--logic", "l3"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), expected);
}

fn variable_disjunction(variable_count: usize) -> String {
    (0..variable_count)
        .map(|index| format!("p{index}"))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn rendered_table_line_count(text: &str) -> usize {
    text.lines().filter(|line| line.contains(" | ")).count()
}

#[test]
fn table_default_limit_is_explicit_and_renders_only_the_selected_rows() {
    let formula = variable_disjunction(10);
    let output = run(&["table".to_owned(), formula]);
    assert!(output.status.success(), "{}", stderr(&output));

    let text = stdout(&output);
    assert_eq!(
        rendered_table_line_count(&text),
        1_001,
        "the header plus exactly 1000 data rows should be rendered"
    );
    assert!(
        text.ends_with("Showing first 1000 of 1024 rows.\nUse --limit 1024 to show all rows.\n")
    );
}

#[test]
fn explicit_limit_can_render_the_complete_table() {
    let formula = variable_disjunction(10);
    let output = run(&[
        "table".to_owned(),
        formula,
        "--limit".to_owned(),
        "1024".to_owned(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));

    let text = stdout(&output);
    assert_eq!(
        rendered_table_line_count(&text),
        1_025,
        "the header plus all 1024 data rows should be rendered"
    );
    assert!(!text.contains("Showing first"));
    assert!(text.ends_with("1 1 1 1 1 1 1 1 1 1 | 1\n"));
}

#[test]
fn large_table_default_page_succeeds_without_promising_one_huge_cli_render() {
    let formula = variable_disjunction(25);
    let output = run(&["table".to_owned(), formula]);
    assert!(output.status.success(), "{}", stderr(&output));

    let text = stdout(&output);
    assert_eq!(
        rendered_table_line_count(&text),
        1_001,
        "the header plus exactly 1000 data rows should be rendered"
    );
    assert!(text.ends_with(
        "Showing first 1000 of 33554432 rows.\nA single table request is limited to 1048576 rows; use the library range API for other pages.\n"
    ));
    assert!(!text.contains("Use --limit 33554432"));
}

#[test]
fn table_rejects_invalid_limits_without_partial_output() {
    let exact_cases: &[(&[&str], &str)] = &[
        (
            &["table", "p", "--limit", "0"],
            "--limit must be greater than zero",
        ),
        (
            &["table", "p", "--limit", "many"],
            "invalid --limit value 'many'; expected a positive integer",
        ),
    ];

    for (args, expected) in exact_cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(stdout(&output).is_empty(), "arguments: {args:?}");
        assert!(
            stderr(&output).contains(expected),
            "missing {expected:?} for arguments {args:?}: {}",
            stderr(&output)
        );
    }

    for args in [
        &["table", "p", "--limit"][..],
        &["table", "p", "--limit", "1", "--limit", "2"][..],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(stdout(&output).is_empty(), "arguments: {args:?}");
        assert!(
            stderr(&output).contains("--limit"),
            "diagnostic should identify --limit for arguments {args:?}: {}",
            stderr(&output)
        );
    }
}
