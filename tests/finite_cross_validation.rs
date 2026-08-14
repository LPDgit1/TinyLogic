//! Deterministic, exhaustive cross-validation of the finite AST oracle and
//! compiled evaluator. The generator has no external dependency, and every
//! assertion includes enough state to reproduce a mismatch.

use tinylogic::ast::{Expr, TruthConstant};
use tinylogic::compiler::compile;
use tinylogic::evaluator::{finite, finite_reference, scalar};
use tinylogic::logic::{builtins, AssignmentSpace, FiniteLogic, TruthValueId};
use tinylogic::symbols::SymbolId;

#[derive(Clone, Copy)]
struct DeterministicRng(u64);

impl DeterministicRng {
    fn next(&mut self) -> u64 {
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
    if depth == 0 || rng.below(7) == 0 {
        return match rng.below(u64::from(variable_count) + 2) {
            value if value < u64::from(variable_count) => {
                Expr::Var(SymbolId(u32::try_from(value).expect("bounded variable ID")))
            }
            value if value == u64::from(variable_count) => Expr::Const(TruthConstant::False),
            _ => Expr::Const(TruthConstant::True),
        };
    }

    if rng.below(7) == 0 {
        return Expr::Not(Box::new(generated_expr(rng, depth - 1, variable_count)));
    }

    let left = Box::new(generated_expr(rng, depth - 1, variable_count));
    let right = if rng.below(6) == 0 {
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

fn exercise_logic(label: &str, logic: &FiniteLogic) {
    const VARIABLE_COUNT: usize = 4;
    const FORMULA_COUNT: u64 = 64;
    const MASTER_SEED: u64 = 0x5449_4E59_4C4F_4749;

    let space = AssignmentSpace::new(logic.value_count(), VARIABLE_COUNT)
        .expect("small exhaustive test domain");
    let mut assignment = vec![TruthValueId(0); VARIABLE_COUNT];

    for formula_index in 0..FORMULA_COUNT {
        let seed = MASTER_SEED.wrapping_add(formula_index);
        let mut rng = DeterministicRng(seed);
        let expression = generated_expr(&mut rng, 5, VARIABLE_COUNT as u32);
        let program = compile(&expression, VARIABLE_COUNT).unwrap_or_else(|error| {
            panic!("logic {label}, seed {seed:#x}: generated formula failed to compile: {error}")
        });
        let mut scratch = vec![logic.false_value(); program.register_count()];

        for row in 0..space.row_count() {
            space
                .fill_assignment(row, &mut assignment)
                .expect("row is within the checked assignment space");
            let expected = finite_reference::evaluate_with_variable_count(
                &expression,
                VARIABLE_COUNT,
                logic,
                &assignment,
            )
            .unwrap_or_else(|error| {
                panic!(
                    "logic {label}, seed {seed:#x}, row {row}, assignment {assignment:?}: \
                     finite oracle failed: {error}; expression {expression:?}"
                )
            });
            let actual = finite::evaluate_with_scratch(&program, logic, &assignment, &mut scratch)
                .unwrap_or_else(|error| {
                    panic!(
                        "logic {label}, seed {seed:#x}, row {row}, assignment {assignment:?}: \
                     compiled finite evaluation failed: {error}; expression {expression:?}"
                    )
                });

            assert_eq!(
                actual, expected,
                "logic {label}, seed {seed:#x}, row {row}, assignment {assignment:?}, \
                 expression {expression:?}, expected {expected:?}, actual {actual:?}"
            );
        }
    }
}

#[test]
fn compiled_and_reference_finite_evaluators_agree_exhaustively_for_all_builtins() {
    for (label, logic) in [
        ("classical", builtins::classical()),
        ("k3", builtins::k3()),
        ("lp", builtins::lp()),
        ("l3", builtins::l3()),
    ] {
        exercise_logic(label, logic);
    }
}

#[test]
fn boolean_scalar_and_classical_finite_scalar_agree_exhaustively() {
    const VARIABLE_COUNT: usize = 5;
    const FORMULA_COUNT: u64 = 128;
    const MASTER_SEED: u64 = 0x434C_4153_5349_4341;

    let logic = builtins::classical();
    for formula_index in 0..FORMULA_COUNT {
        let seed = MASTER_SEED.wrapping_add(formula_index);
        let mut rng = DeterministicRng(seed);
        let expression = generated_expr(&mut rng, 6, VARIABLE_COUNT as u32);
        let program = compile(&expression, VARIABLE_COUNT).unwrap_or_else(|error| {
            panic!("seed {seed:#x}: generated formula failed to compile: {error}")
        });
        let mut bool_scratch = vec![false; program.register_count()];
        let mut finite_scratch = vec![logic.false_value(); program.register_count()];

        for row in 0..(1usize << VARIABLE_COUNT) {
            let bool_assignment: Vec<_> = (0..VARIABLE_COUNT)
                .map(|index| ((row >> (VARIABLE_COUNT - index - 1)) & 1) != 0)
                .collect();
            let finite_assignment: Vec<_> = bool_assignment
                .iter()
                .copied()
                .map(|value| TruthValueId(u8::from(value)))
                .collect();

            let boolean =
                scalar::evaluate_with_scratch(&program, &bool_assignment, &mut bool_scratch)
                    .unwrap_or_else(|error| {
                        panic!("seed {seed:#x}, row {row}: Boolean evaluation failed: {error}")
                    });
            let finite = finite::evaluate_with_scratch(
                &program,
                logic,
                &finite_assignment,
                &mut finite_scratch,
            )
            .unwrap_or_else(|error| {
                panic!("seed {seed:#x}, row {row}: finite evaluation failed: {error}")
            });

            assert_eq!(
                finite,
                TruthValueId(u8::from(boolean)),
                "seed {seed:#x}, row {row}, Boolean assignment {bool_assignment:?}, \
                 finite assignment {finite_assignment:?}, expression {expression:?}"
            );
        }
    }
}
