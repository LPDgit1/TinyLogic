//! Deterministic correctness and resource tests for the Phase 6 fuzzy backend.

use tinylogic::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};
use tinylogic::compiler::compile;
use tinylogic::evaluator::fuzzy::{self as fuzzy_evaluator, FuzzyEvaluationError};
use tinylogic::evaluator::fuzzy_reference;
use tinylogic::fuzzy::{
    evaluate_batch, evaluate_batch_with_scratch, fuzzy_families, fuzzy_family, FuzzyBatchError,
    FuzzyFamily, FuzzySampleError, FuzzySampleGrid, FuzzyValueErrorKind,
    DEFAULT_FUZZY_1D_RESOLUTION, DEFAULT_FUZZY_2D_RESOLUTION, FUZZY_FAMILY_IDS,
    MAX_FUZZY_BATCH_ASSIGNMENTS, MAX_FUZZY_GRID_POINTS, MAX_FUZZY_GRID_RESOLUTION,
};
use tinylogic::ir::CompiledFormula;
use tinylogic::logic::{k3, l3, BinaryTable, FiniteLogic, TruthValueId, UnaryTable};
use tinylogic::parser::parse;
use tinylogic::symbols::{SymbolId, SymbolTable};

const GRID: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn parsed(source: &str) -> (Expr, CompiledFormula, usize) {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let variable_count = symbols.len();
    let program = compile(&expression, variable_count).expect("test formula should compile");
    (expression, program, variable_count)
}

fn program(source: &str) -> CompiledFormula {
    parsed(source).1
}

fn grid_assignment(mut row: usize, variable_count: usize) -> Vec<f64> {
    let mut assignment = vec![0.0; variable_count];
    for value in assignment.iter_mut().rev() {
        *value = GRID[row % GRID.len()];
        row /= GRID.len();
    }
    assignment
}

fn assert_close(actual: f64, expected: f64, context: impl std::fmt::Display) {
    assert!(
        (actual - expected).abs() <= 1e-12,
        "{context}: expected {expected:.17}, got {actual:.17}"
    );
}

fn finite_unary(table: &UnaryTable, input: u8) -> f64 {
    let result = table
        .get(TruthValueId(input))
        .expect("three-valued input is in range");
    f64::from(result.0) / 2.0
}

fn finite_binary(logic: &FiniteLogic, table: &BinaryTable, left: u8, right: u8) -> f64 {
    debug_assert_eq!(table.value_count(), logic.value_count());
    let result = table
        .get(TruthValueId(left), TruthValueId(right))
        .expect("three-valued inputs are in range");
    f64::from(result.0) / 2.0
}

#[test]
fn fuzzy_registry_and_equations_are_exact_and_stable() {
    assert_eq!(fuzzy_families().map(FuzzyFamily::id), FUZZY_FAMILY_IDS);
    assert_eq!(
        fuzzy_family("zadeh-kd"),
        Some(FuzzyFamily::ZadehKleeneDienes)
    );
    assert_eq!(fuzzy_family("godel"), Some(FuzzyFamily::Godel));
    assert_eq!(fuzzy_family("Godel"), None);
    assert_eq!(fuzzy_family("fuzzy"), None);

    for family in fuzzy_families() {
        let definition = family.definition();
        assert_eq!(definition.id, family.id());
        assert_eq!(definition.name, family.name());
        assert_eq!(definition.iff, "AND(IMPLIES(a,b), IMPLIES(b,a))");
    }
    let expected_equations = [
        (
            FuzzyFamily::ZadehKleeneDienes,
            "1 - a",
            "min(a,b)",
            "max(a,b)",
            "max(1-a,b)",
        ),
        (
            FuzzyFamily::LukasiewiczWeak,
            "1 - a",
            "min(a,b)",
            "max(a,b)",
            "min(1,1-a+b)",
        ),
        (
            FuzzyFamily::LukasiewiczStrong,
            "1 - a",
            "max(0,a+b-1)",
            "min(1,a+b)",
            "min(1,1-a+b)",
        ),
        (
            FuzzyFamily::Godel,
            "if a == 0 then 1 else 0",
            "min(a,b)",
            "max(a,b)",
            "if a <= b then 1 else b",
        ),
    ];
    for (family, not, and, or, implies) in expected_equations {
        let definition = family.definition();
        assert_eq!(definition.not, not, "{} NOT metadata", family.id());
        assert_eq!(definition.and, and, "{} AND metadata", family.id());
        assert_eq!(definition.or, or, "{} OR metadata", family.id());
        assert_eq!(
            definition.implies,
            implies,
            "{} IMPLIES metadata",
            family.id()
        );
    }
}

