//! Presentation-neutral preparation and structural inspection of formulas.
//!
//! This module turns one source formula into a reusable syntax/IR pair, exposes
//! exact syntactic metrics, and projects the private tree ownership and
//! register program into immutable graph models suitable for any client. None
//! of these operations assigns semantic meaning to a connective.

use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

use crate::ast::{Expr, TruthConstant};
use crate::compiler::{compile, CompileError};
use crate::ir::{CompiledFormula, Instruction, Register};
use crate::parser::{parse, ParseError};
use crate::symbols::{SymbolId, SymbolTable};

/// One parsed and compiled formula with its deterministic variable layout.
///
/// Construction through [`prepare_formula`] guarantees that the expression and
/// compiled program use the same dense symbol IDs. The syntax tree and program
/// remain semantics-neutral and can therefore be reused with every backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedFormula {
    expression: Expr,
    program: CompiledFormula,
    variable_names: Vec<String>,
}

impl PreparedFormula {
    /// Returns the parsed, semantics-neutral syntax tree.
    #[must_use]
    pub const fn expression(&self) -> &Expr {
        &self.expression
    }

    /// Returns the structurally shared compiled program.
    #[must_use]
    pub const fn program(&self) -> &CompiledFormula {
        &self.program
    }

    /// Returns variable names in dense assignment-slot order.
    #[must_use]
    pub fn variable_names(&self) -> &[String] {
        &self.variable_names
    }

    /// Returns the exact number of variables in the shared assignment layout.
    #[must_use]
    pub fn variable_count(&self) -> usize {
        self.variable_names.len()
    }

    /// Computes structural information for this formula.
    #[must_use]
    pub fn info(&self) -> FormulaInfo {
        formula_info(self)
    }

    /// Builds a deterministic preorder view of this formula's syntax tree.
    #[must_use]
    pub fn ast_graph(&self) -> AstGraph {
        ast_graph(self)
    }

    /// Builds a deterministic topological view of the compiled shared DAG.
    #[must_use]
    pub fn dag_graph(&self) -> DagGraph {
        dag_graph(self)
    }

    /// Renders this formula using unambiguous ASCII syntax.
    #[must_use]
    pub fn canonical_source(&self) -> String {
        render_canonical(&self.expression, &self.variable_names)
            .expect("a prepared formula's symbol layout must resolve every variable")
    }
}

/// A structured failure while parsing or compiling one source formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormulaPreparationError {
    /// The source could not be parsed.
    Parse(ParseError),
    /// The parsed syntax tree could not be represented by the compiled IR.
    Compile(CompileError),
}

impl fmt::Display for FormulaPreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(formatter, "could not parse formula: {error}"),
            Self::Compile(error) => write!(formatter, "could not compile formula: {error}"),
        }
    }
}

impl Error for FormulaPreparationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            Self::Compile(error) => Some(error),
        }
    }
}

/// Parses and compiles one formula against a fresh deterministic symbol table.
pub fn prepare_formula(source: &str) -> Result<PreparedFormula, FormulaPreparationError> {
    let mut symbols = SymbolTable::new();
    let expression = parse(source, &mut symbols).map_err(FormulaPreparationError::Parse)?;
    let variable_names = symbols.names().map(str::to_owned).collect::<Vec<_>>();
    let program = compile(&expression, symbols.len()).map_err(FormulaPreparationError::Compile)?;

    Ok(PreparedFormula {
        expression,
        program,
        variable_names,
    })
}

/// Exact counts of syntactic node kinds in an AST.
///
/// Repeated occurrences are counted repeatedly, even when compilation shares
/// them in the DAG. Consequently, the sum of these fields equals
/// [`FormulaInfo::ast_node_count`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OperatorCounts {
    /// Syntax-level `true` and `false` occurrences.
    pub constants: usize,
    /// Variable occurrences, not the number of distinct variable names.
    pub variables: usize,
    /// Negation occurrences.
    pub not: usize,
    /// Conjunction occurrences.
    pub and: usize,
    /// Disjunction occurrences.
    pub or: usize,
    /// Primitive implication occurrences.
    pub implies: usize,
    /// Primitive biconditional occurrences.
    pub iff: usize,
}

