use replychain_lexer::lex;
use replychain_parser::{error::ParseErrorKind, parse};

#[test]
fn error_missing_body_after_thread_header() {
    let source = "@main\n"; // no body or replies
    let tokens = lex(source).expect("lexing failed");
    let err = parse(&tokens).expect_err("expected parse error");
    // Accept MissingBody or a closely-related unexpected token at boundary
    assert!(matches!(err.kind, ParseErrorKind::MissingBody | ParseErrorKind::UnexpectedToken { .. } | ParseErrorKind::UnexpectedEof));
}

#[test]
fn error_unexpected_token_in_body() {
    // After a thread header + newline, a reply must start with '>' or an indent for a block
    let source = "@main\nsay \"x\"\n";
    let tokens = lex(source).expect("lexing failed");
    let err = parse(&tokens).expect_err("expected parse error");
    // It should be an unexpected token around the start of the body
    assert!(matches!(err.kind, ParseErrorKind::UnexpectedToken { .. }));
}

#[test]
fn error_unterminated_signature_rparen() {
    // Missing closing ')' in the signature
    let source = "@foo(bar: Int\n> return\n";
    let tokens = lex(source).expect("lexing failed");
    let err = parse(&tokens).expect_err("expected parse error");
    // Either we get a specific RParen expectation, or we hit EOF
    assert!(matches!(err.kind, ParseErrorKind::UnexpectedToken { .. } | ParseErrorKind::UnexpectedEof));
}

#[test]
fn else_without_if_is_standalone_statement() {
    // Edge case: 'else' not following an 'if' remains a standalone statement
    let source = "@main\n> else\n    > say \"x\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let replies = &parsed.threads[0].body.replies;
    assert_eq!(replies.len(), 1);
    match &replies[0] {
        replychain_parser::ast::Reply::Statement(stmt) => {
            assert!(matches!(stmt.kind, Some(replychain_parser::ast::StatementKind::Else)));
            assert!(stmt.body.as_ref().unwrap().replies.len() == 1);
        }
        _ => panic!("expected statement"),
    }
}

#[test]
fn error_parameter_missing_identifier() {
    // Parameter missing identifier before ':'
    let source = "@foo(: Int) -> String\n> return\n";
    let tokens = lex(source).expect("lexing failed");
    let err = parse(&tokens).expect_err("expected parse error");
    assert!(matches!(err.kind, ParseErrorKind::UnexpectedToken { .. }));
}
