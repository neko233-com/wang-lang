use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("explicit-type-arguments"))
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
fn explicit_type_arguments_match_vm_native_and_wbc() {
    for (label, source) in [
        ("functions", include_str!("../../../tests/ExplicitTypeArguments.test.wang")),
        ("methods", include_str!("../../../tests/ExplicitTypeArgumentMethods.test.wang")),
    ] {
        let scratch = Scratch::new();
        fs::write(scratch.0.join("main.wang"), source).unwrap();
        let vm = cli(&scratch.0, &["run", "main.wang"]);
        assert!(vm.status.success(), "{label} vm: {vm:?}");
        support::wbc_archive(&scratch.0, "main.wang", "explicit.wanglib");
        let wbc = cli(&scratch.0, &["run", "explicit.wanglib"]);
        assert!(wbc.status.success(), "{label} wbc: {wbc:?}");
        assert_eq!(wbc.stdout, vm.stdout, "{label}");

        let native = cli(&scratch.0, &["test", "main.wang", "--strict", "--native"]);
        assert!(native.status.success(), "{label} native: {native:?}");
        assert!(String::from_utf8_lossy(&native.stdout).contains("1 passed"));

        let formatted = cli(&scratch.0, &["format", "--check", "main.wang"]);
        assert!(formatted.status.success(), "{label} format: {formatted:?}");
    }
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/ExplicitTypeArguments.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let ast = cli(&scratch.0, &["ast", "main.wang", "--json"]);
    assert!(ast.status.success(), "{ast:?}");
    assert!(String::from_utf8_lossy(&ast.stdout).contains("\"type-apply\""));
}

#[test]
fn explicit_type_argument_rejections_are_stable() {
    let cases = [
        (
            "fn main() { const y = identity<>(1); }\n",
            "generic type arguments cannot be empty",
        ),
        (
            "fn identity<T>(value: T) -> T { return value; } fn main() { const y = identity<List<List<int32>>>(1); }\n",
            "must be a concrete bool, integer, float or string type",
        ),
        (
            "fn plain(x: int32) -> int32 { return x; } fn main() { const y = plain<int32>(1); Io.Println(y); }\n",
            "E_GENERIC_INFERENCE",
        ),
        (
            "fn identity<T>(value: T) -> T { return value; } fn main() { const y = identity<int32, int64>(1); Io.Println(y); }\n",
            "expected 1 explicit type argument(s), found 2",
        ),
        (
            "fn identity<T>(value: T) -> T { return value; } fn main() { const y = identity<[int32]>(1); Io.Println(y); }\n",
            "must be a concrete bool, integer, float or string type",
        ),
        (
            "fn identity<T>(value: T) -> T { return value; } fn main() { const y = identity<int32>(\"x\"); Io.Println(y); }\n",
            "type mismatch: expected `int32`, found `string`",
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