#[test]
fn family_discriminator_values_match_every_documented_equation() {
    let a = 0.25;
    let b = 0.5;
    let expected = [
        (FuzzyFamily::ZadehKleeneDienes, 0.75, 0.25, 0.5, 0.75, 0.5),
        (FuzzyFamily::LukasiewiczWeak, 0.75, 0.25, 0.5, 1.0, 0.75),
        (FuzzyFamily::LukasiewiczStrong, 0.75, 0.0, 0.75, 1.0, 0.75),
        (FuzzyFamily::Godel, 0.0, 0.25, 0.5, 1.0, 0.25),
    ];

    for (family, not, and, or, implies, iff) in expected {
        assert_eq!(family.not(a), Ok(not), "{} NOT", family.id());
        assert_eq!(family.and(a, b), Ok(and), "{} AND", family.id());
        assert_eq!(family.or(a, b), Ok(or), "{} OR", family.id());
        assert_eq!(family.implies(a, b), Ok(implies), "{} IMPLIES", family.id());
        assert_eq!(family.iff(a, b), Ok(iff), "{} IFF", family.id());
    }

    assert_eq!(FuzzyFamily::Godel.not(0.0), Ok(1.0));
    assert_eq!(FuzzyFamily::Godel.not(0.25), Ok(0.0));
    assert_eq!(FuzzyFamily::Godel.implies(0.5, 0.5), Ok(1.0));
    assert_eq!(FuzzyFamily::Godel.implies(0.5, 0.25), Ok(0.25));
    assert_eq!(FuzzyFamily::LukasiewiczStrong.and(0.75, 0.75), Ok(0.5));
    assert_eq!(FuzzyFamily::LukasiewiczStrong.or(0.75, 0.5), Ok(1.0));
}

#[test]
fn iff_is_explicitly_built_from_each_familys_implications() {
    for family in fuzzy_families() {
        for &left in &GRID {
            for &right in &GRID {
                let forward = family.implies(left, right).expect("grid value");
                let backward = family.implies(right, left).expect("grid value");
                let expected = family.and(forward, backward).expect("derived values");
                assert_eq!(family.iff(left, right), Ok(expected));
                assert_eq!(family.iff(left, right), family.iff(right, left));
            }
        }
    }
}

#[test]
fn invalid_external_degrees_are_rejected_without_clamping() {
    for (value, kind) in [
        (f64::NAN, FuzzyValueErrorKind::NotFinite),
        (f64::INFINITY, FuzzyValueErrorKind::NotFinite),
        (f64::NEG_INFINITY, FuzzyValueErrorKind::NotFinite),
        (-0.001, FuzzyValueErrorKind::OutsideUnitInterval),
        (1.001, FuzzyValueErrorKind::OutsideUnitInterval),
    ] {
        let error = FuzzyFamily::LukasiewiczWeak
            .not(value)
            .expect_err("invalid value must not be clamped");
        assert_eq!(error.index, 0);
        assert_eq!(error.kind, kind);
        if value.is_nan() {
            assert!(error.value.is_nan());
        } else {
            assert_eq!(error.value, value);
        }
    }

    let program = program("p");
    for value in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
        let error = fuzzy_evaluator::evaluate(&program, FuzzyFamily::ZadehKleeneDienes, &[value])
            .expect_err("invalid assignment must fail");
        assert!(matches!(
            error,
            FuzzyEvaluationError::AssignmentValue(value_error)
                if value_error.index == 0
        ));
    }

    let right_error = FuzzyFamily::LukasiewiczWeak
        .and(0.5, f64::NAN)
        .expect_err("an invalid right operand must identify operand slot one");
    assert_eq!(right_error.index, 1);
    assert!(right_error.value.is_nan());
}

