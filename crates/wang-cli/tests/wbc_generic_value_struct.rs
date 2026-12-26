use std::{fs, path::PathBuf, process::{Command, Output}};
#[allow(dead_code)]
mod support;
struct Scratch(PathBuf);
impl Scratch { fn new() -> Self { Self(support::exclusive_temp_dir("wbc-generic-value-struct")) } }
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home")).args(args).output().unwrap()
}
#[test]
fn generic_value_structs_match_vm_wbc_and_native() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/GenericValueStruct.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"generic value structs passed\n");
    support::wbc_archive(&scratch.0, "main.wang", "generic-value.wanglib");
    let wbc = cli(&scratch.0, &["run", "generic-value.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
}
