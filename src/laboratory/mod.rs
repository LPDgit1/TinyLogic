//! Advanced, presentation-neutral analysis for the TinyLogic Laboratory.
//!
//! Ordinary evaluation and enumeration remain in [`crate::query`]. This layer
//! builds structural inspection, finite-algebra analysis, system-level
//! cross-logic comparison, and deliberately bounded formula search on top of
//! the same semantics-neutral compiler and validated runtime logics.

pub mod algebra;
pub mod compare;
pub mod derived;
pub mod diff;
pub mod formula;
pub mod isomorphism;
pub mod resource;
pub mod separator;
pub mod synthesis;

pub use algebra::{
    analyze_binary_operator, analyze_logic, analyze_negation, analyze_relationships,
    analyze_semantic_laws, AbsorptionAnalysis, AbsorptionWitness, AlgebraAnalysis,
    AssociativityWitness, BinaryOperationAnalysis, BinaryOperator, CommutativityWitness,
    ContrapositionWitness, DeMorganLaw, DeMorganWitness, DistributivityAnalysis,
    DistributivityOrientation, DistributivityWitness, DoubleNegationAnalysis,
    DoubleNegationDirection, DoubleNegationWitness, ElementAnalysis, ElementPropertyAnalysis,
    ElementRejection, ElementSide, ExcludedMiddleWitness, ExplosionWitness, IdempotenceWitness,
    InvolutionWitness, ModusPonensWitness, NegationAnalysis, NonContradictionWitness,
    PropertyResult, RelationshipAnalysis, SemanticLawAnalysis,
};
pub use compare::{
    compare_formula_across_logics, LogicFormulaAnalysis, LogicFormulaComparison,
    LogicFormulaStatistics, ValueFrequency,
};
pub use derived::DerivedBinaryOperator;
pub use diff::{
    diff_logics, AlignedLogicDiff, ConstantDiff, LogicDiff, LogicDiffError, LogicIdentity,
    LogicValueMapping, OperatorCellDiff, OperatorDiff, ValueAlignmentDiff, ValueMappingSource,
};
pub use formula::{
    ast_graph, dag_graph, formula_info, prepare_formula, render_canonical, render_formula,
    AstGraph, AstNode, DagGraph, DagNode, FormulaInfo, FormulaNodeKind, FormulaPreparationError,
    FormulaRenderError, OperatorCounts, PreparedFormula,
};
pub use isomorphism::{
    canonical_fingerprint, find_isomorphism, verify_isomorphism, CanonicalLogicFingerprint,
    IsomorphismCertificate, IsomorphismDomainTooLarge, MAX_EXACT_ISOMORPHISM_VALUES,
};
pub use resource::{WorkAccount, WorkBudgetExhaustion, WorkResource};
pub use separator::{
    find_validity_separator, SeparatorFound, SeparatorLogicStatus, SeparatorSearchError,
    SeparatorSearchOptions, SeparatorSearchResult, DEFAULT_SEPARATOR_SEMANTIC_ROWS,
    MAX_SEPARATOR_CANDIDATES, MAX_SEPARATOR_FORMULA_SIZE, MAX_SEPARATOR_SEMANTIC_ROWS,
    MAX_SEPARATOR_VARIABLES,
};
pub use synthesis::{
    estimate_synthesis, BinaryCellConstraint, BinaryConstraints, CrossOperationConstraints,
    DesignationConstraints, FormulaBehavior, FormulaBehaviorConstraint, OperatorSearchMode,
    PartialCell, PartialFiniteLogic, SynthesisCandidate, SynthesisConstraints, SynthesisError,
    SynthesisEstimate, SynthesisLimits, SynthesisProblem, SynthesisProgress, SynthesisSession,
    SynthesisStatus, SynthesisStep, UnaryCellConstraint, UnaryConstraints,
    MAX_SYNTHESIS_NAIVE_POSSIBILITIES, MAX_SYNTHESIS_SEARCH_NODES, MAX_SYNTHESIS_SEMANTIC_ROWS,
    MAX_SYNTHESIS_STORED_CANDIDATES, MAX_SYNTHESIS_UNKNOWN_CELLS, MAX_SYNTHESIS_VALUES,
};
