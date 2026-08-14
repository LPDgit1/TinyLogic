use std::collections::HashSet;

use tinylogic::laboratory::algebra::*;
use tinylogic::logic::{
    classical, k3, l3, lp, BinaryTable, FiniteLogic, FiniteLogicDefinition, TruthValueId,
};

fn id(value: u8) -> TruthValueId {
    TruthValueId(value)
}

fn ids(values: &[u8]) -> Vec<TruthValueId> {
    values.iter().copied().map(id).collect()
}

fn artificial_logic() -> FiniteLogic {
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: "artificial-algebra".into(),
        name: "Artificial algebra".into(),
        value_names: vec!["A".into(), "B".into()],
        designated: ids(&[1]),
        false_value: id(0),
        true_value: id(1),
        not: ids(&[1, 0]),
        // NAND: commutative but not associative.
        and: ids(&[1, 1, 1, 0]),
        // Left projection: associative and idempotent but not commutative.
        or: ids(&[0, 0, 1, 1]),
        implies: ids(&[0, 1, 0, 0]),
        iff: ids(&[1, 0, 0, 1]),
    })
    .expect("artificial tables are total")
}

fn orientation_logic(and: &[u8], or: &[u8]) -> FiniteLogic {
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: "orientation".into(),
        name: "Distributivity orientation test".into(),
        value_names: vec!["F".into(), "T".into()],
        designated: ids(&[1]),
        false_value: id(0),
        true_value: id(1),
        not: ids(&[1, 0]),
        and: ids(and),
        or: ids(or),
        implies: ids(&[1, 1, 0, 1]),
        iff: ids(&[1, 0, 0, 1]),
    })
    .expect("orientation tables are total")
}

fn negation_and_contraposition_failure_logic() -> FiniteLogic {
    FiniteLogic::try_new(FiniteLogicDefinition {
        id: "negation-contraposition-failures".into(),
        name: "Negation and contraposition failures".into(),
        value_names: vec!["F".into(), "T".into()],
        designated: ids(&[1]),
        false_value: id(0),
        true_value: id(1),
        // T -> F -> F, so negation is not involutive at value T.
        not: ids(&[0, 0]),
        and: ids(&[0, 0, 0, 1]),
        or: ids(&[0, 1, 1, 1]),
        // T -> F is designated, while NOT F -> NOT T is F -> F = F.
        implies: ids(&[0, 0, 1, 0]),
        iff: ids(&[1, 0, 0, 1]),
    })
    .expect("artificial failure tables are total")
}

fn operation(analysis: &AlgebraAnalysis, operator: BinaryOperator) -> &BinaryOperationAnalysis {
    analysis
        .binary_operations
        .iter()
        .find(|analysis| analysis.operator == operator)
        .expect("every binary operator is analyzed")
}

fn table(logic: &FiniteLogic, operator: BinaryOperator) -> &BinaryTable {
    operator.table(logic)
}

fn binary(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    left: TruthValueId,
    right: TruthValueId,
) -> TruthValueId {
    table(logic, operator)
        .get(left, right)
        .expect("test inputs belong to the logic")
}

fn not(logic: &FiniteLogic, value: TruthValueId) -> TruthValueId {
    logic
        .not_table()
        .get(value)
        .expect("test input belongs to the logic")
}

