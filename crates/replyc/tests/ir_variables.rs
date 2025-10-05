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
fn variables_ir_gen() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ex = Path::new(manifest_dir).join("../../examples/variables.rc");
    let status = Command::new(&bin).arg("build").arg(&ex).args(["--emit","ir"]).status().unwrap();
    assert!(status.success());
    let ll = std::fs::read_to_string(find_ll("variables")).unwrap();
    assert!(ll.contains("alloca i64"), "expected alloca\n{}", ll);
    assert!(ll.contains("store i64 10"), "expected store\n{}", ll);
    assert!(ll.contains("load i64"), "expected load\n{}", ll);
}

