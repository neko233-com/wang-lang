use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-payload-enum-float32"))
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
fn float32_payload_enum_matches_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/PayloadEnumFloat32.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"float32 payload enum passed\n");

    support::wbc_archive(&scratch.0, "main.wang", "float32.wanglib");
    let wbc = cli(&scratch.0, &["run", "float32.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native_test = cli(
        &scratch.0,
        &["test", "main.wang", "--strict", "--native"],
    );
    assert!(native_test.status.success(), "{native_test:?}");
}
