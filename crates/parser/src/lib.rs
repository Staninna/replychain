use nom::error::ParseError as NomParseError;
use nom::{
    combinator::opt,
    error::ErrorKind,
    multi::{many0, many1, many_till, separated_list0, separated_list1},
    sequence::{preceded, tuple},
    Err as NomErr, IResult,
};
use replychain_lexer::{Span, Token, TokenKind};

pub mod ast;
pub mod error;
mod expr;
use crate::error::{ParseError, ParseErrorKind, TokenKindExpectation, TokenKindRepresentation};
use crate::expr::{parse_statement_kind_from_tokens, token_to_string};

// error types imported above as needed

type Input<'a> = &'a [Token];
type PResult<'a, T> = IResult<Input<'a>, T, ParseError>;

fn resolve<'a, T>(
    result: PResult<'a, T>,
    fallback_span: Span,
) -> Result<(Input<'a>, T), ParseError> {
    match result {
        Ok(value) => Ok(value),
        Err(NomErr::Error(err)) | Err(NomErr::Failure(err)) => Err(err),
        Err(NomErr::Incomplete(_)) => Err(ParseError {
            kind: ParseErrorKind::UnexpectedEof,
            span: fallback_span,
        }),
    }
}

pub fn parse(tokens: &[Token]) -> Result<ast::Program, ParseError> {
    let fallback_span = tokens.last().map(|t| t.span).unwrap_or(Span::new(0, 0));
    let (rest, program) = resolve(program(tokens), fallback_span)?;
    let (rest, _) = resolve(expect_kind(TokenKind::Eof)(rest), fallback_span)?;
    if rest.is_empty() {
        Ok(program)
    } else {
        let span = rest.first().map(|t| t.span).unwrap_or(Span::new(0, 0));
        Err(ParseError {
            kind: ParseErrorKind::UnexpectedToken {
                expected: vec![TokenKindExpectation::Token(TokenKind::Eof)],
                found: rest
                    .first()
                    .map(|t| TokenKindRepresentation(t.kind.clone())),
            },
            span,
        })
    }
}

// ParseError for nom implemented in error.rs

fn program<'a>(input: Input<'a>) -> PResult<'a, ast::Program> {
    let (mut rest, _) = skip_newlines(input)?;
    let mut threads = Vec::new();
    loop {
        match rest.split_first() {
            Some((tok, _)) if matches!(tok.kind, TokenKind::At) => match thread(rest) {
                Ok((next, th)) => {
                    threads.push(th);
                    let (next, _) = skip_newlines(next)?;
                    rest = next;
                }
                Err(e) => return Err(e),
            },
            _ => break,
        }
    }
    Ok((rest, ast::Program { threads }))
}

fn thread<'a>(input: Input<'a>) -> PResult<'a, ast::Thread> {
    let (input, at_token) = expect_kind(TokenKind::At)(input)?;
    let (input, name) = thread_name(input)?;
    let mut rest = input;
    let signature = if matches!(rest.first().map(|t| &t.kind), Some(TokenKind::LParen)) {
        let (next, sig) = parse_signature(rest)?;
        rest = next;
        Some(sig)
    } else {
        None
    };
    let (rest_after_newline, _) = newline(rest)?;

    let (rest, body) = match rest_after_newline.split_first() {
        Some((token, _)) => match &token.kind {
            TokenKind::Indent(width) => {
                let (after_indent, _) = expect_indent(rest_after_newline)?;
                let (after_block, block) = block(after_indent, Some(*width))?;
                (after_block, block)
            }
            TokenKind::Reply | TokenKind::Newline => block(rest_after_newline, None)?,
            TokenKind::Eof => {
                return Err(NomErr::Error(ParseError {
                    kind: ParseErrorKind::MissingBody,
                    span: at_token.span,
                }))
            }
            _ => {
                return Err(NomErr::Error(ParseError {
                    kind: ParseErrorKind::UnexpectedToken {
                        expected: vec![TokenKindExpectation::AnyReply],
                        found: Some(TokenKindRepresentation(token.kind.clone())),
                    },
                    span: token.span,
                }))
            }
        },
        None => {
            return Err(NomErr::Error(ParseError {
                kind: ParseErrorKind::MissingBody,
                span: at_token.span,
            }))
        }
    };

    let span = Span::new(at_token.span.start, body.span.end);
    Ok((
        rest,
        ast::Thread {
            name,
            signature,
            body,
            span,
        },
    ))
}