#[test]
fn classical_analysis_covers_all_operators_and_standard_lattice_laws() {
    let logic = classical();
    let analysis = analyze_logic(logic);

    assert_eq!(
        analysis
            .binary_operations
            .iter()
            .map(|operation| operation.operator)
            .collect::<Vec<_>>(),
        BinaryOperator::ALL
    );

    let and = operation(&analysis, BinaryOperator::And);
    assert!(and.commutativity.is_holds());
    assert!(and.associativity.is_holds());
    assert!(and.idempotence.is_holds());
    assert_eq!(and.identities.left.elements, ids(&[1]));
    assert_eq!(and.identities.right.elements, ids(&[1]));
    assert_eq!(and.identities.two_sided.elements, ids(&[1]));
    assert_eq!(and.absorbing_elements.two_sided.elements, ids(&[0]));

    let or = operation(&analysis, BinaryOperator::Or);
    assert!(or.commutativity.is_holds());
    assert!(or.associativity.is_holds());
    assert!(or.idempotence.is_holds());
    assert_eq!(or.identities.two_sided.elements, ids(&[0]));
    assert_eq!(or.absorbing_elements.two_sided.elements, ids(&[1]));

    let relationships = &analysis.relationships;
    assert!(relationships.distributivity.and_over_or_left.is_holds());
    assert!(relationships.distributivity.and_over_or_right.is_holds());
    assert!(relationships.distributivity.or_over_and_left.is_holds());
    assert!(relationships.distributivity.or_over_and_right.is_holds());
    assert!(relationships.absorption.and_absorbs_or.is_holds());
    assert!(relationships.absorption.or_absorbs_and.is_holds());

    assert!(analysis.negation.involution.is_holds());
    assert!(analysis.negation.fixed_points.is_empty());
    assert!(analysis.negation.de_morgan_and.is_holds());
    assert!(analysis.negation.de_morgan_or.is_holds());

    assert!(analysis.semantic_laws.excluded_middle.is_holds());
    assert!(analysis.semantic_laws.non_contradiction.is_holds());
    assert!(analysis
        .semantic_laws
        .double_negation
        .introduction
        .is_holds());
    assert!(analysis
        .semantic_laws
        .double_negation
        .elimination
        .is_holds());
    assert!(analysis.semantic_laws.modus_ponens.is_holds());
    assert!(analysis.semantic_laws.contraposition.is_holds());
    assert!(analysis.semantic_laws.explosion.is_holds());
}

#[test]
fn many_valued_builtins_separate_raw_equalities_from_designated_schemata() {
    let k3_analysis = analyze_logic(k3());
    assert!(k3_analysis.negation.involution.is_holds());
    assert_eq!(k3_analysis.negation.fixed_points, ids(&[1]));
    assert!(k3_analysis.negation.de_morgan_and.is_holds());
    assert!(k3_analysis.negation.de_morgan_or.is_holds());
    assert!(matches!(
        k3_analysis.semantic_laws.excluded_middle,
        PropertyResult::Fails(ExcludedMiddleWitness {
            value: TruthValueId(1),
            ..
        })
    ));
    assert!(matches!(
        k3_analysis.semantic_laws.non_contradiction,
        PropertyResult::Fails(NonContradictionWitness {
            value: TruthValueId(1),
            ..
        })
    ));
    assert!(matches!(
        k3_analysis.semantic_laws.double_negation.introduction,
        PropertyResult::Fails(DoubleNegationWitness {
            value: TruthValueId(1),
            direction: DoubleNegationDirection::Introduction,
            ..
        })
    ));
    assert!(matches!(
        k3_analysis.semantic_laws.double_negation.elimination,
        PropertyResult::Fails(DoubleNegationWitness {
            value: TruthValueId(1),
            direction: DoubleNegationDirection::Elimination,
            ..
        })
    ));
    assert!(k3_analysis.semantic_laws.modus_ponens.is_holds());
    assert!(k3_analysis.semantic_laws.explosion.is_holds());

    let lp_analysis = analyze_logic(lp());
    assert_eq!(lp_analysis.negation.fixed_points, ids(&[1]));
    assert!(lp_analysis.semantic_laws.excluded_middle.is_holds());
    assert!(lp_analysis.semantic_laws.non_contradiction.is_holds());
    assert!(lp_analysis
        .semantic_laws
        .double_negation
        .introduction
        .is_holds());
    assert!(matches!(
        lp_analysis.semantic_laws.modus_ponens,
        PropertyResult::Fails(ModusPonensWitness {
            antecedent: TruthValueId(1),
            consequent: TruthValueId(0),
            ..
        })
    ));
    assert!(matches!(
        lp_analysis.semantic_laws.explosion,
        PropertyResult::Fails(ExplosionWitness {
            contradiction_value: TruthValueId(1),
            conclusion: TruthValueId(0),
            ..
        })
    ));

    let l3_analysis = analyze_logic(l3());
    assert_eq!(l3_analysis.negation.fixed_points, ids(&[1]));
    assert!(matches!(
        l3_analysis.semantic_laws.excluded_middle,
        PropertyResult::Fails(ExcludedMiddleWitness {
            value: TruthValueId(1),
            ..
        })
    ));
    assert!(matches!(
        l3_analysis.semantic_laws.non_contradiction,
        PropertyResult::Fails(NonContradictionWitness {
            value: TruthValueId(1),
            ..
        })
    ));
    assert!(l3_analysis
        .semantic_laws
        .double_negation
        .introduction
        .is_holds());
    assert!(l3_analysis
        .semantic_laws
        .double_negation
        .elimination
        .is_holds());
}

