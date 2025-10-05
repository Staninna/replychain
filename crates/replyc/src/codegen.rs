use anyhow::Result;
use replychain_parser::ast;
use std::collections::{HashMap, HashSet};
use crate::util::{encode_cstring, unquote};

pub fn emit_llvm_module(p: &ast::Program) -> Result<String> {
    let mut cg = Codegen::new();
    cg.emit_prelude();
    // Emit functions for all threads (including nested)
    let mut seen = HashSet::new();
    for t in &p.threads {
        cg.emit_thread_recursive(t, &mut seen)?;
    }
    // Entry point calls @_thread_main if present
    cg.emit_entry(p);
    Ok(cg.finish())
}

struct Codegen {
    globals: Vec<String>,
    fns: Vec<String>,
    string_pool: HashMap<String, (String, usize)>,
    next_str_id: usize,
    next_block_id: usize,
}

impl Codegen {
    fn new() -> Self {
        Self { globals: Vec::new(), fns: Vec::new(), string_pool: HashMap::new(), next_str_id: 0, next_block_id: 0 }
    }

    fn emit_prelude(&mut self) {
        self.fns.push("declare i32 @puts(i8*)\n\n".to_string());
    }

    fn intern_cstring(&mut self, s: &str) -> (String, usize) {
        if let Some((name, len)) = self.string_pool.get(s) { return (name.clone(), *len); }
        let name = format!("@.str{}", self.next_str_id); self.next_str_id += 1;
        let encoded = encode_cstring(s); let len = encoded.len() + 1;
        let global = format!("{} = private unnamed_addr constant [{} x i8] c\"{}\00\", align 1\n", name, len, encoded);
        self.globals.push(global); self.string_pool.insert(s.to_string(), (name.clone(), len)); (name, len)
    }

    fn thread_fn_name(name: &ast::ThreadName) -> String {
        let mangled = name.segments.join("_");
        format!("@_thread_{}", mangled)
    }

    fn emit_thread_recursive(&mut self, t: &ast::Thread, seen: &mut HashSet<String>) -> Result<()> {
        let fname = Self::thread_fn_name(&t.name);
        if !seen.insert(fname.clone()) {
            return Ok(());
        }
        // Build function body separately to avoid borrowing self twice
        let start_id = self.next_block_id;
        let mut fg = FuncGen::new_void(fname.clone(), start_id);
        fg.emit_label("entry".to_string());
        {
            // emit statements referencing only &mut fg and &mut self (string pool)
            let body = &t.body;
            self.emit_block(&mut fg, body)?;
        }
        fg.ensure_terminated();
        let (fn_text, new_id) = fg.finish_with_id();
        self.next_block_id = new_id;
        self.fns.push(fn_text);
        // Recurse into nested threads to emit functions
        for r in &t.body.replies {
            if let ast::Reply::NestedThread(nt) = r { self.emit_thread_recursive(nt, seen)?; }
        }
        Ok(())
    }

    fn emit_entry(&mut self, p: &ast::Program) {
        let mut s = String::new();
        s.push_str("define i32 @main() {\n");
        s.push_str("entry:\n");
        if let Some(main) = p.threads.iter().find(|t| t.name.segments == vec!["main"]) {
            let fname = Self::thread_fn_name(&main.name);
            s.push_str(&format!("  call void {}()\n", fname));
        }
        s.push_str("  ret i32 0\n}\n");
        self.fns.push(s);
    }

    fn emit_block(&mut self, fg: &mut FuncGen, b: &ast::Block) -> Result<()> {
        for r in &b.replies {
            match r {
                ast::Reply::Empty(_) => {} // do nothing
                ast::Reply::NestedThread(_) => {} // do nothing
                ast::Reply::Statement(s) => self.emit_stmt(fg, s)?,
            }
        }
        Ok(())
    }