fn block<'a>(input: Input<'a>, indent_width: Option<usize>) -> PResult<'a, ast::Block> {
    let (rest0, _) = skip_newlines(input)?;
    let span_start = rest0.first().map(|t| t.span.start).unwrap_or(0);

    // Parser for a single reply preceded by optional newlines
    let item = |i| {
        let (mut i2, _) = skip_newlines(i)?;
        if indent_width.is_none() {
            // In flat blocks, skip any dedents/newlines from nested closures
            while let Some((tok, rest)) = i2.split_first() {
                match tok.kind {
                    TokenKind::Dedent(_) | TokenKind::Newline => {
                        i2 = rest;
                        continue;
                    }
                    _ => break,
                }
            }
        } else {
            // In indented blocks, if we're at a Dedent, signal termination to many_till
            if let Some((tok, _)) = i2.split_first() {
                if matches!(tok.kind, TokenKind::Dedent(_)) {
                    return Err(NomErr::Error(ParseError::from_error_kind(i2, ErrorKind::Tag)));
                }
            }
        }
        reply(i2)
    };

    // Terminator differs for indented vs top-level blocks
    let (rest_after, (replies, term_end_opt)) = match indent_width {
        Some(w) => {
            // Consume the matching dedent as terminator (skip any newlines first)
            let term = |i: Input<'a>| {
                let (i2, _) = skip_newlines(i)?;
                let (rest, ded) = expect_kind(TokenKind::Dedent(w))(i2)?;
                Ok((rest, Some(ded.span.end)))
            };
            many_till(item, term)(rest0)?
        }
        None => {
            // Terminate when we peek a boundary token: '@' or Eof (do not consume),
            // or consume any pending Dedent tokens that close nested blocks.
            let term = |i: Input<'a>| {
                let (mut j, _) = skip_newlines(i)?;
                match j.split_first() {
                    Some((t, _)) => match t.kind {
                        TokenKind::At | TokenKind::Eof => Ok((i, None)),
                        TokenKind::Dedent(_) => {
                            // consume all consecutive dedents and newlines
                            let mut last_end = t.span.end;
                            while let Some((tok, rest2)) = j.split_first() {
                                match tok.kind {
                                    TokenKind::Dedent(_) => {
                                        last_end = tok.span.end;
                                        j = rest2;
                                    }
                                    TokenKind::Newline => {
                                        j = rest2;
                                    }
                                    _ => break,
                                }
                            }
                            Ok((j, Some(last_end)))
                        }
                        _ => Err(NomErr::Error(ParseError::from_error_kind(
                            i,
                            ErrorKind::Tag,
                        ))),
                    },
                    None => Ok((i, None)),
                }
            };
            many_till(item, term)(rest0)?
        }
    };

    // Fold else/else-if blocks into preceding if statements
    let mut folded: Vec<ast::Reply> = Vec::new();
    let mut idx = 0usize;
    while idx < replies.len() {
        match &replies[idx] {
            ast::Reply::Statement(stmt) => {
                if let Some(ast::StatementKind::If { .. }) = &stmt.kind {
                    // Start a working copy of this if-statement
                    let mut top_if = stmt.clone();
                    // Promote inline body to then_block if present
                    if let Some(ast::StatementKind::If { ref mut then_block, .. }) = top_if.kind
                    {
                        if top_if.body.is_some() {
                            *then_block = top_if.body.clone();
                            top_if.body = None;
                        }
                    }

                    // We'll iteratively chain else-if and final else
                    let mut current_if_span_end = top_if.span.end;

                    let mut lookahead = idx + 1;
                    // Collect chained else-if parts and optional final else body
                    struct ElseIfPart { cond: ast::Expr, body: Option<ast::Block>, span: Span, head_span: Span, head_tokens: Vec<String> }
                    let mut else_ifs: Vec<ElseIfPart> = Vec::new();
                    let mut final_else: Option<ast::Block> = None;
                    while lookahead < replies.len() {
                        match &replies[lookahead] {
                            ast::Reply::Statement(next_stmt) => {
                                if matches!(next_stmt.kind, Some(ast::StatementKind::Else)) {
                                    let is_else_if = {
                                        let h = &next_stmt.head.tokens;
                                        h.len() >= 2 && h[0] == "else" && h[1] == "if"
                                    };
                                    if is_else_if {
                                        let cond_tokens = next_stmt.head.tokens.iter().skip(2).cloned().collect::<Vec<_>>();
                                        let cond_text = cond_tokens.join(" ");
                                        let cond = ast::Expr { repr: cond_text, span: next_stmt.head.span };
                                        else_ifs.push(ElseIfPart { cond, body: next_stmt.body.clone(), span: next_stmt.span, head_span: next_stmt.head.span, head_tokens: cond_tokens });
                                        current_if_span_end = current_if_span_end.max(next_stmt.span.end);
                                        lookahead += 1;
                                        continue;
                                    } else {
                                        final_else = next_stmt.body.clone();
                                        let end = next_stmt
                                            .body
                                            .as_ref()
                                            .map(|b| b.span.end)
                                            .unwrap_or(next_stmt.span.end);
                                        current_if_span_end = current_if_span_end.max(end);
                                        lookahead += 1;
                                        break;
                                    }
                                } else {
                                    break;
                                }
                            }
                            _ => break,
                        }
                    }

                    // Build nested else-if chain from collected parts (right-associative)
                    let mut chain_block: Option<ast::Block> = final_else.clone();
                    for part in else_ifs.into_iter().rev() {
                        let stmt = ast::Statement {
                            head: ast::ReplyHead { tokens: {
                                let mut v = Vec::with_capacity(1 + part.head_tokens.len());
                                v.push("if".to_string());
                                v.extend(part.head_tokens);
                                v
                            }, span: part.head_span },
                            body: None,
                            kind: Some(ast::StatementKind::If { cond: part.cond, then_block: part.body.clone(), else_block: chain_block.clone() }),
                            span: part.span,
                        };
                        chain_block = Some(ast::Block { replies: vec![ast::Reply::Statement(stmt)], span: part.span });
                    }

                    // Attach chain to the top if
                    if let Some(ast::StatementKind::If { ref mut else_block, .. }) = top_if.kind {
                        *else_block = chain_block;
                    }

                    // Update span to include any chained elses
                    top_if.span.end = current_if_span_end.max(top_if.span.end);
                    folded.push(ast::Reply::Statement(top_if));
                    idx = lookahead;
                    continue;
                }
                // Not an if: pass through
                folded.push(ast::Reply::Statement(stmt.clone()));
                idx += 1;
            }
            other => {
                folded.push(other.clone());
                idx += 1;
            }
        }
    }

    let mut last_end = span_start;
    for r in &folded {
        last_end = reply_span_end(r).max(last_end);
    }
    if let Some(end) = term_end_opt {
        last_end = last_end.max(end);
    }

    Ok((
        rest_after,
        ast::Block {
            replies: folded,
            span: Span::new(span_start, last_end),
        },
    ))
}

