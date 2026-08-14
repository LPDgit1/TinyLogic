use tinylogic::compiler::compile;
use tinylogic::laboratory::{compare_formula_across_logics, LogicFormulaAnalysis, ValueFrequency};
use tinylogic::logic::{classical, k3, lp, TruthValueId};
use tinylogic::parser::parse;
use tinylogic::query::{QueryPolicy, ValidityResult};
use tinylogic::symbols::SymbolTable;

fn program(source: &str) -> tinylogic::ir::CompiledFormula {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula parses");
    compile(&expression, symbols.len()).expect("test formula compiles")
}

#[test]
fn comparison_streams_independent_domains_and_exact_distributions() {
    let comparisons = compare_formula_across_logics(
        &program("p | !p"),
        &[classical(), k3(), lp()],
        QueryPolicy::DEFAULT,
    )
    .expect("small comparison succeeds");

    let classical_entry = &comparisons[0];
    assert_eq!(classical_entry.logic_id, "classical");
    assert_eq!(classical_entry.total_assignments, 2);
    let LogicFormulaAnalysis::Complete(classical_stats) = &classical_entry.analysis else {
        panic!("classical analysis should be complete");
    };
    assert_eq!(classical_stats.validity, ValidityResult::Valid);
    assert_eq!(classical_stats.designated_rows, 2);
    assert_eq!(
        classical_stats.raw_distribution,
        vec![
            ValueFrequency {
                value: TruthValueId(0),
                rows: 0,
            },
            ValueFrequency {
                value: TruthValueId(1),
                rows: 2,
            },
        ]
    );

    let LogicFormulaAnalysis::Complete(k3_stats) = &comparisons[1].analysis else {
        panic!("K3 analysis should be complete");
    };
    assert_eq!(comparisons[1].total_assignments, 3);
    assert_eq!(k3_stats.counterexample_row, Some(1));
    assert_eq!(k3_stats.designated_rows, 2);
    assert_eq!(
        k3_stats.validity,
        ValidityResult::Invalid {
            assignment: vec![TruthValueId(1)],
            result: TruthValueId(1),
        }
    );
    assert_eq!(
        k3_stats
            .raw_distribution
            .iter()
            .map(|entry| entry.rows)
            .sum::<usize>(),
        3
    );

    let LogicFormulaAnalysis::Complete(lp_stats) = &comparisons[2].analysis else {
        panic!("LP analysis should be complete");
    };
    assert_eq!(lp_stats.validity, ValidityResult::Valid);
    assert_eq!(lp_stats.designated_rows, 3);
}

#[test]
fn one_over_budget_logic_does_not_erase_completed_smaller_logic() {
    let comparisons = compare_formula_across_logics(
        &program("p & q"),
        &[classical(), k3()],
        QueryPolicy::new(4, 100, 100),
    )
    .expect("assignment counts are representable");

    assert!(matches!(
        comparisons[0].analysis,
        LogicFormulaAnalysis::Complete(_)
    ));
    assert_eq!(
        comparisons[1].analysis,
        LogicFormulaAnalysis::ExhaustiveBudgetExceeded {
            required_rows: 9,
            max_exhaustive_rows: 4,
        }
    );
}

#[test]
fn zero_variable_formula_has_one_row_per_logic() {
    let comparisons =
        compare_formula_across_logics(&program("true"), &[classical(), k3()], QueryPolicy::DEFAULT)
            .expect("constant comparison succeeds");

    assert!(comparisons.iter().all(|entry| entry.total_assignments == 1));
    for entry in comparisons {
        let LogicFormulaAnalysis::Complete(statistics) = entry.analysis else {
            panic!("one row must fit the default budget");
        };
        assert_eq!(statistics.designated_rows, 1);
        assert_eq!(
            statistics
                .raw_distribution
                .iter()
                .map(|item| item.rows)
                .sum::<usize>(),
            1
        );
    }
}
