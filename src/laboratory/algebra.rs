//! Exhaustive, presentation-neutral analysis of validated finite logics.
//!
//! Every universal law is checked against the runtime truth tables in stable
//! truth-value ID order. Failure results retain the first lexicographic tuple
//! together with all intermediate values needed to display and independently
//! verify the calculation.

use crate::logic::{BinaryTable, FiniteLogic, TruthTableOperator, TruthValueId};

/// A universal property either holds or has a deterministic counterexample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyResult<W> {
    Holds,
    Fails(W),
}

impl<W> PropertyResult<W> {
    /// Returns whether exhaustive analysis found no counterexample.
    #[must_use]
    pub const fn is_holds(&self) -> bool {
        matches!(self, Self::Holds)
    }

    /// Borrows the failure witness, when one exists.
    #[must_use]
    pub fn failure(&self) -> Option<&W> {
        match self {
            Self::Holds => None,
            Self::Fails(witness) => Some(witness),
        }
    }
}

/// One of TinyLogic's four primitive binary connectives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BinaryOperator {
    And,
    Or,
    Implies,
    Iff,
}

impl BinaryOperator {
    /// Binary operators in stable analyzer order.
    pub const ALL: [Self; 4] = [Self::And, Self::Or, Self::Implies, Self::Iff];

    /// Returns the corresponding core truth-table operator.
    #[must_use]
    pub const fn truth_table_operator(self) -> TruthTableOperator {
        match self {
            Self::And => TruthTableOperator::And,
            Self::Or => TruthTableOperator::Or,
            Self::Implies => TruthTableOperator::Implies,
            Self::Iff => TruthTableOperator::Iff,
        }
    }

    /// Returns the exact validated runtime table for this operator.
    #[must_use]
    pub fn table(self, logic: &FiniteLogic) -> &BinaryTable {
        match self {
            Self::And => logic.and_table(),
            Self::Or => logic.or_table(),
            Self::Implies => logic.implies_table(),
            Self::Iff => logic.iff_table(),
        }
    }
}

/// Calculation showing `a * b != b * a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommutativityWitness {
    pub a: TruthValueId,
    pub b: TruthValueId,
    pub a_op_b: TruthValueId,
    pub b_op_a: TruthValueId,
}

/// Calculation showing `(a * b) * c != a * (b * c)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssociativityWitness {
    pub a: TruthValueId,
    pub b: TruthValueId,
    pub c: TruthValueId,
    pub a_op_b: TruthValueId,
    pub left_result: TruthValueId,
    pub b_op_c: TruthValueId,
    pub right_result: TruthValueId,
}

/// Calculation showing `a * a != a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdempotenceWitness {
    pub value: TruthValueId,
    pub result: TruthValueId,
}

/// Side on which a candidate identity or absorber failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementSide {
    Left,
    Right,
}

/// First calculation rejecting one candidate identity or absorber.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementRejection {
    pub candidate: TruthValueId,
    pub side: ElementSide,
    pub argument: TruthValueId,
    pub result: TruthValueId,
    pub expected: TruthValueId,
}

/// All qualifying elements plus one deterministic rejection per other value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementPropertyAnalysis {
    pub elements: Vec<TruthValueId>,
    pub rejections: Vec<ElementRejection>,
}

/// Left, right, and genuinely two-sided element searches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementAnalysis {
    pub left: ElementPropertyAnalysis,
    pub right: ElementPropertyAnalysis,
    pub two_sided: ElementPropertyAnalysis,
}

/// Exhaustive results for one binary connective.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryOperationAnalysis {
    pub operator: BinaryOperator,
    pub commutativity: PropertyResult<CommutativityWitness>,
    pub associativity: PropertyResult<AssociativityWitness>,
    pub idempotence: PropertyResult<IdempotenceWitness>,
    pub identities: ElementAnalysis,
    pub absorbing_elements: ElementAnalysis,
}

/// Left or right distributivity orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DistributivityOrientation {
    /// `a * (b + c) = (a * b) + (a * c)`.
    Left,
    /// `(a + b) * c = (a * c) + (b * c)`.
    Right,
}

