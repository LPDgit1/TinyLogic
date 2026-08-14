use tinylogic::laboratory::{
    BinaryConstraints, FormulaBehaviorConstraint, PartialCell, PartialFiniteLogic, SynthesisError,
    SynthesisProblem, SynthesisSession, SynthesisStatus,
};
use tinylogic::logic::{classical, k3, TruthTableOperator, TruthValueId};
use tinylogic::query::prepare_equivalence;

fn id(value: u8) -> TruthValueId {
    TruthValueId(value)
}

fn problem_for(operator: TruthTableOperator) -> SynthesisProblem {
    let mut partial = PartialFiniteLogic::from_logic(classical());
    partial.clear_operator(operator);
    SynthesisProblem::new(partial)
}

fn run_to_end(mut session: SynthesisSession) -> SynthesisSession {
    loop {
        let step = session.step(10_000).expect("synthesis step");
        match step.status {
            SynthesisStatus::Running => {}
            SynthesisStatus::Complete => return session,
            SynthesisStatus::WorkBudgetExhausted => {
                panic!(
                    "test workload should fit configured budget: {:?}",
                    step.exhaustion
                )
            }
        }
    }
}

fn binary_problem(configure: impl FnOnce(&mut BinaryConstraints)) -> SynthesisProblem {
    let mut problem = problem_for(TruthTableOperator::And);
    let mut constraints = BinaryConstraints::new(tinylogic::laboratory::BinaryOperator::And);
    configure(&mut constraints);
    problem.constraints.binary.push(constraints);
    problem
}

#[test]
fn exact_two_valued_function_counts_match_combinatorics() {
    let unary = run_to_end(SynthesisSession::new(problem_for(TruthTableOperator::Not)).unwrap());
    assert_eq!(unary.progress().raw_solutions, 4);

    let binary = run_to_end(SynthesisSession::new(binary_problem(|_| {})).unwrap());
    assert_eq!(binary.progress().raw_solutions, 16);

    let commutative = run_to_end(
        SynthesisSession::new(binary_problem(|constraint| constraint.commutative = true)).unwrap(),
    );
    assert_eq!(commutative.estimate().naive_possibilities, 16);
    assert_eq!(commutative.estimate().effective_possibilities, 8);
    assert_eq!(commutative.progress().raw_solutions, 8);

    let idempotent = run_to_end(
        SynthesisSession::new(binary_problem(|constraint| constraint.idempotent = true)).unwrap(),
    );
    assert_eq!(idempotent.progress().raw_solutions, 4);

    let both = run_to_end(
        SynthesisSession::new(binary_problem(|constraint| {
            constraint.commutative = true;
            constraint.idempotent = true;
        }))
        .unwrap(),
    );
    assert_eq!(both.estimate().effective_possibilities, 2);
    assert_eq!(both.progress().raw_solutions, 2);
}

#[test]
fn classical_and_and_or_are_reconstructed_uniquely() {
    for (operator, identity, absorber, expected) in [
        (
            tinylogic::laboratory::BinaryOperator::And,
            id(1),
            id(0),
            classical().and_table().entries(),
        ),
        (
            tinylogic::laboratory::BinaryOperator::Or,
            id(0),
            id(1),
            classical().or_table().entries(),
        ),
    ] {
        let mut partial = PartialFiniteLogic::from_logic(classical());
        partial.clear_operator(operator.truth_table_operator());
        let mut problem = SynthesisProblem::new(partial);
        let mut constraint = BinaryConstraints::new(operator)
            .with_two_sided_identity(identity)
            .with_two_sided_absorber(absorber);
        constraint.commutative = true;
        constraint.associative = true;
        constraint.idempotent = true;
        problem.constraints.binary.push(constraint);
        let session = run_to_end(SynthesisSession::new(problem).unwrap());
        assert_eq!(session.progress().raw_solutions, 1);
        let candidate = &session.candidates()[0].logic;
        assert_eq!(operator.table(candidate).entries(), expected);
    }
}

