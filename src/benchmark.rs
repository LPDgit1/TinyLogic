//! Dependency-free Phase 3 benchmark harness.
//!
//! This module exists only with the `benchmarks` feature. Normal library and
//! CLI builds do not include benchmark setup, formulas, or reporting code.

use std::hint::black_box;
use std::time::{Duration, Instant};

use crate::compiler::compile;
use crate::evaluator::{bitparallel, finite as finite_evaluator, scalar};
use crate::ir::CompiledFormula;
use crate::logic::{classical, k3, AssignmentOdometer, AssignmentSpace, FiniteLogic, TruthValueId};
use crate::parser::parse;
use crate::query::{
    boolean::{self as boolean_query, BooleanBackend},
    finite as finite_query, prepare_equivalence, EquivalenceResult, QueryPolicy, ValidityResult,
};
use crate::symbols::SymbolTable;

const SAMPLE_COUNT: usize = 11;
const TARGET_SAMPLE_TIME: Duration = Duration::from_millis(20);
const MAX_BATCH_SIZE: usize = 1 << 20;

/// Runs the complete deterministic local Phase 3 benchmark suite.
pub fn run() {
    println!("TinyLogic Phase 3 local benchmark suite");
    println!("version={}", env!("CARGO_PKG_VERSION"));
    println!("os={}", std::env::consts::OS);
    println!("arch={}", std::env::consts::ARCH);
    println!("release={}", !cfg!(debug_assertions));
    println!("samples={SAMPLE_COUNT}");
    println!("target_sample_ms={}", TARGET_SAMPLE_TIME.as_millis());
    println!();
    println!(
        "{:<48} {:>9} {:>15} {:>15} {:>15}",
        "workload", "batch", "median ns/op", "min ns/op", "max ns/op"
    );

    benchmark_direct_boolean_families();
    benchmark_direct_finite_families();
    benchmark_bitparallel_components();
    benchmark_boolean_queries();
    benchmark_backend_crossover();
    benchmark_finite_queries();
    benchmark_assignment_generation();
    benchmark_finite_validation();
    benchmark_scratch_reuse();
}

fn benchmark_direct_finite_families() {
    let classical_program = compile_source(&implication_chain(12));
    let classical_assignment = (0..classical_program.variable_count())
        .map(|index| {
            if index % 2 == 0 {
                classical().true_value()
            } else {
                classical().false_value()
            }
        })
        .collect::<Vec<_>>();
    let mut classical_scratch = vec![classical().false_value(); classical_program.register_count()];
    bench_case("direct_finite/classical_implication_heavy", move || {
        finite_evaluator::evaluate_with_scratch(
            black_box(&classical_program),
            classical(),
            black_box(&classical_assignment),
            black_box(&mut classical_scratch),
        )
        .expect("benchmark assignment and scratch should fit")
        .0 as u64
    });

    let k3_program = compile_source(&implication_chain(12));
    let k3_assignment = alternating_finite_assignment(k3_program.variable_count());
    let mut k3_scratch = vec![k3().false_value(); k3_program.register_count()];
    bench_case("direct_finite/k3_implication_heavy", move || {
        finite_evaluator::evaluate_with_scratch(
            black_box(&k3_program),
            k3(),
            black_box(&k3_assignment),
            black_box(&mut k3_scratch),
        )
        .expect("benchmark assignment and scratch should fit")
        .0 as u64
    });
}

fn benchmark_backend_crossover() {
    for variable_count in [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 15, 20] {
        let scalar_program = compile_source(&tautology(variable_count));
        let scalar_name = format!("crossover/valid_full_{variable_count}_scalar");
        bench_case(&scalar_name, move || {
            validity_checksum(
                boolean_query::valid_with_backend(
                    black_box(&scalar_program),
                    permissive_policy(),
                    BooleanBackend::Scalar,
                )
                .expect("benchmark query should fit"),
            )
        });

        let bitparallel_program = compile_source(&tautology(variable_count));
        let bitparallel_name = format!("crossover/valid_full_{variable_count}_bitparallel");
        bench_case(&bitparallel_name, move || {
            validity_checksum(
                boolean_query::valid_with_backend(
                    black_box(&bitparallel_program),
                    permissive_policy(),
                    BooleanBackend::BitParallel,
                )
                .expect("benchmark query should fit"),
            )
        });
    }
}

