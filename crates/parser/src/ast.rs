use crate::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub threads: Vec<Thread>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thread {
    pub name: ThreadName,
    pub signature: Option<Signature>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThreadName {
    pub segments: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub parameters: Vec<Parameter>,
    pub return_type: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub repr: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub replies: Vec<Reply>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Statement(Statement),
    NestedThread(Thread),
    Empty(Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub head: ReplyHead,
    pub body: Option<Block>,
    pub kind: Option<StatementKind>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatementKind {
    Say(Expr),
    Return(Option<Expr>),
    Let {
        name: String,
        mutable: bool,
        ty: Option<TypeExpr>,
        value: Option<Expr>,
    },
    If {
        cond: Expr,
        then_block: Option<Block>,
        else_block: Option<Block>,
    },
    While {
        cond: Expr,
    },
    Loop,
    Break,
    Continue,
    Each {
        item: String,
        iterable: Expr,
    },
    Else,
    Raw,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplyHead {
    pub tokens: Vec<String>,
    pub span: Span,
}

impl ReplyHead {
    pub fn text(&self) -> String {
        self.tokens.join(" ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub repr: String,
    pub span: Span,
}
