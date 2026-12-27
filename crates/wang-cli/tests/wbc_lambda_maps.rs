use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-lambda-maps"))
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
fn lambda_maps_match_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/LambdaMaps.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"lambda maps passed\n");

    support::wbc_archive(&scratch.0, "main.wang", "lambda-maps.wanglib");
    let wbc = cli(&scratch.0, &["run", "lambda-maps.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let native = cli(
        &scratch.0,
        &["test", "main.wang", "--strict", "--native"],
    );
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("3 passed"));

    let formatted = cli(&scratch.0, &["format", "--check", "main.wang"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn lambda_map_rejections_keep_inference_boundary() {
    let cases = [
        (
            "fn main() { let k = 2; let xs: List<int32> = [1]; let ys = xs.Map(x => x + k); Io.Println(ys); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { let xs: List<int32> = [1]; let ys = xs.Map(x => Io.Println(x)); Io.Println(ys.Len()); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { let xs: List<int32> = [1]; let ys = xs.Map(() => 1); Io.Println(ys.Len()); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { let o: Option<int32> = Option.Some(1); let n = Option.AndThen(o, () => Option.Some(2)); Io.Println(n); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { let r: Result<int32, int32> = Result.Ok(1); let n = Result.AndThen(r, v => Result.Error(\"bad\")); Io.Println(n); }\n",
            "must preserve the input Error payload type",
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