#[test]
fn artificial_operations_return_first_lexicographic_counterexamples() {
    let logic = artificial_logic();
    let analysis = analyze_logic(&logic);

    assert_eq!(
        operation(&analysis, BinaryOperator::And)
            .associativity
            .failure(),
        Some(&AssociativityWitness {
            a: id(0),
            b: id(0),
            c: id(1),
            a_op_b: id(1),
            left_result: id(0),
            b_op_c: id(1),
            right_result: id(1),
        })
    );
    assert_eq!(
        operation(&analysis, BinaryOperator::Or)
            .commutativity
            .failure(),
        Some(&CommutativityWitness {
            a: id(0),
            b: id(1),
            a_op_b: id(0),
            b_op_a: id(1),
        })
    );
}

#[test]
fn element_searches_include_complete_rejection_certificates() {
    let logic = artificial_logic();
    let analysis = analyze_logic(&logic);
    let projection = operation(&analysis, BinaryOperator::Or);

    assert!(projection.identities.left.elements.is_empty());
    assert_eq!(projection.identities.left.rejections.len(), 2);
    assert_eq!(
        projection.identities.left.rejections[0],
        ElementRejection {
            candidate: id(0),
            side: ElementSide::Left,
            argument: id(1),
            result: id(0),
            expected: id(1),
        }
    );
    assert_eq!(projection.identities.right.elements, ids(&[0, 1]));
    assert!(projection.identities.right.rejections.is_empty());
    assert!(projection.identities.two_sided.elements.is_empty());
    assert_eq!(projection.identities.two_sided.rejections.len(), 2);

    assert_eq!(projection.absorbing_elements.left.elements, ids(&[0, 1]));
    assert!(projection.absorbing_elements.right.elements.is_empty());
    assert_eq!(projection.absorbing_elements.right.rejections.len(), 2);
    assert!(projection.absorbing_elements.two_sided.elements.is_empty());
    assert_eq!(projection.absorbing_elements.two_sided.rejections.len(), 2);
}

#[test]
fn distributivity_orientations_are_checked_independently() {
    // AND [0,1,0,0] distributes from the left over constant-zero OR, but not
    // from the right.
    let left_only = orientation_logic(&[0, 1, 0, 0], &[0, 0, 0, 0]);
    let analysis = analyze_relationships(&left_only);
    assert!(analysis.distributivity.and_over_or_left.is_holds());
    assert_eq!(
        analysis.distributivity.and_over_or_right.failure(),
        Some(&DistributivityWitness {
            outer: BinaryOperator::And,
            inner: BinaryOperator::Or,
            orientation: DistributivityOrientation::Right,
            a: id(0),
            b: id(0),
            c: id(1),
            inner_result: id(0),
            left_result: id(1),
            first_branch: id(1),
            second_branch: id(1),
            right_result: id(0),
        })
    );

    // The operation `NOT left` distributes from the right over itself, but not
    // from the left.
    let right_only = orientation_logic(&[1, 1, 0, 0], &[1, 1, 0, 0]);
    let analysis = analyze_relationships(&right_only);
    assert!(analysis.distributivity.and_over_or_left.failure().is_some());
    assert!(analysis.distributivity.and_over_or_right.is_holds());
}

#[test]
fn every_failure_witness_recomputes_from_the_runtime_tables() {
    let artificial = artificial_logic();
    let left_only = orientation_logic(&[0, 1, 0, 0], &[0, 0, 0, 0]);
    let right_only = orientation_logic(&[1, 1, 0, 0], &[1, 1, 0, 0]);
    let negation_and_contraposition = negation_and_contraposition_failure_logic();
    for logic in [
        classical(),
        k3(),
        lp(),
        l3(),
        &artificial,
        &left_only,
        &right_only,
        &negation_and_contraposition,
    ] {
        assert_failure_witnesses(logic, &analyze_logic(logic));
    }
}