fn benchmark_bitparallel_components() {
    let generation_space = AssignmentSpace::new(2, 10).expect("1,024 rows fit");
    let mut generation_words = vec![0u64; 10];
    bench_case("bitparallel/generate_words_10_vars", move || {
        bitparallel_generation_checksum(generation_space, &mut generation_words)
    });

    let execution_program = compile_source(&implication_chain(10));
    let execution_space = AssignmentSpace::new(2, 10).expect("1,024 rows fit");
    let mut execution_words = vec![0u64; 10];
    bitparallel::fill_variable_words(execution_space, 0, 64, &mut execution_words)
        .expect("first full block should fit");
    let mut execution_scratch = vec![0u64; execution_program.register_count()];
    bench_case("bitparallel/execute_word_10_vars", move || {
        bitparallel::evaluate_with_scratch(
            black_box(&execution_program),
            black_box(&execution_words),
            black_box(&mut execution_scratch),
        )
        .expect("benchmark word buffers should fit")
    });

    let block_program = compile_source(&implication_chain(10));
    bench_case("boolean_blocks/full_10_vars_bitparallel", move || {
        bitparallel_blocks_checksum(black_box(&block_program))
    });
}

fn benchmark_direct_boolean_families() {
    direct_boolean_case("direct_bool/shallow", "p & q");
    direct_boolean_case("direct_bool/implication_heavy", &implication_chain(12));
    direct_boolean_case("direct_bool/negation_heavy", "!!!!!!!!!!!!!!!!p");
    direct_boolean_case(
        "direct_bool/mixed",
        "((p -> q) & (r | !s)) <-> ((!p | q) & (r | !s))",
    );
    direct_boolean_case(
        "direct_bool/repeated_dag",
        "((p -> q) & (r | !s)) | ((p -> q) & (r | !s))",
    );
    direct_boolean_case("direct_bool/larger_program", &implication_chain(24));
}

fn direct_boolean_case(name: &str, source: &str) {
    let program = compile_source(source);
    let assignment = alternating_boolean_assignment(program.variable_count());
    let mut scratch = vec![false; program.register_count()];

    bench_case(name, move || {
        let result = scalar::evaluate_with_scratch(
            black_box(&program),
            black_box(&assignment),
            black_box(&mut scratch),
        )
        .expect("benchmark assignment and scratch are correctly sized");
        bool_checksum(result)
    });
}