fn reply<'a>(input: Input<'a>) -> PResult<'a, ast::Reply> {
    // Leading '>'
    let (rest_after_reply, reply_token) = expect_kind(TokenKind::Reply)(input)?;

    // Attempt nested thread variant first
    if let Some((next, nested)) = try_parse_nested_thread(rest_after_reply, reply_token.span.start)?
    {
        return Ok((next, nested));
    }

    // Accumulate head tokens with many0 over non-structural tokens
    let head_start = reply_token.span.start;
    let token_head = |i: Input<'a>| match i.split_first() {
        Some((tok, rest)) => match tok.kind {
            TokenKind::Newline | TokenKind::Eof | TokenKind::Indent(_) | TokenKind::Dedent(_) => {
                Err(NomErr::Error(ParseError::from_error_kind(
                    i,
                    ErrorKind::Tag,
                )))
            }
            _ => Ok((rest, tok.clone())),
        },
        None => Err(NomErr::Error(ParseError::from_error_kind(
            i,
            ErrorKind::Eof,
        ))),
    };
    let (mut rest, head_parts) = many0(token_head)(rest_after_reply)?;
    let head_tokens: Vec<String> = head_parts.iter().map(token_to_string).collect();
    let head_end = head_parts
        .last()
        .map(|t| t.span.end)
        .unwrap_or(reply_token.span.end);

    let mut span_end = head_end;
    let mut body = None;
    if let Some((tok, next)) = rest.split_first() {
        if matches!(tok.kind, TokenKind::Newline) {
            // consume the newline and optionally an indented body
            rest = next;
            if let Some((indent_tok, after_indent)) = rest.split_first() {
                if let TokenKind::Indent(width) = indent_tok.kind {
                    let (after_block, blk) = block(after_indent, Some(width))?;
                    span_end = blk.span.end;
                    body = Some(blk);
                    rest = after_block;
                }
            }
        }
    }

    if head_tokens.is_empty() && body.is_none() {
        return Ok((rest, ast::Reply::Empty(reply_token.span)));
    }

    let head = ast::ReplyHead {
        tokens: head_tokens,
        span: Span::new(head_start, head_end),
    };
    let mut kind = parse_statement_kind_from_tokens(&head_parts);
    let final_end = body.as_ref().map(|b| b.span.end).unwrap_or(span_end);
    // If statement: promote inline body to then_block for structured AST
    if let Some(ast::StatementKind::If { .. }) = kind {
        if let Some(ast::StatementKind::If { ref mut then_block, .. }) = kind {
            *then_block = body.clone();
        }
    }
    let stmt = ast::Statement {
        head,
        body,
        kind,
        span: Span::new(reply_token.span.start, final_end),
    };
    Ok((rest, ast::Reply::Statement(stmt)))
}

