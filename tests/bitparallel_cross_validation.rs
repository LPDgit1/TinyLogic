//! Deterministic scalar/bit-parallel cross-validation for Phase 3.

use tinylogic::compiler::compile;
use tinylogic::evaluator::{bitparallel, scalar};
use tinylogic::ir::CompiledFormula;
use tinylogic::logic::AssignmentSpace;
use tinylogic::parser::parse;
use tinylogic::query::{
    boolean::{self, BooleanBackend},
    prepare_equivalence, EquivalenceResult, QueryPolicy, ValidityResult,
};
use tinylogic::symbols::SymbolTable;

const VARIABLE_COUNTS: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10];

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

fn generated_source(rng: &mut DeterministicRng, depth: usize, variable_count: usize) -> String {
    if depth == 0 || rng.below(7) == 0 {
        let choice = rng.below(variable_count as u64 + 2);
        return if choice < variable_count as u64 {
            format!("p{choice}")
        } else if choice == variable_count as u64 {
            "false".to_owned()
        } else {
            "true".to_owned()
        };
    }

    if rng.below(6) == 0 {
        return format!("!({})", generated_source(rng, depth - 1, variable_count));
    }

    let left = generated_source(rng, depth - 1, variable_count);
    let right = if rng.below(5) == 0 {
        left.clone()
    } else {
        generated_source(rng, depth - 1, variable_count)
    };
    let operator = match rng.below(5) {
        0 => "&",
        1 => "|",
        2 => "->",
        3 => "<->",
        _ => return format!("!(({left}) & ({right}))"),
    };
    format!("({left}) {operator} ({right})")
}

fn with_complete_domain(source: &str, variable_count: usize) -> String {
    if variable_count == 0 {
        return source.to_owned();
    }

    let domain = (0..variable_count)
        .map(|index| format!("(p{index} | !p{index})"))
        .collect::<Vec<_>>()
        .join(" & ");
    format!("({domain}) & ({source})")
}

fn compile_source(source: &str) -> CompiledFormula {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("generated formula should parse");
    compile(&expression, symbols.len()).expect("generated formula should compile")
}

fn assignment(row: usize, variable_count: usize) -> Vec<bool> {
    (0..variable_count)
        .map(|index| ((row >> (variable_count - index - 1)) & 1) != 0)
        .collect()
}

fn permissive_policy() -> QueryPolicy {
    QueryPolicy::new(usize::MAX, usize::MAX, usize::MAX)
}

fn bit_at(word: u64, lane: usize) -> bool {
    (word >> lane) & 1 != 0
}

#[test]
fn every_generated_block_result_matches_every_scalar_row() {
    const SEEDS_PER_WIDTH: u64 = 24;

    for variable_count in VARIABLE_COUNTS {
        for seed in 0..SEEDS_PER_WIDTH {
            let reproducible_seed = seed ^ ((variable_count as u64) << 32);
            let mut rng = DeterministicRng(reproducible_seed);
            let source = with_complete_domain(
                &generated_source(&mut rng, 5, variable_count),
                variable_count,
            );
            let program = compile_source(&source);
            assert_eq!(program.variable_count(), variable_count, "seed {seed}");

            let space = AssignmentSpace::new(2, variable_count).expect("small space should fit");
            let mut variable_words = vec![0; variable_count];
            let mut word_scratch = vec![0; program.register_count()];
            let mut scalar_scratch = vec![false; program.register_count()];
            let mut block_start = 0;

            while block_start < space.row_count() {
                let lanes = (space.row_count() - block_start).min(64);
                let mask = bitparallel::fill_variable_words(
                    space,
                    block_start,
                    lanes,
                    &mut variable_words,
                )
                .unwrap_or_else(|error| {
                    panic!(
                        "seed {reproducible_seed}, source {source:?}, block {block_start}, lanes {lanes}: {error}"
                    )
                });
                assert_eq!(
                    mask,
                    bitparallel::active_mask(lanes).expect("generated lane count should fit")
                );
                let word = bitparallel::evaluate_with_scratch(
                    &program,
                    &variable_words,
                    &mut word_scratch,
                )
                .unwrap_or_else(|error| {
                    panic!(
                        "seed {reproducible_seed}, source {source:?}, block {block_start}: {error}"
                    )
                });
                for lane in 0..lanes {
                    let row = block_start + lane;
                    let valuation = assignment(row, variable_count);
                    let scalar_result =
                        scalar::evaluate_with_scratch(&program, &valuation, &mut scalar_scratch)
                            .expect("generated scalar assignment should fit");
                    let bitparallel_result = bit_at(word, lane);
                    assert_eq!(
                        bitparallel_result, scalar_result,
                        "seed {reproducible_seed}, source {source:?}, variables {variable_count}, block {block_start}, row {row}, lane {lane}, scalar {scalar_result}, bitparallel {bitparallel_result}"
                    );
                }

                block_start += lanes;
            }
        }
    }
}

