//! Recursive-descent parser for propositional expressions.
//!
//! From highest to lowest, precedence is `!`, `&`, `|`, `->`, `<->`.
//! Conjunction, disjunction, and equivalence are left-associative; implication
//! is right-associative.

use std::fmt;

use crate::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};
use crate::lexer::{lex, LexError, Span, Token, TokenKind};
use crate::symbols::SymbolTable;

// Parentheses do not add AST nodes, so expression depth alone cannot bound the
// recursive-descent call stack used for grouping. Keep this deliberately lower
// than the expression-depth limit because each group crosses several parser
// functions before reaching its matching primary.
const MAX_GROUPING_DEPTH: usize = 64;

/// A syntax error tied to a half-open UTF-8 byte span in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "parse error at bytes {}..{}: {}",
            self.span.start, self.span.end, self.message
        )
    }
}

impl std::error::Error for ParseError {}

impl From<LexError> for ParseError {
    fn from(error: LexError) -> Self {
        Self {
            span: error.span,
            message: error.message,
        }
    }
}

/// Parse one complete formula, interning variables into `symbols`.
///
/// The same symbol table may be reused for several formulas so a name receives
/// the same compact ID in all of them. Successful parsing always consumes the
/// entire input; trailing tokens are an error. Failed parses leave `symbols`
/// unchanged.
pub fn parse(source: &str, symbols: &mut SymbolTable) -> Result<Expr, ParseError> {
    let tokens = lex(source)?;
    let mut staged_symbols = symbols.clone();
    let expression = Parser::new(tokens, &mut staged_symbols).parse_complete()?;
    *symbols = staged_symbols;
    Ok(expression)
}

struct Parsed {
    expr: Expr,
    depth: usize,
}

impl Parsed {
    fn leaf(expr: Expr) -> Self {
        Self { expr, depth: 1 }
    }

    fn not(self, operator_span: Span) -> Result<Self, ParseError> {
        if self.depth >= MAX_EXPRESSION_DEPTH {
            return Err(expression_depth_error(operator_span));
        }

        Ok(Self {
            expr: Expr::Not(Box::new(self.expr)),
            depth: self.depth + 1,
        })
    }

    fn binary(
        left: Self,
        right: Self,
        operator_span: Span,
        constructor: fn(Box<Expr>, Box<Expr>) -> Expr,
    ) -> Result<Self, ParseError> {
        let child_depth = left.depth.max(right.depth);
        if child_depth >= MAX_EXPRESSION_DEPTH {
            return Err(expression_depth_error(operator_span));
        }

        Ok(Self {
            expr: constructor(Box::new(left.expr), Box::new(right.expr)),
            depth: child_depth + 1,
        })
    }
}

fn expression_depth_error(span: Span) -> ParseError {
    ParseError {
        span,
        message: format!(
            "expression exceeds the maximum depth of {MAX_EXPRESSION_DEPTH} AST nodes"
        ),
    }
}

struct Parser<'a> {
    tokens: Vec<Token>,
    cursor: usize,
    grouping_depth: usize,
    symbols: &'a mut SymbolTable,
}

impl<'a> Parser<'a> {
    fn new(tokens: Vec<Token>, symbols: &'a mut SymbolTable) -> Self {
        debug_assert!(matches!(
            tokens.last().map(|token| &token.kind),
            Some(TokenKind::End)
        ));
        Self {
            tokens,
            cursor: 0,
            grouping_depth: 0,
            symbols,
        }
    }

    fn parse_complete(mut self) -> Result<Expr, ParseError> {
        let expression = self.parse_iff()?;
        let trailing = self.peek();
        if !matches!(trailing.kind, TokenKind::End) {
            return Err(ParseError {
                span: trailing.span,
                message: format!(
                    "unexpected {}; expected end of input",
                    trailing.kind.description()
                ),
            });
        }
        Ok(expression.expr)
    }