fn benchmark_boolean_queries() {
    let traversal = compile_source(&implication_chain(10));
    bench_case("boolean_table/full_10_vars_scalar", move || {
        boolean_table_checksum(black_box(&traversal))
    });

    let full_validity = compile_source(&tautology(10));
    bench_case("boolean_valid/full_10_vars_scalar", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&full_validity),
                permissive_policy(),
                BooleanBackend::Scalar,
            )
            .expect("benchmark query should fit"),
        )
    });

    let full_validity_bitparallel = compile_source(&tautology(10));
    bench_case("boolean_valid/full_10_vars_bitparallel", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&full_validity_bitparallel),
                permissive_policy(),
                BooleanBackend::BitParallel,
            )
            .expect("benchmark query should fit"),
        )
    });

    let full_validity_auto = compile_source(&tautology(10));
    bench_case("boolean_valid/full_10_vars_auto", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&full_validity_auto),
                permissive_policy(),
                BooleanBackend::Auto,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_validity = compile_source(&early_invalid_formula(10));
    bench_case("boolean_valid/early_row_0_scalar", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&early_validity),
                permissive_policy(),
                BooleanBackend::Scalar,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_validity_bitparallel = compile_source(&early_invalid_formula(10));
    bench_case("boolean_valid/early_row_0_bitparallel", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&early_validity_bitparallel),
                permissive_policy(),
                BooleanBackend::BitParallel,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_validity_auto = compile_source(&early_invalid_formula(10));
    bench_case("boolean_valid/early_row_0_auto", move || {
        validity_checksum(
            boolean_query::valid_with_backend(
                black_box(&early_validity_auto),
                permissive_policy(),
                BooleanBackend::Auto,
            )
            .expect("benchmark query should fit"),
        )
    });

    let full_equivalence = prepare_equivalence(&implication_chain(10), &implication_chain(10))
        .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/full_10_vars_scalar", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&full_equivalence),
                permissive_policy(),
                BooleanBackend::Scalar,
            )
            .expect("benchmark query should fit"),
        )
    });

    let full_equivalence_bitparallel =
        prepare_equivalence(&implication_chain(10), &implication_chain(10))
            .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/full_10_vars_bitparallel", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&full_equivalence_bitparallel),
                permissive_policy(),
                BooleanBackend::BitParallel,
            )
            .expect("benchmark query should fit"),
        )
    });

    let full_equivalence_auto = prepare_equivalence(&implication_chain(10), &implication_chain(10))
        .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/full_10_vars_auto", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&full_equivalence_auto),
                permissive_policy(),
                BooleanBackend::Auto,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_equivalence = prepare_equivalence(
        &guarded_variable_formula(0, 10),
        &guarded_variable_formula(9, 10),
    )
    .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/early_row_1_scalar", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&early_equivalence),
                permissive_policy(),
                BooleanBackend::Scalar,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_equivalence_bitparallel = prepare_equivalence(
        &guarded_variable_formula(0, 10),
        &guarded_variable_formula(9, 10),
    )
    .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/early_row_1_bitparallel", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&early_equivalence_bitparallel),
                permissive_policy(),
                BooleanBackend::BitParallel,
            )
            .expect("benchmark query should fit"),
        )
    });

    let early_equivalence_auto = prepare_equivalence(
        &guarded_variable_formula(0, 10),
        &guarded_variable_formula(9, 10),
    )
    .expect("benchmark formulas should prepare");
    bench_case("boolean_equiv/early_row_1_auto", move || {
        equivalence_checksum(
            boolean_query::equivalent_with_backend(
                black_box(&early_equivalence_auto),
                permissive_policy(),
                BooleanBackend::Auto,
            )
            .expect("benchmark query should fit"),
        )
    });
}

fn benchmark_finite_queries() {
    let classical_program = compile_source(&implication_chain(10));
    bench_case("finite_table/classical_10_vars", move || {
        finite_table_checksum(black_box(&classical_program), classical())
    });

    let k3_program = compile_source(&implication_chain(6));
    bench_case("finite_table/k3_6_vars", move || {
        finite_table_checksum(black_box(&k3_program), k3())
    });

    let k3_validity = compile_source(&finite_tautology(6));
    bench_case("finite_valid/k3_full_6_vars", move || {
        finite_validity_checksum(
            finite_query::valid(black_box(&k3_validity), k3(), permissive_policy())
                .expect("benchmark query should fit"),
        )
    });
}

fn benchmark_assignment_generation() {
    let binary_space = AssignmentSpace::new(2, 10).expect("small binary space");
    let mut binary_assignment = vec![TruthValueId(0); 10];
    bench_case("assignment_decode/base2_10_vars", move || {
        assignment_space_checksum(binary_space, &mut binary_assignment)
    });

    let binary_odometer_space = AssignmentSpace::new(2, 10).expect("small binary space");
    let mut binary_odometer_assignment = vec![TruthValueId(0); 10];
    bench_case("assignment_odometer/base2_10_vars", move || {
        odometer_space_checksum(binary_odometer_space, &mut binary_odometer_assignment)
    });

    let ternary_space = AssignmentSpace::new(3, 7).expect("small ternary space");
    let mut ternary_assignment = vec![TruthValueId(0); 7];
    bench_case("assignment_decode/base3_7_vars", move || {
        assignment_space_checksum(ternary_space, &mut ternary_assignment)
    });

    let ternary_odometer_space = AssignmentSpace::new(3, 7).expect("small ternary space");
    let mut ternary_odometer_assignment = vec![TruthValueId(0); 7];
    bench_case("assignment_odometer/base3_7_vars", move || {
        odometer_space_checksum(ternary_odometer_space, &mut ternary_odometer_assignment)
    });
}

