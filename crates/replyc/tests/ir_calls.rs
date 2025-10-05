use std::path::Path;
use std::process::Command;

fn bin_path() -> String {
    std::env::var("CARGO_BIN_EXE_replyc").unwrap_or_else(|_| {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        Path::new(manifest_dir).join("../../target/debug/replyc").to_string_lossy().into_owned()
    })
}

#[test]
fn signature_build_contains_thread_call() {
    let bin = bin_path();
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let example = Path::new(manifest_dir).join("../../examples/signature.rc");
    let status = Command::new(&bin)
        .arg("build")
        .arg(&example)
        .args(["--emit", "ir"])
        .status()
        .expect("run replyc build");
    assert!(status.success());
    let out_ws = Path::new(manifest_dir).join("../../target/replyc/signature/out.ll");
    let out_crate = Path::new(manifest_dir).join("target/replyc/signature/out.ll");
    let out = if out_ws.is_file() { out_ws } else { out_crate };
    let ll = std::fs::read_to_string(&out).expect("read ll");
    assert!(ll.contains("define void @_thread_greet()"), "missing greet function in IR\n{}", ll);
    assert!(ll.contains("call void @_thread_greet()"), "missing call to greet in IR\n{}", ll);
}