    // Equivalence is intentionally left-associative: a <-> b <-> c parses as
    // (a <-> b) <-> c. Parentheses are recommended when chaining it.
    fn parse_iff(&mut self) -> Result<Parsed, ParseError> {
        let mut left = self.parse_implies()?;
        while let Some(operator_span) = self.consume(TokenKind::Iff) {
            if left.depth >= MAX_EXPRESSION_DEPTH {
                return Err(expression_depth_error(operator_span));
            }
            let right = self.parse_implies()?;
            left = Parsed::binary(left, right, operator_span, Expr::Iff)?;
        }
        Ok(left)
    }

    // Collect operands iteratively, then fold from the right to preserve
    // implication's right associativity without consuming call-stack depth.
    fn parse_implies(&mut self) -> Result<Parsed, ParseError> {
        let mut operands = vec![self.parse_or()?];
        let mut operator_spans = Vec::new();
        while let Some(operator_span) = self.consume(TokenKind::Implies) {
            operator_spans.push(operator_span);
            if operator_spans.len() >= MAX_EXPRESSION_DEPTH {
                return Err(expression_depth_error(operator_span));
            }
            operands.push(self.parse_or()?);
        }

        let mut expression = operands
            .pop()
            .expect("an implication expression always has at least one operand");
        for (left, operator_span) in operands.into_iter().zip(operator_spans).rev() {
            expression = Parsed::binary(left, expression, operator_span, Expr::Implies)?;
        }
        Ok(expression)
    }