    fn emit_stmt(&mut self, fg: &mut FuncGen, s: &ast::Statement) -> Result<()> {
        match &s.kind {
            Some(ast::StatementKind::Say(expr)) => {
                if let Some(text) = unquote(&expr.repr) {
                    let (g, n) = self.intern_cstring(&text); let tmp = fg.tmp();
                    fg.emit(&format!("  %{} = call i32 @puts(i8* getelementptr inbounds ([{} x i8], [{} x i8]* {}, i64 0, i64 0))", tmp, n, n, g));
                }
                Ok(())
            }
            Some(ast::StatementKind::Let { name, value, .. }) => {
                // just i64 for now
                let ptr = fg.tmp();
                fg.emit(&format!("  %{} = alloca i64, align 8", ptr));
                fg.variables.insert(name.clone(), format!("%{}", ptr));
                if let Some(val_expr) = value {
                    let val_node = parse_cond(&val_expr.repr);
                    let val_reg = emit_node_to_i64(fg, &val_node);
                    fg.emit(&format!("  store i64 {}, i64* %{}, align 8", val_reg, ptr));
                }
                Ok(())
            }
            Some(ast::StatementKind::If { cond, then_block, else_block }) => {
                let then_label = fg.new_block_label("then");
                let else_label = fg.new_block_label("else");
                let merge_label = fg.new_block_label("ifend");
                let c = lower_cond_to_i1(fg, &cond.repr);
                fg.emit(&format!("  br i1 {}, label %{}, label %{}", c, then_label, else_label));
                fg.emit_label(then_label.clone());
                if let Some(tb) = then_block { self.emit_block(fg, tb)?; }
                fg.emit(&format!("  br label %{}", merge_label));
                fg.emit_label(else_label.clone());
                if let Some(eb) = else_block { self.emit_block(fg, eb)?; }
                fg.emit(&format!("  br label %{}", merge_label));
                fg.emit_label(merge_label);
                Ok(())
            }
            Some(ast::StatementKind::While { cond }) => {
                let cond_label = fg.new_block_label("while.cond");
                let body_label = fg.new_block_label("while.body");
                let end_label = fg.new_block_label("while.end");
                fg.emit(&format!("  br label %{}", cond_label));
                fg.emit_label(cond_label.clone());
                let c = lower_cond_to_i1(fg, &cond.repr);
                fg.emit(&format!("  br i1 {}, label %{}, label %{}", c, body_label, end_label));
                fg.emit_label(body_label.clone());
                fg.push_loop(cond_label.clone(), end_label.clone());
                if let Some(b) = &s.body { self.emit_block(fg, b)?; }
                fg.pop_loop();
                fg.emit(&format!("  br label %{}", cond_label));
                fg.emit_label(end_label);
                Ok(())
            }
            Some(ast::StatementKind::Break) => { if let Some(lbl) = fg.cur_break() { fg.emit(&format!("  br label %{}", lbl)); fg.mark_terminated(); } Ok(()) }
            Some(ast::StatementKind::Continue) => { if let Some(lbl) = fg.cur_continue() { fg.emit(&format!("  br label %{}", lbl)); fg.mark_terminated(); } Ok(()) }
            Some(ast::StatementKind::Raw) | None => {
                if let Some(target) = lower_call_target(&s.head) {
                    fg.emit(&format!("  call void {}()", target));
                }
                if let Some(b) = &s.body { self.emit_block(fg, b)?; }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn finish(self) -> String {
        let mut s = String::new();
        s.push_str("; ModuleID = 'replyc'\n");
        for g in self.globals { s.push_str(&g); }
        s.push_str("\n");
        for f in self.fns { s.push_str(&f); }
        s
    }
}

struct FuncGen {
    name: String,
    code: String,
    next_block_id: usize,
    terminated: bool,
    loop_stack: Vec<(String, String)>, // (continue->cond, break->end)
    tmp_id: usize,
    variables: HashMap<String, String>, // var name -> ptr
}

impl FuncGen {
    fn new_void(name: String, next_block_id: usize) -> Self {
        Self { name, code: String::new(), next_block_id, terminated: false, loop_stack: Vec::new(), tmp_id: 0, variables: HashMap::new() }
    }
    fn emit(&mut self, line: &str) { self.code.push_str(line); self.code.push('\n'); }
    fn emit_label(&mut self, label: String) { self.code.push_str(&format!("{}:\n", label)); self.terminated = false; }
    fn new_block_label(&mut self, prefix: &str) -> String { let id = self.next_block_id; self.next_block_id += 1; format!("{}.{}", prefix, id) }
    fn tmp(&mut self) -> String { let id = self.tmp_id; self.tmp_id += 1; format!("t{}", id) }
    fn push_loop(&mut self, cont: String, brk: String) { self.loop_stack.push((cont, brk)); }
    fn pop_loop(&mut self) { let _ = self.loop_stack.pop(); }
    fn cur_break(&self) -> Option<String> { self.loop_stack.last().map(|(_, b)| b.clone()) }
    fn cur_continue(&self) -> Option<String> { self.loop_stack.last().map(|(c, _)| c.clone()) }
    fn mark_terminated(&mut self) { self.terminated = true; }
    fn ensure_terminated(&mut self) { if !self.terminated { self.emit("  ret void"); self.terminated = true; } self.code.push_str("}\n"); }
    fn finish_with_id(self) -> (String, usize) { (format!("define void {}() {{\n{}", self.name, self.code), self.next_block_id) }
}

fn lower_cond_to_i1(fg: &mut FuncGen, repr: &str) -> String {
    let node = parse_cond(repr);
    emit_node_to_i1(fg, &node)
}

// Condition parsing: mini-language of ||, &&, comparisons, and integer/bool literals.
#[derive(Clone, Debug, PartialEq)]
enum Tok { Or, And, Eq, Ne, Lt, Le, Gt, Ge, Add, Sub, Mul, Div, LParen, RParen, Bool(bool), Int(i64), Ident(String) }
#[derive(Clone, Debug)]
enum Node { Bool(bool), Int(i64), Ident(String), Or(Box<Node>, Box<Node>), And(Box<Node>, Box<Node>), Cmp(&'static str, Box<Node>, Box<Node>), Add(Box<Node>, Box<Node>), Sub(Box<Node>, Box<Node>), Mul(Box<Node>, Box<Node>), Div(Box<Node>, Box<Node>) }

fn lex_cond(s: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    for w in s.split_whitespace() {
        let t = match w {
            "||" => Tok::Or,
            "&&" => Tok::And,
            "==" => Tok::Eq,
            "!=" => Tok::Ne,
            "<=" => Tok::Le,
            ">=" => Tok::Ge,
            "<" => Tok::Lt,
            ">" => Tok::Gt,
            "+" => Tok::Add,
            "-" => Tok::Sub,
            "*" => Tok::Mul,
            "/" => Tok::Div,
            "(" => Tok::LParen,
            ")" => Tok::RParen,
            "true" => Tok::Bool(true),
            "false" => Tok::Bool(false),
            _ => {
                if let Ok(v) = w.parse::<i64>() { Tok::Int(v) } else { Tok::Ident(w.to_string()) }
            }
        };
        toks.push(t);
    }
    toks
}

struct CondParser { toks: Vec<Tok>, i: usize }
impl CondParser {
    fn peek(&self) -> Option<&Tok> { self.toks.get(self.i) }
    fn eat(&mut self) { self.i += 1; }
    fn parse(&mut self) -> Node { self.parse_or() }
    fn parse_or(&mut self) -> Node {
        let mut n = self.parse_and();
        while matches!(self.peek(), Some(Tok::Or)) { self.eat(); let r = self.parse_and(); n = Node::Or(Box::new(n), Box::new(r)); }
        n
    }
    fn parse_and(&mut self) -> Node {
        let mut n = self.parse_cmp();
        while matches!(self.peek(), Some(Tok::And)) { self.eat(); let r = self.parse_cmp(); n = Node::And(Box::new(n), Box::new(r)); }
        n
    }
    fn parse_cmp(&mut self) -> Node {
        let mut n = self.parse_add_sub();
        match self.peek() {
            Some(Tok::Eq) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("eq", Box::new(n), Box::new(r)); }
            Some(Tok::Ne) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("ne", Box::new(n), Box::new(r)); }
            Some(Tok::Lt) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("lt", Box::new(n), Box::new(r)); }
            Some(Tok::Le) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("le", Box::new(n), Box::new(r)); }
            Some(Tok::Gt) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("gt", Box::new(n), Box::new(r)); }
            Some(Tok::Ge) => { self.eat(); let r = self.parse_add_sub(); n = Node::Cmp("ge", Box::new(n), Box::new(r)); }
            _ => {} // no comparison
        }
        n
    }
    fn parse_add_sub(&mut self) -> Node {
        let mut n = self.parse_mul_div();
        loop {
            match self.peek() {
                Some(Tok::Add) => { self.eat(); let r = self.parse_mul_div(); n = Node::Add(Box::new(n), Box::new(r)); }
                Some(Tok::Sub) => { self.eat(); let r = self.parse_mul_div(); n = Node::Sub(Box::new(n), Box::new(r)); }
                _ => break
            }
        }
        n
    }
    fn parse_mul_div(&mut self) -> Node {
        let mut n = self.parse_primary();
        loop {
            match self.peek() {
                Some(Tok::Mul) => { self.eat(); let r = self.parse_primary(); n = Node::Mul(Box::new(n), Box::new(r)); }
                Some(Tok::Div) => { self.eat(); let r = self.parse_primary(); n = Node::Div(Box::new(n), Box::new(r)); }
                _ => break
            }
        }
        n
    }
    fn parse_primary(&mut self) -> Node {
        match self.peek().cloned() {
            Some(Tok::Bool(b)) => { self.eat(); Node::Bool(b) }
            Some(Tok::Int(v)) => { self.eat(); Node::Int(v) }
            Some(Tok::Ident(s)) => { self.eat(); Node::Ident(s) }
            Some(Tok::LParen) => { self.eat(); let n = self.parse_or(); if matches!(self.peek(), Some(Tok::RParen)) { self.eat(); } n }
            _ => { self.eat(); Node::Bool(true) } // unknown tokens default to true
        }
    }
}