#[test]
fn compiled_and_recursive_fuzzy_evaluators_cross_validate_deterministically() {
    let formulas = [
        "false",
        "true",
        "!p",
        "p & q",
        "p | q",
        "p -> q",
        "p <-> q",
        "((p -> q) & (!q | r)) <-> ((p -> q) & (!q | r))",
        "(!(p & q) | r) -> ((p <-> r) & (q | true))",
    ];

    for family in fuzzy_families() {
        for source in formulas {
            let (expression, program, variable_count) = parsed(source);
            let row_count = GRID
                .len()
                .pow(u32::try_from(variable_count).expect("test formulas use a few variables"));
            for row in 0..row_count {
                let assignment = grid_assignment(row, variable_count);
                let recursive = fuzzy_reference::evaluate_with_variable_count(
                    &expression,
                    variable_count,
                    family,
                    &assignment,
                )
                .expect("oracle assignment is valid");
                let compiled = fuzzy_evaluator::evaluate(&program, family, &assignment)
                    .expect("compiled assignment is valid");
                assert_close(
                    compiled,
                    recursive,
                    format_args!(
                        "family={} formula={source:?} assignment={assignment:?}",
                        family.id()
                    ),
                );
            }
        }
    }
}

#[test]
fn every_family_reproduces_classical_primitive_endpoints() {
    for family in fuzzy_families() {
        assert_eq!(family.not(0.0), Ok(1.0));
        assert_eq!(family.not(1.0), Ok(0.0));
        for left in [0.0, 1.0] {
            for right in [0.0, 1.0] {
                let left_bool = left == 1.0;
                let right_bool = right == 1.0;
                assert_eq!(
                    family.and(left, right),
                    Ok((left_bool && right_bool) as u8 as f64)
                );
                assert_eq!(
                    family.or(left, right),
                    Ok((left_bool || right_bool) as u8 as f64)
                );
                assert_eq!(
                    family.implies(left, right),
                    Ok((!left_bool || right_bool) as u8 as f64)
                );
                assert_eq!(
                    family.iff(left, right),
                    Ok((left_bool == right_bool) as u8 as f64)
                );
            }
        }
    }

    for constant in [TruthConstant::False, TruthConstant::True] {
        let expression = Expr::Const(constant);
        let program = compile(&expression, 0).expect("constant compiles");
        for family in fuzzy_families() {
            assert_eq!(
                fuzzy_evaluator::evaluate(&program, family, &[]),
                Ok(family.constant(constant))
            );
        }
    }
}

#[test]
fn lukasiewicz_weak_matches_every_finite_l3_primitive_cell() {
    let logic = l3();
    let family = FuzzyFamily::LukasiewiczWeak;
    for input in 0..3 {
        let fuzzy = f64::from(input) / 2.0;
        assert_eq!(
            family.not(fuzzy),
            Ok(finite_unary(logic.not_table(), input))
        );
    }
    for left in 0..3 {
        for right in 0..3 {
            let a = f64::from(left) / 2.0;
            let b = f64::from(right) / 2.0;
            assert_eq!(
                family.and(a, b),
                Ok(finite_binary(logic, logic.and_table(), left, right))
            );
            assert_eq!(
                family.or(a, b),
                Ok(finite_binary(logic, logic.or_table(), left, right))
            );
            assert_eq!(
                family.implies(a, b),
                Ok(finite_binary(logic, logic.implies_table(), left, right))
            );
            assert_eq!(
                family.iff(a, b),
                Ok(finite_binary(logic, logic.iff_table(), left, right))
            );
        }
    }
}

#[test]
fn zadeh_kd_matches_every_finite_strong_kleene_grid_cell() {
    let logic = k3();
    let family = FuzzyFamily::ZadehKleeneDienes;
    for input in 0..3 {
        let fuzzy = f64::from(input) / 2.0;
        assert_eq!(
            family.not(fuzzy),
            Ok(finite_unary(logic.not_table(), input))
        );
    }
    for left in 0..3 {
        for right in 0..3 {
            let a = f64::from(left) / 2.0;
            let b = f64::from(right) / 2.0;
            assert_eq!(
                family.and(a, b),
                Ok(finite_binary(logic, logic.and_table(), left, right))
            );
            assert_eq!(
                family.or(a, b),
                Ok(finite_binary(logic, logic.or_table(), left, right))
            );
            assert_eq!(
                family.implies(a, b),
                Ok(finite_binary(logic, logic.implies_table(), left, right))
            );
            assert_eq!(
                family.iff(a, b),
                Ok(finite_binary(logic, logic.iff_table(), left, right))
            );
        }
    }
}

