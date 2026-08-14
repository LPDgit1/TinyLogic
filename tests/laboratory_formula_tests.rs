use std::error::Error;

use tinylogic::ast::Expr;
use tinylogic::laboratory::formula::{
    prepare_formula, render_canonical, render_formula, FormulaNodeKind, FormulaPreparationError,
    FormulaRenderError, OperatorCounts,
};
use tinylogic::symbols::SymbolId;

#[test]
fn preparation_retains_one_deterministic_syntax_ir_and_variable_layout() {
    let prepared = prepare_formula("q & (p | q)").expect("formula should prepare");

    assert_eq!(
        prepared
            .variable_names()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["q", "p"]
    );
    assert_eq!(prepared.variable_count(), 2);
    assert_eq!(prepared.program().variable_count(), 2);
    assert!(matches!(prepared.expression(), Expr::And(_, _)));

    let error = prepare_formula("p & -> q").expect_err("malformed formula must fail");
    assert!(matches!(error, FormulaPreparationError::Parse(_)));
    assert!(error.source().is_some());
}

#[test]
fn unicode_and_latex_aliases_share_one_ascii_canonical_form() {
    let unicode = prepare_formula("(p → q) ∧ ¬q").expect("Unicode aliases should prepare");
    let latex = prepare_formula(r"(p \to q) \land \lnot q")
        .expect("documented LaTeX aliases should prepare");
    let ascii = prepare_formula("(p -> q) & !q").expect("ASCII should prepare");

    assert_eq!(unicode.canonical_source(), "((p -> q) & (!q))");
    assert_eq!(latex.canonical_source(), unicode.canonical_source());
    assert_eq!(ascii.canonical_source(), unicode.canonical_source());

    let malformed = prepare_formula("p ∧ → q").expect_err("missing operand must fail");
    match malformed {
        FormulaPreparationError::Parse(error) => {
            let arrow = "p ∧ → q".find('→').expect("arrow occurs");
            assert_eq!(error.span.start, arrow);
            assert_eq!(error.span.end, arrow + '→'.len_utf8());
        }
        FormulaPreparationError::Compile(error) => panic!("unexpected compile error: {error}"),
    }
}

#[test]
fn formula_info_counts_exact_syntax_and_compiled_sharing_separately() {
    let prepared = prepare_formula("!(p & true) <-> (p | q)").expect("formula should prepare");
    let info = prepared.info();

    assert_eq!(info.variables, vec!["p".to_owned(), "q".to_owned()]);
    assert_eq!(info.ast_node_count, 8);
    assert_eq!(info.ast_depth, 4);
    assert_eq!(
        info.operator_counts,
        OperatorCounts {
            constants: 1,
            variables: 3,
            not: 1,
            and: 1,
            or: 1,
            implies: 0,
            iff: 1,
        }
    );
    assert_eq!(info.operator_counts.total(), info.ast_node_count);
    assert_eq!(info.dag_node_count, 7);
    assert_eq!(info.compiled_instruction_count, 7);
    assert_eq!(info.register_count, 7);
    assert_eq!(info.shared_subexpression_savings, 1);
}

#[test]
fn ast_graph_ids_are_stable_left_to_right_preorder() {
    let prepared = prepare_formula("(p & q) | !p").expect("formula should prepare");
    let graph = prepared.ast_graph();

    assert_eq!(
        graph,
        prepared.ast_graph(),
        "inspection must be deterministic"
    );
    assert_eq!(graph.root, 0);
    assert_eq!(graph.nodes.len(), 6);
    assert_eq!(
        graph
            .nodes
            .iter()
            .map(|node| (
                node.id,
                node.kind,
                node.label.as_str(),
                node.children.clone()
            ))
            .collect::<Vec<_>>(),
        vec![
            (0, FormulaNodeKind::Or, "|", vec![1, 4]),
            (1, FormulaNodeKind::And, "&", vec![2, 3]),
            (2, FormulaNodeKind::Variable(SymbolId(0)), "p", vec![]),
            (3, FormulaNodeKind::Variable(SymbolId(1)), "q", vec![]),
            (4, FormulaNodeKind::Not, "!", vec![5]),
            (5, FormulaNodeKind::Variable(SymbolId(0)), "p", vec![]),
        ]
    );
}

