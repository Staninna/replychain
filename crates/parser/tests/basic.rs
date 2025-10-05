use replychain_lexer::lex;
use replychain_parser::{ast, parse};

#[test]
fn parse_simple_thread() {
    let source = "@main\n> say \"hi\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    assert_eq!(parsed.threads.len(), 1);
    let thread = &parsed.threads[0];
    assert_eq!(thread.name.segments, vec!["main"]);
    assert_eq!(thread.body.replies.len(), 1);
}

#[test]
fn parse_thread_with_nested_reply() {
    let source = "@main\n> if true\n    > say \"hi\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let thread = &parsed.threads[0];
    assert_eq!(thread.body.replies.len(), 1);
    match &thread.body.replies[0] {
        ast::Reply::Statement(stmt) => {
            assert_eq!(stmt.head.tokens.join(" "), "if true");
            match &stmt.kind {
                Some(ast::StatementKind::If { then_block, .. }) => {
                    assert_eq!(then_block.as_ref().map(|b| b.replies.len()).unwrap_or(0), 1);
                }
                other => panic!("expected If, got {:?}", other),
            }
        }
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_nested_thread_inside_reply() {
    let source = "@std\n> @io\n    > say \"hi\"\n> say \"done\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    assert_eq!(parsed.threads.len(), 1);
    let thread = &parsed.threads[0];
    assert_eq!(thread.name.segments, vec!["std"]);
    assert_eq!(thread.body.replies.len(), 2);
    match &thread.body.replies[0] {
        ast::Reply::NestedThread(nested) => {
            assert_eq!(nested.name.segments, vec!["io"]);
            assert_eq!(nested.body.replies.len(), 1);
        }
        other => panic!("expected NestedThread, got {:?}", other),
    }
    match &thread.body.replies[1] {
        ast::Reply::Statement(stmt) => {
            assert_eq!(stmt.head.tokens.join(" "), "say \"done\"");
        }
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_if_else_folding() {
    let source = "@main\n> if true\n    > say \"then\"\n> else\n    > say \"else\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let thread = &parsed.threads[0];
    assert_eq!(thread.body.replies.len(), 1);
    match &thread.body.replies[0] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::If {
                then_block,
                else_block,
                ..
            }) => {
                assert!(then_block.as_ref().map(|b| b.replies.len()).unwrap_or(0) == 1);
                assert!(else_block.as_ref().map(|b| b.replies.len()).unwrap_or(0) == 1);
            }
            other => panic!("expected If, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_thread_with_signature() {
    let source = "@foo(bar: Int, baz: List[Int]) -> String\n> return";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    assert_eq!(parsed.threads.len(), 1);
    let t = &parsed.threads[0];
    let sig = t.signature.as_ref().expect("signature expected");
    assert_eq!(sig.parameters.len(), 2);
    assert_eq!(sig.parameters[0].name, "bar");
    assert_eq!(sig.parameters[0].ty.as_ref().unwrap().repr, "Int");
    assert_eq!(sig.parameters[1].name, "baz");
    assert_eq!(sig.parameters[1].ty.as_ref().unwrap().repr, "List [ Int ]");
    assert_eq!(sig.return_type.as_ref().unwrap().repr, "String");
}

#[test]
fn parse_two_threads_top_level() {
    let source = "@a\n> say \"one\"\n@b\n> say \"two\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    assert_eq!(parsed.threads.len(), 2);
    assert_eq!(parsed.threads[0].name.segments, vec!["a"]);
    assert_eq!(parsed.threads[1].name.segments, vec!["b"]);
}

#[test]
fn parse_empty_reply_and_statement() {
    let source = "@main\n>\n> say \"x\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let replies = &parsed.threads[0].body.replies;
    assert_eq!(replies.len(), 2);
    assert!(matches!(replies[0], ast::Reply::Empty(_)));
    match &replies[1] {
        ast::Reply::Statement(stmt) => {
            assert!(matches!(stmt.kind, Some(ast::StatementKind::Say(_))));
        }
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_let_and_return_variants() {
    let source = "@main\n> let mut x: Int = 42\n> let y = \"s\"\n> return\n> return 1\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let replies = &parsed.threads[0].body.replies;
    assert_eq!(replies.len(), 4);
    // let mut x: Int = 42
    match &replies[0] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::Let { name, mutable, ty, value }) => {
                assert_eq!(name, "x");
                assert_eq!(*mutable, true);
                assert_eq!(ty.as_ref().unwrap().repr, "Int");
                assert!(value.as_ref().unwrap().repr.contains("42"));
            }
            other => panic!("expected let, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
    // let y = "s"
    match &replies[1] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::Let { name, mutable, ty, value }) => {
                assert_eq!(name, "y");
                assert_eq!(*mutable, false);
                assert!(ty.is_none());
                assert!(value.as_ref().unwrap().repr.contains("\"s\""));
            }
            other => panic!("expected let, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
    // return
    match &replies[2] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::Return(v)) => assert!(v.is_none()),
            other => panic!("expected return, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
    // return 1
    match &replies[3] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::Return(v)) => {
                assert!(v.as_ref().unwrap().repr.contains("1"));
            }
            other => panic!("expected return, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
}