#[test]
fn compiled_evaluator_checks_lengths_and_reuses_scratch() {
    let program = program("(p -> q) & !p");
    let family = FuzzyFamily::LukasiewiczStrong;
    let mut scratch = vec![0.0; program.register_count()];
    let first =
        fuzzy_evaluator::evaluate_with_scratch(&program, family, &[0.25, 0.75], &mut scratch)
            .expect("first assignment");
    let second =
        fuzzy_evaluator::evaluate_with_scratch(&program, family, &[0.75, 0.25], &mut scratch)
            .expect("second assignment");
    assert_ne!(first, second);

    assert_eq!(
        fuzzy_evaluator::evaluate(&program, family, &[0.5]),
        Err(FuzzyEvaluationError::AssignmentLength {
            expected: 2,
            actual: 1,
        })
    );
    assert_eq!(
        fuzzy_evaluator::evaluate_with_scratch(&program, family, &[0.5, 0.5], &mut []),
        Err(FuzzyEvaluationError::ScratchLength {
            required: program.register_count(),
            actual: 0,
        })
    );
}

#[test]
fn recursive_oracle_checks_ast_shape_before_recursing() {
    let invalid = Expr::And(
        Box::new(Expr::Const(TruthConstant::True)),
        Box::new(Expr::Var(SymbolId(1))),
    );
    assert_eq!(
        fuzzy_reference::evaluate_with_variable_count(&invalid, 1, FuzzyFamily::Godel, &[0.5],),
        Err(FuzzyEvaluationError::VariableOutOfRange {
            variable: SymbolId(1),
            variable_count: 1,
        })
    );

    let mut too_deep = Expr::Const(TruthConstant::True);
    for _ in 0..MAX_EXPRESSION_DEPTH {
        too_deep = Expr::Not(Box::new(too_deep));
    }
    assert_eq!(
        fuzzy_reference::evaluate(&too_deep, FuzzyFamily::Godel, &[]),
        Err(FuzzyEvaluationError::ExpressionTooDeep {
            maximum_depth: MAX_EXPRESSION_DEPTH,
        })
    );
}

#[test]
fn fuzzy_trace_matches_compiled_evaluation_and_has_no_matrix_coordinate() {
    let program = program("((!p | q) & (p -> q)) <-> true");
    let assignment = [0.3, 0.8];
    for family in fuzzy_families() {
        let trace = fuzzy_evaluator::evaluate_with_trace(&program, family, &assignment)
            .expect("trace assignment is valid");
        assert_eq!(trace.steps.len(), program.instructions().len());
        assert!(trace
            .steps
            .iter()
            .all(|step| step.matrix_coordinate.is_none()));
        assert_eq!(
            trace.result,
            fuzzy_evaluator::evaluate(&program, family, &assignment)
                .expect("ordinary assignment is valid")
        );
    }
}

#[test]
fn contiguous_batch_matches_scalar_and_reuses_one_scratch_file() {
    let program = program("p -> q");
    let family = FuzzyFamily::LukasiewiczWeak;
    let assignments = [0.0, 0.25, 0.25, 0.5, 0.75, 0.25, 1.0, 1.0];
    let mut output = [0.0; 4];
    evaluate_batch(&program, family, &assignments, &mut output).expect("batch is valid");
    for (row, result) in assignments.chunks_exact(2).zip(output) {
        assert_eq!(
            result,
            fuzzy_evaluator::evaluate(&program, family, row).expect("scalar row")
        );
    }

    let mut scratch = vec![0.0; program.register_count()];
    let mut reused_output = [0.0; 4];
    evaluate_batch_with_scratch(
        &program,
        family,
        &assignments,
        &mut reused_output,
        &mut scratch,
    )
    .expect("caller scratch is valid");
    assert_eq!(reused_output, output);
}

