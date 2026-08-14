//! Lexer for TinyLogic's propositional formula syntax.

use std::fmt;

/// A half-open UTF-8 byte range in the original source string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub const fn len(self) -> usize {
        self.end - self.start
    }

    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// A lexical token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    True,
    False,
    Identifier(String),
    Not,
    And,
    Or,
    Implies,
    Iff,
    LeftParen,
    RightParen,
    End,
}

impl TokenKind {
    /// A human-readable description suitable for diagnostics.
    pub fn description(&self) -> String {
        match self {
            Self::True => "'true'".to_owned(),
            Self::False => "'false'".to_owned(),
            Self::Identifier(name) => format!("identifier '{name}'"),
            Self::Not => "'!'".to_owned(),
            Self::And => "'&'".to_owned(),
            Self::Or => "'|'".to_owned(),
            Self::Implies => "'->'".to_owned(),
            Self::Iff => "'<->'".to_owned(),
            Self::LeftParen => "'('".to_owned(),
            Self::RightParen => "')'".to_owned(),
            Self::End => "end of input".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "lex error at bytes {}..{}: {}",
            self.span.start, self.span.end, self.message
        )
    }
}

impl std::error::Error for LexError {}

/// A single-pass lexer over a UTF-8 source string.
///
/// Variable names use the deliberately small, portable grammar
/// `[A-Za-z_][A-Za-z0-9_]*`. The reserved lower-case names `true` and `false`
/// are constants. The iterator emits one final [`TokenKind::End`] token.
pub struct Lexer<'a> {
    source: &'a str,
    offset: usize,
    emitted_end: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            offset: 0,
            emitted_end: false,
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.source[self.offset..].chars().next() {
            if !ch.is_whitespace() {
                break;
            }
            self.offset += ch.len_utf8();
        }
    }

    fn token(&mut self, kind: TokenKind, width: usize) -> Token {
        let start = self.offset;
        self.offset += width;
        Token {
            kind,
            span: Span::new(start, self.offset),
        }
    }

    fn identifier(&mut self) -> Token {
        let start = self.offset;
        let rest = &self.source[start..];
        let mut width = 0;

        for ch in rest.chars() {
            if !(ch.is_ascii_alphanumeric() || ch == '_') {
                break;
            }
            width += ch.len_utf8();
        }

        self.offset += width;
        let text = &self.source[start..self.offset];
        let kind = match text {
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            _ => TokenKind::Identifier(text.to_owned()),
        };

        Token {
            kind,
            span: Span::new(start, self.offset),
        }
    }

    fn latex_alias(&mut self) -> Result<Token, LexError> {
        let start = self.offset;
        // Every supported alias is an ASCII control word beginning with one
        // literal backslash. Consume the complete word before deciding so a
        // near miss such as `\negative` is not split into a valid alias plus
        // an identifier.
        self.offset += 1;
        while let Some(ch) = self.source[self.offset..].chars().next() {
            if !ch.is_ascii_alphabetic() {
                break;
            }
            self.offset += ch.len_utf8();
        }

        let alias = &self.source[start..self.offset];
        let kind = match alias {
            "\\neg" | "\\lnot" => TokenKind::Not,
            "\\land" | "\\wedge" => TokenKind::And,
            "\\lor" | "\\vee" => TokenKind::Or,
            "\\to" | "\\rightarrow" => TokenKind::Implies,
            "\\leftrightarrow" => TokenKind::Iff,
            "\\top" => TokenKind::True,
            "\\bot" => TokenKind::False,
            _ => {
                return Err(LexError {
                    span: Span::new(start, self.offset),
                    message: format!("unsupported LaTeX-style alias '{alias}'"),
                });
            }
        };
        Ok(Token {
            kind,
            span: Span::new(start, self.offset),
        })
    }

    fn next_result(&mut self) -> Result<Token, LexError> {
        self.skip_whitespace();

        if self.offset == self.source.len() {
            self.emitted_end = true;
            return Ok(Token {
                kind: TokenKind::End,
                span: Span::new(self.offset, self.offset),
            });
        }

        let rest = &self.source[self.offset..];
        if rest.starts_with("<->") {
            return Ok(self.token(TokenKind::Iff, 3));
        }
        if rest.starts_with("->") {
            return Ok(self.token(TokenKind::Implies, 2));
        }
        if rest.starts_with('\\') {
            return self.latex_alias();
        }

        let ch = rest
            .chars()
            .next()
            .expect("non-empty source remainder must contain a character");
        let token = match ch {
            '!' => self.token(TokenKind::Not, 1),
            '¬' => self.token(TokenKind::Not, ch.len_utf8()),
            '&' => self.token(TokenKind::And, 1),
            '∧' => self.token(TokenKind::And, ch.len_utf8()),
            '|' => self.token(TokenKind::Or, 1),
            '∨' => self.token(TokenKind::Or, ch.len_utf8()),
            '→' => self.token(TokenKind::Implies, ch.len_utf8()),
            '↔' => self.token(TokenKind::Iff, ch.len_utf8()),
            '⊤' => self.token(TokenKind::True, ch.len_utf8()),
            '⊥' => self.token(TokenKind::False, ch.len_utf8()),
            '(' => self.token(TokenKind::LeftParen, 1),
            ')' => self.token(TokenKind::RightParen, 1),
            first if first.is_ascii_alphabetic() || first == '_' => self.identifier(),
            invalid => {
                let start = self.offset;
                self.offset += invalid.len_utf8();
                return Err(LexError {
                    span: Span::new(start, self.offset),
                    message: format!("unexpected character '{invalid}'"),
                });
            }
        };

        Ok(token)
    }
}

