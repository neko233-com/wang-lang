use std::{fs, path::PathBuf, process::{Command, Output}};
#[allow(dead_code)]
mod support;
struct Scratch(PathBuf);
impl Scratch { fn new() -> Self { Self(support::exclusive_temp_dir("wbc-float32-list")) } }
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home")).args(args).output().unwrap()
}
#[test]
fn float32_list_containers_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/Float32ListContainers.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"float32 list containers passed\n");
    support::wbc_archive(&scratch.0, "main.wang", "float32-list.wanglib");
    let wbc = cli(&scratch.0, &["run", "float32-list.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
}
