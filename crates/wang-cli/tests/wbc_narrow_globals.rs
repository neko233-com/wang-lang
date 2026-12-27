use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-narrow-globals"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn narrow_globals_match_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/NarrowGlobals.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"narrow globals passed\n");

    support::wbc_archive(&scratch.0, "main.wang", "narrow-globals.wanglib");
    let wbc = cli(&scratch.0, &["run", "narrow-globals.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native = cli(
        &scratch.0,
        &["test", "main.wang", "--strict", "--native"],
    );
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("1 passed"));
}