/// Complete calculation for a failed distributivity equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistributivityWitness {
    pub outer: BinaryOperator,
    pub inner: BinaryOperator,
    pub orientation: DistributivityOrientation,
    pub a: TruthValueId,
    pub b: TruthValueId,
    pub c: TruthValueId,
    pub inner_result: TruthValueId,
    pub left_result: TruthValueId,
    pub first_branch: TruthValueId,
    pub second_branch: TruthValueId,
    pub right_result: TruthValueId,
}

/// Both orientations of both requested distributivity relationships.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistributivityAnalysis {
    pub and_over_or_left: PropertyResult<DistributivityWitness>,
    pub and_over_or_right: PropertyResult<DistributivityWitness>,
    pub or_over_and_left: PropertyResult<DistributivityWitness>,
    pub or_over_and_right: PropertyResult<DistributivityWitness>,
}

/// Complete calculation for a failed canonical absorption law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbsorptionWitness {
    pub outer: BinaryOperator,
    pub inner: BinaryOperator,
    pub a: TruthValueId,
    pub b: TruthValueId,
    pub inner_result: TruthValueId,
    pub result: TruthValueId,
    pub expected: TruthValueId,
}

/// The two canonical absorption laws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbsorptionAnalysis {
    /// `a AND (a OR b) = a`.
    pub and_absorbs_or: PropertyResult<AbsorptionWitness>,
    /// `a OR (a AND b) = a`.
    pub or_absorbs_and: PropertyResult<AbsorptionWitness>,
}

/// Cross-connective algebraic relationships.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationshipAnalysis {
    pub distributivity: DistributivityAnalysis,
    pub absorption: AbsorptionAnalysis,
}

/// Calculation showing `NOT NOT a != a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvolutionWitness {
    pub value: TruthValueId,
    pub negated: TruthValueId,
    pub double_negated: TruthValueId,
}

/// Which De Morgan equation was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeMorganLaw {
    /// `NOT (a AND b) = (NOT a) OR (NOT b)`.
    And,
    /// `NOT (a OR b) = (NOT a) AND (NOT b)`.
    Or,
}

/// Complete calculation for a failed De Morgan equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeMorganWitness {
    pub law: DeMorganLaw,
    pub a: TruthValueId,
    pub b: TruthValueId,
    pub combined: TruthValueId,
    pub left_result: TruthValueId,
    pub not_a: TruthValueId,
    pub not_b: TruthValueId,
    pub right_result: TruthValueId,
}

/// Exhaustive negation and negation/connective analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegationAnalysis {
    pub involution: PropertyResult<InvolutionWitness>,
    /// Every `a` for which `NOT a = a`, in truth-value ID order.
    pub fixed_points: Vec<TruthValueId>,
    pub de_morgan_and: PropertyResult<DeMorganWitness>,
    pub de_morgan_or: PropertyResult<DeMorganWitness>,
}

/// A failed instance of `a OR NOT a` being designated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcludedMiddleWitness {
    pub value: TruthValueId,
    pub negated: TruthValueId,
    pub result: TruthValueId,
}

/// A failed instance of `NOT (a AND NOT a)` being designated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonContradictionWitness {
    pub value: TruthValueId,
    pub negated: TruthValueId,
    pub contradiction: TruthValueId,
    pub result: TruthValueId,
}

/// Direction of the designation-based double-negation implication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoubleNegationDirection {
    /// `a -> NOT NOT a`.
    Introduction,
    /// `NOT NOT a -> a`.
    Elimination,
}

/// A non-designated double-negation implication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoubleNegationWitness {
    pub direction: DoubleNegationDirection,
    pub value: TruthValueId,
    pub negated: TruthValueId,
    pub double_negated: TruthValueId,
    pub implication: TruthValueId,
}

/// Both semantic directions of double negation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoubleNegationAnalysis {
    pub introduction: PropertyResult<DoubleNegationWitness>,
    pub elimination: PropertyResult<DoubleNegationWitness>,
}

/// Values refuting designation-preserving modus ponens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModusPonensWitness {
    pub antecedent: TruthValueId,
    pub consequent: TruthValueId,
    pub implication: TruthValueId,
}

/// Values refuting pointwise contraposition preservation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContrapositionWitness {
    pub antecedent: TruthValueId,
    pub consequent: TruthValueId,
    pub implication: TruthValueId,
    pub not_consequent: TruthValueId,
    pub not_antecedent: TruthValueId,
    pub contrapositive: TruthValueId,
}