impl OperatorCounts {
    /// Returns the total number of counted syntactic nodes.
    #[must_use]
    pub const fn total(self) -> usize {
        self.constants + self.variables + self.not + self.and + self.or + self.implies + self.iff
    }
}

/// Structural facts about one prepared formula.
///
/// These fields describe syntax and compilation only. They do not imply
/// validity, equivalence, designation, or any other semantic property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaInfo {
    /// Distinct variable names in assignment-slot order.
    pub variables: Vec<String>,
    /// Number of syntax nodes, including repeated subexpressions and leaves.
    pub ast_node_count: usize,
    /// Maximum number of nodes on a root-to-leaf AST path.
    pub ast_depth: usize,
    /// Number of structurally unique compiled nodes.
    pub dag_node_count: usize,
    /// Number of instructions emitted by the compiler.
    pub compiled_instruction_count: usize,
    /// Number of evaluator registers required by the compiled program.
    pub register_count: usize,
    /// Exact syntactic occurrence counts by node kind.
    pub operator_counts: OperatorCounts,
    /// AST nodes eliminated by exact structural sharing during compilation.
    pub shared_subexpression_savings: usize,
}

/// Computes exact structural information for a prepared formula.
#[must_use]
pub fn formula_info(prepared: &PreparedFormula) -> FormulaInfo {
    let mut ast_node_count = 0usize;
    let mut ast_depth = 0usize;
    let mut operator_counts = OperatorCounts::default();
    let mut pending = vec![(prepared.expression(), 1usize)];

    while let Some((expression, depth)) = pending.pop() {
        ast_node_count += 1;
        ast_depth = ast_depth.max(depth);

        match expression {
            Expr::Const(_) => operator_counts.constants += 1,
            Expr::Var(_) => operator_counts.variables += 1,
            Expr::Not(input) => {
                operator_counts.not += 1;
                pending.push((input, depth + 1));
            }
            Expr::And(left, right) => {
                operator_counts.and += 1;
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
            Expr::Or(left, right) => {
                operator_counts.or += 1;
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
            Expr::Implies(left, right) => {
                operator_counts.implies += 1;
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
            Expr::Iff(left, right) => {
                operator_counts.iff += 1;
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
        }
    }

    debug_assert_eq!(operator_counts.total(), ast_node_count);
    let compiled_instruction_count = prepared.program().instructions().len();
    let dag_node_count = compiled_instruction_count;
    debug_assert!(dag_node_count <= ast_node_count);

    FormulaInfo {
        variables: prepared.variable_names.clone(),
        ast_node_count,
        ast_depth,
        dag_node_count,
        compiled_instruction_count,
        register_count: prepared.program().register_count(),
        operator_counts,
        shared_subexpression_savings: ast_node_count.saturating_sub(dag_node_count),
    }
}

/// Stable structural kind shared by the AST and compiled-DAG graph models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormulaNodeKind {
    /// A syntax-level truth constant.
    Constant(TruthConstant),
    /// A variable identified by its dense assignment slot.
    Variable(SymbolId),
    /// Negation.
    Not,
    /// Conjunction.
    And,
    /// Disjunction.
    Or,
    /// Primitive implication.
    Implies,
    /// Primitive biconditional.
    Iff,
}

/// One immutable node in a presentation-neutral AST graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AstNode {
    /// Deterministic preorder node ID.
    pub id: usize,
    /// Structural syntax kind.
    pub kind: FormulaNodeKind,
    /// Short ASCII label suitable for tree presentation.
    pub label: String,
    /// Child node IDs in operand order.
    pub children: Vec<usize>,
}

/// An immutable tree projection of one parsed formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AstGraph {
    /// Root node ID. A prepared formula always has a root.
    pub root: usize,
    /// Nodes ordered by deterministic left-to-right preorder ID.
    pub nodes: Vec<AstNode>,
}

/// Builds a deterministic, left-to-right preorder AST graph.
#[must_use]
pub fn ast_graph(prepared: &PreparedFormula) -> AstGraph {
    let mut nodes = Vec::<AstNode>::new();
    let mut pending = vec![(prepared.expression(), None::<usize>)];

    while let Some((expression, parent)) = pending.pop() {
        let id = nodes.len();
        let (kind, label) = expression_node(expression, &prepared.variable_names);
        nodes.push(AstNode {
            id,
            kind,
            label,
            children: Vec::new(),
        });

        if let Some(parent_id) = parent {
            nodes[parent_id].children.push(id);
        }

        match expression {
            Expr::Const(_) | Expr::Var(_) => {}
            Expr::Not(input) => pending.push((input, Some(id))),
            Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Implies(left, right)
            | Expr::Iff(left, right) => {
                pending.push((right, Some(id)));
                pending.push((left, Some(id)));
            }
        }
    }

    AstGraph { root: 0, nodes }
}

/// One immutable node in the structurally shared compiled DAG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagNode {
    /// Deterministic node ID in compiled instruction order.
    pub id: usize,
    /// Structural instruction kind.
    pub kind: FormulaNodeKind,
    /// Short ASCII label suitable for graph presentation.
    pub label: String,
    /// Producer node IDs in operand order. Repeated IDs expose sharing.
    pub inputs: Vec<usize>,
    /// Register written by this node's compiled instruction.
    pub result_register: Register,
}