fn parse_cond(repr: &str) -> Node {
    let toks = lex_cond(repr);
    let mut p = CondParser { toks, i: 0 };
    p.parse()
}

use self::Node as N;
fn emit_node_to_i1(fg: &mut FuncGen, n: &N) -> String {
    match n {
        N::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
        N::Int(v) => {
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = icmp ne i64 {}, 0", tmp, v));
            format!("%{}", tmp)
        }
        N::Ident(_name) => {
            let i64v = emit_node_to_i64(fg, n);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = icmp ne i64 {}, 0", tmp, i64v));
            format!("%{}", tmp)
        }
        N::Or(a, b) => {
            let la = emit_node_to_i1(fg, a);
            let lb = emit_node_to_i1(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = or i1 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        N::And(a, b) => {
            let la = emit_node_to_i1(fg, a);
            let lb = emit_node_to_i1(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = and i1 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        N::Cmp(op, a, b) => {
            let la = emit_node_to_i64(fg, a);
            let lb = emit_node_to_i64(fg, b);
            let pred = match *op { "eq"=>"eq", "ne"=>"ne", "lt"=>"slt", "le"=>"sle", "gt"=>"sgt", "ge"=>"sge", _=>"ne" };
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = icmp {} i64 {}, {}", tmp, pred, la, lb));
            format!("%{}", tmp)
        }
        N::Add(..) | N::Sub(..) | N::Mul(..) | N::Div(..) => {
            let i64v = emit_node_to_i64(fg, n);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = icmp ne i64 {}, 0", tmp, i64v));
            format!("%{}", tmp)
        }
    }
}

fn emit_node_to_i64(fg: &mut FuncGen, n: &N) -> String {
    match n {
        N::Int(v) => v.to_string(),
        N::Bool(b) => if *b { "1".to_string() } else { "0".to_string() },
        N::Ident(name) => {
            if let Some(ptr) = fg.variables.get(name).cloned() {
                let tmp = fg.tmp();
                fg.emit(&format!("  %{} = load i64, i64* {}, align 8", tmp, &ptr));
                format!("%{}", tmp)
            } else {
                // variable not found, what to do? For now, return 0
                "0".to_string()
            }
        }
        N::Add(a, b) => {
            let la = emit_node_to_i64(fg, a);
            let lb = emit_node_to_i64(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = add nsw i64 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        N::Sub(a, b) => {
            let la = emit_node_to_i64(fg, a);
            let lb = emit_node_to_i64(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = sub nsw i64 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        N::Mul(a, b) => {
            let la = emit_node_to_i64(fg, a);
            let lb = emit_node_to_i64(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = mul nsw i64 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        N::Div(a, b) => {
            let la = emit_node_to_i64(fg, a);
            let lb = emit_node_to_i64(fg, b);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = sdiv i64 {}, {}", tmp, la, lb));
            format!("%{}", tmp)
        }
        // For composite booleans, compute to i1 then zext to i64
        N::Or(..) | N::And(..) | N::Cmp(..) => {
            let i1v = emit_node_to_i1(fg, n);
            let tmp = fg.tmp();
            fg.emit(&format!("  %{} = zext i1 {} to i64", tmp, i1v));
            format!("%{}", tmp)
        }
    }
}

fn lower_call_target(head: &ast::ReplyHead) -> Option<String> {
    let toks = &head.tokens;
    if toks.get(0).map(|s| s.as_str()) != Some("call") { return None; }
    if toks.get(1).map(|s| s.as_str()) != Some("@") { return None; }
    let mut segments: Vec<String> = Vec::new();
    for tok in toks.iter().skip(2) {
        if tok == "." { continue; }
        if tok == "@" { continue; }
        segments.push(tok.clone());
    }
    if segments.is_empty() { return None; }
    Some(format!("@_thread_{}", segments.join("_")))
}