#[test]
fn batch_shape_values_and_explicit_bounds_are_checked_before_output_changes() {
    let two_variables = program("p & q");
    let mut output = [9.0; 2];
    assert_eq!(
        evaluate_batch(
            &two_variables,
            FuzzyFamily::ZadehKleeneDienes,
            &[0.0, 0.5, 1.0],
            &mut output,
        ),
        Err(FuzzyBatchError::AssignmentDataLength {
            actual: 3,
            variable_count: 2,
        })
    );
    assert_eq!(output, [9.0; 2]);

    assert_eq!(
        evaluate_batch(
            &two_variables,
            FuzzyFamily::ZadehKleeneDienes,
            &[0.0, 0.5],
            &mut output,
        ),
        Err(FuzzyBatchError::OutputLength {
            expected: 1,
            actual: 2,
        })
    );
    assert_eq!(output, [9.0; 2]);

    let one_variable = program("p");
    let assignments = vec![0.5; MAX_FUZZY_BATCH_ASSIGNMENTS + 1];
    let mut too_many_output = vec![9.0; MAX_FUZZY_BATCH_ASSIGNMENTS + 1];
    assert_eq!(
        evaluate_batch(
            &one_variable,
            FuzzyFamily::ZadehKleeneDienes,
            &assignments,
            &mut too_many_output,
        ),
        Err(FuzzyBatchError::TooManyAssignments {
            actual: MAX_FUZZY_BATCH_ASSIGNMENTS + 1,
            maximum: MAX_FUZZY_BATCH_ASSIGNMENTS,
        })
    );
    assert!(too_many_output.iter().all(|value| *value == 9.0));

    let mut invalid_output = [9.0];
    let error = evaluate_batch(
        &one_variable,
        FuzzyFamily::ZadehKleeneDienes,
        &[f64::NAN],
        &mut invalid_output,
    )
    .expect_err("NaN batch input must fail");
    assert!(matches!(
        error,
        FuzzyBatchError::Evaluation(FuzzyEvaluationError::AssignmentValue(value_error))
            if value_error.value.is_nan()
    ));
    assert_eq!(invalid_output, [9.0]);

    let mut invalid_later_row_output = [9.0; 2];
    let error = evaluate_batch(
        &two_variables,
        FuzzyFamily::Godel,
        &[0.0, 0.25, 0.5, 1.1],
        &mut invalid_later_row_output,
    )
    .expect_err("a later invalid row must report its flattened position");
    assert!(matches!(
        error,
        FuzzyBatchError::Evaluation(FuzzyEvaluationError::AssignmentValue(value_error))
            if value_error.index == 3
    ));
    assert_eq!(invalid_later_row_output, [9.0; 2]);

    let wide_constant = compile(
        &Expr::Const(TruthConstant::True),
        tinylogic::fuzzy::MAX_FUZZY_BATCH_VALUES + 1,
    )
    .expect("constant does not reference the declared slots");
    let too_many_values = vec![0.5; tinylogic::fuzzy::MAX_FUZZY_BATCH_VALUES + 1];
    let mut one_output = [9.0];
    assert_eq!(
        evaluate_batch(
            &wide_constant,
            FuzzyFamily::Godel,
            &too_many_values,
            &mut one_output,
        ),
        Err(FuzzyBatchError::TooManyValues {
            actual: tinylogic::fuzzy::MAX_FUZZY_BATCH_VALUES + 1,
            maximum: tinylogic::fuzzy::MAX_FUZZY_BATCH_VALUES,
        })
    );
    assert_eq!(one_output, [9.0]);

    let mut short_scratch_output = [9.0];
    assert_eq!(
        evaluate_batch_with_scratch(
            &one_variable,
            FuzzyFamily::Godel,
            &[0.5],
            &mut short_scratch_output,
            &mut [],
        ),
        Err(FuzzyBatchError::Evaluation(
            FuzzyEvaluationError::ScratchLength {
                required: one_variable.register_count(),
                actual: 0,
            }
        ))
    );
    assert_eq!(short_scratch_output, [9.0]);
}

#[test]
fn constant_formula_batches_have_an_explicit_output_driven_row_count() {
    let program = program("true");
    let mut output = [0.0; 3];
    evaluate_batch(&program, FuzzyFamily::Godel, &[], &mut output)
        .expect("three empty assignments are represented by three output slots");
    assert_eq!(output, [1.0; 3]);
}

