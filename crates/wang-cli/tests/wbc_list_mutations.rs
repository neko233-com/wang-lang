use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-list-mutations"))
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
fn scalar_list_mutations_match_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/ListMutations.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"list mutations passed\n");

    support::wbc_archive(&scratch.0, "main.wang", "list-mutations.wanglib");
    let wbc = cli(&scratch.0, &["run", "list-mutations.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native = cli(
        &scratch.0,
        &["test", "main.wang", "--strict", "--native"],
    );
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("1 passed"));

    let bad = Scratch::new();
    fs::write(
        bad.0.join("main.wang"),
        "fn main() { const xs: List<float32> = [1.5]; const x = xs.RemoveAt(3); Io.Println(x); }\n",
    )
    .unwrap();
    let vm_bad = cli(&bad.0, &["run", "main.wang"]);
    assert!(!vm_bad.status.success());
    let vm_err = String::from_utf8_lossy(&vm_bad.stderr);
    assert!(vm_err.contains("remove index out of bounds"), "{vm_err}");
    support::wbc_archive(&bad.0, "main.wang", "bad-remove.wanglib");
    let wbc_bad = cli(&bad.0, &["run", "bad-remove.wanglib"]);
    assert!(!wbc_bad.status.success());
    let wbc_err = String::from_utf8_lossy(&wbc_bad.stderr);
    assert!(wbc_err.contains("remove index out of bounds"), "{wbc_err}");
}