/// An immutable graph projection of a structurally shared compiled formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagGraph {
    /// Node producing the formula's result register.
    pub root: usize,
    /// The register containing the complete formula result.
    pub result_register: Register,
    /// Nodes in deterministic topological instruction order.
    pub nodes: Vec<DagNode>,
}

/// Builds a register-consistent view of the compiled formula DAG.
#[must_use]
pub fn dag_graph(prepared: &PreparedFormula) -> DagGraph {
    let program = prepared.program();
    let mut producers = vec![None::<usize>; program.register_count()];
    let mut nodes = Vec::with_capacity(program.instructions().len());

    for (id, instruction) in program.instructions().iter().copied().enumerate() {
        let (kind, label, input_registers) =
            instruction_node(instruction, &prepared.variable_names);
        let inputs = input_registers
            .into_iter()
            .map(|register| {
                producers[register.index()]
                    .expect("compiled instructions must follow their input producers")
            })
            .collect();
        let result_register = instruction.destination();
        producers[result_register.index()] = Some(id);
        nodes.push(DagNode {
            id,
            kind,
            label,
            inputs,
            result_register,
        });
    }

    let root = producers[program.result().index()]
        .expect("a compiled formula's result register must have a producer");
    DagGraph {
        root,
        result_register: program.result(),
        nodes,
    }
}

/// A canonical-rendering failure for a caller-constructed AST.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormulaRenderError {
    /// A variable ID has no corresponding name in the supplied layout.
    VariableOutOfRange {
        /// The unresolved dense symbol ID.
        variable: SymbolId,
        /// Number of names in the supplied layout.
        variable_count: usize,
    },
    /// A supplied name is not a TinyLogic identifier.
    InvalidVariableName {
        /// Dense position of the invalid name in the supplied layout.
        index: usize,
        /// The rejected name.
        name: String,
    },
    /// A supplied name is reserved for a TinyLogic truth constant.
    ReservedVariableName {
        /// Dense position of the reserved name in the supplied layout.
        index: usize,
        /// The rejected reserved name.
        name: String,
    },
    /// Two dense symbol slots were assigned the same source name.
    DuplicateVariableName {
        /// The duplicated name.
        name: String,
        /// Position of the first occurrence.
        first_index: usize,
        /// Position of the repeated occurrence.
        duplicate_index: usize,
    },
}