/// Values refuting designation-preserving explosion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplosionWitness {
    pub contradiction_value: TruthValueId,
    pub negated_contradiction_value: TruthValueId,
    pub conclusion: TruthValueId,
}

/// Designation-based semantic laws, kept separate from algebraic equality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticLawAnalysis {
    pub excluded_middle: PropertyResult<ExcludedMiddleWitness>,
    pub non_contradiction: PropertyResult<NonContradictionWitness>,
    pub double_negation: DoubleNegationAnalysis,
    pub modus_ponens: PropertyResult<ModusPonensWitness>,
    pub contraposition: PropertyResult<ContrapositionWitness>,
    pub explosion: PropertyResult<ExplosionWitness>,
}

/// Complete Phase 4 finite-algebra report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlgebraAnalysis {
    pub binary_operations: Vec<BinaryOperationAnalysis>,
    pub relationships: RelationshipAnalysis,
    pub negation: NegationAnalysis,
    pub semantic_laws: SemanticLawAnalysis,
}

/// Exhaustively analyzes every requested algebraic and semantic property.
#[must_use]
pub fn analyze_logic(logic: &FiniteLogic) -> AlgebraAnalysis {
    AlgebraAnalysis {
        binary_operations: BinaryOperator::ALL
            .into_iter()
            .map(|operator| analyze_binary_operator(logic, operator))
            .collect(),
        relationships: analyze_relationships(logic),
        negation: analyze_negation(logic),
        semantic_laws: analyze_semantic_laws(logic),
    }
}

/// Exhaustively analyzes one primitive binary operator.
#[must_use]
pub fn analyze_binary_operator(
    logic: &FiniteLogic,
    operator: BinaryOperator,
) -> BinaryOperationAnalysis {
    BinaryOperationAnalysis {
        operator,
        commutativity: analyze_commutativity(logic, operator),
        associativity: analyze_associativity(logic, operator),
        idempotence: analyze_idempotence(logic, operator),
        identities: analyze_elements(logic, operator, ElementKind::Identity),
        absorbing_elements: analyze_elements(logic, operator, ElementKind::Absorber),
    }
}

/// Exhaustively analyzes distributivity and the two canonical absorption laws.
#[must_use]
pub fn analyze_relationships(logic: &FiniteLogic) -> RelationshipAnalysis {
    RelationshipAnalysis {
        distributivity: DistributivityAnalysis {
            and_over_or_left: analyze_distributivity(
                logic,
                BinaryOperator::And,
                BinaryOperator::Or,
                DistributivityOrientation::Left,
            ),
            and_over_or_right: analyze_distributivity(
                logic,
                BinaryOperator::And,
                BinaryOperator::Or,
                DistributivityOrientation::Right,
            ),
            or_over_and_left: analyze_distributivity(
                logic,
                BinaryOperator::Or,
                BinaryOperator::And,
                DistributivityOrientation::Left,
            ),
            or_over_and_right: analyze_distributivity(
                logic,
                BinaryOperator::Or,
                BinaryOperator::And,
                DistributivityOrientation::Right,
            ),
        },
        absorption: AbsorptionAnalysis {
            and_absorbs_or: analyze_absorption(logic, BinaryOperator::And, BinaryOperator::Or),
            or_absorbs_and: analyze_absorption(logic, BinaryOperator::Or, BinaryOperator::And),
        },
    }
}

/// Exhaustively analyzes negation, its fixed points, and De Morgan equations.
#[must_use]
pub fn analyze_negation(logic: &FiniteLogic) -> NegationAnalysis {
    let mut involution = PropertyResult::Holds;
    let mut fixed_points = Vec::new();

    for index in 0..logic.value_count() {
        let value = value_id(index);
        let negated = apply_not(logic, value);
        if negated == value {
            fixed_points.push(value);
        }
        let double_negated = apply_not(logic, negated);
        if involution.is_holds() && double_negated != value {
            involution = PropertyResult::Fails(InvolutionWitness {
                value,
                negated,
                double_negated,
            });
        }
    }

    NegationAnalysis {
        involution,
        fixed_points,
        de_morgan_and: analyze_de_morgan(logic, DeMorganLaw::And),
        de_morgan_or: analyze_de_morgan(logic, DeMorganLaw::Or),
    }
}

