use thiserror::Error;
use crate::tokens::Span;

#[derive(Debug, Error)]
pub enum LexErrorKind {
    #[error("unexpected character '{0}'")]
    UnexpectedCharacter(char),
    #[error("unexpected tab character in indentation")]
    UnexpectedTab,
    #[error("unterminated string literal")]
    UnterminatedString,
    #[error("invalid escape sequence '\\{0}'")]
    InvalidEscape(char),
    #[error("unterminated block comment")]
    UnterminatedBlockComment,
    #[error("inconsistent indentation: expected one of {expected:?}, found {found}")]
    InconsistentIndentation { expected: Vec<usize>, found: usize },
}

#[derive(Debug, Error)]
#[error("{kind} at {span}")]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
}

