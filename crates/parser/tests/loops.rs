use replychain_lexer::lex;
use replychain_parser::{ast, parse};

#[test]
fn parse_loop_with_body_and_break_continue() {
    let source = "@main\n> loop\n    > say \"tick\"\n    > break\n    > continue\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let replies = &parsed.threads[0].body.replies;
    assert_eq!(replies.len(), 1);
    match &replies[0] {
        ast::Reply::Statement(stmt) => {
            assert!(matches!(stmt.kind, Some(ast::StatementKind::Loop)));
            let body = stmt.body.as_ref().expect("loop should have body");
            assert_eq!(body.replies.len(), 3);
            // say "tick"
            match &body.replies[0] {
                ast::Reply::Statement(s) => assert!(matches!(s.kind, Some(ast::StatementKind::Say(_)))),
                _ => panic!("expected statement"),
            }
            // break
            match &body.replies[1] {
                ast::Reply::Statement(s) => assert!(matches!(s.kind, Some(ast::StatementKind::Break))),
                _ => panic!("expected statement"),
            }
            // continue
            match &body.replies[2] {
                ast::Reply::Statement(s) => assert!(matches!(s.kind, Some(ast::StatementKind::Continue))),
                _ => panic!("expected statement"),
            }
        }
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_each_in_loop() {
    let source = "@main\n> each item in items\n    > say item\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let replies = &parsed.threads[0].body.replies;
    assert_eq!(replies.len(), 1);
    match &replies[0] {
        ast::Reply::Statement(stmt) => {
            match &stmt.kind {
                Some(ast::StatementKind::Each { item, iterable }) => {
                    assert_eq!(item, "item");
                    assert!(iterable.repr.contains("items"));
                }
                other => panic!("expected each, got {:?}", other),
            }
            let body = stmt.body.as_ref().expect("each should have body");
            assert_eq!(body.replies.len(), 1);
        }
        _ => panic!("expected statement"),
    }
}

