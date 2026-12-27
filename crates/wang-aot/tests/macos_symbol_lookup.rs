#![cfg(target_os = "macos")]

use std::{fs, path::Path, process::Command};

#[test]
fn hot_exports_are_thread_local_and_own_their_keys() {
    let dir = std::env::temp_dir().join(format!("wang-symbols-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("probe");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let status = Command::new("cc")
        .args(["-std=gnu11", "-O2", "-Wl,-dead_strip"])
        .arg(root.join("tests/fixtures/macos_symbol_lookup.c"))
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success());
    let ok = Command::new(&exe).current_dir(&dir).output().unwrap();
    let invalid = Command::new(&exe)
        .arg("invalid")
        .current_dir(&dir)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(invalid.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("embedded NUL"));
}