/// Exhaustively analyzes all designation-based laws in this module.
#[must_use]
pub fn analyze_semantic_laws(logic: &FiniteLogic) -> SemanticLawAnalysis {
    SemanticLawAnalysis {
        excluded_middle: analyze_excluded_middle(logic),
        non_contradiction: analyze_non_contradiction(logic),
        double_negation: DoubleNegationAnalysis {
            introduction: analyze_double_negation(logic, DoubleNegationDirection::Introduction),
            elimination: analyze_double_negation(logic, DoubleNegationDirection::Elimination),
        },
        modus_ponens: analyze_modus_ponens(logic),
        contraposition: analyze_contraposition(logic),
        explosion: analyze_explosion(logic),
    }
}

fn analyze_commutativity(
    logic: &FiniteLogic,
    operator: BinaryOperator,
) -> PropertyResult<CommutativityWitness> {
    for a_index in 0..logic.value_count() {
        let a = value_id(a_index);
        for b_index in 0..logic.value_count() {
            let b = value_id(b_index);
            let a_op_b = apply_binary(logic, operator, a, b);
            let b_op_a = apply_binary(logic, operator, b, a);
            if a_op_b != b_op_a {
                return PropertyResult::Fails(CommutativityWitness {
                    a,
                    b,
                    a_op_b,
                    b_op_a,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_associativity(
    logic: &FiniteLogic,
    operator: BinaryOperator,
) -> PropertyResult<AssociativityWitness> {
    for a_index in 0..logic.value_count() {
        let a = value_id(a_index);
        for b_index in 0..logic.value_count() {
            let b = value_id(b_index);
            for c_index in 0..logic.value_count() {
                let c = value_id(c_index);
                let a_op_b = apply_binary(logic, operator, a, b);
                let left_result = apply_binary(logic, operator, a_op_b, c);
                let b_op_c = apply_binary(logic, operator, b, c);
                let right_result = apply_binary(logic, operator, a, b_op_c);
                if left_result != right_result {
                    return PropertyResult::Fails(AssociativityWitness {
                        a,
                        b,
                        c,
                        a_op_b,
                        left_result,
                        b_op_c,
                        right_result,
                    });
                }
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_idempotence(
    logic: &FiniteLogic,
    operator: BinaryOperator,
) -> PropertyResult<IdempotenceWitness> {
    for index in 0..logic.value_count() {
        let value = value_id(index);
        let result = apply_binary(logic, operator, value, value);
        if result != value {
            return PropertyResult::Fails(IdempotenceWitness { value, result });
        }
    }
    PropertyResult::Holds
}

#[derive(Clone, Copy)]
enum ElementKind {
    Identity,
    Absorber,
}

fn analyze_elements(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    kind: ElementKind,
) -> ElementAnalysis {
    ElementAnalysis {
        left: analyze_element_property(logic, operator, kind, ElementMode::Left),
        right: analyze_element_property(logic, operator, kind, ElementMode::Right),
        two_sided: analyze_element_property(logic, operator, kind, ElementMode::TwoSided),
    }
}

#[derive(Clone, Copy)]
enum ElementMode {
    Left,
    Right,
    TwoSided,
}

fn analyze_element_property(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    kind: ElementKind,
    mode: ElementMode,
) -> ElementPropertyAnalysis {
    let mut elements = Vec::new();
    let mut rejections = Vec::new();
    for candidate_index in 0..logic.value_count() {
        let candidate = value_id(candidate_index);
        let rejection = match mode {
            ElementMode::Left => {
                first_element_rejection(logic, operator, kind, candidate, ElementSide::Left)
            }
            ElementMode::Right => {
                first_element_rejection(logic, operator, kind, candidate, ElementSide::Right)
            }
            ElementMode::TwoSided => {
                first_element_rejection(logic, operator, kind, candidate, ElementSide::Left)
                    .or_else(|| {
                        first_element_rejection(
                            logic,
                            operator,
                            kind,
                            candidate,
                            ElementSide::Right,
                        )
                    })
            }
        };

        if let Some(rejection) = rejection {
            rejections.push(rejection);
        } else {
            elements.push(candidate);
        }
    }
    ElementPropertyAnalysis {
        elements,
        rejections,
    }
}

fn first_element_rejection(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    kind: ElementKind,
    candidate: TruthValueId,
    side: ElementSide,
) -> Option<ElementRejection> {
    for argument_index in 0..logic.value_count() {
        let argument = value_id(argument_index);
        let result = match side {
            ElementSide::Left => apply_binary(logic, operator, candidate, argument),
            ElementSide::Right => apply_binary(logic, operator, argument, candidate),
        };
        let expected = match kind {
            ElementKind::Identity => argument,
            ElementKind::Absorber => candidate,
        };
        if result != expected {
            return Some(ElementRejection {
                candidate,
                side,
                argument,
                result,
                expected,
            });
        }
    }
    None
}

fn analyze_distributivity(
    logic: &FiniteLogic,
    outer: BinaryOperator,
    inner: BinaryOperator,
    orientation: DistributivityOrientation,
) -> PropertyResult<DistributivityWitness> {
    for a_index in 0..logic.value_count() {
        let a = value_id(a_index);
        for b_index in 0..logic.value_count() {
            let b = value_id(b_index);
            for c_index in 0..logic.value_count() {
                let c = value_id(c_index);
                let (inner_result, left_result, first_branch, second_branch, right_result) =
                    match orientation {
                        DistributivityOrientation::Left => {
                            let inner_result = apply_binary(logic, inner, b, c);
                            let left_result = apply_binary(logic, outer, a, inner_result);
                            let first_branch = apply_binary(logic, outer, a, b);
                            let second_branch = apply_binary(logic, outer, a, c);
                            let right_result =
                                apply_binary(logic, inner, first_branch, second_branch);
                            (
                                inner_result,
                                left_result,
                                first_branch,
                                second_branch,
                                right_result,
                            )
                        }
                        DistributivityOrientation::Right => {
                            let inner_result = apply_binary(logic, inner, a, b);
                            let left_result = apply_binary(logic, outer, inner_result, c);
                            let first_branch = apply_binary(logic, outer, a, c);
                            let second_branch = apply_binary(logic, outer, b, c);
                            let right_result =
                                apply_binary(logic, inner, first_branch, second_branch);
                            (
                                inner_result,
                                left_result,
                                first_branch,
                                second_branch,
                                right_result,
                            )
                        }
                    };
                if left_result != right_result {
                    return PropertyResult::Fails(DistributivityWitness {
                        outer,
                        inner,
                        orientation,
                        a,
                        b,
                        c,
                        inner_result,
                        left_result,
                        first_branch,
                        second_branch,
                        right_result,
                    });
                }
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_absorption(
    logic: &FiniteLogic,
    outer: BinaryOperator,
    inner: BinaryOperator,
) -> PropertyResult<AbsorptionWitness> {
    for a_index in 0..logic.value_count() {
        let a = value_id(a_index);
        for b_index in 0..logic.value_count() {
            let b = value_id(b_index);
            let inner_result = apply_binary(logic, inner, a, b);
            let result = apply_binary(logic, outer, a, inner_result);
            if result != a {
                return PropertyResult::Fails(AbsorptionWitness {
                    outer,
                    inner,
                    a,
                    b,
                    inner_result,
                    result,
                    expected: a,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_de_morgan(logic: &FiniteLogic, law: DeMorganLaw) -> PropertyResult<DeMorganWitness> {
    let (combined_operator, right_operator) = match law {
        DeMorganLaw::And => (BinaryOperator::And, BinaryOperator::Or),
        DeMorganLaw::Or => (BinaryOperator::Or, BinaryOperator::And),
    };
    for a_index in 0..logic.value_count() {
        let a = value_id(a_index);
        for b_index in 0..logic.value_count() {
            let b = value_id(b_index);
            let combined = apply_binary(logic, combined_operator, a, b);
            let left_result = apply_not(logic, combined);
            let not_a = apply_not(logic, a);
            let not_b = apply_not(logic, b);
            let right_result = apply_binary(logic, right_operator, not_a, not_b);
            if left_result != right_result {
                return PropertyResult::Fails(DeMorganWitness {
                    law,
                    a,
                    b,
                    combined,
                    left_result,
                    not_a,
                    not_b,
                    right_result,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_excluded_middle(logic: &FiniteLogic) -> PropertyResult<ExcludedMiddleWitness> {
    for index in 0..logic.value_count() {
        let value = value_id(index);
        let negated = apply_not(logic, value);
        let result = apply_binary(logic, BinaryOperator::Or, value, negated);
        if !logic.is_designated(result) {
            return PropertyResult::Fails(ExcludedMiddleWitness {
                value,
                negated,
                result,
            });
        }
    }
    PropertyResult::Holds
}

fn analyze_non_contradiction(logic: &FiniteLogic) -> PropertyResult<NonContradictionWitness> {
    for index in 0..logic.value_count() {
        let value = value_id(index);
        let negated = apply_not(logic, value);
        let contradiction = apply_binary(logic, BinaryOperator::And, value, negated);
        let result = apply_not(logic, contradiction);
        if !logic.is_designated(result) {
            return PropertyResult::Fails(NonContradictionWitness {
                value,
                negated,
                contradiction,
                result,
            });
        }
    }
    PropertyResult::Holds
}

fn analyze_double_negation(
    logic: &FiniteLogic,
    direction: DoubleNegationDirection,
) -> PropertyResult<DoubleNegationWitness> {
    for index in 0..logic.value_count() {
        let value = value_id(index);
        let negated = apply_not(logic, value);
        let double_negated = apply_not(logic, negated);
        let implication = match direction {
            DoubleNegationDirection::Introduction => {
                apply_binary(logic, BinaryOperator::Implies, value, double_negated)
            }
            DoubleNegationDirection::Elimination => {
                apply_binary(logic, BinaryOperator::Implies, double_negated, value)
            }
        };
        if !logic.is_designated(implication) {
            return PropertyResult::Fails(DoubleNegationWitness {
                direction,
                value,
                negated,
                double_negated,
                implication,
            });
        }
    }
    PropertyResult::Holds
}

fn analyze_modus_ponens(logic: &FiniteLogic) -> PropertyResult<ModusPonensWitness> {
    for antecedent_index in 0..logic.value_count() {
        let antecedent = value_id(antecedent_index);
        for consequent_index in 0..logic.value_count() {
            let consequent = value_id(consequent_index);
            let implication = apply_binary(logic, BinaryOperator::Implies, antecedent, consequent);
            if logic.is_designated(antecedent)
                && logic.is_designated(implication)
                && !logic.is_designated(consequent)
            {
                return PropertyResult::Fails(ModusPonensWitness {
                    antecedent,
                    consequent,
                    implication,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_contraposition(logic: &FiniteLogic) -> PropertyResult<ContrapositionWitness> {
    for antecedent_index in 0..logic.value_count() {
        let antecedent = value_id(antecedent_index);
        for consequent_index in 0..logic.value_count() {
            let consequent = value_id(consequent_index);
            let implication = apply_binary(logic, BinaryOperator::Implies, antecedent, consequent);
            let not_consequent = apply_not(logic, consequent);
            let not_antecedent = apply_not(logic, antecedent);
            let contrapositive = apply_binary(
                logic,
                BinaryOperator::Implies,
                not_consequent,
                not_antecedent,
            );
            if logic.is_designated(implication) && !logic.is_designated(contrapositive) {
                return PropertyResult::Fails(ContrapositionWitness {
                    antecedent,
                    consequent,
                    implication,
                    not_consequent,
                    not_antecedent,
                    contrapositive,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn analyze_explosion(logic: &FiniteLogic) -> PropertyResult<ExplosionWitness> {
    for contradiction_index in 0..logic.value_count() {
        let contradiction_value = value_id(contradiction_index);
        let negated_contradiction_value = apply_not(logic, contradiction_value);
        for conclusion_index in 0..logic.value_count() {
            let conclusion = value_id(conclusion_index);
            if logic.is_designated(contradiction_value)
                && logic.is_designated(negated_contradiction_value)
                && !logic.is_designated(conclusion)
            {
                return PropertyResult::Fails(ExplosionWitness {
                    contradiction_value,
                    negated_contradiction_value,
                    conclusion,
                });
            }
        }
    }
    PropertyResult::Holds
}

fn apply_not(logic: &FiniteLogic, value: TruthValueId) -> TruthValueId {
    logic
        .not_table()
        .get(value)
        .expect("validated finite logic must define NOT for every truth value")
}

fn apply_binary(
    logic: &FiniteLogic,
    operator: BinaryOperator,
    left: TruthValueId,
    right: TruthValueId,
) -> TruthValueId {
    operator
        .table(logic)
        .get(left, right)
        .expect("validated finite logic must define every binary matrix cell")
}

fn value_id(index: usize) -> TruthValueId {
    TruthValueId(
        u8::try_from(index).expect("validated finite logic truth-value index must fit in u8"),
    )
}
