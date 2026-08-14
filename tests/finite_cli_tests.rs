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
fn explicit_logic_evaluation_uses_declared_case_sensitive_value_names() {
    for (logic, value) in [("classical", "T"), ("k3", "U"), ("lp", "B"), ("l3", "M")] {
        let output = run(&["eval", "p", "--logic", logic, &format!("p={value}")]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), format!("{value}\n"));
    }

    let wrong_case = run(&["eval", "p", "--logic", "k3", "p=u"]);
    assert_eq!(wrong_case.status.code(), Some(2));
    let diagnostic = stderr(&wrong_case);
    assert!(diagnostic.contains("unknown truth value 'u'"));
    assert!(diagnostic.contains("F, U, T"));
}

#[test]
fn finite_assignment_errors_are_clean() {
    for args in [
        &["eval", "p & q", "--logic", "k3", "p=T"][..],
        &["eval", "p", "--logic", "k3", "p=T", "p=U"][..],
        &["eval", "p", "--logic", "k3", "q=T"][..],
        &["eval", "p", "--logic", "unknown", "p=T"][..],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(stdout(&output).is_empty());
        assert!(!stderr(&output).is_empty());
    }
}

#[test]
fn k3_table_enumerates_raw_values_in_base_three_order() {
    let output = run(&["table", "p | !p", "--logic", "k3"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "p | result\nF | T\nU | U\nT | T\n");
}

#[test]
fn designation_drives_validity_and_reports_raw_counterexample() {
    let classical = run(&["valid", "p | !p", "--logic", "classical"]);
    assert!(classical.status.success(), "{}", stderr(&classical));
    assert_eq!(stdout(&classical), "VALID\n");

    let k3 = run(&["valid", "p | !p", "--logic", "k3"]);
    assert!(k3.status.success(), "{}", stderr(&k3));
    assert_eq!(
        stdout(&k3),
        "NOT VALID\n\nCounterexample:\np = U\n\nResult: U\nDesignated: no\n"
    );

    let lp = run(&["valid", "p | !p", "--logic", "lp"]);
    assert!(lp.status.success(), "{}", stderr(&lp));
    assert_eq!(stdout(&lp), "VALID\n");
}

#[test]
fn l3_implication_differs_from_k3_material_implication() {
    let k3 = run(&["valid", "p -> p", "--logic", "k3"]);
    assert!(k3.status.success(), "{}", stderr(&k3));
    assert!(stdout(&k3).contains("p = U"));
    assert!(stdout(&k3).contains("Result: U"));

    let l3 = run(&["valid", "p -> p", "--logic", "l3"]);
    assert!(l3.status.success(), "{}", stderr(&l3));
    assert_eq!(stdout(&l3), "VALID\n");

    let material = run(&["equivalent", "p -> q", "!p | q", "--logic", "l3"]);
    assert!(material.status.success(), "{}", stderr(&material));
    assert_eq!(
        stdout(&material),
        "NOT EQUIVALENT\n\nWitness:\np = M\nq = M\n\nleft  = T\nright = M\n"
    );
}

#[test]
fn finite_equivalence_compares_raw_values_not_designation_only() {
    let output = run(&["equivalent", "true", "p | !p", "--logic", "lp"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "NOT EQUIVALENT\n\nWitness:\np = B\n\nleft  = T\nright = B\n"
    );
}

#[test]
fn inspect_logic_renders_runtime_metadata_and_every_matrix() {
    let output = run(&["inspect-logic", "k3"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    for expected in [
        "Logic: Kleene K3",
        "ID: k3",
        "0   F     no",
        "1   U     no",
        "2   T     yes",
        "false -> F",
        "true  -> T",
        "\nNOT\n",
        "\nAND\n",
        "\nOR\n",
        "\nIMPLIES\n",
        "\nIFF\n",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
    assert!(
        text.contains("U   F U U"),
        "AND middle row should be visible"
    );
    assert!(
        text.contains("U   U U T"),
        "OR middle row should be visible"
    );
}

#[test]
fn row_budget_depends_on_k_to_the_n_but_not_direct_evaluation() {
    let names: Vec<String> = (0..13).map(|index| format!("p{index}")).collect();
    let formula = names.join(" | ");

    let rejected = run(&[
        "valid".to_owned(),
        formula.clone(),
        "--logic".to_owned(),
        "k3".to_owned(),
    ]);
    assert_eq!(rejected.status.code(), Some(2));
    let diagnostic = stderr(&rejected);
    assert!(diagnostic.contains("1594323"));
    assert!(diagnostic.contains("row budget"));

    let mut eval_args = vec![
        "eval".to_owned(),
        formula,
        "--logic".to_owned(),
        "k3".to_owned(),
    ];
    eval_args.extend(names.iter().map(|name| format!("{name}=F")));
    let evaluated = run(&eval_args);
    assert!(evaluated.status.success(), "{}", stderr(&evaluated));
    assert_eq!(stdout(&evaluated), "F\n");
}

#[test]
fn option_can_follow_assignments_and_help_lists_phase_two_surface() {
    let evaluated = run(&["eval", "p", "p=U", "--logic", "k3"]);
    assert!(evaluated.status.success(), "{}", stderr(&evaluated));
    assert_eq!(stdout(&evaluated), "U\n");

    let help = run(&["--help"]);
    assert!(help.status.success(), "{}", stderr(&help));
    let text = stdout(&help);
    assert!(text.contains("--logic LOGIC"));
    assert!(text.contains("inspect-logic"));
    assert!(text.contains("classical, k3, lp, l3"));
}