#[test]
fn ast_and_dag_graph_edges_are_in_bounds_and_have_consistent_arities() {
    let prepared =
        prepare_formula("(!p & (q | false)) -> (p <-> q)").expect("formula should prepare");
    let ast = prepared.ast_graph();
    let dag = prepared.dag_graph();
    let info = prepared.info();

    assert_eq!(ast.nodes.len(), info.ast_node_count);
    assert_eq!(dag.nodes.len(), info.dag_node_count);

    let mut ast_incoming = vec![0usize; ast.nodes.len()];
    for (expected_id, node) in ast.nodes.iter().enumerate() {
        assert_eq!(node.id, expected_id);
        assert_eq!(node.children.len(), arity(node.kind));
        for &child in &node.children {
            assert!(child < ast.nodes.len());
            assert!(child > node.id, "preorder children follow their parent");
            ast_incoming[child] += 1;
        }
    }
    assert_eq!(ast_incoming[ast.root], 0);
    assert!(ast_incoming
        .iter()
        .enumerate()
        .all(|(id, &incoming)| id == ast.root || incoming == 1));

    let mut register_producers = vec![None; prepared.program().register_count()];
    for (expected_id, node) in dag.nodes.iter().enumerate() {
        assert_eq!(node.id, expected_id);
        assert_eq!(node.inputs.len(), arity(node.kind));
        assert!(node
            .inputs
            .iter()
            .all(|&input| input < node.id && input < dag.nodes.len()));
        let slot = &mut register_producers[node.result_register.index()];
        assert!(
            slot.replace(node.id).is_none(),
            "registers have one producer"
        );
    }
    assert_eq!(dag.nodes[dag.root].result_register, dag.result_register);
    assert_eq!(dag.result_register, prepared.program().result());
    assert!(register_producers.iter().all(Option::is_some));
}

#[test]
fn compiled_dag_exposes_exact_common_subexpression_sharing() {
    let prepared = prepare_formula("(p & q) | (p & q)").expect("formula should prepare");
    let ast = prepared.ast_graph();
    let dag = prepared.dag_graph();
    let info = prepared.info();

    assert_eq!(ast.nodes.len(), 7);
    assert_eq!(dag.nodes.len(), 4);
    assert_eq!(info.shared_subexpression_savings, 3);

    let conjunctions = dag
        .nodes
        .iter()
        .filter(|node| node.kind == FormulaNodeKind::And)
        .collect::<Vec<_>>();
    assert_eq!(conjunctions.len(), 1);

    let root = &dag.nodes[dag.root];
    assert_eq!(root.kind, FormulaNodeKind::Or);
    assert_eq!(root.inputs, [conjunctions[0].id, conjunctions[0].id]);
}

#[test]
fn canonical_rendering_is_fully_parenthesized_and_round_trips() {
    let prepared =
        prepare_formula("!(p & false) | (q -> (r <-> true))").expect("formula should prepare");
    let canonical = prepared.canonical_source();

    assert_eq!(canonical, "((!(p & false)) | (q -> (r <-> true)))");
    let reparsed = prepare_formula(&canonical).expect("canonical output should parse");
    assert_eq!(reparsed.expression(), prepared.expression());
    assert_eq!(reparsed.variable_names(), prepared.variable_names());

    assert_eq!(
        render_canonical(&Expr::Var(SymbolId(1)), &["p".to_owned()]),
        Err(FormulaRenderError::VariableOutOfRange {
            variable: SymbolId(1),
            variable_count: 1,
        })
    );

    let generated = Expr::Implies(
        Box::new(Expr::Var(SymbolId(0))),
        Box::new(Expr::And(
            Box::new(Expr::Var(SymbolId(3))),
            Box::new(Expr::Var(SymbolId(4))),
        )),
    );
    assert_eq!(render_formula(&generated), "(p -> (s & v4))");
}

#[test]
fn canonical_rendering_rejects_names_that_cannot_round_trip() {
    let variable = Expr::Var(SymbolId(0));

    for invalid in ["", "1p", "p q", "π"] {
        assert_eq!(
            render_canonical(&variable, &[invalid.to_owned()]),
            Err(FormulaRenderError::InvalidVariableName {
                index: 0,
                name: invalid.to_owned(),
            })
        );
    }

    for reserved in ["true", "false"] {
        assert_eq!(
            render_canonical(&variable, &[reserved.to_owned()]),
            Err(FormulaRenderError::ReservedVariableName {
                index: 0,
                name: reserved.to_owned(),
            })
        );
    }

    assert_eq!(
        render_canonical(&variable, &["p".to_owned(), "p".to_owned()]),
        Err(FormulaRenderError::DuplicateVariableName {
            name: "p".to_owned(),
            first_index: 0,
            duplicate_index: 1,
        })
    );

    let rendered = render_canonical(&variable, &["True".to_owned()])
        .expect("only lower-case truth constants are reserved");
    assert_eq!(rendered, "True");
    let reparsed = prepare_formula(&rendered).expect("valid rendered identifier should parse");
    assert_eq!(reparsed.variable_names(), ["True"]);
}

const fn arity(kind: FormulaNodeKind) -> usize {
    match kind {
        FormulaNodeKind::Constant(_) | FormulaNodeKind::Variable(_) => 0,
        FormulaNodeKind::Not => 1,
        FormulaNodeKind::And
        | FormulaNodeKind::Or
        | FormulaNodeKind::Implies
        | FormulaNodeKind::Iff => 2,
    }
}
