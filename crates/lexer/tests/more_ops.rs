use replychain_lexer::{lex, NumberLiteral, TokenKind};

#[test]
fn ge_at_line_start_is_operator_not_reply() {
    // Edge-case: a line beginning with ">=" should be tokenized as GreaterEq, not Reply
    let source = ">= 1\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::GreaterEq,
            TokenKind::NumberLiteral(NumberLiteral::Int("1".into())),
            TokenKind::Newline,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn operators_inside_replies_with_indentation() {
    let source = "@main\n> while true\n    > say x >= 1\n    > say y > 2\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    // Ensure both >= and > appear as operators in body lines
    assert!(kinds.windows(2).any(|w| matches!(w, [TokenKind::Identifier(_), TokenKind::GreaterEq])));
    assert!(kinds.windows(2).any(|w| matches!(w, [TokenKind::Identifier(_), TokenKind::Greater])));
}

#[test]
fn comments_with_operators_in_conditions() {
    let source = "@main\n> while x/*c*/>=/*c*/1 && y // eol\n    > say \"ok\"\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    // Around the while condition: x >= 1 && y (with comments in between)
    let mut saw = (false, false, false);
    for w in kinds.windows(2) {
        match w {
            [TokenKind::Identifier(_), TokenKind::GreaterEq] => saw.0 = true,
            [TokenKind::NumberLiteral(_), TokenKind::AndAnd] => saw.1 = true,
            [TokenKind::AndAnd, TokenKind::Identifier(_)] => saw.2 = true,
            _ => {}
        }
    }
    assert!(saw.0 && saw.1 && saw.2);
    // Ensure newline terminated the // comment
    assert!(kinds.contains(&TokenKind::Newline));
}

#[test]
fn negative_numbers_and_operator_sequence() {
    let source = "@main\n> say -1 + 2 * -3\n";
    let tokens = lex(source).expect("lexing failed");
    let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind.clone()).collect();
    // Expect: Reply, Say, Minus, 1, Plus, 2, Star, Minus, 3 ...
    let idx = kinds.iter().position(|k| matches!(k, TokenKind::Keyword(_))).unwrap();
    let slice = &kinds[idx+1..];
    assert!(matches!(slice[0], TokenKind::Minus));
    assert!(matches!(slice[1], TokenKind::NumberLiteral(NumberLiteral::Int(_))));
    assert!(matches!(slice[2], TokenKind::Plus));
    assert!(matches!(slice[3], TokenKind::NumberLiteral(NumberLiteral::Int(_))));
    assert!(matches!(slice[4], TokenKind::Star));
    assert!(matches!(slice[5], TokenKind::Minus));
    assert!(matches!(slice[6], TokenKind::NumberLiteral(NumberLiteral::Int(_))));
}
