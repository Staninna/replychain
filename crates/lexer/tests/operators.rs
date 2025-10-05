use replychain_lexer::{lex, TokenKind};

#[test]
fn lex_while_condition_with_operators() {
    let source = "@main\n> while x > 1 && y <= 3 || z == 0\n    > say \"ok\"\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::At,
            TokenKind::Identifier("main".into()),
            TokenKind::Newline,
            TokenKind::Reply,
            TokenKind::Keyword(replychain_lexer::Keyword::While),
            TokenKind::Identifier("x".into()),
            TokenKind::Greater,
            TokenKind::NumberLiteral(replychain_lexer::NumberLiteral::Int("1".into())),
            TokenKind::AndAnd,
            TokenKind::Identifier("y".into()),
            TokenKind::LessEq,
            TokenKind::NumberLiteral(replychain_lexer::NumberLiteral::Int("3".into())),
            TokenKind::OrOr,
            TokenKind::Identifier("z".into()),
            TokenKind::EqEq,
            TokenKind::NumberLiteral(replychain_lexer::NumberLiteral::Int("0".into())),
            TokenKind::Newline,
            TokenKind::Indent(4),
            TokenKind::Reply,
            TokenKind::Keyword(replychain_lexer::Keyword::Say),
            TokenKind::StringLiteral("ok".into()),
            TokenKind::Newline,
            TokenKind::Dedent(4),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lex_not_and_not_eq_variants() {
    let source = "@main\n> while !done || a != b\n    > say \"tick\"\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    // Spot check the key sequence around the condition
    assert!(kinds.contains(&TokenKind::Bang));
    assert!(kinds.contains(&TokenKind::OrOr));
    assert!(kinds.contains(&TokenKind::NotEq));
}

#[test]
fn lex_reply_vs_greater_context() {
    let source = "> say \"top\"\n@main\n> while x > 0\n    > say \"in\"\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    // The very first '>' must be a Reply
    assert_eq!(kinds[0], TokenKind::Reply);
    // The '>' inside the while condition must be Greater, not Reply
    assert!(kinds.windows(3).any(|w| matches!(w, [TokenKind::Identifier(_), TokenKind::Greater, TokenKind::NumberLiteral(_)])));
}
