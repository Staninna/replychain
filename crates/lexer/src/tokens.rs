use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    At,
    Reply,
    Identifier(String),
    StringLiteral(String),
    NumberLiteral(NumberLiteral),
    BooleanLiteral(bool),
    Keyword(Keyword),
    Colon,
    Comma,
    Dot,
    Hash,
    Equals,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Less,
    LessEq,
    Greater,
    GreaterEq,
    EqEq,
    NotEq,
    AndAnd,
    OrOr,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    ThinArrow,
    ThickArrow,
    Newline,
    Indent(usize),
    Dedent(usize),
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberLiteral {
    Int(String),
    Float(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    If,
    Else,
    Loop,
    Each,
    In,
    Break,
    Continue,
    Spill,
    Case,
    When,
    While,
    Spawn,
    Await,
    Stream,
    Guard,
    Async,
    Detach,
    Cancel,
    Let,
    Mut,
    Borrow,
    Tap,
    Dup,
    Return,
    Oops,
    Say,
    Match,
    Type,
    Trait,
    Pub,
}

