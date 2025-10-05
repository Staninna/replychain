use std::path::Path;
use std::process::Command;

fn bin_path() -> String {
    std::env::var("CARGO_BIN_EXE_replyc").unwrap_or_else(|_| {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        Path::new(manifest_dir).join("../../target/debug/replyc").to_string_lossy().into_owned()
    })
}

fn find_ll(stem: &str) -> std::path::PathBuf {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ws = Path::new(manifest_dir).join(format!("../../target/replyc/{}/out.ll", stem));
    if ws.is_file() { ws } else { Path::new(manifest_dir).join(format!("target/replyc/{}/out.ll", stem)) }
}

#[test]
fn while_cond_cfg() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ex = Path::new(manifest_dir).join("../../examples/while_cond.rc");
    let status = Command::new(&bin).arg("build").arg(&ex).args(["--emit","ir"]).status().unwrap();
    assert!(status.success());
    let ll = std::fs::read_to_string(find_ll("while_cond")).unwrap();
    assert!(ll.contains("while.cond."), "expected while.cond label\n{}", ll);
    assert!(ll.contains("icmp slt i64 1, 2"), "expected slt
{}", ll);
    assert!(ll.contains("icmp eq i64 0, 0"), "expected eq
{}", ll);
    assert!(ll.contains("and i1"), "expected and
{}", ll);
}

#[test]
fn break_continue_branches() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ex = Path::new(manifest_dir).join("../../examples/while_break_continue.rc");
    let status = Command::new(&bin).arg("build").arg(&ex).args(["--emit","ir"]).status().unwrap();
    assert!(status.success());
    let ll = std::fs::read_to_string(find_ll("while_break_continue")).unwrap();
    assert!(ll.contains("while.end."), "expected while.end label\n{}", ll);
    assert!(ll.contains("while.cond."), "expected while.cond label\n{}", ll);
}