fn benchmark_finite_validation() {
    let checked_program = compile_source(&implication_chain(8));
    let checked_assignment = alternating_finite_assignment(checked_program.variable_count());
    let mut checked_scratch = vec![k3().false_value(); checked_program.register_count()];
    bench_case("finite_eval/k3_checked_reused", move || {
        finite_evaluator::evaluate_with_scratch(
            black_box(&checked_program),
            k3(),
            black_box(&checked_assignment),
            black_box(&mut checked_scratch),
        )
        .expect("benchmark assignment and scratch are correctly sized")
        .0 as u64
    });

    let trusted_program = compile_source(&implication_chain(8));
    let trusted_assignment = alternating_finite_assignment(trusted_program.variable_count());
    let mut trusted_scratch = vec![k3().false_value(); trusted_program.register_count()];
    bench_case("finite_eval/k3_trusted_reused", move || {
        finite_evaluator::evaluate_validated_assignment_with_scratch(
            black_box(&trusted_program),
            k3(),
            black_box(&trusted_assignment),
            black_box(&mut trusted_scratch),
        )
        .0 as u64
    });
}

fn benchmark_scratch_reuse() {
    let boolean_allocating = compile_source(&implication_chain(16));
    let boolean_allocating_assignment =
        alternating_boolean_assignment(boolean_allocating.variable_count());
    bench_case("scratch/boolean_allocating", move || {
        bool_checksum(
            scalar::evaluate(
                black_box(&boolean_allocating),
                black_box(&boolean_allocating_assignment),
            )
            .expect("benchmark assignment is correctly sized"),
        )
    });

    let boolean_reused = compile_source(&implication_chain(16));
    let boolean_reused_assignment = alternating_boolean_assignment(boolean_reused.variable_count());
    let mut boolean_scratch = vec![false; boolean_reused.register_count()];
    bench_case("scratch/boolean_reused", move || {
        bool_checksum(
            scalar::evaluate_with_scratch(
                black_box(&boolean_reused),
                black_box(&boolean_reused_assignment),
                black_box(&mut boolean_scratch),
            )
            .expect("benchmark assignment and scratch are correctly sized"),
        )
    });

    let finite_allocating = compile_source(&implication_chain(12));
    let finite_allocating_assignment =
        alternating_finite_assignment(finite_allocating.variable_count());
    bench_case("scratch/finite_k3_allocating", move || {
        finite_evaluator::evaluate(
            black_box(&finite_allocating),
            k3(),
            black_box(&finite_allocating_assignment),
        )
        .expect("benchmark assignment is correctly sized")
        .0 as u64
    });

    let finite_reused = compile_source(&implication_chain(12));
    let finite_reused_assignment = alternating_finite_assignment(finite_reused.variable_count());
    let mut finite_scratch = vec![k3().false_value(); finite_reused.register_count()];
    bench_case("scratch/finite_k3_reused", move || {
        finite_evaluator::evaluate_with_scratch(
            black_box(&finite_reused),
            k3(),
            black_box(&finite_reused_assignment),
            black_box(&mut finite_scratch),
        )
        .expect("benchmark assignment and scratch are correctly sized")
        .0 as u64
    });
}

fn bench_case(name: &str, mut operation: impl FnMut() -> u64) {
    for _ in 0..8 {
        black_box(operation());
    }

    let batch_size = calibrate(&mut operation);
    let mut samples = Vec::with_capacity(SAMPLE_COUNT);
    for _ in 0..SAMPLE_COUNT {
        let started = Instant::now();
        black_box(run_batch(&mut operation, batch_size));
        samples.push(started.elapsed().as_nanos() / batch_size as u128);
    }
    samples.sort_unstable();

    println!(
        "{name:<48} {batch_size:>9} {:>15} {:>15} {:>15}",
        samples[SAMPLE_COUNT / 2],
        samples[0],
        samples[SAMPLE_COUNT - 1]
    );
}

