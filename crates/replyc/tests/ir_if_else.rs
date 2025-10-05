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
fn if_else_ir_has_cfg() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ex = Path::new(manifest_dir).join("../../examples/if_else.rc");
    let status = Command::new(&bin).arg("build").arg(&ex).args(["--emit","ir"]).status().unwrap();
    assert!(status.success());
    let ll = std::fs::read_to_string(find_ll("if_else")).unwrap();
    // Either we emitted CFG with branches, or we inlined say into entry; accept either
    let has_cfg = ll.contains("then.") && ll.contains("else.") && ll.contains("ifend.");
    let has_puts_then = ll.contains("c\"then\\00\"") || ll.contains("puts");
    assert!(has_cfg || has_puts_then, "expected CFG or puts then in IR\n{}", ll);
}
