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
fn arithmetic_ir_gen() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let ex = Path::new(manifest_dir).join("../../examples/arithmetic.rc");
    let status = Command::new(&bin).arg("build").arg(&ex).args(["--emit","ir"]).status().unwrap();
    assert!(status.success());
    let ll = std::fs::read_to_string(find_ll("arithmetic")).unwrap();
    assert!(ll.contains("mul nsw i64 2, 3"), "expected mul\n{}", ll);
    assert!(ll.contains("add nsw i64 2, %t"), "expected add\n{}", ll);
    assert!(ll.contains("sub nsw i64 %t"), "expected sub\n{}", ll);
    assert!(ll.contains("icmp eq i64 %t"), "expected icmp eq\n{}", ll);
}

