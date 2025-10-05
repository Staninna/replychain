use replychain_lexer::lex;
use replychain_parser::{ast, parse};

#[test]
fn parse_else_if_chain_with_final_else() {
    let source = "@main\n> if a\n    > say \"A\"\n> else if b\n    > say \"B\"\n> else if c\n    > say \"C\"\n> else\n    > say \"Z\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let thread = &parsed.threads[0];
    assert_eq!(thread.body.replies.len(), 1);
    let mut cur = match &thread.body.replies[0] {
        ast::Reply::Statement(stmt) => stmt.clone(),
        _ => panic!("expected statement"),
    };
    // if a
    match &cur.kind { Some(ast::StatementKind::If { then_block, else_block, .. }) => {
        assert_eq!(then_block.as_ref().unwrap().replies.len(), 1);
        // else if b nested
        let nested = else_block.as_ref().unwrap();
        assert_eq!(nested.replies.len(), 1);
        cur = match &nested.replies[0] { ast::Reply::Statement(s) => s.clone(), _ => panic!("expected nested if") };
    } _ => panic!("expected if") }
    match &cur.kind { Some(ast::StatementKind::If { then_block, else_block, .. }) => {
        assert_eq!(then_block.as_ref().unwrap().replies.len(), 1);
        // else if c nested
        let nested = else_block.as_ref().unwrap();
        assert_eq!(nested.replies.len(), 1);
        cur = match &nested.replies[0] { ast::Reply::Statement(s) => s.clone(), _ => panic!("expected nested if") };
    } _ => panic!("expected if") }
    match &cur.kind { Some(ast::StatementKind::If { then_block, else_block, .. }) => {
        assert_eq!(then_block.as_ref().unwrap().replies.len(), 1);
        // final else body attached here
        let final_else = else_block.as_ref().unwrap();
        assert_eq!(final_else.replies.len(), 1);
        match &final_else.replies[0] { ast::Reply::Statement(s) => assert_eq!(s.head.text(), "say \"Z\""), _ => panic!("expected statement") }
    } _ => panic!("expected if") }
}

#[test]
fn parse_else_if_without_final_else() {
    let source = "@main\n> if a\n    > say \"A\"\n> else if b\n    > say \"B\"\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let thread = &parsed.threads[0];
    assert_eq!(thread.body.replies.len(), 1);
    match &thread.body.replies[0] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::If { then_block, else_block, .. }) => {
                assert_eq!(then_block.as_ref().unwrap().replies.len(), 1);
                let nested = else_block.as_ref().unwrap();
                assert_eq!(nested.replies.len(), 1);
                match &nested.replies[0] { ast::Reply::Statement(s) => match &s.kind { Some(ast::StatementKind::If { then_block, else_block, .. }) => {
                    assert_eq!(then_block.as_ref().unwrap().replies.len(), 1);
                    assert!(else_block.is_none());
                } _ => panic!("expected nested if") }, _ => panic!("expected statement") }
            }
            _ => panic!("expected if"),
        },
        _ => panic!("expected statement"),
    }
}

#[test]
fn parse_while_loop() {
    let source = "@main\n> while x < 10 && y != 0\n    > say x\n";
    let tokens = lex(source).expect("lexing failed");
    let parsed = parse(&tokens).expect("parse failed");
    let thread = &parsed.threads[0];
    assert_eq!(thread.body.replies.len(), 1);
    match &thread.body.replies[0] {
        ast::Reply::Statement(stmt) => match &stmt.kind {
            Some(ast::StatementKind::While { cond }) => {
                assert!(cond.repr.contains("x < 10"));
                assert!(cond.repr.contains("y != 0") || cond.repr.contains("y ! = 0"));
                let body = stmt.body.as_ref().expect("while needs body");
                assert_eq!(body.replies.len(), 1);
            }
            other => panic!("expected while, got {:?}", other),
        },
        _ => panic!("expected statement"),
    }
}
