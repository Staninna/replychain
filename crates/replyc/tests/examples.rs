use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn examples_dir() -> PathBuf {
    // examples live at workspace_root/examples; this crate is at workspace_root/crates/replyc
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    Path::new(manifest_dir).join("../../examples")
}

#[test]
fn examples_parse_and_run() {
    let bin = env::var("CARGO_BIN_EXE_replyc").unwrap_or_else(|_| {
        // Fallback to target/debug/replyc under workspace target
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let p = Path::new(manifest_dir).join("../../target/debug/replyc");
        p.to_string_lossy().into_owned()
    });
    let dir = examples_dir();
    let entries = fs::read_dir(&dir).expect("read examples dir");
    let mut tested_any = false;
    for e in entries {
        let p = e.expect("dir entry").path();
        if p.extension().and_then(|s| s.to_str()) != Some("rc") { continue; }
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or_default();
        if name.ends_with(".fail.rc") { continue; }
        tested_any = true;
        // parse
        let status = Command::new(&bin)
            .arg("parse")
            .arg(&p)
            .status()
            .expect("run replyc parse");
        assert!(status.success(), "parse failed for {:?}", p);
        // run (native or interpreter) only if file contains @main
        let content = fs::read_to_string(&p).unwrap_or_default();
        if content.contains("@main") {
            // capture stdout
            let mut cmd = Command::new(&bin);
            cmd.env("REPLYC_FORCE_INTERP", "1");
            let out = cmd
                .arg("run")
                .arg(&p)
                .output()
                .expect("run replyc run");
            assert!(out.status.success(), "run failed for {:?}", p);
            // if an expected .out exists, compare normalized lines
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let expected_path = dir.join(format!("{}.out", stem));
            if expected_path.is_file() {
                let expected = fs::read_to_string(&expected_path).expect("read expected .out");
                let actual = String::from_utf8_lossy(&out.stdout).to_string();
                fn norm(s: &str) -> Vec<String> {
                    s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
                }
                let exp = norm(&expected);
                let act = norm(&actual);
                assert_eq!(act, exp, "stdout mismatch for {:?}", p);
            }
        }
    }
    assert!(tested_any, "no example .rc files found to test");
}
