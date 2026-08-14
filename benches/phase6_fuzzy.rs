//! Focused dependency-free Phase 6 fuzzy benchmark harness.

use std::hint::black_box;
use std::time::{Duration, Instant};

use tinylogic::compiler::compile;
use tinylogic::evaluator::fuzzy as fuzzy_evaluator;
use tinylogic::fuzzy::{
    evaluate_batch_with_scratch, FuzzyFamily, FuzzySampleGrid, DEFAULT_FUZZY_1D_RESOLUTION,
    DEFAULT_FUZZY_2D_RESOLUTION,
};
use tinylogic::ir::CompiledFormula;
use tinylogic::parser::parse;
use tinylogic::symbols::{SymbolId, SymbolTable};

const SAMPLE_COUNT: usize = 11;
const TARGET_SAMPLE_TIME: Duration = Duration::from_millis(10);
const MAX_BATCH_SIZE: usize = 1 << 16;
const FUZZY_BATCH_ROWS: usize = 10_000;

fn main() {
    println!("TinyLogic Phase 6 focused fuzzy benchmarks");
    println!("version={}", env!("CARGO_PKG_VERSION"));
    println!("release={}", !cfg!(debug_assertions));
    println!("samples={SAMPLE_COUNT}");
    println!();
    println!(
        "{:<40} {:>8} {:>12} {:>15} {:>15} {:>15}",
        "workload", "units", "call batch", "median ns/unit", "min ns/unit", "max ns/unit"
    );

    benchmark_scalar_allocating();
    benchmark_scalar_scratch_reuse();
    benchmark_contiguous_batch();
    benchmark_default_one_dimensional_grid();
    benchmark_default_two_dimensional_grid();
}

fn benchmark_scalar_allocating() {
    let program = mixed_program();
    let assignment = [0.3, 0.8];
    bench_case("fuzzy/scalar_allocating", 1, move || {
        fuzzy_evaluator::evaluate(
            black_box(&program),
            FuzzyFamily::LukasiewiczWeak,
            black_box(&assignment),
        )
        .expect("benchmark assignment is valid")
        .to_bits()
    });
}

fn benchmark_scalar_scratch_reuse() {
    let program = mixed_program();
    let assignment = [0.3, 0.8];
    let mut scratch = vec![0.0; program.register_count()];
    bench_case("fuzzy/scalar_reused_scratch", 1, move || {
        fuzzy_evaluator::evaluate_with_scratch(
            black_box(&program),
            FuzzyFamily::LukasiewiczWeak,
            black_box(&assignment),
            black_box(&mut scratch),
        )
        .expect("benchmark buffers are valid")
        .to_bits()
    });
}

fn benchmark_contiguous_batch() {
    let program = mixed_program();
    let mut assignments = Vec::with_capacity(FUZZY_BATCH_ROWS * 2);
    for row in 0..FUZZY_BATCH_ROWS {
        assignments.push((row % 201) as f64 / 200.0);
        assignments.push(((row * 37) % 201) as f64 / 200.0);
    }
    let mut output = vec![0.0; FUZZY_BATCH_ROWS];
    let mut scratch = vec![0.0; program.register_count()];
    bench_case("fuzzy/contiguous_batch_10k", FUZZY_BATCH_ROWS, move || {
        evaluate_batch_with_scratch(
            black_box(&program),
            FuzzyFamily::LukasiewiczWeak,
            black_box(&assignments),
            black_box(&mut output),
            black_box(&mut scratch),
        )
        .expect("benchmark batch fits");
        output[0].to_bits() ^ output[FUZZY_BATCH_ROWS - 1].to_bits()
    });
}

fn benchmark_default_one_dimensional_grid() {
    let program = mixed_program();
    let grid = FuzzySampleGrid::one_dimensional(SymbolId(0), vec![0.0, 0.8])
        .expect("default 1D grid is valid");
    let mut assignment = vec![0.0; program.variable_count()];
    let mut scratch = vec![0.0; program.register_count()];
    let mut output = vec![0.0; grid.point_count()];
    bench_case(
        "fuzzy/default_1d_201",
        DEFAULT_FUZZY_1D_RESOLUTION,
        move || {
            grid.sample_into(
                black_box(&program),
                FuzzyFamily::LukasiewiczWeak,
                black_box(&mut assignment),
                black_box(&mut scratch),
                black_box(&mut output),
            )
            .expect("benchmark grid buffers fit");
            output[0].to_bits() ^ output[output.len() - 1].to_bits()
        },
    );
}

fn benchmark_default_two_dimensional_grid() {
    let program = mixed_program();
    let grid = FuzzySampleGrid::two_dimensional(SymbolId(0), SymbolId(1), vec![0.0, 0.0])
        .expect("default 2D grid is valid");
    let mut assignment = vec![0.0; program.variable_count()];
    let mut scratch = vec![0.0; program.register_count()];
    let mut output = vec![0.0; grid.point_count()];
    bench_case(
        "fuzzy/default_2d_101x101",
        DEFAULT_FUZZY_2D_RESOLUTION * DEFAULT_FUZZY_2D_RESOLUTION,
        move || {
            grid.sample_into(
                black_box(&program),
                FuzzyFamily::LukasiewiczWeak,
                black_box(&mut assignment),
                black_box(&mut scratch),
                black_box(&mut output),
            )
            .expect("benchmark grid buffers fit");
            output[0].to_bits() ^ output[output.len() - 1].to_bits()
        },
    );
}

fn bench_case(name: &str, work_units: usize, mut operation: impl FnMut() -> u64) {
    for _ in 0..4 {
        black_box(operation());
    }
    let call_batch = calibrate(&mut operation);
    let mut samples = Vec::with_capacity(SAMPLE_COUNT);
    for _ in 0..SAMPLE_COUNT {
        let started = Instant::now();
        black_box(run_batch(&mut operation, call_batch));
        let units = (call_batch as u128) * (work_units as u128);
        samples.push(started.elapsed().as_nanos() / units);
    }
    samples.sort_unstable();
    println!(
        "{name:<40} {work_units:>8} {call_batch:>12} {:>15} {:>15} {:>15}",
        samples[SAMPLE_COUNT / 2],
        samples[0],
        samples[SAMPLE_COUNT - 1]
    );
}

fn calibrate(operation: &mut impl FnMut() -> u64) -> usize {
    let mut batch = 1usize;
    loop {
        let started = Instant::now();
        black_box(run_batch(operation, batch));
        if started.elapsed() >= TARGET_SAMPLE_TIME || batch == MAX_BATCH_SIZE {
            return batch;
        }
        batch = batch.saturating_mul(2).min(MAX_BATCH_SIZE);
    }
}

fn run_batch(operation: &mut impl FnMut() -> u64, batch: usize) -> u64 {
    let mut checksum = 0u64;
    for iteration in 0..batch {
        checksum = checksum
            .rotate_left(7)
            .wrapping_add(black_box(operation()))
            .wrapping_add(iteration as u64);
    }
    checksum
}

fn mixed_program() -> CompiledFormula {
    let mut symbols = SymbolTable::new();
    let expression = parse("((!p | q) & (p -> q)) <-> (p & true)", &mut symbols)
        .expect("benchmark formula should parse");
    compile(&expression, symbols.len()).expect("benchmark formula should compile")
}