#[test]
fn involution_and_contraposition_failures_have_recomputable_first_witnesses() {
    let logic = negation_and_contraposition_failure_logic();
    let analysis = analyze_logic(&logic);

    assert_eq!(
        analysis.negation.involution.failure(),
        Some(&InvolutionWitness {
            value: id(1),
            negated: id(0),
            double_negated: id(0),
        })
    );
    assert_eq!(
        analysis.semantic_laws.contraposition.failure(),
        Some(&ContrapositionWitness {
            antecedent: id(1),
            consequent: id(0),
            implication: id(1),
            not_consequent: id(0),
            not_antecedent: id(0),
            contrapositive: id(0),
        })
    );

    assert_failure_witnesses(&logic, &analysis);
}

#[test]
fn singleton_domain_handles_vacuous_and_existential_properties() {
    let logic = FiniteLogic::try_new(FiniteLogicDefinition {
        id: "singleton".into(),
        name: "Singleton".into(),
        value_names: vec!["Only".into()],
        designated: Vec::new(),
        false_value: id(0),
        true_value: id(0),
        not: ids(&[0]),
        and: ids(&[0]),
        or: ids(&[0]),
        implies: ids(&[0]),
        iff: ids(&[0]),
    })
    .expect("singleton logic is total");
    let analysis = analyze_logic(&logic);

    for operation in &analysis.binary_operations {
        assert!(operation.commutativity.is_holds());
        assert!(operation.associativity.is_holds());
        assert!(operation.idempotence.is_holds());
        assert_eq!(operation.identities.two_sided.elements, ids(&[0]));
        assert_eq!(operation.absorbing_elements.two_sided.elements, ids(&[0]));
    }
    assert_eq!(analysis.negation.fixed_points, ids(&[0]));
    assert!(analysis.semantic_laws.excluded_middle.failure().is_some());
    assert!(analysis.semantic_laws.non_contradiction.failure().is_some());
    // There is no designated premise, so designation-preservation rules hold
    // vacuously even though no formula result is designated.
    assert!(analysis.semantic_laws.modus_ponens.is_holds());
    assert!(analysis.semantic_laws.contraposition.is_holds());
    assert!(analysis.semantic_laws.explosion.is_holds());
}