#[test]
fn generated_validity_results_match_complete_structures() {
    const SEEDS_PER_WIDTH: u64 = 24;

    for variable_count in VARIABLE_COUNTS {
        for seed in 0..SEEDS_PER_WIDTH {
            let reproducible_seed = 0xA11C_E000_0000_0000 ^ seed ^ variable_count as u64;
            let mut rng = DeterministicRng(reproducible_seed);
            let source = with_complete_domain(
                &generated_source(&mut rng, 5, variable_count),
                variable_count,
            );
            let program = compile_source(&source);
            let scalar_result =
                boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Scalar);
            let bitparallel_result = boolean::valid_with_backend(
                &program,
                permissive_policy(),
                BooleanBackend::BitParallel,
            );
            let auto_result =
                boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Auto);

            assert_eq!(
                bitparallel_result, scalar_result,
                "seed {reproducible_seed}, source {source:?}, variables {variable_count}"
            );
            assert_eq!(
                auto_result, scalar_result,
                "Auto mismatch: seed {reproducible_seed}, source {source:?}, variables {variable_count}"
            );
        }
    }
}

#[test]
fn generated_equivalence_results_match_complete_structures() {
    const SEEDS_PER_WIDTH: u64 = 16;

    for variable_count in VARIABLE_COUNTS {
        for seed in 0..SEEDS_PER_WIDTH {
            let reproducible_seed = 0xE901_0000_0000_0000 ^ seed ^ variable_count as u64;
            let mut rng = DeterministicRng(reproducible_seed);
            let left = with_complete_domain(
                &generated_source(&mut rng, 4, variable_count),
                variable_count,
            );
            let right = with_complete_domain(
                &generated_source(&mut rng, 4, variable_count),
                variable_count,
            );
            let prepared = prepare_equivalence(&left, &right).unwrap_or_else(|error| {
                panic!("seed {reproducible_seed}: generated pair should prepare: {error}")
            });
            assert_eq!(prepared.variable_count(), variable_count);

            let scalar_result = boolean::equivalent_with_backend(
                &prepared,
                permissive_policy(),
                BooleanBackend::Scalar,
            );
            let bitparallel_result = boolean::equivalent_with_backend(
                &prepared,
                permissive_policy(),
                BooleanBackend::BitParallel,
            );
            let auto_result = boolean::equivalent_with_backend(
                &prepared,
                permissive_policy(),
                BooleanBackend::Auto,
            );

            assert_eq!(
                bitparallel_result, scalar_result,
                "seed {reproducible_seed}, variables {variable_count}, left {left:?}, right {right:?}"
            );
            assert_eq!(
                auto_result, scalar_result,
                "Auto mismatch: seed {reproducible_seed}, variables {variable_count}, left {left:?}, right {right:?}"
            );
        }
    }
}

#[test]
fn implication_and_iff_match_scalar_in_irregular_partial_blocks() {
    let block_shapes = [
        (0, 1),
        (1, 2),
        (31, 31),
        (32, 32),
        (63, 63),
        (64, 64),
        (127, 64),
        (192, 63),
    ];

    for connective in ["p0 -> p1", "p0 <-> p1", "!(p0 -> p1) <-> (p2 -> p3)"] {
        let source = with_complete_domain(connective, 8);
        let program = compile_source(&source);
        let space = AssignmentSpace::new(2, 8).expect("256 rows fit");
        let mut variable_words = vec![0; 8];
        let mut word_scratch = vec![0; program.register_count()];
        let mut scalar_scratch = vec![false; program.register_count()];

        for (start, lanes) in block_shapes {
            let mask = bitparallel::fill_variable_words(space, start, lanes, &mut variable_words)
                .expect("irregular block should fit");
            let word =
                bitparallel::evaluate_with_scratch(&program, &variable_words, &mut word_scratch)
                    .expect("word buffers should fit");

            for lane in 0..lanes {
                let row = start + lane;
                let scalar_result = scalar::evaluate_with_scratch(
                    &program,
                    &assignment(row, 8),
                    &mut scalar_scratch,
                )
                .expect("scalar assignment should fit");
                assert_eq!(
                    bit_at(word & mask, lane),
                    scalar_result,
                    "source {source:?}, start {start}, lanes {lanes}, row {row}, lane {lane}"
                );
            }
        }
    }
}

