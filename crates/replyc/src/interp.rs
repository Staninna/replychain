use anyhow::{Context, Result};
use replychain_parser::ast;
use crate::util::truthy;

pub fn run_program(p: &ast::Program) -> Result<()> {
    let main = p.threads.iter().find(|t| t.name.segments == vec!["main"]).context("@main not found")?;
    let _ = eval_block(&main.body)?; Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum Value { Unit, Text(String) }

fn eval_block(b: &ast::Block) -> Result<Value> {
    let mut last = Value::Unit; for r in &b.replies { last = match r { ast::Reply::Empty(_) => Value::Unit, ast::Reply::NestedThread(_) => Value::Unit, ast::Reply::Statement(s) => eval_stmt(s)?, }; } Ok(last)
}

fn eval_stmt(s: &ast::Statement) -> Result<Value> {
    match &s.kind {
        Some(ast::StatementKind::Say(expr)) => { println!("{}", expr.repr); Ok(Value::Unit) }
        Some(ast::StatementKind::Return(expr)) => { if let Some(e) = expr { Ok(Value::Text(e.repr.clone())) } else { Ok(Value::Unit) } }
        Some(ast::StatementKind::Let { .. }) => Ok(Value::Unit),
        Some(ast::StatementKind::If { cond, then_block, else_block }) => { if truthy(&cond.repr) { if let Some(b) = then_block { eval_block(b) } else { Ok(Value::Unit) } } else if let Some(b) = else_block { eval_block(b) } else { Ok(Value::Unit) } }
        Some(ast::StatementKind::Else) => Ok(Value::Unit),
        Some(ast::StatementKind::Loop) => Ok(Value::Unit),
        Some(ast::StatementKind::While { cond }) => { if truthy(&cond.repr) { if let Some(b) = &s.body { let _ = eval_block(b)?; } } Ok(Value::Unit) }
        Some(ast::StatementKind::Each { .. }) => Ok(Value::Unit),
        Some(ast::StatementKind::Break) => Ok(Value::Unit),
        Some(ast::StatementKind::Continue) => Ok(Value::Unit),
        Some(ast::StatementKind::Raw) | None => { println!("{}", s.head.text()); if let Some(b) = &s.body { let _ = eval_block(b)?; } Ok(Value::Unit) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replychain_lexer::lex;
    use replychain_parser::parse;

    #[test]
    fn run_simple_program() {
        let src = "@main\n> say \"hi\"\n> if true\n    > say \"ok\"\n> return done\n";
        let tokens = lex(src).unwrap();
        let program = parse(&tokens).unwrap();
        let ret = run_program(&program);
        assert!(ret.is_ok());
    }
}

