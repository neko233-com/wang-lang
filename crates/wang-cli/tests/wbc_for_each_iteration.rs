use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-for-each-iteration"))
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
fn for_each_matches_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/ForEachIteration.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"foreach passed\n");

    support::wbc_archive(&scratch.0, "main.wang", "foreach.wanglib");
    let wbc = cli(&scratch.0, &["run", "foreach.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native = cli(&scratch.0, &["test", "main.wang", "--strict", "--native"]);
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("3 passed"));

    let built = cli(&scratch.0, &["build-bin", "main.wang", "--backend", "native", "--no-plugins", "-o", "out"]);
    assert!(built.status.success(), "{built:?}");
    let exe = scratch.0.join("out").join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(exe).current_dir(&scratch.0).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, vm.stdout);

    let formatted = cli(&scratch.0, &["format", "--check", "main.wang"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn for_each_rejects_non_indexable_and_immutable_binding() {
    let cases = [
        ("fn main() { for i, i in [1] {} }", "loop index and element must be distinct"),
        ("fn main() { for i, x in 0..3 {} }", "range loops accept one binding"),
        ("fn main() { for i, x in [1] { i = 2; } }", "cannot assign to immutable variable `i`"),
        ("fn main() { for i, x in [1] { x = 2; } }", "cannot assign to immutable variable `x`"),
        ("fn main() { for i, x in [1] {} Io.Println(i); }", "unknown variable `i`"),
        ("fn main() { for i, x in 5 {} }", "`int32` has no method `Len`"),
        (
            "fn main() { for x in 5 { Io.Println(x); } }\n",
            "`int32` has no method `Len`",
        ),
        (
            "fn main() { const xs: List<int32> = [1]; for x in xs { x = 2; } }\n",
            "cannot assign to immutable variable `x`",
        ),
    ];
    for (index, (source, expected)) in cases.into_iter().enumerate() {
        let scratch = Scratch::new();
        let name = format!("case{index}.wang");
        fs::write(scratch.0.join(&name), source).unwrap();
        let checked = cli(&scratch.0, &["check", &name]);
        assert!(!checked.status.success(), "case {index} unexpectedly passed");
        let stderr = String::from_utf8_lossy(&checked.stderr);
        assert!(stderr.contains(expected), "case {index}: {stderr}");
    }
}