fn calibrate(operation: &mut impl FnMut() -> u64) -> usize {
    let mut batch_size = 1usize;
    loop {
        let started = Instant::now();
        black_box(run_batch(operation, batch_size));
        if started.elapsed() >= TARGET_SAMPLE_TIME || batch_size == MAX_BATCH_SIZE {
            return batch_size;
        }
        batch_size = batch_size.saturating_mul(2).min(MAX_BATCH_SIZE);
    }
}

fn run_batch(operation: &mut impl FnMut() -> u64, batch_size: usize) -> u64 {
    let mut checksum = 0u64;
    for iteration in 0..batch_size {
        checksum = checksum
            .rotate_left(7)
            .wrapping_add(black_box(operation()))
            .wrapping_add(iteration as u64);
    }
    checksum
}

fn compile_source(source: &str) -> CompiledFormula {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("benchmark formula should parse");
    compile(&expression, symbols.len()).expect("benchmark formula should compile")
}

fn implication_chain(variable_count: usize) -> String {
    assert!(variable_count >= 2);
    (0..variable_count - 1)
        .map(|index| format!("(p{index} -> p{})", index + 1))
        .collect::<Vec<_>>()
        .join(" & ")
}

fn tautology(variable_count: usize) -> String {
    if variable_count == 0 {
        return "true".to_owned();
    }
    (0..variable_count)
        .map(|index| format!("(p{index} | !p{index})"))
        .collect::<Vec<_>>()
        .join(" & ")
}

fn finite_tautology(variable_count: usize) -> String {
    (0..variable_count)
        .map(|index| format!("(p{index} | true)"))
        .collect::<Vec<_>>()
        .join(" & ")
}

fn early_invalid_formula(variable_count: usize) -> String {
    let mut terms = vec!["p0".to_owned()];
    terms.extend((1..variable_count).map(|index| format!("(p{index} | !p{index})")));
    terms.join(" & ")
}

fn guarded_variable_formula(selected: usize, variable_count: usize) -> String {
    let mut terms = vec![format!("p{selected}")];
    terms.extend(
        (0..variable_count)
            .filter(|index| *index != selected)
            .map(|index| format!("(p{index} | !p{index})")),
    );
    terms.join(" & ")
}

fn alternating_boolean_assignment(variable_count: usize) -> Vec<bool> {
    (0..variable_count).map(|index| index % 2 == 0).collect()
}

fn alternating_finite_assignment(variable_count: usize) -> Vec<TruthValueId> {
    (0..variable_count)
        .map(|index| TruthValueId((index % 3) as u8))
        .collect()
}

fn boolean_table_checksum(program: &CompiledFormula) -> u64 {
    let row_count = AssignmentSpace::new(2, program.variable_count())
        .expect("benchmark assignment space should fit")
        .row_count();
    let mut cursor = boolean_query::truth_table_range(program, permissive_policy(), 0..row_count)
        .expect("benchmark table should fit");
    let mut checksum = 0u64;
    while let Some(row) = cursor
        .next_row()
        .expect("generated Boolean row should evaluate")
    {
        checksum = checksum
            .rotate_left(3)
            .wrapping_add(row.row_index as u64)
            .wrapping_add(bool_checksum(row.result));
    }
    checksum
}

fn bitparallel_generation_checksum(space: AssignmentSpace, variable_words: &mut [u64]) -> u64 {
    let mut checksum = 0u64;
    let mut block_start = 0;
    while block_start < space.row_count() {
        let lanes = (space.row_count() - block_start).min(bitparallel::LANES_PER_WORD);
        let mask = bitparallel::fill_variable_words(space, block_start, lanes, variable_words)
            .expect("benchmark block should fit");
        checksum = variable_words
            .iter()
            .copied()
            .fold(checksum.rotate_left(3).wrapping_add(mask), |value, word| {
                value.rotate_left(1).wrapping_add(word)
            });
        block_start += lanes;
    }
    checksum
}

