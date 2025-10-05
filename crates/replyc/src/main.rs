use anyhow::{bail, Context, Result};
use replychain_lexer::lex;
use replychain_parser::parse;
use std::env;
use std::fs;

mod util;
mod codegen;
mod interp;
mod build;

fn main() -> Result<()> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() || matches!(args.get(0).map(|s| s.as_str()), Some("-h"|"--help")) {
        print_help();
        return Ok(());
    }
    let cmd = args.remove(0);
    match cmd.as_str() {
        "parse" => cmd_parse(args),
        "run" => cmd_run(args),
        "build" => cmd_build(args),
        "llvm" | "emit-llvm" => cmd_emit_llvm(args),
        "tokens" => cmd_tokens(args),
        _ => { eprintln!("unknown command: {}", cmd); print_help(); bail!("unknown command") }
    }
}

fn print_help() {
    eprintln!("replyc usage:\n  replyc parse <file>\n  replyc run <file> [build flags]  # build+run native if toolchain found, else interpret; set REPLYC_FORCE_INTERP=1 to force interpreter\n  replyc build <file> [-o <out>] [--emit ir|obj|exe] [--no-pie] [--llc PATH] [--clang PATH] [--llc-flags \"...\"] [--clang-flags \"...\"]\n      Hints: set REPLYC_LLC=/path/to/llc and REPLYC_CLANG=/path/to/clang to override toolchain discovery.\n  replyc llvm <file>               # emit LLVM IR to stdout\n  replyc tokens <file>             # debug: dump tokens");
}

fn cmd_parse(args: Vec<String>) -> Result<()> {
    let path = args.get(0).context("parse requires <file>")?;
    let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
    let tokens = lex(&src).context("lexing failed")?;
    let program = parse(&tokens).context("parse failed")?;
    println!("threads: {}", program.threads.len());
    for t in &program.threads {
        println!("@{} (sig: {})", t.name.segments.join("."), if t.signature.is_some() {"yes"} else {"no"});
        println!("  replies: {}", t.body.replies.len());
    }
    Ok(())
}

fn cmd_run(args: Vec<String>) -> Result<()> {
    if has_help(&args) || args.is_empty() {
        eprintln!("usage: replyc run <file> [--emit ir|obj|exe] [-o <out>] [--no-pie] [--llc PATH] [--clang PATH] [--llc-flags \"...\"] [--clang-flags \"...\"]\n       set REPLYC_FORCE_INTERP=1 to force interpreter");
        return Ok(());
    }
    let path = args.get(0).context("run requires <file>")?;
    // Allow forcing interpreter via env
    let force_interp = std::env::var("REPLYC_FORCE_INTERP").ok().map(|v| v != "0" && !v.is_empty()).unwrap_or(false);
    if force_interp {
        let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
        let tokens = lex(&src).context("lexing failed")?;
        let program = parse(&tokens).context("parse failed")?;
        return interp::run_program(&program);
    }
    // parse optional build flags after file
    let mut opts = build::BuildOptions::default();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => { i += 1; opts.out = args.get(i).cloned(); }
            "--emit" => { i += 1; opts.emit = args.get(i).cloned(); }
            "--no-pie" => { opts.no_pie = true; }
            "--llc" => { i += 1; if let Some(p) = args.get(i) { opts.llc_path = Some(std::path::PathBuf::from(p)); } }
            "--clang" => { i += 1; if let Some(p) = args.get(i) { opts.clang_path = Some(std::path::PathBuf::from(p)); } }
            "--llc-flags" => { i += 1; if let Some(s) = args.get(i) { opts.llc_flags.extend(shell_split(s)); } }
            "--clang-flags" => { i += 1; if let Some(s) = args.get(i) { opts.clang_flags.extend(shell_split(s)); } }
            other => { bail!("unknown option: {}", other); }
        }
        i += 1;
    }

    if let Err(e) = build::build_native_with_options(path, &opts) {
        eprintln!("native run unavailable: {}\nfalling back to interpreter", e);
        let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
        let tokens = lex(&src).context("lexing failed")?;
        let program = parse(&tokens).context("parse failed")?;
        return interp::run_program(&program);
    }
    let exe = match opts.out { Some(p) => std::path::PathBuf::from(p), None => build::default_out_exe_path(path) };
    let status = std::process::Command::new(&exe).status().with_context(|| format!("running {:?}", exe))?;
    if !status.success() { bail!("program exited with status {:?}", status.code()); }
    Ok(())
}

fn cmd_emit_llvm(args: Vec<String>) -> Result<()> {
    let path = args.get(0).context("llvm requires <file>")?;
    let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
    let tokens = lex(&src).context("lexing failed")?;
    let program = parse(&tokens).context("parse failed")?;
    let ll = codegen::emit_llvm_module(&program)?;
    println!("{}", ll);
    Ok(())
}

fn cmd_build(args: Vec<String>) -> Result<()> {
    if has_help(&args) || args.is_empty() {
        eprintln!("usage: replyc build <file> [-o <out>] [--emit ir|obj|exe] [--no-pie] [--llc PATH] [--clang PATH] [--llc-flags \"...\"] [--clang-flags \"...\"]");
        return Ok(());
    }
    let path = args.get(0).context("build requires <file>")?;
    let mut opts = build::BuildOptions::default();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => { i += 1; opts.out = args.get(i).cloned(); }
            "--emit" => { i += 1; opts.emit = args.get(i).cloned(); }
            "--no-pie" => { opts.no_pie = true; }
            "--llc" => { i += 1; if let Some(p) = args.get(i) { opts.llc_path = Some(std::path::PathBuf::from(p)); } }
            "--clang" => { i += 1; if let Some(p) = args.get(i) { opts.clang_path = Some(std::path::PathBuf::from(p)); } }
            "--llc-flags" => { i += 1; if let Some(s) = args.get(i) { opts.llc_flags.extend(shell_split(s)); } }
            "--clang-flags" => { i += 1; if let Some(s) = args.get(i) { opts.clang_flags.extend(shell_split(s)); } }
            s => { bail!("unknown option: {}", s); }
        }
        i += 1;
    }
    build::build_native_with_options(path, &opts)
}

fn cmd_tokens(args: Vec<String>) -> Result<()> {
    let path = args.get(0).context("tokens requires <file>")?;
    let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
    let tokens = lex(&src).context("lexing failed")?;
    for t in tokens { println!("{:?} @ {}..{}", t.kind, t.span.start, t.span.end); }
    Ok(())
}

fn shell_split(s: &str) -> Vec<String> {
    // Minimal shell-like splitter supporting single and double quotes and backslash escapes inside double quotes.
    let mut out: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut chars = s.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    while let Some(ch) = chars.next() {
        match ch {
            '\'' if !in_double => {
                in_single = !in_single;
            }
            '"' if !in_single => {
                in_double = !in_double;
            }
            '\\' if in_double => {
                if let Some(next) = chars.next() {
                    buf.push(next);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !buf.is_empty() { out.push(std::mem::take(&mut buf)); }
            }
            c => buf.push(c),
        }
    }
    if !buf.is_empty() { out.push(buf); }
    out
}

fn has_help(args: &[String]) -> bool {
    args.iter().any(|a| a == "-h" || a == "--help")
}
