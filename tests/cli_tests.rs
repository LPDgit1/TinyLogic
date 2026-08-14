use std::ffi::OsStr;
use std::process::{Command, Output};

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

#[test]
fn eval_prints_boolean_result() {
    let output = run(&["eval", "p & !q", "p=true", "q=false"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "true\n");
}

#[test]
fn eval_accepts_constants_without_assignments() {
    let output = run(&["eval", "true <-> !false"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "true\n");
}

#[test]
fn eval_rejects_missing_and_unknown_assignments() {
    let missing = run(&["eval", "p & q", "p=true"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("q"));

    let unknown = run(&["eval", "p", "p=true", "q=false"]);
    assert!(!unknown.status.success());
    assert!(stderr(&unknown).contains("q"));
}

#[test]
fn table_uses_first_appearance_order_and_binary_counting() {
    let output = run(&["table", "(p -> q) & p"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "p q | result\n0 0 | 0\n0 1 | 0\n1 0 | 0\n1 1 | 1\n"
    );
}

#[test]
fn valid_reports_success_and_a_counterexample() {
    let valid = run(&["valid", "(p & (p -> q)) -> q"]);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert_eq!(stdout(&valid), "VALID\n");

    let invalid = run(&["valid", "p -> q"]);
    assert!(invalid.status.success(), "{}", stderr(&invalid));
    assert_eq!(
        stdout(&invalid),
        "NOT VALID\n\nCounterexample:\np = true\nq = false\n"
    );
}

#[test]
fn equivalent_reports_success_and_a_distinguishing_valuation() {
    let equal = run(&["equivalent", "p -> q", "!p | q"]);
    assert!(equal.status.success(), "{}", stderr(&equal));
    assert_eq!(stdout(&equal), "EQUIVALENT\n");

    let different = run(&["equivalent", "p", "q"]);
    assert!(different.status.success(), "{}", stderr(&different));
    assert_eq!(
        stdout(&different),
        "NOT EQUIVALENT\n\nCounterexample:\np = false\nq = true\nFirst formula = false\nSecond formula = true\n"
    );
}

#[test]
fn parse_errors_are_clean_and_positional() {
    let output = run(&["valid", "p & -> q"]);
    assert!(!output.status.success());
    let text = stderr(&output);
    assert!(text.contains("expected"));
    assert!(text.contains("p & -> q"));
    assert!(text.contains('^'));
}

#[test]
fn help_is_available_without_network_or_configuration() {
    let output = run(&["--help"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("eval"));
    assert!(text.contains("table"));
    assert!(text.contains("valid"));
    assert!(text.contains("equivalent"));
}

#[test]
fn constant_only_exhaustive_commands_use_the_empty_valuation() {
    let table = run(&["table", "true"]);
    assert!(table.status.success(), "{}", stderr(&table));
    assert_eq!(stdout(&table), "| result\n| 1\n");

    let invalid = run(&["valid", "false"]);
    assert!(invalid.status.success(), "{}", stderr(&invalid));
    assert_eq!(
        stdout(&invalid),
        "NOT VALID\n\nCounterexample:\n(empty valuation)\n"
    );

    let different = run(&["equivalent", "true", "false"]);
    assert!(different.status.success(), "{}", stderr(&different));
    assert_eq!(
        stdout(&different),
        "NOT EQUIVALENT\n\nCounterexample:\n(empty valuation)\nFirst formula = true\nSecond formula = false\n"
    );
}

#[test]
fn shared_equivalence_symbols_preserve_first_appearance_order() {
    let output = run(&["equivalent", "q", "p"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "NOT EQUIVALENT\n\nCounterexample:\nq = false\np = true\nFirst formula = false\nSecond formula = true\n"
    );
}

#[test]
fn input_errors_use_exit_two_and_do_not_write_normal_output() {
    let cases: &[&[&str]] = &[
        &["eval", "p", "p=true", "p=false"],
        &["eval", "p", "p=maybe"],
        &["table", "p", "extra"],
        &["unknown"],
    ];

    for args in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(stdout(&output).is_empty(), "arguments: {args:?}");
        assert!(!stderr(&output).is_empty(), "arguments: {args:?}");
    }
}

#[test]
fn enumeration_cap_does_not_apply_to_direct_eval() {
    let names: Vec<String> = (0..21).map(|index| format!("p{index}")).collect();
    let formula = names.join(" | ");

    let mut eval_args = vec!["eval".to_owned(), formula.clone()];
    eval_args.extend(names.iter().map(|name| format!("{name}=false")));
    let evaluated = run(&eval_args);
    assert!(evaluated.status.success(), "{}", stderr(&evaluated));
    assert_eq!(stdout(&evaluated), "false\n");

    let rejected = run(&["valid".to_owned(), formula]);
    assert_eq!(rejected.status.code(), Some(2));
    assert!(stderr(&rejected).contains("at most 20 variables"));
}

#[test]
fn excessive_formula_depth_is_a_clean_error_not_a_process_abort() {
    let long_and = vec!["p"; 1_000].join(" & ");
    let long_implication = vec!["p"; 1_000].join(" -> ");
    let formulas = [
        format!("{}p", "!".repeat(1_000)),
        "!".repeat(1_000),
        format!("{}p{}", "(".repeat(1_000), ")".repeat(1_000)),
        long_and,
        long_implication,
    ];

    for formula in formulas {
        let output = run(&["valid".to_owned(), formula]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "deep formula should produce the normal input-error exit code"
        );
        assert!(stdout(&output).is_empty());
        assert!(
            stderr(&output).contains("could not parse formula"),
            "{}",
            stderr(&output)
        );
    }
}
