use std::path::Path;
use std::fs;
use replychain_lexer::lex;
use replychain_parser::parse;

fn example(path: &str) -> String {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let p = Path::new(manifest).join("../../").join(path);
    fs::read_to_string(p).expect("read example")
}

#[test]
fn parse_else_if_example() {
    let src = example("examples/else_if.rc");
    let tokens = lex(&src).expect("lex");
    let _program = parse(&tokens).expect("parse");
}

#[test]
fn parse_if_else_example() {
    let src = example("examples/if_else.rc");
    let tokens = lex(&src).expect("lex");
    let _program = parse(&tokens).expect("parse");
}

