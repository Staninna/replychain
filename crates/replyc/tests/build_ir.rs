use std::path::Path;
use std::process::Command;

fn bin_path() -> String {
    std::env::var("CARGO_BIN_EXE_replyc").unwrap_or_else(|_| {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        Path::new(manifest_dir).join("../../target/debug/replyc").to_string_lossy().into_owned()
    })
}

#[test]
fn build_ir_outputs_ll_file() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let example = Path::new(manifest_dir).join("../../examples/hello.rc");
    let status = Command::new(&bin)
        .arg("build")
        .arg(example)
        .args(["--emit", "ir"])
        .status()
        .expect("run replyc build");
    assert!(status.success());
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/replyc/hello/out.ll");
    assert!(out.is_file(), "expected {:?} to exist", out);
}