fn try_parse_nested_thread<'a>(
    input: Input<'a>,
    reply_start: usize,
) -> Result<Option<(Input<'a>, ast::Reply)>, NomErr<ParseError>> {
    let mut rest = input;
    match rest.split_first() {
        Some((tok, next)) if matches!(tok.kind, TokenKind::At) => {
            rest = next;
            let (rest_after_name, name) = thread_name(rest)?;
            let (rest_after_sig, signature) = match rest_after_name.first().map(|t| &t.kind) {
                Some(TokenKind::LParen) => {
                    let (n, sig) = parse_signature(rest_after_name)?;
                    (n, Some(sig))
                }
                _ => (rest_after_name, None),
            };
            let (rest_after_nl, _) = newline(rest_after_sig)?;
            let (after_indent, indent_tok) = expect_indent(rest_after_nl)?;
            let width = match indent_tok.kind {
                TokenKind::Indent(w) => w,
                _ => unreachable!(),
            };
            let (after_block, body) = block(after_indent, Some(width))?;
            let thread = ast::Thread {
                name,
                signature,
                body,
                span: Span::new(reply_start, 0),
            };
            let thread_end = thread.body.span.end;
            let thread = ast::Thread {
                span: Span::new(reply_start, thread_end),
                ..thread
            };
            Ok(Some((after_block, ast::Reply::NestedThread(thread))))
        }
        _ => Ok(None),
    }
}

fn thread_name<'a>(input: Input<'a>) -> PResult<'a, ast::ThreadName> {
    // identifier ('.' identifier)*
    let (rest, parts) = separated_list1(|i| expect_kind(TokenKind::Dot)(i), identifier)(input)?;
    let span_start = parts.first().map(|p| p.span.start).unwrap_or(0);
    let span_end = parts.last().map(|p| p.span.end).unwrap_or(span_start);
    let segments = parts.into_iter().map(|p| p.text).collect();
    Ok((
        rest,
        ast::ThreadName {
            segments,
            span: Span::new(span_start, span_end),
        },
    ))
}

fn parse_signature<'a>(input: Input<'a>) -> PResult<'a, ast::Signature> {
    let (rest, (lparen, (params, rparen))) = tuple((
        expect_kind(TokenKind::LParen),
        tuple((
            separated_list0(|i| expect_kind(TokenKind::Comma)(i), parameter),
            expect_kind(TokenKind::RParen),
        )),
    ))(input)?;
    let (rest, ret) = opt(preceded(
        |i| expect_kind(TokenKind::ThinArrow)(i),
        type_expr,
    ))(rest)?;
    let end = ret.as_ref().map(|t| t.span.end).unwrap_or(rparen.span.end);
    Ok((
        rest,
        ast::Signature {
            parameters: params,
            return_type: ret,
            span: Span::new(lparen.span.start, end),
        },
    ))
}

fn parameter<'a>(input: Input<'a>) -> PResult<'a, ast::Parameter> {
    let (rest, ident) = identifier(input)?;
    let (rest, ty) = opt(preceded(|i| expect_kind(TokenKind::Colon)(i), type_expr))(rest)?;
    let end = ty.as_ref().map(|t| t.span.end).unwrap_or(ident.span.end);
    Ok((
        rest,
        ast::Parameter {
            name: ident.text,
            ty,
            span: Span::new(ident.span.start, end),
        },
    ))
}

