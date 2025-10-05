use anyhow::{anyhow, bail, Context, Result};
use std::fs;

use replychain_lexer::lex;
use replychain_parser::parse;

use crate::codegen::emit_llvm_module;

pub struct BuildOptions {
    pub out: Option<String>,
    pub emit: Option<String>, // ir|obj|exe
    pub no_pie: bool,
    pub llc_path: Option<std::path::PathBuf>,
    pub clang_path: Option<std::path::PathBuf>,
    pub llc_flags: Vec<String>,
    pub clang_flags: Vec<String>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            out: None,
            emit: None,
            no_pie: false,
            llc_path: None,
            clang_path: None,
            llc_flags: Vec::new(),
            clang_flags: Vec::new(),
        }
    }
}

pub fn build_native(path: &str, out: Option<&str>, emit: Option<&str>) -> Result<()> {
    let mut opts = BuildOptions::default();
    opts.out = out.map(|s| s.to_string());
    opts.emit = emit.map(|s| s.to_string());
    build_native_with_options(path, &opts)
}

pub fn build_native_with_options(path: &str, opts: &BuildOptions) -> Result<()> {
    let src = fs::read_to_string(path).with_context(|| format!("reading {}", path))?;
    let tokens = lex(&src).context("lexing failed")?;
    let program = parse(&tokens).context("parse failed")?;
    let ll = emit_llvm_module(&program)?;

    let emit_kind = opts.emit.as_deref().unwrap_or("exe");
    let out_ll = match opts.out.as_deref() {
        Some(p) if emit_kind == "ir" => std::path::PathBuf::from(p),
        _ => default_out_ll_path(path),
    };
    fs::create_dir_all(out_ll.parent().unwrap()).ok();
    fs::write(&out_ll, ll).with_context(|| format!("writing {:?}", out_ll))?;
    if emit_kind == "ir" { return Ok(()); }

    let llc = opts
        .llc_path
        .clone()
        .or_else(|| which_env("REPLYC_LLC"))
        .or_else(|| which("llc"))
        .with_context(|| "llc not found. Install LLVM tools or set REPLYC_LLC=/path/to/llc")?;
    let clang = opts
        .clang_path
        .clone()
        .or_else(|| which_env("REPLYC_CLANG"))
        .or_else(|| which("clang"))
        .with_context(|| "clang not found. Install Clang or set REPLYC_CLANG=/path/to/clang")?;

    // llc -> .o (PIC for modern toolchains)
    let out_obj = match opts.out.as_deref() {
        Some(p) if emit_kind == "obj" => std::path::PathBuf::from(p),
        _ => default_out_obj_path(path),
    };
    let mut llc_cmd = std::process::Command::new(llc);
    llc_cmd.args(["-filetype=obj", "-relocation-model=pic"]).arg(&out_ll);
    if !opts.llc_flags.is_empty() { llc_cmd.args(&opts.llc_flags); }
    llc_cmd.arg("-o").arg(&out_obj);
    let llc_out = llc_cmd.output().context("running llc")?;
    if !llc_out.status.success() {
        let msg = format!(
            "llc failed with status {:?}\nstdout:\n{}\nstderr:\n{}",
            llc_out.status.code(),
            String::from_utf8_lossy(&llc_out.stdout),
            String::from_utf8_lossy(&llc_out.stderr)
        );
        return Err(anyhow!(msg));
    }
    if emit_kind == "obj" { return Ok(()); }

    // clang link -> exe
    let exe = match opts.out.as_deref() {
        Some(p) if emit_kind == "exe" => std::path::PathBuf::from(p),
        _ => default_out_exe_path(path),
    };
    let mut clang_cmd = std::process::Command::new(clang);
    clang_cmd.arg(&out_obj);
    if opts.no_pie { clang_cmd.arg("-no-pie"); }
    if !opts.clang_flags.is_empty() { clang_cmd.args(&opts.clang_flags); }
    clang_cmd.arg("-o").arg(&exe);
    let clang_out = clang_cmd.output().context("running clang")?;
    if !clang_out.status.success() {
        let msg = format!(
            "clang failed with status {:?}\nstdout:\n{}\nstderr:\n{}",
            clang_out.status.code(),
            String::from_utf8_lossy(&clang_out.stdout),
            String::from_utf8_lossy(&clang_out.stderr)
        );
        return Err(anyhow!(msg));
    }
    Ok(())
}

pub fn default_out_dir(path: &str) -> std::path::PathBuf {
    let mut dir = std::path::PathBuf::from("target/replyc");
    let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("a");
    dir.push(stem);
    dir
}
pub fn default_out_ll_path(path: &str) -> std::path::PathBuf { let mut p = default_out_dir(path); p.push("out.ll"); p }
pub fn default_out_obj_path(path: &str) -> std::path::PathBuf { let mut p = default_out_dir(path); p.push("out.o"); p }
pub fn default_out_exe_path(path: &str) -> std::path::PathBuf { let mut p = default_out_dir(path); p.push("out"); p }

pub fn which(bin: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let full = dir.join(bin);
            if full.is_file() { Some(full) } else { None }
        })
    })
}

fn which_env(var: &str) -> Option<std::path::PathBuf> {
    std::env::var_os(var).map(std::path::PathBuf::from)
}