#[test]
fn validity_witnesses_are_exact_at_requested_block_edges() {
    for target_row in [31, 32, 63, 64, 127, 128] {
        let source = false_only_at_row(target_row, 8);
        let program = compile_source(&source);
        let expected = Ok(ValidityResult::Invalid {
            assignment: assignment(target_row, 8),
            result: false,
        });

        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Scalar,),
            expected,
            "scalar target row {target_row}"
        );
        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::BitParallel,),
            expected,
            "bit-parallel target row {target_row}"
        );
        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Auto),
            expected,
            "Auto target row {target_row}"
        );
    }
}

#[test]
fn equivalence_witnesses_are_exact_at_requested_block_edges() {
    let left = with_complete_domain("true", 8);
    for target_row in [31, 32, 63, 64, 127, 128] {
        let right = false_only_at_row(target_row, 8);
        let prepared = prepare_equivalence(&left, &right).expect("boundary pair should prepare");
        let expected = Ok(EquivalenceResult::Different {
            assignment: assignment(target_row, 8),
            left: true,
            right: false,
        });

        assert_eq!(
            boolean::equivalent_with_backend(
                &prepared,
                permissive_policy(),
                BooleanBackend::Scalar,
            ),
            expected,
            "scalar target row {target_row}"
        );
        assert_eq!(
            boolean::equivalent_with_backend(
                &prepared,
                permissive_policy(),
                BooleanBackend::BitParallel,
            ),
            expected,
            "bit-parallel target row {target_row}"
        );
        assert_eq!(
            boolean::equivalent_with_backend(&prepared, permissive_policy(), BooleanBackend::Auto,),
            expected,
            "Auto target row {target_row}"
        );
    }
}

#[test]
fn zero_variable_constants_match_for_validity_and_equivalence() {
    for (source, expected) in [
        ("true", Ok(ValidityResult::Valid)),
        (
            "false",
            Ok(ValidityResult::Invalid {
                assignment: Vec::new(),
                result: false,
            }),
        ),
    ] {
        let program = compile_source(source);
        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Scalar,),
            expected
        );
        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::BitParallel,),
            expected
        );
        assert_eq!(
            boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Auto),
            expected
        );
    }

    let prepared = prepare_equivalence("true", "false").expect("constants should prepare");
    let expected = Ok(EquivalenceResult::Different {
        assignment: Vec::new(),
        left: true,
        right: false,
    });
    assert_eq!(
        boolean::equivalent_with_backend(&prepared, permissive_policy(), BooleanBackend::Scalar,),
        expected
    );
    assert_eq!(
        boolean::equivalent_with_backend(
            &prepared,
            permissive_policy(),
            BooleanBackend::BitParallel,
        ),
        expected
    );
    assert_eq!(
        boolean::equivalent_with_backend(&prepared, permissive_policy(), BooleanBackend::Auto,),
        expected
    );
}

#[test]
fn simple_query_entry_points_use_auto_without_changing_structured_results() {
    let program = compile_source(&with_complete_domain("p0 -> p1", 8));
    assert_eq!(
        boolean::valid(&program, permissive_policy()),
        boolean::valid_with_backend(&program, permissive_policy(), BooleanBackend::Auto)
    );

    let prepared = prepare_equivalence(
        &with_complete_domain("p0 -> p1", 8),
        &with_complete_domain("!p0 | p1", 8),
    )
    .expect("equivalent pair should prepare");
    assert_eq!(
        boolean::equivalent(&prepared, permissive_policy()),
        boolean::equivalent_with_backend(&prepared, permissive_policy(), BooleanBackend::Auto)
    );
}

fn false_only_at_row(target_row: usize, variable_count: usize) -> String {
    let row_match = (0..variable_count)
        .map(|index| {
            let shift = variable_count - index - 1;
            if (target_row >> shift) & 1 == 0 {
                format!("!p{index}")
            } else {
                format!("p{index}")
            }
        })
        .collect::<Vec<_>>()
        .join(" & ");
    format!("!({row_match})")
}