#[test]
fn bounded_three_valued_reconstruction_uses_direct_propagation() {
    let mut partial = PartialFiniteLogic::from_logic(k3());
    partial.clear_operator(TruthTableOperator::And);
    let mut problem = SynthesisProblem::new(partial);
    let mut constraint = BinaryConstraints::new(tinylogic::laboratory::BinaryOperator::And)
        .with_two_sided_identity(id(2))
        .with_two_sided_absorber(id(0));
    constraint.commutative = true;
    constraint.associative = true;
    constraint.idempotent = true;
    problem.constraints.binary.push(constraint);
    let session = run_to_end(SynthesisSession::new(problem).unwrap());
    assert_eq!(session.estimate().unknown_cell_count, 9);
    assert_eq!(session.estimate().immediately_fixed_cells, 9);
    assert_eq!(session.progress().raw_solutions, 1);
    assert_eq!(
        session.candidates()[0].logic.and_table().entries(),
        k3().and_table().entries()
    );
}

#[test]
fn prepared_formula_constraints_reuse_normal_query_semantics() {
    let mut problem = problem_for(TruthTableOperator::Implies);
    let prepared = prepare_equivalence("p -> q", "!p | q").expect("shared layout");
    problem
        .constraints
        .formulas
        .push(FormulaBehaviorConstraint::RawEquivalent(prepared));
    let session = run_to_end(SynthesisSession::new(problem).unwrap());
    assert_eq!(session.progress().raw_solutions, 1);
    assert_eq!(
        session.candidates()[0].logic.implies_table().entries(),
        classical().implies_table().entries()
    );
    assert!(session.progress().semantic_rows_charged > 0);
}

#[test]
fn stepping_resumes_deterministically_and_global_exhaustion_is_not_no_solution() {
    let problem = binary_problem(|_| {});
    let mut first = SynthesisSession::new(problem.clone()).unwrap();
    assert_eq!(first.step(1).unwrap().status, SynthesisStatus::Running);
    let first = run_to_end(first);

    let second = run_to_end(SynthesisSession::new(problem).unwrap());
    assert_eq!(first.progress(), second.progress());
    assert_eq!(
        first
            .candidates()
            .iter()
            .map(|candidate| &candidate.canonical_fingerprint)
            .collect::<Vec<_>>(),
        second
            .candidates()
            .iter()
            .map(|candidate| &candidate.canonical_fingerprint)
            .collect::<Vec<_>>()
    );

    let mut limited_problem = binary_problem(|_| {});
    limited_problem.limits.max_search_nodes = 1;
    let mut limited = SynthesisSession::new(limited_problem).unwrap();
    let step = limited.step(100).unwrap();
    assert_eq!(step.status, SynthesisStatus::WorkBudgetExhausted);
    assert_eq!(step.progress.raw_solutions, 0);
    assert!(step.exhaustion.is_some());

    let mut fixed_problem = SynthesisProblem::new(PartialFiniteLogic::from_logic(classical()));
    fixed_problem.limits.max_search_nodes = 1;
    let fixed = run_to_end(SynthesisSession::new(fixed_problem).unwrap());
    assert_eq!(fixed.status(), SynthesisStatus::Complete);
    assert_eq!(fixed.progress().raw_solutions, 1);
}

#[test]
fn excessive_effective_space_is_refused_before_search() {
    let mut partial = PartialFiniteLogic::from_logic(k3());
    partial.clear_operator(TruthTableOperator::And);
    let mut problem = SynthesisProblem::new(partial);
    problem.limits.max_naive_possibilities = 100;
    assert!(matches!(
        SynthesisSession::new(problem),
        Err(SynthesisError::SearchSpaceTooLarge {
            estimated: 19_683,
            maximum: 100,
        })
    ));
}

#[test]
fn isomorphic_solutions_are_counted_but_collapsed_to_one_representative() {
    let fixed_binary = vec![PartialCell::Fixed(id(0)); 16];
    let partial = PartialFiniteLogic {
        id: "symmetric-four".to_owned(),
        name: "Symmetric four-valued test".to_owned(),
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
        and: fixed_binary.clone(),
        or: fixed_binary.clone(),
        implies: fixed_binary.clone(),
        iff: fixed_binary,
    };
    let mut problem = SynthesisProblem::new(partial);
    problem.constraints.unary.involutive = true;

    let session = run_to_end(SynthesisSession::new(problem).expect("bounded four-value search"));
    assert_eq!(session.progress().raw_solutions, 10);
    assert!(session.progress().isomorphic_duplicates > 0);
    assert!(session.progress().unique_classes < session.progress().raw_solutions);
    assert_eq!(
        session.candidates().len(),
        session.progress().unique_classes
    );
}