impl fmt::Display for FormulaRenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VariableOutOfRange {
                variable,
                variable_count,
            } => write!(
                formatter,
                "variable id {} is outside the rendering layout 0..{}",
                variable.0, variable_count
            ),
            Self::InvalidVariableName { index, name } => write!(
                formatter,
                "variable name at layout index {index} is not a TinyLogic identifier: '{name}'"
            ),
            Self::ReservedVariableName { index, name } => write!(
                formatter,
                "variable name at layout index {index} is reserved by TinyLogic: '{name}'"
            ),
            Self::DuplicateVariableName {
                name,
                first_index,
                duplicate_index,
            } => write!(
                formatter,
                "variable name '{name}' is duplicated at layout indices {first_index} and {duplicate_index}"
            ),
        }
    }
}

impl Error for FormulaRenderError {}

/// Renders an AST as unambiguous, fully parenthesized TinyLogic ASCII syntax.
///
/// This standalone entry point also supports formulas generated by laboratory
/// searches. Rendering is iterative, so caller-constructed deep trees do not
/// consume the process call stack. Variables are resolved by dense symbol ID.
/// The supplied layout must contain unique lexer-valid identifiers and may not
/// use the reserved lower-case constant names `true` or `false`.
pub fn render_canonical(
    expression: &Expr,
    variable_names: &[String],
) -> Result<String, FormulaRenderError> {
    validate_variable_names(variable_names)?;
    render_with_variables(expression, |variable, rendered| {
        let name =
            variable_names
                .get(variable.index())
                .ok_or(FormulaRenderError::VariableOutOfRange {
                    variable,
                    variable_count: variable_names.len(),
                })?;
        rendered.push_str(name);
        Ok(())
    })
}

fn validate_variable_names(variable_names: &[String]) -> Result<(), FormulaRenderError> {
    for (index, name) in variable_names.iter().enumerate() {
        let mut characters = name.chars();
        let valid_first = characters
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic() || character == '_');
        let valid_rest =
            characters.all(|character| character.is_ascii_alphanumeric() || character == '_');

        if !valid_first || !valid_rest {
            return Err(FormulaRenderError::InvalidVariableName {
                index,
                name: name.clone(),
            });
        }
        if name == "true" || name == "false" {
            return Err(FormulaRenderError::ReservedVariableName {
                index,
                name: name.clone(),
            });
        }
        if let Some(first_index) = variable_names[..index]
            .iter()
            .position(|candidate| candidate == name)
        {
            return Err(FormulaRenderError::DuplicateVariableName {
                name: name.clone(),
                first_index,
                duplicate_index: index,
            });
        }
    }
    Ok(())
}

/// Renders an AST with deterministic synthetic variable names.
///
/// `SymbolId(0)` through `SymbolId(3)` are rendered as `p`, `q`, `r`, and `s`;
/// larger IDs use `vN`. This entry point is intended for
/// laboratory-generated formulas, whose AST does not carry a source symbol
/// table. Use [`PreparedFormula::canonical_source`] to preserve names parsed
/// from user input.
#[must_use]
pub fn render_formula(expression: &Expr) -> String {
    render_with_variables(expression, |variable, rendered| {
        const SHORT_NAMES: [&str; 4] = ["p", "q", "r", "s"];

        if let Some(name) = SHORT_NAMES.get(variable.index()) {
            rendered.push_str(name);
        } else {
            write!(rendered, "v{}", variable.0).expect("writing into an owned string cannot fail");
        }
        Ok::<(), std::convert::Infallible>(())
    })
    .expect("synthetic variable rendering is infallible")
}

