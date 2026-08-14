//! Construction, validation, metadata, evaluator-error, and assignment-
//! enumeration tests for arbitrary finite logics.

use tinylogic::ast::TruthConstant;
use tinylogic::compiler::compile;
use tinylogic::evaluator::finite::{self, FiniteEvaluationError};
use tinylogic::logic::finite::{TruthTableCellLocation, TruthTableOperator};
use tinylogic::logic::{
    checked_assignment_count, fill_assignment, AssignmentEnumerationError, FiniteLogic,
    FiniteLogicDefinition, FiniteLogicError, TruthValueId, MAX_TRUTH_VALUES,
};
use tinylogic::parser::parse;
use tinylogic::symbols::SymbolTable;

fn ids(values: &[u8]) -> Vec<TruthValueId> {
    values.iter().copied().map(TruthValueId).collect()
}

fn arbitrary_definition() -> FiniteLogicDefinition {
    FiniteLogicDefinition {
        id: "arbitrary".to_owned(),
        name: "Arbitrary test logic".to_owned(),
        value_names: ["TRUEISH", "MIDDLE", "FALSEISH"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        designated: ids(&[0, 2]),
        false_value: TruthValueId(2),
        true_value: TruthValueId(0),
        not: ids(&[1, 2, 0]),
        and: ids(&[0, 1, 2, 1, 2, 0, 2, 0, 1]),
        or: ids(&[2, 1, 0, 0, 2, 1, 1, 0, 2]),
        implies: ids(&[1, 0, 2, 2, 1, 0, 0, 2, 1]),
        iff: ids(&[2, 0, 1, 1, 2, 0, 0, 1, 2]),
    }
}

fn operator_entries_mut(
    definition: &mut FiniteLogicDefinition,
    operator: TruthTableOperator,
) -> &mut Vec<TruthValueId> {
    match operator {
        TruthTableOperator::Not => &mut definition.not,
        TruthTableOperator::And => &mut definition.and,
        TruthTableOperator::Or => &mut definition.or,
        TruthTableOperator::Implies => &mut definition.implies,
        TruthTableOperator::Iff => &mut definition.iff,
    }
}

fn evaluate(logic: &FiniteLogic, source: &str, assignment: &[TruthValueId]) -> TruthValueId {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");
    finite::evaluate(&program, logic, assignment).expect("test assignment should evaluate")
}

fn logic_error(definition: FiniteLogicDefinition) -> FiniteLogicError {
    FiniteLogic::try_new(definition).expect_err("definition must be rejected")
}

#[test]
fn supports_arbitrary_constant_ids_and_multiple_designated_values() {
    let logic = FiniteLogic::try_new(arbitrary_definition()).expect("valid finite logic");

    assert_eq!(logic.id(), "arbitrary");
    assert_eq!(logic.name(), "Arbitrary test logic");
    assert_eq!(logic.false_value(), TruthValueId(2));
    assert_eq!(logic.true_value(), TruthValueId(0));
    assert_eq!(logic.constant(TruthConstant::False), logic.false_value());
    assert_eq!(logic.constant(TruthConstant::True), logic.true_value());
    assert_eq!(logic.designated_values(), ids(&[0, 2]));
    assert!(logic.is_designated(TruthValueId(0)));
    assert!(!logic.is_designated(TruthValueId(1)));
    assert!(logic.is_designated(TruthValueId(2)));

    assert_eq!(evaluate(&logic, "true", &[]), TruthValueId(0));
    assert_eq!(evaluate(&logic, "false", &[]), TruthValueId(2));
    assert_eq!(evaluate(&logic, "!p", &[TruthValueId(0)]), TruthValueId(1));
    assert_eq!(
        evaluate(&logic, "p & q", &[TruthValueId(2), TruthValueId(0)]),
        TruthValueId(2)
    );
    assert_eq!(
        evaluate(&logic, "p | q", &[TruthValueId(2), TruthValueId(0)]),
        TruthValueId(1)
    );
    assert_eq!(
        evaluate(&logic, "p -> q", &[TruthValueId(2), TruthValueId(0)]),
        TruthValueId(0)
    );
    assert_eq!(
        evaluate(&logic, "p <-> q", &[TruthValueId(2), TruthValueId(0)]),
        TruthValueId(0)
    );
}

#[test]
fn permits_a_structural_logic_with_no_designated_values() {
    let mut definition = arbitrary_definition();
    definition.designated.clear();
    let logic = FiniteLogic::try_new(definition).expect("empty designation is structurally valid");

    assert!(logic.designated_values().is_empty());
    for raw in 0..logic.value_count() {
        assert!(!logic.is_designated(TruthValueId(u8::try_from(raw).expect("small test ID"))));
    }
}

#[test]
fn accepts_all_256_ids_and_rejects_a_257th_value() {
    let mut maximum = arbitrary_definition();
    maximum.value_names = (0..=u8::MAX).map(|value| format!("v{value}")).collect();
    maximum.designated = ids(&[0, u8::MAX]);
    maximum.false_value = TruthValueId(u8::MAX);
    maximum.true_value = TruthValueId(0);
    maximum.not = vec![TruthValueId(0); 256];
    maximum.and = vec![TruthValueId(0); 256 * 256];
    maximum.or = vec![TruthValueId(0); 256 * 256];
    maximum.implies = vec![TruthValueId(0); 256 * 256];
    maximum.iff = vec![TruthValueId(0); 256 * 256];
    let logic = FiniteLogic::try_new(maximum).expect("u8 represents IDs 0 through 255");
    assert_eq!(logic.value_count(), 256);
    assert_eq!(logic.value_name(TruthValueId(u8::MAX)), Some("v255"));

    let mut excessive = arbitrary_definition();
    excessive.value_names = (0..257).map(|value| format!("v{value}")).collect();
    assert_eq!(
        logic_error(excessive),
        FiniteLogicError::TooManyTruthValues {
            count: 257,
            maximum: MAX_TRUTH_VALUES,
        }
    );
}

#[test]
fn rejects_zero_values() {
    let mut definition = arbitrary_definition();
    definition.value_names.clear();
    definition.designated.clear();
    definition.not.clear();
    definition.and.clear();
    definition.or.clear();
    definition.implies.clear();
    definition.iff.clear();
    assert_eq!(logic_error(definition), FiniteLogicError::NoTruthValues);
}

#[test]
fn rejects_empty_stable_id_and_display_name() {
    let mut empty_id = arbitrary_definition();
    empty_id.id = " \t".to_owned();
    assert_eq!(logic_error(empty_id), FiniteLogicError::EmptyId);

    let mut empty_name = arbitrary_definition();
    empty_name.name = "\n".to_owned();
    assert_eq!(logic_error(empty_name), FiniteLogicError::EmptyName);
}

#[test]
fn rejects_empty_and_duplicate_value_names() {
    let mut empty = arbitrary_definition();
    empty.value_names[1].clear();
    assert_eq!(
        logic_error(empty),
        FiniteLogicError::EmptyTruthValueName { index: 1 }
    );

    let mut duplicate = arbitrary_definition();
    duplicate.value_names[2] = duplicate.value_names[0].clone();
    assert_eq!(
        logic_error(duplicate),
        FiniteLogicError::DuplicateTruthValueName {
            name: "TRUEISH".to_owned(),
        }
    );
}

#[test]
fn rejects_invalid_and_duplicate_designated_ids() {
    let mut invalid = arbitrary_definition();
    invalid.designated.push(TruthValueId(3));
    assert_eq!(
        logic_error(invalid),
        FiniteLogicError::DesignatedValueOutOfRange {
            value: TruthValueId(3),
            value_count: 3,
        }
    );

    let mut duplicate = arbitrary_definition();
    duplicate.designated.push(TruthValueId(0));
    assert_eq!(
        logic_error(duplicate),
        FiniteLogicError::DuplicateDesignatedValue {
            value: TruthValueId(0),
        }
    );
}

#[test]
fn rejects_each_out_of_range_constant_id() {
    let mut invalid_false = arbitrary_definition();
    invalid_false.false_value = TruthValueId(3);
    assert_eq!(
        logic_error(invalid_false),
        FiniteLogicError::ConstantOutOfRange {
            constant: TruthConstant::False,
            value: TruthValueId(3),
            value_count: 3,
        }
    );

    let mut invalid_true = arbitrary_definition();
    invalid_true.true_value = TruthValueId(3);
    assert_eq!(
        logic_error(invalid_true),
        FiniteLogicError::ConstantOutOfRange {
            constant: TruthConstant::True,
            value: TruthValueId(3),
            value_count: 3,
        }
    );
}

#[test]
fn rejects_short_and_long_lengths_for_every_operation_table() {
    let mut cases = Vec::new();

    for operator in TruthTableOperator::ALL {
        let expected = if operator.arity() == 1 { 3 } else { 9 };
        let mut short = arbitrary_definition();
        operator_entries_mut(&mut short, operator).pop();
        cases.push((operator, expected, expected - 1, short));

        let mut long = arbitrary_definition();
        operator_entries_mut(&mut long, operator).push(TruthValueId(0));
        cases.push((operator, expected, expected + 1, long));
    }

    for (operator, expected, actual, definition) in cases {
        assert_eq!(
            logic_error(definition),
            FiniteLogicError::TableLength {
                operator,
                expected,
                actual,
            }
        );
    }
}

#[test]
fn operator_metadata_is_stable_and_complete() {
    let expected = [
        (TruthTableOperator::Not, "not", 1),
        (TruthTableOperator::And, "and", 2),
        (TruthTableOperator::Or, "or", 2),
        (TruthTableOperator::Implies, "implies", 2),
        (TruthTableOperator::Iff, "iff", 2),
    ];

    assert_eq!(TruthTableOperator::ALL.len(), expected.len());
    for (actual, (operator, name, arity)) in TruthTableOperator::ALL.into_iter().zip(expected) {
        assert_eq!(actual, operator);
        assert_eq!(operator.as_str(), name);
        assert_eq!(operator.to_string(), name);
        assert_eq!(operator.arity(), arity);
    }
}

#[test]
fn rejects_every_out_of_range_result_with_exact_gui_cell_metadata() {
    let value_count = 3;

    for operator in TruthTableOperator::ALL {
        let cell_count = if operator.arity() == 1 {
            value_count
        } else {
            value_count * value_count
        };

        for flat_index in 0..cell_count {
            let mut definition = arbitrary_definition();
            operator_entries_mut(&mut definition, operator)[flat_index] = TruthValueId(3);

            let location = if operator.arity() == 1 {
                TruthTableCellLocation::Unary {
                    flat_index,
                    row: flat_index,
                }
            } else {
                TruthTableCellLocation::Binary {
                    flat_index,
                    row: flat_index / value_count,
                    column: flat_index % value_count,
                }
            };
            let error = logic_error(definition);
            assert_eq!(
                error,
                FiniteLogicError::TableResultOutOfRange {
                    operator,
                    location,
                    value: TruthValueId(3),
                    value_count,
                }
            );
            assert_eq!(location.flat_index(), flat_index);
            let expected_row = if operator.arity() == 1 {
                flat_index
            } else {
                flat_index / value_count
            };
            assert_eq!(location.row(), expected_row);
            assert_eq!(
                location.column(),
                (operator.arity() == 2).then_some(flat_index % value_count)
            );

            let diagnostic = error.to_string();
            assert!(diagnostic.contains(operator.as_str()));
            assert!(diagnostic.contains(&format!("entry {flat_index}")));
            assert!(diagnostic.contains(&format!("row {}", location.row())));
            if let Some(column) = location.column() {
                assert!(diagnostic.contains(&format!("column {column}")));
            }
        }
    }
}

#[test]
fn metadata_and_dense_table_accessors_are_total_at_the_boundary() {
    let definition = arbitrary_definition();
    let expected_not = definition.not.clone();
    let expected_and = definition.and.clone();
    let expected_or = definition.or.clone();
    let expected_implies = definition.implies.clone();
    let expected_iff = definition.iff.clone();
    let logic = FiniteLogic::try_new(definition).expect("valid finite logic");

    assert_eq!(logic.value_names(), ["TRUEISH", "MIDDLE", "FALSEISH"]);
    assert_eq!(logic.value_by_name("TRUEISH"), Some(TruthValueId(0)));
    assert_eq!(logic.value_by_name("trueish"), None);
    assert!(logic.contains_value(TruthValueId(2)));
    assert!(!logic.contains_value(TruthValueId(3)));
    assert_eq!(logic.value_name(TruthValueId(3)), None);
    assert!(!logic.is_designated(TruthValueId(3)));

    assert_eq!(logic.not_table().entries(), expected_not);
    assert_eq!(logic.and_table().entries(), expected_and);
    assert_eq!(logic.or_table().entries(), expected_or);
    assert_eq!(logic.implies_table().entries(), expected_implies);
    assert_eq!(logic.iff_table().entries(), expected_iff);
    assert_eq!(
        logic.not_table().get(TruthValueId(0)),
        Some(TruthValueId(1))
    );
    assert_eq!(logic.not_table().get(TruthValueId(3)), None);
    assert_eq!(
        logic.and_table().get(TruthValueId(2), TruthValueId(0)),
        Some(TruthValueId(2))
    );
    assert_eq!(
        logic.and_table().get(TruthValueId(3), TruthValueId(0)),
        None
    );
    assert_eq!(
        logic.and_table().get(TruthValueId(0), TruthValueId(3)),
        None
    );
}

#[test]
fn finite_evaluator_rejects_bad_assignment_ids_lengths_and_scratch() {
    let logic = FiniteLogic::try_new(arbitrary_definition()).expect("valid finite logic");
    let mut symbols = SymbolTable::new();
    let expression = parse("p", &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("test formula should compile");

    assert_eq!(
        finite::evaluate(&program, &logic, &[]),
        Err(FiniteEvaluationError::AssignmentLength {
            expected: 1,
            actual: 0,
        })
    );
    assert_eq!(
        finite::evaluate(&program, &logic, &[TruthValueId(3)]),
        Err(FiniteEvaluationError::AssignmentValueOutOfRange {
            index: 0,
            value: TruthValueId(3),
            value_count: 3,
        })
    );
    assert_eq!(
        finite::evaluate_with_scratch(&program, &logic, &[TruthValueId(0)], &mut []),
        Err(FiniteEvaluationError::ScratchLength {
            required: program.register_count(),
            actual: 0,
        })
    );
}

#[test]
fn checked_assignment_count_supports_arbitrary_bases_and_zero_variables() {
    assert_eq!(checked_assignment_count(3, 0).expect("3^0"), 1);
    assert_eq!(checked_assignment_count(3, 2).expect("3^2"), 9);
    assert_eq!(checked_assignment_count(4, 3).expect("4^3"), 64);
    assert_eq!(checked_assignment_count(2, 20).expect("2^20"), 1_048_576);
    assert_eq!(checked_assignment_count(256, 1).expect("256^1"), 256);
}

#[test]
fn fill_assignment_uses_deterministic_big_endian_base_k_order() {
    let expected = [
        [0, 0],
        [0, 1],
        [0, 2],
        [1, 0],
        [1, 1],
        [1, 2],
        [2, 0],
        [2, 1],
        [2, 2],
    ];

    let mut assignment = [TruthValueId(99); 2];
    for (row, raw_expected) in expected.into_iter().enumerate() {
        fill_assignment(row, 3, &mut assignment).expect("row is within 3^2");
        assert_eq!(
            assignment,
            [TruthValueId(raw_expected[0]), TruthValueId(raw_expected[1])]
        );
    }

    let mut base_four = [TruthValueId(0); 3];
    fill_assignment(27, 4, &mut base_four).expect("27 is 123 in base four");
    assert_eq!(base_four, ids(&[1, 2, 3]).as_slice());
    fill_assignment(27, 4, &mut base_four).expect("same row is deterministic");
    assert_eq!(base_four, ids(&[1, 2, 3]).as_slice());

    let mut maximum = [TruthValueId(0); 1];
    fill_assignment(255, 256, &mut maximum).expect("maximum compact ID");
    assert_eq!(maximum, [TruthValueId(255)]);
}

#[test]
fn enumeration_rejects_zero_or_unrepresentable_bases_out_of_range_rows_and_overflow() {
    assert_eq!(
        checked_assignment_count(0, 1),
        Err(AssignmentEnumerationError::NoTruthValues)
    );
    assert_eq!(
        checked_assignment_count(257, 1),
        Err(AssignmentEnumerationError::TooManyTruthValues {
            count: 257,
            maximum: MAX_TRUTH_VALUES,
        })
    );
    assert_eq!(
        checked_assignment_count(256, usize::BITS as usize),
        Err(AssignmentEnumerationError::AssignmentCountOverflow {
            value_count: 256,
            variable_count: usize::BITS as usize,
        })
    );

    let mut assignment = [TruthValueId(0); 2];
    assert_eq!(
        fill_assignment(0, 0, &mut assignment),
        Err(AssignmentEnumerationError::NoTruthValues)
    );
    assert_eq!(
        fill_assignment(0, 257, &mut assignment),
        Err(AssignmentEnumerationError::TooManyTruthValues {
            count: 257,
            maximum: MAX_TRUTH_VALUES,
        })
    );
    assert_eq!(
        fill_assignment(9, 3, &mut assignment),
        Err(AssignmentEnumerationError::RowOutOfRange {
            row: 9,
            assignment_count: 9,
        })
    );

    let mut empty = [];
    fill_assignment(0, 3, &mut empty).expect("the sole empty assignment is row zero");
    assert_eq!(
        fill_assignment(1, 3, &mut empty),
        Err(AssignmentEnumerationError::RowOutOfRange {
            row: 1,
            assignment_count: 1,
        })
    );
}
