//! Architectural regression tests for the semantics-neutral syntax and IR.
//!
//! These tests intentionally inspect compiled structure. A classical truth
//! table alone cannot detect compiler rewrites that would prevent a future
//! backend from assigning its own meaning to a connective.

use tinylogic::ast::{Expr, TruthConstant};
use tinylogic::compiler::compile;
use tinylogic::evaluator::scalar;
use tinylogic::ir::{CompiledFormula, Instruction, Register};
use tinylogic::parser::parse;
use tinylogic::symbols::SymbolTable;

fn parse_and_compile(source: &str) -> (Expr, CompiledFormula) {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).expect("test formula should parse");
    let program = compile(&expression, symbols.len()).expect("parsed test formula should compile");
    (expression, program)
}

fn result_binary_inputs(
    program: &CompiledFormula,
    select: impl Fn(Instruction) -> Option<(Register, Register, Register)>,
) -> (Register, Register) {
    program
        .instructions()
        .iter()
        .copied()
        .find_map(|instruction| {
            select(instruction)
                .and_then(|(dst, left, right)| (dst == program.result()).then_some((left, right)))
        })
        .expect("the selected connective should produce the program result")
}

#[test]
fn implication_survives_parsing_and_compilation_as_a_primitive_connective() {
    let (expression, program) = parse_and_compile("p -> q");

    assert!(matches!(expression, Expr::Implies(_, _)));

    let implication_destinations: Vec<_> = program
        .instructions()
        .iter()
        .filter_map(|instruction| match *instruction {
            Instruction::Implies { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    assert_eq!(implication_destinations, [program.result()]);
    assert!(
        !program.instructions().iter().any(|instruction| matches!(
            instruction,
            Instruction::Not { .. } | Instruction::Or { .. }
        )),
        "the compiler must not lower implication to Boolean !p | q"
    );
}

#[test]
fn equivalence_survives_parsing_and_compilation_as_a_primitive_connective() {
    let (expression, program) = parse_and_compile("p <-> q");

    assert!(matches!(expression, Expr::Iff(_, _)));

    let equivalence_destinations: Vec<_> = program
        .instructions()
        .iter()
        .filter_map(|instruction| match *instruction {
            Instruction::Iff { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    assert_eq!(equivalence_destinations, [program.result()]);
    assert!(program.instructions().iter().all(|instruction| matches!(
        instruction,
        Instruction::Var { .. } | Instruction::Iff { .. }
    )));
}

#[test]
fn repeated_identical_subexpressions_share_one_compiled_node() {
    let (_, program) = parse_and_compile("(p & q) | (p & q)");

    let conjunction_destinations: Vec<_> = program
        .instructions()
        .iter()
        .filter_map(|instruction| match *instruction {
            Instruction::And { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    assert_eq!(
        conjunction_destinations.len(),
        1,
        "the repeated conjunction should be compiled once"
    );

    let disjunction_count = program
        .instructions()
        .iter()
        .filter(|instruction| matches!(instruction, Instruction::Or { .. }))
        .count();
    assert_eq!(disjunction_count, 1);

    let (left, right) = result_binary_inputs(&program, |instruction| match instruction {
        Instruction::Or { dst, left, right } => Some((dst, left, right)),
        _ => None,
    });
    assert_eq!(left, right);
    assert_eq!(left, conjunction_destinations[0]);
}

#[test]
fn commuted_subexpressions_remain_structurally_distinct() {
    let (_, program) = parse_and_compile("(p & q) | (q & p)");

    let conjunction_destinations: Vec<_> = program
        .instructions()
        .iter()
        .filter_map(|instruction| match *instruction {
            Instruction::And { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    assert_eq!(conjunction_destinations.len(), 2);
    assert_ne!(conjunction_destinations[0], conjunction_destinations[1]);

    let (left, right) = result_binary_inputs(&program, |instruction| match instruction {
        Instruction::Or { dst, left, right } => Some((dst, left, right)),
        _ => None,
    });
    assert_ne!(left, right);
    assert!(conjunction_destinations.contains(&left));
    assert!(conjunction_destinations.contains(&right));
}

#[test]
fn parser_and_compiler_do_not_apply_boolean_identity_simplification() {
    let (expression, program) = parse_and_compile("p & true");

    match &expression {
        Expr::And(left, right) => {
            assert!(matches!(left.as_ref(), Expr::Var(_)));
            assert_eq!(
                right.as_ref(),
                &Expr::Const(TruthConstant::True),
                "the parser must retain the syntactic constant"
            );
        }
        other => panic!("expected a structural conjunction, got {other:?}"),
    }

    let conjunction_destinations: Vec<_> = program
        .instructions()
        .iter()
        .filter_map(|instruction| match *instruction {
            Instruction::And { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    assert_eq!(conjunction_destinations, [program.result()]);
    assert!(program.instructions().iter().any(|instruction| matches!(
        instruction,
        Instruction::Const {
            value: TruthConstant::True,
            ..
        }
    )));
}

#[test]
fn syntactic_constants_are_mapped_by_the_boolean_scalar_backend() {
    for (source, constant, expected) in [
        ("true", TruthConstant::True, true),
        ("false", TruthConstant::False, false),
    ] {
        let mut symbols = SymbolTable::new();
        let expression = parse(source, &mut symbols).expect("constant should parse");
        assert_eq!(expression, Expr::Const(constant));
        assert!(symbols.is_empty());

        let program = compile(&expression, symbols.len()).expect("constant should compile");
        assert_eq!(program.instructions().len(), 1);
        match program.instructions()[0] {
            Instruction::Const { value, .. } => assert_eq!(value, constant),
            other => panic!("expected a constant load, got {other:?}"),
        }
        assert_eq!(
            scalar::evaluate(&program, &[]).expect("empty assignment is valid"),
            expected
        );
    }
}

#[test]
fn direct_scalar_evaluation_supports_more_than_the_cli_enumeration_limit() {
    const VARIABLE_COUNT: usize = 24;

    let names: Vec<_> = (0..VARIABLE_COUNT)
        .map(|index| format!("p{index}"))
        .collect();
    let source = names.join(" & ");
    let mut symbols = SymbolTable::new();
    let expression = parse(&source, &mut symbols).expect("24-variable formula should parse");
    assert_eq!(symbols.len(), VARIABLE_COUNT);

    let program = compile(&expression, symbols.len()).expect("24-variable formula should compile");
    assert_eq!(program.variable_count(), VARIABLE_COUNT);

    let mut assignment = vec![true; VARIABLE_COUNT];
    assert!(scalar::evaluate(&program, &assignment).expect("explicit assignment should evaluate"));

    assignment[VARIABLE_COUNT / 2] = false;
    assert!(!scalar::evaluate(&program, &assignment).expect("explicit assignment should evaluate"));
}
