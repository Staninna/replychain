use std::fmt;

use nom::error::ErrorKind;
use replychain_lexer::{Span, Token, TokenKind};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ParseErrorKind {
    #[error("unexpected end of file")]
    UnexpectedEof,
    #[error("unexpected token {found:?}, expected {expected:?}")]
    UnexpectedToken {
        expected: Vec<TokenKindExpectation>,
        found: Option<TokenKindRepresentation>,
    },
    #[error("invalid indentation: found dedent {found}, expected {expected}")]
    InvalidDedent { expected: usize, found: usize },
    #[error("thread must contain replies")]
    MissingBody,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenKindRepresentation(pub TokenKind);

impl fmt::Display for TokenKindRepresentation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKindExpectation {
    Token(TokenKind),
    AnyReply,
    Newline,
    Identifier,
}

#[derive(Debug, Error, Clone, PartialEq)]
#[error("{kind} at {span}")]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub span: Span,
}

// Allow nom combinators to produce our custom error from tokens input
impl nom::error::ParseError<&[Token]> for ParseError {
    fn from_error_kind(input: &[Token], _kind: ErrorKind) -> Self {
        let span = input.first().map(|t| t.span).unwrap_or(Span::new(0, 0));
        let found = input
            .first()
            .map(|t| TokenKindRepresentation(t.kind.clone()));
        ParseError {
            kind: ParseErrorKind::UnexpectedToken {
                expected: vec![],
                found,
            },
            span,
        }
    }

    fn append(_input: &[Token], _kind: ErrorKind, other: Self) -> Self {
        other
    }
}
