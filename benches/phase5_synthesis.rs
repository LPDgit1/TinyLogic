use std::hint::black_box;
use std::time::{Duration, Instant};

use tinylogic::laboratory::{
    canonical_fingerprint, BinaryConstraints, BinaryOperator, PartialCell, PartialFiniteLogic,
    SynthesisProblem, SynthesisProgress, SynthesisSession, SynthesisStatus,
};
use tinylogic::logic::{classical, k3, TruthTableOperator, TruthValueId};

const SAMPLES: usize = 31;

#[derive(Clone, Copy, Debug)]
struct SearchMetrics {
    naive_nodes: u128,
    visited_nodes: usize,
    pruned_nodes: usize,
    raw_solutions: usize,
    unique_classes: usize,
}

fn id(value: u8) -> TruthValueId {
    TruthValueId(value)
}

fn run_session(problem: SynthesisProblem) -> SearchMetrics {
    let mut session = SynthesisSession::new(problem).expect("benchmark problem must be safe");
    let estimate = session.estimate();
    loop {
        let result = session.step(50_000).expect("benchmark step must succeed");
        match result.status {
            SynthesisStatus::Running => {}
            SynthesisStatus::Complete => break,
            SynthesisStatus::WorkBudgetExhausted => {
                panic!("benchmark workload unexpectedly exhausted its budget")
            }
        }
    }
    let progress = session.progress();
    SearchMetrics {
        naive_nodes: full_tree_nodes(
            session.candidates().first().map_or_else(
                || estimate.naive_possibilities.max(1),
                |candidate| candidate.logic.value_count(),
            ),
            estimate.unknown_cell_count,
            estimate.naive_possibilities,
        ),
        visited_nodes: progress.partial_nodes_visited,
        pruned_nodes: progress.pruned_nodes,
        raw_solutions: progress.raw_solutions,
        unique_classes: progress.unique_classes,
    }
}

fn full_tree_nodes(base_hint: usize, depth: usize, naive_leaves: usize) -> u128 {
    if depth == 0 {
        return 1;
    }
    let mut base = base_hint.max(1) as u128;
    if base.pow(u32::try_from(depth).unwrap_or(u32::MAX)) != naive_leaves as u128 {
        base = integer_root(naive_leaves as u128, depth).max(1);
    }
    let mut power = 1_u128;
    let mut total = 1_u128;
    for _ in 0..depth {
        power = power.saturating_mul(base);
        total = total.saturating_add(power);
    }
    total
}

fn integer_root(value: u128, degree: usize) -> u128 {
    (1..=value)
        .find(|candidate| {
            candidate.saturating_pow(u32::try_from(degree).unwrap_or(u32::MAX)) >= value
        })
        .unwrap_or(value)
}

fn operator_problem(operator: TruthTableOperator) -> SynthesisProblem {
    let mut partial = PartialFiniteLogic::from_logic(classical());
    partial.clear_operator(operator);
    SynthesisProblem::new(partial)
}

fn binary_problem(configure: impl FnOnce(&mut BinaryConstraints)) -> SynthesisProblem {
    let mut problem = operator_problem(TruthTableOperator::And);
    let mut constraint = BinaryConstraints::new(BinaryOperator::And);
    configure(&mut constraint);
    problem.constraints.binary.push(constraint);
    problem
}

fn symmetric_involution_problem() -> SynthesisProblem {
    let fixed = vec![PartialCell::Fixed(id(0)); 16];
    let partial = PartialFiniteLogic {
        id: "bench-four".to_owned(),
        name: "Benchmark four".to_owned(),
        value_names: vec![
            "F".to_owned(),
            "T".to_owned(),
            "A".to_owned(),
            "B".to_owned(),
        ],
        designated: vec![id(1)],
        false_value: id(0),
        true_value: id(1),
        not: vec![PartialCell::Unknown; 4],
        and: fixed.clone(),
        or: fixed.clone(),
        implies: fixed.clone(),
        iff: fixed,
    };
    let mut problem = SynthesisProblem::new(partial);
    problem.constraints.unary.involutive = true;
    problem
}

fn median_search(
    name: &str,
    make_problem: impl Fn() -> SynthesisProblem,
) -> (Duration, SearchMetrics) {
    let mut samples = Vec::with_capacity(SAMPLES);
    let mut metrics = None;
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let current = black_box(run_session(black_box(make_problem())));
        samples.push(started.elapsed());
        metrics = Some(current);
    }
    samples.sort_unstable();
    let median = samples[SAMPLES / 2];
    let metrics = metrics.expect("at least one sample");
    let reduction = if metrics.naive_nodes == 0 {
        0.0
    } else {
        100.0 * (1.0 - metrics.visited_nodes as f64 / metrics.naive_nodes as f64)
    };
    println!(
        "case={name} median_ns={} naive_nodes={} visited_nodes={} pruned_nodes={} reduction_percent={reduction:.2} raw_solutions={} unique_classes={}",
        median.as_nanos(),
        metrics.naive_nodes,
        metrics.visited_nodes,
        metrics.pruned_nodes,
        metrics.raw_solutions,
        metrics.unique_classes,
    );
    (median, metrics)
}

fn median_operation(name: &str, operation: impl Fn()) {
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        operation();
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    println!("case={name} median_ns={}", samples[SAMPLES / 2].as_nanos());
}

fn main() {
    println!("TinyLogic Phase 5 synthesis benchmark; samples={SAMPLES}; unit=nanoseconds");
    median_search("naive_binary_2v", || binary_problem(|_| {}));
    median_search("commutative_idempotent_2v", || {
        binary_problem(|constraint| {
            constraint.commutative = true;
            constraint.idempotent = true;
        })
    });
    median_search("associative_pruning_2v", || {
        binary_problem(|constraint| constraint.associative = true)
    });
    median_search("classical_and_propagation_certification", || {
        binary_problem(|constraint| {
            constraint.commutative = true;
            constraint.associative = true;
            constraint.idempotent = true;
            constraint.left_identity = Some(id(1));
            constraint.right_identity = Some(id(1));
            constraint.left_absorber = Some(id(0));
            constraint.right_absorber = Some(id(0));
        })
    });
    median_search("fixed_candidate_certification", || {
        SynthesisProblem::new(PartialFiniteLogic::from_logic(classical()))
    });
    median_search(
        "isomorphism_dedup_4v_involution",
        symmetric_involution_problem,
    );
    median_operation("canonicalize_k3", || {
        black_box(canonical_fingerprint(black_box(k3())).expect("K3 is within fingerprint bound"));
    });

    // Prevent an over-aggressive optimizer from treating the public progress
    // type as otherwise unused by this standalone harness.
    black_box(SynthesisProgress::default());
}
