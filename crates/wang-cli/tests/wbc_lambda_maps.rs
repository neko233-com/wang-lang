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
fn lambda_calls_match_vm_native_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/LambdaCalls.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"lambda calls passed\n");
    support::wbc_archive(&scratch.0, "main.wang", "calls.wanglib");
    let wbc = cli(&scratch.0, &["run", "calls.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
    let native = cli(&scratch.0, &["test", "main.wang", "--strict", "--native"]);
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8_lossy(&native.stdout).contains("4 passed"));
}

#[test]
fn lambda_helpers_respect_module_visibility_and_local_shadowing() {
    let scratch = Scratch::new();
    fs::write(
        scratch.0.join("score.wang"),
        "pub fn Scale(n: int32) -> int32 { return n * 3; } fn hidden(n: int32) -> int32 { return n; }",
    ).unwrap();
    let source = r#"import "score.wang" as scoring;
fn main() {
    const n = 10;
    const xs: List<int32> = [1, 3];
    const ys = xs.Map(n => scoring.Scale(n));
    AssertEq(n, 10);
    Io.Println(ys[1]);
}
"#;
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"9\n");
    support::wbc_archive(&scratch.0, "main.wang", "module.wanglib");
    let wbc = cli(&scratch.0, &["run", "module.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
    fs::write(scratch.0.join("main.wang"), source.replace("Scale", "hidden")).unwrap();
    let private = cli(&scratch.0, &["check", "main.wang"]);
    assert!(!private.status.success(), "{private:?}");
    assert!(String::from_utf8_lossy(&private.stderr).contains("is private"), "{private:?}");
    let shadowed = source.replace("const n = 10;", "const n = 10; const scoring = 1;");
    fs::write(scratch.0.join("main.wang"), shadowed).unwrap();
    let captured = cli(&scratch.0, &["check", "main.wang"]);
    assert!(!captured.status.success(), "{captured:?}");
    assert!(String::from_utf8_lossy(&captured.stderr).contains("E_LAMBDA_CONTEXT"), "{captured:?}");
}

#[test]
fn lambda_map_rejections_keep_inference_boundary() {
    let cases = [
        (
            "fn Next(n: int32) -> int32 { return n + 1; } fn main() { const Next = 8; const xs: List<int32> = [1]; const ys = xs.Map(x => Next(Next)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn Copy(n: int32) -> int32 { return n; } fn Next(n: int32) -> int32 { return n + 1; } fn main() { const Next = Copy; const xs: List<int32> = [1]; const ys = xs.Map(x => Next(x)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn Copy(n: int32) -> int32 { return n; } fn Next(n: int32) -> int32 { return n + 1; } fn main() { var Next = Copy; const xs: List<int32> = [1]; Assert(xs.Any(x => Next(x) > 0)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "var bonus: int32 = 1; fn main() { const bonus = 7; const xs: List<int32> = [1]; Assert(xs.Any(x => x == bonus)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "var bonus: int32 = 1; fn main() { const bonus = 7; const task = Task.Launch(() => Io.Println(bonus)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "var bonus: int32 = 1; fn Score(v: int32) -> int32 { return v; } fn main() { const bonus = 7; const xs: List<int32> = [1]; const ys = xs.Map(x => Score(x + bonus)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn Score(v: int32) -> int32 { return v; } fn main() { const xs: List<string> = [\"ok\"]; const ys = xs.Map(x => Score(x)); }",
            "expected `int32`",
        ),
        (
            "fn Sink(v: int32) { Io.Println(v); } fn main() { const xs: List<int32> = [1]; const ys = xs.Map(x => Sink(x)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const xs: List<bytes> = [b\"data\"]; const ys = xs.Map(x => x.View()); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const xs: List<string> = [\"a\"]; const ys = xs.Map(x => x.Trim(1)); }",
            "expects 0 argument",
        ),
        (
            "async fn Fetch(v: int32) -> int32 { return v; } fn main() { const xs: List<int32> = [1]; const ys = xs.Map(x => Fetch(x)); }",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const k = 2; const xs: List<int32> = [1]; const ys = xs.Map(x => x + k); Io.Println(ys); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const xs: List<int32> = [1]; const ys = xs.Map(x => Io.Println(x)); Io.Println(ys.Len()); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const xs: List<int32> = [1]; const ys = xs.Map(() => 1); Io.Println(ys.Len()); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const o: Option<int32> = Option.Some(1); const n = Option.AndThen(o, () => Option.Some(2)); Io.Println(n); }\n",
            "E_LAMBDA_CONTEXT",
        ),
        (
            "fn main() { const r: Result<int32, int32> = Result.Ok(1); const n = Result.AndThen(r, v => Result.Error(\"bad\")); Io.Println(n); }\n",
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