#[test]
fn sample_grid_validates_axes_values_and_resolution() {
    assert_eq!(
        FuzzySampleGrid::new(SymbolId(0), None, vec![], 3),
        Err(FuzzySampleError::NoVariables)
    );
    assert_eq!(
        FuzzySampleGrid::new(SymbolId(1), None, vec![0.5], 3),
        Err(FuzzySampleError::VariableOutOfRange {
            variable: SymbolId(1),
            variable_count: 1,
        })
    );
    assert_eq!(
        FuzzySampleGrid::new(SymbolId(0), Some(SymbolId(0)), vec![0.5], 3),
        Err(FuzzySampleError::DuplicateAxes {
            variable: SymbolId(0),
        })
    );
    for resolution in [1, MAX_FUZZY_GRID_RESOLUTION + 1] {
        assert_eq!(
            FuzzySampleGrid::new(SymbolId(0), None, vec![0.5], resolution),
            Err(FuzzySampleError::ResolutionOutOfRange {
                actual: resolution,
                minimum: 2,
                maximum: MAX_FUZZY_GRID_RESOLUTION,
            })
        );
    }
    assert!(matches!(
        FuzzySampleGrid::new(SymbolId(0), None, vec![f64::NAN], 3),
        Err(FuzzySampleError::FixedValue(error)) if error.value.is_nan()
    ));

    let one = FuzzySampleGrid::one_dimensional(SymbolId(0), vec![0.5]).expect("default 1D");
    assert_eq!(one.resolution(), DEFAULT_FUZZY_1D_RESOLUTION);
    assert_eq!(one.point_count(), DEFAULT_FUZZY_1D_RESOLUTION);
    let two = FuzzySampleGrid::two_dimensional(SymbolId(0), SymbolId(1), vec![0.5, 0.5])
        .expect("default 2D");
    assert_eq!(two.resolution(), DEFAULT_FUZZY_2D_RESOLUTION);
    assert_eq!(
        two.point_count(),
        DEFAULT_FUZZY_2D_RESOLUTION * DEFAULT_FUZZY_2D_RESOLUTION
    );
    let maximum = FuzzySampleGrid::new(
        SymbolId(0),
        Some(SymbolId(1)),
        vec![0.5, 0.5],
        MAX_FUZZY_GRID_RESOLUTION,
    )
    .expect("maximum grid is accepted");
    assert_eq!(maximum.point_count(), MAX_FUZZY_GRID_POINTS);
}

#[test]
fn one_and_two_dimensional_sampling_is_endpoint_inclusive_and_row_major() {
    let one = FuzzySampleGrid::new(SymbolId(0), None, vec![0.75], 5).expect("1D grid");
    let values = one
        .sample(&program("p"), FuzzyFamily::Godel)
        .expect("sample evaluates");
    assert_eq!(values, GRID);
    assert_eq!(one.coordinates(0), Ok((0.0, None)));
    assert_eq!(one.coordinates(4), Ok((1.0, None)));

    let two =
        FuzzySampleGrid::new(SymbolId(0), Some(SymbolId(1)), vec![0.0, 0.0], 3).expect("2D grid");
    assert_eq!(two.coordinates(0), Ok((0.0, Some(0.0))));
    assert_eq!(two.coordinates(1), Ok((0.5, Some(0.0))));
    assert_eq!(two.coordinates(3), Ok((0.0, Some(0.5))));
    assert_eq!(two.coordinates(8), Ok((1.0, Some(1.0))));
    assert_eq!(
        two.coordinates(9),
        Err(FuzzySampleError::PointOutOfRange {
            index: 9,
            point_count: 9,
        })
    );

    let values = two
        .sample(&program("p & q"), FuzzyFamily::ZadehKleeneDienes)
        .expect("heatmap sample evaluates");
    assert_eq!(values, [0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.5, 1.0]);
}

#[test]
fn sample_into_checks_all_buffers_and_reuses_them() {
    let compiled = program("p | q");
    let grid = FuzzySampleGrid::new(SymbolId(0), Some(SymbolId(1)), vec![0.25, 0.75], 3)
        .expect("grid is valid");
    let mut assignment = vec![0.0; 2];
    let mut scratch = vec![0.0; compiled.register_count()];
    let mut output = vec![0.0; 9];
    grid.sample_into(
        &compiled,
        FuzzyFamily::LukasiewiczStrong,
        &mut assignment,
        &mut scratch,
        &mut output,
    )
    .expect("buffers fit");
    assert_eq!(output.first(), Some(&0.0));
    assert_eq!(output.last(), Some(&1.0));

    let mut unchanged = [9.0; 9];
    assert_eq!(
        grid.sample_into(
            &compiled,
            FuzzyFamily::LukasiewiczStrong,
            &mut [0.0],
            &mut scratch,
            &mut unchanged,
        ),
        Err(FuzzySampleError::AssignmentBufferLength {
            expected: 2,
            actual: 1,
        })
    );
    assert_eq!(unchanged, [9.0; 9]);

    assert_eq!(
        grid.sample(&program("p"), FuzzyFamily::LukasiewiczWeak),
        Err(FuzzySampleError::ProgramVariableCount {
            expected: 2,
            actual: 1,
        })
    );
}