fn type_expr<'a>(input: Input<'a>) -> PResult<'a, ast::TypeExpr> {
    fn type_token<'a>(input: Input<'a>) -> PResult<'a, (String, Span)> {
        match input.split_first() {
            Some((token, rest)) => match &token.kind {
                TokenKind::Identifier(_)
                | TokenKind::Dot
                | TokenKind::LBracket
                | TokenKind::RBracket => Ok((rest, (token_to_string(token), token.span))),
                _ => Err(NomErr::Error(
                    <ParseError as NomParseError<Input>>::from_error_kind(input, ErrorKind::Tag),
                )),
            },
            None => Err(NomErr::Error(
                <ParseError as NomParseError<Input>>::from_error_kind(input, ErrorKind::Eof),
            )),
        }
    }

    let start = input.first().map(|t| t.span.start).unwrap_or(0);
    let (rest, parts) = many1(type_token)(input)?;
    let end = parts.last().map(|(_, s)| s.end).unwrap_or(start);
    let repr = parts
        .into_iter()
        .map(|(s, _)| s)
        .collect::<Vec<_>>()
        .join(" ");
    Ok((
        rest,
        ast::TypeExpr {
            repr,
            span: Span::new(start, end),
        },
    ))
}

fn identifier<'a>(input: Input<'a>) -> PResult<'a, IdentifierToken> {
    match input.split_first() {
        Some((token, rest)) => match &token.kind {
            TokenKind::Identifier(text) => Ok((
                rest,
                IdentifierToken {
                    text: text.clone(),
                    span: token.span,
                },
            )),
            _ => Err(NomErr::Error(ParseError {
                kind: ParseErrorKind::UnexpectedToken {
                    expected: vec![TokenKindExpectation::Identifier],
                    found: Some(TokenKindRepresentation(token.kind.clone())),
                },
                span: token.span,
            })),
        },
        None => Err(NomErr::Error(ParseError {
            kind: ParseErrorKind::UnexpectedEof,
            span: Span::new(0, 0),
        })),
    }
}

fn skip_newlines<'a>(input: Input<'a>) -> PResult<'a, ()> {
    let (rest, _) = many0(newline)(input)?;
    Ok((rest, ()))
}

fn newline<'a>(input: Input<'a>) -> PResult<'a, Token> {
    expect_kind(TokenKind::Newline)(input)
}

fn expect_indent<'a>(input: Input<'a>) -> PResult<'a, Token> {
    match input.split_first() {
        Some((token, rest)) => match token.kind {
            TokenKind::Indent(_) => Ok((rest, token.clone())),
            _ => Err(NomErr::Error(ParseError {
                kind: ParseErrorKind::UnexpectedToken {
                    expected: vec![TokenKindExpectation::Token(TokenKind::Indent(0))],
                    found: Some(TokenKindRepresentation(token.kind.clone())),
                },
                span: token.span,
            })),
        },
        None => Err(NomErr::Error(ParseError {
            kind: ParseErrorKind::UnexpectedEof,
            span: Span::new(0, 0),
        })),
    }
}

fn expect_kind<'a>(expected: TokenKind) -> impl Fn(Input<'a>) -> PResult<'a, Token> {
    move |input: Input<'a>| match input.split_first() {
        Some((token, rest)) => {
            if token.kind == expected {
                Ok((rest, token.clone()))
            } else {
                Err(NomErr::Error(ParseError {
                    kind: ParseErrorKind::UnexpectedToken {
                        expected: vec![TokenKindExpectation::Token(expected.clone())],
                        found: Some(TokenKindRepresentation(token.kind.clone())),
                    },
                    span: token.span,
                }))
            }
        }
        None => Err(NomErr::Error(ParseError {
            kind: ParseErrorKind::UnexpectedEof,
            span: Span::new(0, 0),
        })),
    }
}

fn reply_span_end(reply: &ast::Reply) -> usize {
    match reply {
        ast::Reply::Statement(stmt) => stmt.span.end,
        ast::Reply::NestedThread(thread) => thread.span.end,
        ast::Reply::Empty(span) => span.end,
    }
}

#[derive(Debug, Clone)]
struct IdentifierToken {
    text: String,
    span: Span,
}

// helper fns moved to expr.rs

// tests moved to integration tests in crates/parser/tests
