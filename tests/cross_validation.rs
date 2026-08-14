//! Deterministic cross-validation between the readable AST oracle and the
//! compiled scalar evaluator. No random-test dependency is needed, and every
//! failure reports the seed and valuation that reproduce it.

use tinylogic::ast::{Expr, TruthConstant};
use tinylogic::compiler::compile;
use tinylogic::evaluator::{reference, scalar};
use tinylogic::parser::parse;
use tinylogic::symbols::{SymbolId, SymbolTable};

fn assignment(row: usize, variable_count: usize) -> Vec<bool> {
    (0..variable_count)
        .map(|index| ((row >> (variable_count - index - 1)) & 1) != 0)
        .collect()
}

fn truth_vector(source: &str) -> Vec<bool> {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");

    (0..(1usize << symbols.len()))
        .map(|row| {
            scalar::evaluate(&program, &assignment(row, symbols.len()))
                .expect("generated assignment has the correct length")
        })
        .collect()
}

#[test]
fn classical_truth_functions_match_their_complete_tables() {
    assert_eq!(truth_vector("!p"), [true, false]);
    assert_eq!(truth_vector("p & q"), [false, false, false, true]);
    assert_eq!(truth_vector("p | q"), [false, true, true, true]);
    assert_eq!(truth_vector("p -> q"), [true, true, false, true]);
    assert_eq!(truth_vector("p <-> q"), [true, false, false, true]);
    assert_eq!(truth_vector("true"), [true]);
    assert_eq!(truth_vector("false"), [false]);
}

#[test]
fn parsed_implication_is_right_associative_semantically() {
    let mut symbols = SymbolTable::new();
    let expression = parse("p -> q -> r", &mut symbols).expect("valid formula");
    let program = compile(&expression, symbols.len()).expect("valid AST");

    // p=false, q=true, r=false distinguishes p -> (q -> r) from
    // (p -> q) -> r.
    assert!(scalar::evaluate(&program, &[false, true, false]).expect("valid assignment"));
}

#[derive(Clone, Copy)]
struct DeterministicRng(u64);

impl DeterministicRng {
    fn next(&mut self) -> u64 {
        // Numerical Recipes LCG. Its statistical quality is irrelevant here;
        // the important property is stable, dependency-free reproduction.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn below(&mut self, upper: u64) -> u64 {
        self.next() % upper
    }
}

fn generated_expr(rng: &mut DeterministicRng, depth: usize, variable_count: u32) -> Expr {
    if depth == 0 || rng.below(6) == 0 {
        return match rng.below(u64::from(variable_count) + 2) {
            value if value < u64::from(variable_count) => {
                Expr::Var(SymbolId(u32::try_from(value).expect("bounded variable ID")))
            }
            value if value == u64::from(variable_count) => Expr::Const(TruthConstant::False),
            _ => Expr::Const(TruthConstant::True),
        };
    }

    if rng.below(6) == 0 {
        return Expr::Not(Box::new(generated_expr(rng, depth - 1, variable_count)));
    }

    let left = Box::new(generated_expr(rng, depth - 1, variable_count));
    // Occasionally repeat a whole subtree to exercise hash-consing as well as
    // semantics. Otherwise generate an independent right operand.
    let right = if rng.below(5) == 0 {
        left.clone()
    } else {
        Box::new(generated_expr(rng, depth - 1, variable_count))
    };

    match rng.below(5) {
        0 => Expr::And(left, right),
        1 => Expr::Or(left, right),
        2 => Expr::Implies(left, right),
        3 => Expr::Iff(left, right),
        _ => Expr::Not(Box::new(Expr::And(left, right))),
    }
}

#[test]
fn compiled_and_reference_evaluators_agree_for_seeded_formulas() {
    const VARIABLE_COUNT: usize = 4;
    const SEEDS: u64 = 128;

    for seed in 0..SEEDS {
        let mut rng = DeterministicRng(seed);
        let expression = generated_expr(&mut rng, 5, VARIABLE_COUNT as u32);
        let program = compile(&expression, VARIABLE_COUNT).unwrap_or_else(|error| {
            panic!("seed {seed}: generated formula should compile: {error}")
        });
        let mut scratch = vec![false; program.register_count()];

        for row in 0..(1usize << VARIABLE_COUNT) {
            let valuation = assignment(row, VARIABLE_COUNT);
            let expected =
                reference::evaluate_with_variable_count(&expression, VARIABLE_COUNT, &valuation)
                    .unwrap_or_else(|error| {
                        panic!("seed {seed}, row {row}: oracle failed: {error}")
                    });
            let actual = scalar::evaluate_with_scratch(&program, &valuation, &mut scratch)
                .unwrap_or_else(|error| {
                    panic!("seed {seed}, row {row}: compiled evaluation failed: {error}")
                });

            assert_eq!(
                actual, expected,
                "seed {seed}, row {row}, valuation {valuation:?}, expression {expression:?}"
            );
        }
    }
}