fn assert_failure_witnesses(logic: &FiniteLogic, analysis: &AlgebraAnalysis) {
    for operation in &analysis.binary_operations {
        if let PropertyResult::Fails(witness) = operation.commutativity {
            assert_eq!(
                witness.a_op_b,
                binary(logic, operation.operator, witness.a, witness.b)
            );
            assert_eq!(
                witness.b_op_a,
                binary(logic, operation.operator, witness.b, witness.a)
            );
            assert_ne!(witness.a_op_b, witness.b_op_a);
        }
        if let PropertyResult::Fails(witness) = operation.associativity {
            assert_eq!(
                witness.a_op_b,
                binary(logic, operation.operator, witness.a, witness.b)
            );
            assert_eq!(
                witness.left_result,
                binary(logic, operation.operator, witness.a_op_b, witness.c)
            );
            assert_eq!(
                witness.b_op_c,
                binary(logic, operation.operator, witness.b, witness.c)
            );
            assert_eq!(
                witness.right_result,
                binary(logic, operation.operator, witness.a, witness.b_op_c)
            );
            assert_ne!(witness.left_result, witness.right_result);
        }
        if let PropertyResult::Fails(witness) = operation.idempotence {
            assert_eq!(
                witness.result,
                binary(logic, operation.operator, witness.value, witness.value)
            );
            assert_ne!(witness.result, witness.value);
        }
        assert_element_analysis(logic, operation.operator, &operation.identities, false);
        assert_element_analysis(
            logic,
            operation.operator,
            &operation.absorbing_elements,
            true,
        );
    }

    let distribution = &analysis.relationships.distributivity;
    for property in [
        &distribution.and_over_or_left,
        &distribution.and_over_or_right,
        &distribution.or_over_and_left,
        &distribution.or_over_and_right,
    ] {
        if let PropertyResult::Fails(witness) = property {
            assert_distributivity_witness(logic, *witness);
        }
    }
    let absorption = &analysis.relationships.absorption;
    for property in [&absorption.and_absorbs_or, &absorption.or_absorbs_and] {
        if let PropertyResult::Fails(witness) = property {
            assert_eq!(
                witness.inner_result,
                binary(logic, witness.inner, witness.a, witness.b)
            );
            assert_eq!(
                witness.result,
                binary(logic, witness.outer, witness.a, witness.inner_result)
            );
            assert_eq!(witness.expected, witness.a);
            assert_ne!(witness.result, witness.expected);
        }
    }

    if let PropertyResult::Fails(witness) = analysis.negation.involution {
        assert_eq!(witness.negated, not(logic, witness.value));
        assert_eq!(witness.double_negated, not(logic, witness.negated));
        assert_ne!(witness.double_negated, witness.value);
    }
    for property in [
        &analysis.negation.de_morgan_and,
        &analysis.negation.de_morgan_or,
    ] {
        if let PropertyResult::Fails(witness) = property {
            let (combined_operator, right_operator) = match witness.law {
                DeMorganLaw::And => (BinaryOperator::And, BinaryOperator::Or),
                DeMorganLaw::Or => (BinaryOperator::Or, BinaryOperator::And),
            };
            assert_eq!(
                witness.combined,
                binary(logic, combined_operator, witness.a, witness.b)
            );
            assert_eq!(witness.left_result, not(logic, witness.combined));
            assert_eq!(witness.not_a, not(logic, witness.a));
            assert_eq!(witness.not_b, not(logic, witness.b));
            assert_eq!(
                witness.right_result,
                binary(logic, right_operator, witness.not_a, witness.not_b)
            );
            assert_ne!(witness.left_result, witness.right_result);
        }
    }

    let semantic = &analysis.semantic_laws;
    if let PropertyResult::Fails(witness) = semantic.excluded_middle {
        assert_eq!(witness.negated, not(logic, witness.value));
        assert_eq!(
            witness.result,
            binary(logic, BinaryOperator::Or, witness.value, witness.negated)
        );
        assert!(!logic.is_designated(witness.result));
    }
    if let PropertyResult::Fails(witness) = semantic.non_contradiction {
        assert_eq!(witness.negated, not(logic, witness.value));
        assert_eq!(
            witness.contradiction,
            binary(logic, BinaryOperator::And, witness.value, witness.negated)
        );
        assert_eq!(witness.result, not(logic, witness.contradiction));
        assert!(!logic.is_designated(witness.result));
    }
    for property in [
        &semantic.double_negation.introduction,
        &semantic.double_negation.elimination,
    ] {
        if let PropertyResult::Fails(witness) = property {
            assert_eq!(witness.negated, not(logic, witness.value));
            assert_eq!(witness.double_negated, not(logic, witness.negated));
            let expected = match witness.direction {
                DoubleNegationDirection::Introduction => binary(
                    logic,
                    BinaryOperator::Implies,
                    witness.value,
                    witness.double_negated,
                ),
                DoubleNegationDirection::Elimination => binary(
                    logic,
                    BinaryOperator::Implies,
                    witness.double_negated,
                    witness.value,
                ),
            };
            assert_eq!(witness.implication, expected);
            assert!(!logic.is_designated(witness.implication));
        }
    }
    if let PropertyResult::Fails(witness) = semantic.modus_ponens {
        assert_eq!(
            witness.implication,
            binary(
                logic,
                BinaryOperator::Implies,
                witness.antecedent,
                witness.consequent
            )
        );
        assert!(logic.is_designated(witness.antecedent));
        assert!(logic.is_designated(witness.implication));
        assert!(!logic.is_designated(witness.consequent));
    }
    if let PropertyResult::Fails(witness) = semantic.contraposition {
        assert_eq!(
            witness.implication,
            binary(
                logic,
                BinaryOperator::Implies,
                witness.antecedent,
                witness.consequent
            )
        );
        assert_eq!(witness.not_consequent, not(logic, witness.consequent));
        assert_eq!(witness.not_antecedent, not(logic, witness.antecedent));
        assert_eq!(
            witness.contrapositive,
            binary(
                logic,
                BinaryOperator::Implies,
                witness.not_consequent,
                witness.not_antecedent
            )
        );
        assert!(logic.is_designated(witness.implication));
        assert!(!logic.is_designated(witness.contrapositive));
    }
    if let PropertyResult::Fails(witness) = semantic.explosion {
        assert_eq!(
            witness.negated_contradiction_value,
            not(logic, witness.contradiction_value)
        );
        assert!(logic.is_designated(witness.contradiction_value));
        assert!(logic.is_designated(witness.negated_contradiction_value));
        assert!(!logic.is_designated(witness.conclusion));
    }
}