fn render_with_variables<E>(
    expression: &Expr,
    mut render_variable: impl FnMut(SymbolId, &mut String) -> Result<(), E>,
) -> Result<String, E> {
    let mut rendered = String::new();
    let mut pending = vec![RenderPart::Expression(expression)];

    while let Some(part) = pending.pop() {
        match part {
            RenderPart::Static(text) => rendered.push_str(text),
            RenderPart::Expression(current) => match current {
                Expr::Const(TruthConstant::False) => rendered.push_str("false"),
                Expr::Const(TruthConstant::True) => rendered.push_str("true"),
                Expr::Var(variable) => render_variable(*variable, &mut rendered)?,
                Expr::Not(input) => {
                    pending.push(RenderPart::Static(")"));
                    pending.push(RenderPart::Expression(input));
                    pending.push(RenderPart::Static("(!"));
                }
                Expr::And(left, right) => {
                    push_binary(&mut pending, left, " & ", right);
                }
                Expr::Or(left, right) => {
                    push_binary(&mut pending, left, " | ", right);
                }
                Expr::Implies(left, right) => {
                    push_binary(&mut pending, left, " -> ", right);
                }
                Expr::Iff(left, right) => {
                    push_binary(&mut pending, left, " <-> ", right);
                }
            },
        }
    }

    Ok(rendered)
}

fn push_binary<'expression>(
    pending: &mut Vec<RenderPart<'expression>>,
    left: &'expression Expr,
    operator: &'static str,
    right: &'expression Expr,
) {
    pending.push(RenderPart::Static(")"));
    pending.push(RenderPart::Expression(right));
    pending.push(RenderPart::Static(operator));
    pending.push(RenderPart::Expression(left));
    pending.push(RenderPart::Static("("));
}

enum RenderPart<'expression> {
    Expression(&'expression Expr),
    Static(&'static str),
}

fn expression_node(expression: &Expr, variable_names: &[String]) -> (FormulaNodeKind, String) {
    match expression {
        Expr::Const(value) => (
            FormulaNodeKind::Constant(*value),
            constant_label(*value).to_owned(),
        ),
        Expr::Var(variable) => (
            FormulaNodeKind::Variable(*variable),
            variable_label(*variable, variable_names),
        ),
        Expr::Not(_) => (FormulaNodeKind::Not, "!".to_owned()),
        Expr::And(_, _) => (FormulaNodeKind::And, "&".to_owned()),
        Expr::Or(_, _) => (FormulaNodeKind::Or, "|".to_owned()),
        Expr::Implies(_, _) => (FormulaNodeKind::Implies, "->".to_owned()),
        Expr::Iff(_, _) => (FormulaNodeKind::Iff, "<->".to_owned()),
    }
}

fn instruction_node(
    instruction: Instruction,
    variable_names: &[String],
) -> (FormulaNodeKind, String, Vec<Register>) {
    match instruction {
        Instruction::Const { value, .. } => (
            FormulaNodeKind::Constant(value),
            constant_label(value).to_owned(),
            Vec::new(),
        ),
        Instruction::Var { variable, .. } => (
            FormulaNodeKind::Variable(variable),
            variable_label(variable, variable_names),
            Vec::new(),
        ),
        Instruction::Not { input, .. } => (FormulaNodeKind::Not, "!".to_owned(), vec![input]),
        Instruction::And { left, right, .. } => {
            (FormulaNodeKind::And, "&".to_owned(), vec![left, right])
        }
        Instruction::Or { left, right, .. } => {
            (FormulaNodeKind::Or, "|".to_owned(), vec![left, right])
        }
        Instruction::Implies { left, right, .. } => {
            (FormulaNodeKind::Implies, "->".to_owned(), vec![left, right])
        }
        Instruction::Iff { left, right, .. } => {
            (FormulaNodeKind::Iff, "<->".to_owned(), vec![left, right])
        }
    }
}

const fn constant_label(value: TruthConstant) -> &'static str {
    match value {
        TruthConstant::False => "false",
        TruthConstant::True => "true",
    }
}

fn variable_label(variable: SymbolId, variable_names: &[String]) -> String {
    variable_names
        .get(variable.index())
        .cloned()
        .expect("a prepared formula's symbol layout must resolve every variable")
}