impl Iterator for Lexer<'_> {
    type Item = Result<Token, LexError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.emitted_end {
            None
        } else {
            Some(self.next_result())
        }
    }
}

/// Tokenize a complete source string, including a final end-of-input token.
pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(source).collect()
}

#[cfg(test)]
mod tests {
    use super::{lex, Span, TokenKind};

    #[test]
    fn recognizes_longest_operators_and_byte_spans() {
        let tokens = lex("p <-> q->!false").expect("valid input");
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind.clone()).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::Identifier("p".to_owned()),
                TokenKind::Iff,
                TokenKind::Identifier("q".to_owned()),
                TokenKind::Implies,
                TokenKind::Not,
                TokenKind::False,
                TokenKind::End,
            ]
        );
        assert_eq!(tokens[1].span, Span::new(2, 5));
        assert_eq!(tokens[3].span, Span::new(7, 9));
    }

    #[test]
    fn reports_invalid_utf8_character_with_byte_span() {
        let error = lex("p & π").expect_err("non-ASCII names are not in the grammar");
        assert_eq!(error.span, Span::new(4, 6));
        assert!(error.message.contains('π'));
    }

    #[test]
    fn unicode_aliases_preserve_exact_utf8_byte_spans() {
        let source = "¬p ∧ (q → ⊤) ↔ ⊥ ∨ p";
        let tokens = lex(source).expect("supported Unicode aliases");
        let kinds = tokens
            .iter()
            .map(|token| token.kind.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Not,
                TokenKind::Identifier("p".to_owned()),
                TokenKind::And,
                TokenKind::LeftParen,
                TokenKind::Identifier("q".to_owned()),
                TokenKind::Implies,
                TokenKind::True,
                TokenKind::RightParen,
                TokenKind::Iff,
                TokenKind::False,
                TokenKind::Or,
                TokenKind::Identifier("p".to_owned()),
                TokenKind::End,
            ]
        );
        for (token_index, symbol) in [
            (0, "¬"),
            (2, "∧"),
            (5, "→"),
            (6, "⊤"),
            (8, "↔"),
            (9, "⊥"),
            (10, "∨"),
        ] {
            let start = source.find(symbol).expect("symbol occurs");
            assert_eq!(
                tokens[token_index].span,
                Span::new(start, start + symbol.len())
            );
        }
    }

    #[test]
    fn limited_latex_aliases_are_exact_control_words() {
        let tokens = lex("\\lnot p \\wedge q \\rightarrow \\top \\leftrightarrow \\bot")
            .expect("supported aliases");
        assert_eq!(tokens[0].kind, TokenKind::Not);
        assert_eq!(tokens[2].kind, TokenKind::And);
        assert_eq!(tokens[4].kind, TokenKind::Implies);
        assert_eq!(tokens[5].kind, TokenKind::True);
        assert_eq!(tokens[6].kind, TokenKind::Iff);
        assert_eq!(tokens[7].kind, TokenKind::False);
        assert_eq!(tokens[4].span, Span::new(17, 28));

        let error = lex("p \\negation q").expect_err("prefix near miss is not accepted");
        assert_eq!(error.span, Span::new(2, 11));
        assert!(error.message.contains("\\negation"));
    }
}