    fn parse_or(&mut self) -> Result<Parsed, ParseError> {
        let mut left = self.parse_and()?;
        while let Some(operator_span) = self.consume(TokenKind::Or) {
            if left.depth >= MAX_EXPRESSION_DEPTH {
                return Err(expression_depth_error(operator_span));
            }
            let right = self.parse_and()?;
            left = Parsed::binary(left, right, operator_span, Expr::Or)?;
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Parsed, ParseError> {
        let mut left = self.parse_prefix()?;
        while let Some(operator_span) = self.consume(TokenKind::And) {
            if left.depth >= MAX_EXPRESSION_DEPTH {
                return Err(expression_depth_error(operator_span));
            }
            let right = self.parse_prefix()?;
            left = Parsed::binary(left, right, operator_span, Expr::And)?;
        }
        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Parsed, ParseError> {
        let mut operator_spans = Vec::new();
        while let Some(operator_span) = self.consume(TokenKind::Not) {
            operator_spans.push(operator_span);
            if operator_spans.len() >= MAX_EXPRESSION_DEPTH {
                return Err(expression_depth_error(operator_span));
            }
        }

        let mut expression = self.parse_primary()?;
        for operator_span in operator_spans.into_iter().rev() {
            expression = expression.not(operator_span)?;
        }
        Ok(expression)
    }

    fn parse_primary(&mut self) -> Result<Parsed, ParseError> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::True => Ok(Parsed::leaf(Expr::Const(TruthConstant::True))),
            TokenKind::False => Ok(Parsed::leaf(Expr::Const(TruthConstant::False))),
            TokenKind::Identifier(name) => Ok(Parsed::leaf(Expr::Var(self.symbols.intern(&name)))),
            TokenKind::LeftParen => {
                if self.grouping_depth >= MAX_GROUPING_DEPTH {
                    return Err(ParseError {
                        span: token.span,
                        message: format!(
                            "parenthesis nesting exceeds the maximum depth of {MAX_GROUPING_DEPTH}"
                        ),
                    });
                }

                self.grouping_depth += 1;
                let expression = self.parse_iff();
                self.grouping_depth -= 1;
                let expression = expression?;
                let closing = self.peek();
                if !matches!(closing.kind, TokenKind::RightParen) {
                    return Err(ParseError {
                        span: closing.span,
                        message: format!(
                            "expected ')' to close '(' at byte {}, found {}",
                            token.span.start,
                            closing.kind.description()
                        ),
                    });
                }
                self.cursor += 1;
                Ok(expression)
            }
            unexpected => Err(ParseError {
                span: token.span,
                message: format!("expected expression, found {}", unexpected.description()),
            }),
        }
    }

    fn peek(&self) -> &Token {
        // The lexer always appends End and End is never consumed by the parser.
        &self.tokens[self.cursor]
    }

    fn advance(&mut self) -> &Token {
        let index = self.cursor;
        if !matches!(self.tokens[index].kind, TokenKind::End) {
            self.cursor += 1;
        }
        &self.tokens[index]
    }

    fn consume(&mut self, expected: TokenKind) -> Option<Span> {
        if self.peek().kind == expected {
            let span = self.peek().span;
            self.cursor += 1;
            Some(span)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, MAX_GROUPING_DEPTH};
    use crate::ast::{Expr, TruthConstant, MAX_EXPRESSION_DEPTH};
    use crate::lexer::Span;
    use crate::symbols::{SymbolId, SymbolTable};

    fn boxed(expression: Expr) -> Box<Expr> {
        Box::new(expression)
    }

    #[test]
    fn applies_precedence_and_right_associative_implication() {
        let mut symbols = SymbolTable::new();
        let parsed =
            parse("!p & q | r -> s -> true <-> false", &mut symbols).expect("valid formula");

        let expected = Expr::Iff(
            boxed(Expr::Implies(
                boxed(Expr::Or(
                    boxed(Expr::And(
                        boxed(Expr::Not(boxed(Expr::Var(SymbolId(0))))),
                        boxed(Expr::Var(SymbolId(1))),
                    )),
                    boxed(Expr::Var(SymbolId(2))),
                )),
                boxed(Expr::Implies(
                    boxed(Expr::Var(SymbolId(3))),
                    boxed(Expr::Const(TruthConstant::True)),
                )),
            )),
            boxed(Expr::Const(TruthConstant::False)),
        );

        assert_eq!(parsed, expected);
        assert_eq!(
            symbols.names().collect::<Vec<_>>(),
            vec!["p", "q", "r", "s"]
        );
    }

    #[test]
    fn parentheses_override_precedence() {
        let mut symbols = SymbolTable::new();
        let parsed = parse("p & (q | p)", &mut symbols).expect("valid formula");
        assert_eq!(
            parsed,
            Expr::And(
                boxed(Expr::Var(SymbolId(0))),
                boxed(Expr::Or(
                    boxed(Expr::Var(SymbolId(1))),
                    boxed(Expr::Var(SymbolId(0))),
                )),
            )
        );
    }

    #[test]
    fn equivalence_is_left_associative() {
        let mut symbols = SymbolTable::new();
        let parsed = parse("p <-> q <-> r", &mut symbols).expect("valid formula");
        assert_eq!(
            parsed,
            Expr::Iff(
                boxed(Expr::Iff(
                    boxed(Expr::Var(SymbolId(0))),
                    boxed(Expr::Var(SymbolId(1))),
                )),
                boxed(Expr::Var(SymbolId(2))),
            )
        );
    }

    #[test]
    fn reports_operator_where_expression_is_required() {
        let mut symbols = SymbolTable::new();
        let error = parse("p & -> q", &mut symbols).expect_err("invalid formula");
        assert_eq!(error.span, Span::new(4, 6));
        assert!(error.message.contains("expected expression"));
        assert!(error.message.contains("'->'"));
    }

    #[test]
    fn rejects_trailing_input() {
        let mut symbols = SymbolTable::new();
        let error = parse("p q", &mut symbols).expect_err("invalid formula");
        assert_eq!(error.span, Span::new(2, 3));
        assert!(error.message.contains("end of input"));
    }

    #[test]
    fn points_to_end_of_input_for_unclosed_parenthesis() {
        let mut symbols = SymbolTable::new();
        let error = parse("(p | q", &mut symbols).expect_err("invalid formula");
        assert_eq!(error.span, Span::new(6, 6));
        assert!(error.message.contains("expected ')'"));
        assert!(error.message.contains("byte 0"));
    }

    #[test]
    fn failed_parse_leaves_a_shared_symbol_table_unchanged() {
        let mut symbols = SymbolTable::new();
        assert_eq!(symbols.intern("existing"), SymbolId(0));

        parse("new_name & -> trailing", &mut symbols).expect_err("invalid formula");

        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols.lookup("existing"), Some(SymbolId(0)));
        assert_eq!(symbols.lookup("new_name"), None);
        assert_eq!(symbols.lookup("trailing"), None);
        assert_eq!(symbols.names().collect::<Vec<_>>(), vec!["existing"]);

        assert_eq!(
            parse("later", &mut symbols).expect("valid formula"),
            Expr::Var(SymbolId(1))
        );
    }

    #[test]
    fn enforces_expression_depth_for_prefix_and_left_associative_chains() {
        let mut symbols = SymbolTable::new();
        let deepest_prefix = format!("{}p", "!".repeat(MAX_EXPRESSION_DEPTH - 1));
        parse(&deepest_prefix, &mut symbols).expect("formula at the depth limit");

        let overdeep_prefix = format!("{}p", "!".repeat(MAX_EXPRESSION_DEPTH));
        let error = parse(&overdeep_prefix, &mut symbols).expect_err("formula exceeds depth");
        assert_eq!(
            error.span,
            Span::new(MAX_EXPRESSION_DEPTH - 1, MAX_EXPRESSION_DEPTH)
        );
        assert!(error.message.contains("maximum depth"));

        let deepest_and = std::iter::repeat("p")
            .take(MAX_EXPRESSION_DEPTH)
            .collect::<Vec<_>>()
            .join(" & ");
        parse(&deepest_and, &mut symbols).expect("formula at the depth limit");

        let overdeep_and = std::iter::repeat("p")
            .take(MAX_EXPRESSION_DEPTH + 1)
            .collect::<Vec<_>>()
            .join(" & ");
        let error = parse(&overdeep_and, &mut symbols).expect_err("formula exceeds depth");
        assert!(error.message.contains("maximum depth"));
    }

    #[test]
    fn long_prefix_implication_and_conjunction_inputs_fail_without_recursion() {
        const TERM_COUNT: usize = 10_000;

        let mut symbols = SymbolTable::new();
        let prefix = format!("{}p", "!".repeat(TERM_COUNT));
        assert!(parse(&prefix, &mut symbols).is_err());

        let malformed_prefix = "!".repeat(TERM_COUNT);
        let error = parse(&malformed_prefix, &mut symbols).expect_err("overdeep prefix");
        assert!(error.message.contains("maximum depth"));

        let implication = std::iter::repeat("p")
            .take(TERM_COUNT)
            .collect::<Vec<_>>()
            .join(" -> ");
        assert!(parse(&implication, &mut symbols).is_err());

        let conjunction = std::iter::repeat("p")
            .take(TERM_COUNT)
            .collect::<Vec<_>>()
            .join(" & ");
        assert!(parse(&conjunction, &mut symbols).is_err());

        assert!(symbols.is_empty());
    }

    #[test]
    fn independently_limits_recursive_parenthesis_grouping() {
        let mut symbols = SymbolTable::new();
        let at_limit = format!(
            "{}p{}",
            "(".repeat(MAX_GROUPING_DEPTH),
            ")".repeat(MAX_GROUPING_DEPTH)
        );
        parse(&at_limit, &mut symbols).expect("grouping at the recursion limit");

        let over_limit = format!(
            "{}p{}",
            "(".repeat(MAX_GROUPING_DEPTH + 1),
            ")".repeat(MAX_GROUPING_DEPTH + 1)
        );
        let error = parse(&over_limit, &mut symbols).expect_err("grouping exceeds limit");
        assert_eq!(
            error.span,
            Span::new(MAX_GROUPING_DEPTH, MAX_GROUPING_DEPTH + 1)
        );
        assert!(error.message.contains("parenthesis nesting"));
    }
}
