use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-task-lambdas"))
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
fn task_lambdas_match_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/TaskLambda.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    let vm_stdout = String::from_utf8_lossy(&vm.stdout);
    for marker in [
        "task-lambda-direct",
        "task-lambda-scoped",
        "task-lambda-fallible",
        "task-lambda-with",
        "task lambda passed",
    ] {
        assert!(vm_stdout.contains(marker), "{vm:?}");
    }

    support::wbc_archive(&scratch.0, "main.wang", "task-lambda.wanglib");
    let wbc = cli(&scratch.0, &["run", "task-lambda.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native = cli(&scratch.0, &["test", "main.wang", "--strict", "--native"]);
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("1 passed"));

    let formatted = cli(&scratch.0, &["format", "--check", "main.wang"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn task_lambdas_reject_captures_and_parameters() {
    let cases = [
        (
            "fn main() { const k = 2; const t = Task.Launch(() => Io.Println(k)); }\n",
            "unknown variable `k`",
        ),
        (
            "fn main() { const t = Task.Launch(x => Io.Println(x)); }\n",
            "E_LAMBDA_CONTEXT",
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