fn bitparallel_blocks_checksum(program: &CompiledFormula) -> u64 {
    let space = AssignmentSpace::new(2, program.variable_count())
        .expect("benchmark assignment space should fit");
    let mut variable_words = vec![0u64; program.variable_count()];
    let mut scratch = vec![0u64; program.register_count()];
    let mut checksum = 0u64;
    let mut block_start = 0;
    while block_start < space.row_count() {
        let lanes = (space.row_count() - block_start).min(bitparallel::LANES_PER_WORD);
        let mask = bitparallel::fill_variable_words(space, block_start, lanes, &mut variable_words)
            .expect("benchmark block should fit");
        let result = bitparallel::evaluate_with_scratch(program, &variable_words, &mut scratch)
            .expect("benchmark word buffers should fit");
        checksum = checksum.rotate_left(5).wrapping_add(result & mask);
        block_start += lanes;
    }
    checksum
}

fn finite_table_checksum(program: &CompiledFormula, logic: &FiniteLogic) -> u64 {
    let row_count = AssignmentSpace::new(logic.value_count(), program.variable_count())
        .expect("benchmark assignment space should fit")
        .row_count();
    let mut cursor =
        finite_query::truth_table_range(program, logic, permissive_policy(), 0..row_count)
            .expect("benchmark table should fit");
    let mut checksum = 0u64;
    while let Some(row) = cursor
        .next_row()
        .expect("generated finite row should evaluate")
    {
        checksum = checksum
            .rotate_left(3)
            .wrapping_add(row.row_index as u64)
            .wrapping_add(row.result.0 as u64 + 1);
    }
    checksum
}

fn assignment_space_checksum(space: AssignmentSpace, assignment: &mut [TruthValueId]) -> u64 {
    let mut checksum = 0u64;
    for row in 0..space.row_count() {
        space
            .fill_assignment(row, assignment)
            .expect("benchmark row and buffer should be valid");
        for value in assignment.iter().copied() {
            checksum = checksum.rotate_left(1).wrapping_add(value.0 as u64 + 1);
        }
    }
    checksum
}

fn odometer_space_checksum(space: AssignmentSpace, assignment: &mut [TruthValueId]) -> u64 {
    let mut odometer =
        AssignmentOdometer::new(space, 0, assignment).expect("benchmark start row should fit");
    let mut checksum = 0u64;
    for row in 0..space.row_count() {
        debug_assert_eq!(odometer.current_row(), row);
        for value in assignment.iter().copied() {
            checksum = checksum.rotate_left(1).wrapping_add(value.0 as u64 + 1);
        }
        if row + 1 < space.row_count() {
            let advanced = odometer.advance(assignment);
            debug_assert!(advanced);
        }
    }
    checksum
}

fn validity_checksum(result: ValidityResult<bool>) -> u64 {
    match result {
        ValidityResult::Valid => 1,
        ValidityResult::Invalid { assignment, result } => assignment
            .into_iter()
            .fold(bool_checksum(result), |checksum, value| {
                checksum.rotate_left(1).wrapping_add(bool_checksum(value))
            }),
    }
}

fn equivalence_checksum(result: EquivalenceResult<bool>) -> u64 {
    match result {
        EquivalenceResult::Equivalent => 1,
        EquivalenceResult::Different {
            assignment,
            left,
            right,
        } => assignment.into_iter().fold(
            bool_checksum(left).wrapping_add(bool_checksum(right) << 1),
            |checksum, value| checksum.rotate_left(1).wrapping_add(bool_checksum(value)),
        ),
    }
}

fn finite_validity_checksum(result: ValidityResult<TruthValueId>) -> u64 {
    match result {
        ValidityResult::Valid => 1,
        ValidityResult::Invalid { assignment, result } => assignment
            .into_iter()
            .fold(result.0 as u64 + 1, |checksum, value| {
                checksum.rotate_left(1).wrapping_add(value.0 as u64 + 1)
            }),
    }
}

const fn bool_checksum(value: bool) -> u64 {
    if value {
        2
    } else {
        1
    }
}

const fn permissive_policy() -> QueryPolicy {
    QueryPolicy::new(usize::MAX, usize::MAX, usize::MAX)
}
