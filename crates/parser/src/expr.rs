use crate::ast;
use replychain_lexer::{Keyword, NumberLiteral, Span, Token, TokenKind};

pub(crate) fn token_to_string(token: &Token) -> String {
    match &token.kind {
        TokenKind::Identifier(text) => text.clone(),
        TokenKind::StringLiteral(text) => format!("\"{}\"", text),
        TokenKind::NumberLiteral(NumberLiteral::Int(text)) => text.clone(),
        TokenKind::NumberLiteral(NumberLiteral::Float(text)) => text.clone(),
        TokenKind::Keyword(keyword) => format!("{:?}", keyword).to_lowercase(),
        TokenKind::BooleanLiteral(value) => value.to_string(),
        TokenKind::At => "@".into(),
        TokenKind::Reply => ">".into(),
        TokenKind::Colon => ":".into(),
        TokenKind::Comma => ",".into(),
        TokenKind::Dot => ".".into(),
        TokenKind::Hash => "#".into(),
        TokenKind::Equals => "=".into(),
        TokenKind::Plus => "+".into(),
        TokenKind::Minus => "-".into(),
        TokenKind::Star => "*".into(),
        TokenKind::Slash => "/".into(),
        TokenKind::Percent => "%".into(),
        TokenKind::Bang => "!".into(),
        TokenKind::Less => "<".into(),
        TokenKind::LessEq => "<=".into(),
        TokenKind::Greater => ">".into(),
        TokenKind::GreaterEq => ">=".into(),
        TokenKind::EqEq => "==".into(),
        TokenKind::NotEq => "!=".into(),
        TokenKind::AndAnd => "&&".into(),
        TokenKind::OrOr => "||".into(),
        TokenKind::LParen => "(".into(),
        TokenKind::RParen => ")".into(),
        TokenKind::LBrace => "{".into(),
        TokenKind::RBrace => "}".into(),
        TokenKind::LBracket => "[".into(),
        TokenKind::RBracket => "]".into(),
        TokenKind::ThinArrow => "->".into(),
        TokenKind::ThickArrow => "->>".into(),
        TokenKind::Newline => "\\n".into(),
        TokenKind::Indent(width) => format!("<indent:{}>", width),
        TokenKind::Dedent(width) => format!("<dedent:{}>", width),
        TokenKind::Eof => "<eof>".into(),
    }
}

pub(crate) fn expr_from_tokens(tokens: &[Token]) -> Option<ast::Expr> {
    if tokens.is_empty() {
        return None;
    }
    let start = tokens.first().map(|t| t.span.start).unwrap_or(0);
    let end = tokens.last().map(|t| t.span.end).unwrap_or(start);
    let repr = tokens
        .iter()
        .map(token_to_string)
        .collect::<Vec<_>>()
        .join(" ");
    Some(ast::Expr {
        repr,
        span: Span::new(start, end),
    })
}

pub(crate) fn parse_statement_kind_from_tokens(tokens: &[Token]) -> Option<ast::StatementKind> {
    match tokens.first()?.kind.clone() {
        TokenKind::Keyword(Keyword::Say) => {
            let expr_tokens = if tokens.len() > 1 { &tokens[1..] } else { &[] };
            let expr = expr_from_tokens(expr_tokens).unwrap_or(ast::Expr {
                repr: String::new(),
                span: tokens.first().unwrap().span,
            });
            Some(ast::StatementKind::Say(expr))
        }
        TokenKind::Keyword(Keyword::Return) => {
            let expr_tokens = if tokens.len() > 1 { &tokens[1..] } else { &[] };
            let value = expr_from_tokens(expr_tokens);
            Some(ast::StatementKind::Return(value))
        }
        TokenKind::Keyword(Keyword::Let) => {
            let mut idx = 1usize;
            let mut is_mut = false;
            if let Some(tok) = tokens.get(idx) {
                if matches!(tok.kind, TokenKind::Keyword(Keyword::Mut)) {
                    is_mut = true;
                    idx += 1;
                }
            }
            let name = match tokens.get(idx) {
                Some(Token {
                    kind: TokenKind::Identifier(s),
                    ..
                }) => s.clone(),
                _ => return Some(ast::StatementKind::Raw),
            };
            idx += 1;

            // Optional type annotation
            let mut ty: Option<ast::TypeExpr> = None;
            if let Some(tok) = tokens.get(idx) {
                if matches!(tok.kind, TokenKind::Colon) {
                    idx += 1;
                    let slice = &tokens[idx..];
                    if !slice.is_empty() {
                        if let Ok((rest, texpr)) = super::type_expr(slice) {
                            let consumed = slice.len() - rest.len();
                            ty = Some(texpr);
                            idx += consumed;
                        }
                    }
                }
            }

            // Optional initializer
            let mut value: Option<ast::Expr> = None;
            if let Some(tok) = tokens.get(idx) {
                if matches!(tok.kind, TokenKind::Equals) {
                    idx += 1;
                    let expr_tokens = &tokens[idx..];
                    value = expr_from_tokens(expr_tokens);
                }
            }

            Some(ast::StatementKind::Let {
                name,
                mutable: is_mut,
                ty,
                value,
            })
        }
        TokenKind::Keyword(Keyword::If) => {
            let cond_tokens = if tokens.len() > 1 { &tokens[1..] } else { &[] };
            let cond = expr_from_tokens(cond_tokens).unwrap_or(ast::Expr {
                repr: String::new(),
                span: tokens.first().unwrap().span,
            });
            Some(ast::StatementKind::If {
                cond,
                then_block: None,
                else_block: None,
            })
        }
        TokenKind::Keyword(Keyword::Loop) => Some(ast::StatementKind::Loop),
        TokenKind::Keyword(Keyword::While) => {
            let cond_tokens = if tokens.len() > 1 { &tokens[1..] } else { &[] };
            let cond = expr_from_tokens(cond_tokens).unwrap_or(ast::Expr {
                repr: String::new(),
                span: tokens.first().unwrap().span,
            });
            Some(ast::StatementKind::While { cond })
        }
        TokenKind::Keyword(Keyword::Break) => Some(ast::StatementKind::Break),
        TokenKind::Keyword(Keyword::Continue) => Some(ast::StatementKind::Continue),
        TokenKind::Keyword(Keyword::Each) => {
            // expect: each <identifier> in <expr>
            let mut idx = 1usize;
            let item = match tokens.get(idx) {
                Some(Token { kind: TokenKind::Identifier(s), .. }) => {
                    idx += 1;
                    s.clone()
                }
                _ => return Some(ast::StatementKind::Raw),
            };
            // find 'in'
            if let Some(Token { kind: TokenKind::Keyword(Keyword::In), .. }) = tokens.get(idx) {
                idx += 1;
                let expr_tokens = &tokens[idx..];
                let iterable = expr_from_tokens(expr_tokens).unwrap_or(ast::Expr { repr: String::new(), span: tokens.first().unwrap().span });
                Some(ast::StatementKind::Each { item, iterable })
            } else {
                Some(ast::StatementKind::Raw)
            }
        }
        TokenKind::Keyword(Keyword::Else) => Some(ast::StatementKind::Else),
        _ => Some(ast::StatementKind::Raw),
    }
}