fn assert_element_analysis(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    analysis: &ElementAnalysis,
    absorber: bool,
) {
    assert_element_property(
        logic,
        operator,
        &analysis.left,
        absorber,
        &[ElementSide::Left],
    );
    assert_element_property(
        logic,
        operator,
        &analysis.right,
        absorber,
        &[ElementSide::Right],
    );
    assert_element_property(
        logic,
        operator,
        &analysis.two_sided,
        absorber,
        &[ElementSide::Left, ElementSide::Right],
    );
}

fn assert_element_property(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    analysis: &ElementPropertyAnalysis,
    absorber: bool,
    sides: &[ElementSide],
) {
    let element_set: HashSet<_> = analysis.elements.iter().copied().collect();
    let rejected_set: HashSet<_> = analysis
        .rejections
        .iter()
        .map(|rejection| rejection.candidate)
        .collect();
    assert!(element_set.is_disjoint(&rejected_set));
    assert_eq!(element_set.len() + rejected_set.len(), logic.value_count());

    for &candidate in &analysis.elements {
        for &side in sides {
            for argument_index in 0..logic.value_count() {
                let argument = id(u8::try_from(argument_index).expect("small test logic"));
                let result = match side {
                    ElementSide::Left => binary(logic, operator, candidate, argument),
                    ElementSide::Right => binary(logic, operator, argument, candidate),
                };
                let expected = if absorber { candidate } else { argument };
                assert_eq!(result, expected);
            }
        }
    }
    for rejection in &analysis.rejections {
        assert!(sides.contains(&rejection.side));
        let result = match rejection.side {
            ElementSide::Left => binary(logic, operator, rejection.candidate, rejection.argument),
            ElementSide::Right => binary(logic, operator, rejection.argument, rejection.candidate),
        };
        let expected = if absorber {
            rejection.candidate
        } else {
            rejection.argument
        };
        assert_eq!(rejection.result, result);
        assert_eq!(rejection.expected, expected);
        assert_ne!(rejection.result, rejection.expected);
    }
}

fn assert_distributivity_witness(logic: &FiniteLogic, witness: DistributivityWitness) {
    let (inner_result, left_result, first_branch, second_branch, right_result) =
        match witness.orientation {
            DistributivityOrientation::Left => {
                let inner_result = binary(logic, witness.inner, witness.b, witness.c);
                let left_result = binary(logic, witness.outer, witness.a, inner_result);
                let first_branch = binary(logic, witness.outer, witness.a, witness.b);
                let second_branch = binary(logic, witness.outer, witness.a, witness.c);
                let right_result = binary(logic, witness.inner, first_branch, second_branch);
                (
                    inner_result,
                    left_result,
                    first_branch,
                    second_branch,
                    right_result,
                )
            }
            DistributivityOrientation::Right => {
                let inner_result = binary(logic, witness.inner, witness.a, witness.b);
                let left_result = binary(logic, witness.outer, inner_result, witness.c);
                let first_branch = binary(logic, witness.outer, witness.a, witness.c);
                let second_branch = binary(logic, witness.outer, witness.b, witness.c);
                let right_result = binary(logic, witness.inner, first_branch, second_branch);
                (
                    inner_result,
                    left_result,
                    first_branch,
                    second_branch,
                    right_result,
                )
            }
        };
    assert_eq!(witness.inner_result, inner_result);
    assert_eq!(witness.left_result, left_result);
    assert_eq!(witness.first_branch, first_branch);
    assert_eq!(witness.second_branch, second_branch);
    assert_eq!(witness.right_result, right_result);
    assert_ne!(witness.left_result, witness.right_result);
}
