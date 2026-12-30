mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    support::exclusive_temp_dir(&format!("cli-{name}"))
}

fn wang() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wang"));
    // A developer's optional diagnostics must not change the default pack contract.
    cmd.env_remove("WANG_RETENTION_DETAILS");
    cmd
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root")
}

struct AppScratch(PathBuf);

impl Drop for AppScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn module_report(doc: &serde_json::Value) -> &serde_json::Value {
    let report = &doc["retention"];
    assert_eq!(report["format"], "wang-retention/1");
    assert_eq!(report["granularity"], "module");
    assert!(!report["modules"].as_array().unwrap().is_empty());
    for path in [
        "/functions", "/retained_count", "/globals", "/image/visible_wang_definitions",
        "/reflection/targets", "/object/undefined", "/object/referenced", "/pe_runtime/kept_entries",
    ] {
        assert!(report.pointer(path).is_none(), "unexpected diagnostic field: {path}");
    }
    report
}

fn module_decision<'a>(report: &'a serde_json::Value, file: &str, excluded: bool) -> &'a serde_json::Value {
    let module = report["modules"].as_array().unwrap().iter()
        .find(|m| m["file"] == file).unwrap_or_else(|| panic!("missing module: {file}"));
    assert_eq!(module["excluded"], excluded, "{file}");
    assert_eq!(module["state"], if excluded { "excluded" } else { "included" }, "{file}");
    assert!(module["id"].is_u64());
    assert!(module["imports"].is_array() && module["packages"].is_array());
    module
}

fn assert_import(report: &serde_json::Value, file: &str, package: Option<&str>, excluded: bool) {
    let entry = module_decision(report, "main.wang", false);
    let dep = module_decision(report, file, excluded);
    assert!(entry["imports"].as_array().unwrap().contains(&dep["id"]), "missing import: {file}");
    if let Some(name) = package {
        assert!(entry["packages"].as_array().unwrap().iter()
            .any(|item| item[0] == name && item[1] == dep["id"]), "missing package: {name}");
    }
}

/// Compare the interpreter, a final WBC executable archive fixture and explicit
/// Cranelift. Do not let an auto fallback or a runtime plugin mask missing AOT
/// support.
fn compare_vm_archive_native(dir: &Path, expected: &[u8]) -> serde_json::Value {
    let invoke = |args: &[&str]| {
        let out = wang().current_dir(dir).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        out.stdout
    };
    assert_eq!(invoke(&["run", "main.wang"]), expected);
    support::wbc_archive(dir, "main.wang", "probe.wanglib");
    let archive = std::fs::read(dir.join("probe.wanglib")).unwrap();
    assert_eq!(&archive[..8], b"WANGWBC1", "WBC executable archive magic");
    let image = wang_core::hybrid::Lib2Image::decode(&archive).expect("decodable WBC executable");
    assert_eq!(image.target, wang_core::wanglib::ArchiveTarget::Server);
    assert!(
        image.image.methods.iter().any(|method| method.name == "main" && method.code.is_some()),
        "WBC executable archive must lower main"
    );
    assert_eq!(invoke(&["run", "probe.wanglib"]), expected);
    invoke(&["build-bin", "main.wang", "--backend=native", "--no-plugins", "-o", "out"]);
    let doc: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("out/wang.pack.json")).unwrap()
    ).unwrap();
    let file = module_report(&doc)["image"]["file"].as_str().unwrap();
    let native = Command::new(dir.join("out").join(file))
        .current_dir(dir).output().unwrap();
    assert!(native.status.success(), "{native:?}");
    assert_eq!(native.stdout, expected);
    assert_eq!(doc["target"], "bin-aot");
    doc
}

#[test]
fn nested_arguments_and_aliases_match_across_artifacts() {
    let project = AppScratch(scratch("call-arguments"));
    let dir = &project.0;
    std::fs::write(dir.join("main.wang"), include_str!("../../../tests/CallArguments.test.wang")).unwrap();
    compare_vm_archive_native(dir, b"a long source string outside inline storage|1|2|3\n");
}

#[test]
fn match_expressions_retain_lazy_calls_in_all_artifacts() {
    let project = AppScratch(scratch("match_patterns"));
    let dir = &project.0;
    std::fs::write(dir.join("main.wang"), include_str!("../../../tests/MatchExpressions.test.wang")).unwrap();
    let doc = compare_vm_archive_native(dir, b"SGB\n");
    module_decision(&doc["retention"], "main.wang", false);
}

#[test]
fn inventory_code_uses_the_baseenc_module_in_all_artifacts() {
    let project = AppScratch(scratch("inventory-code"));
    let dir = &project.0;
    std::fs::write(dir.join("main.wang"), include_str!("../../../examples/InventoryCode.wang")).unwrap();
    let doc = compare_vm_archive_native(dir, b"-_8\n7P7Q====\n");
    assert_import(&doc["retention"], "BaseEnc.wang", Some("BaseEnc"), false);
}

#[test]
fn optional_byte_lookup_matches_vm_archive_and_native() {
    let project = AppScratch(scratch("optional-byte-read"));
    let dir = &project.0;
    std::fs::write(
        dir.join("main.wang"),
        include_str!("../../../tests/F2ByteOption.test.wang"),
    ).unwrap();
    let expected = b"optional byte lookup passed\n";
    compare_vm_archive_native(dir, expected);

    // A bytes literal is not a namespace dependency; the optional lookup
    // itself must be enough for the pruning guard to reject it.
    std::fs::write(
        dir.join("only_lookup.wang"),
        r#"fn main() { const result = Bytes.TryGetOption(b"a", 0); }"#,
    ).unwrap();
    let pruned = wang().current_dir(dir)
        .args(["build-bin", "only_lookup.wang", "--no-plugins", "--prune=bytes", "-o", "pruned"])
        .output().unwrap();
    assert!(!pruned.status.success(), "{pruned:?}");
    assert!(String::from_utf8_lossy(&pruned.stderr).contains("pruned"), "{pruned:?}");

    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let build = wang().current_dir(dir)
            .args(["build-bin", "main.wang", "--no-plugins", "-o", "default-pe"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let pe = dir.join("default-pe/main.exe");
        assert!(std::fs::read(&pe).unwrap().starts_with(b"MZ"));
        let run = Command::new(pe).current_dir(dir).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, expected);

        std::fs::write(dir.join("strict.wang"), r#"fn main() { b"a".Get(1); }"#).unwrap();
        let build = wang().current_dir(dir)
            .args(["build-bin", "strict.wang", "--no-plugins", "-o", "raw-get-pe"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let pe = dir.join("raw-get-pe/strict.exe");
        assert!(std::fs::read(&pe).unwrap().starts_with(b"MZ"));
        let run = Command::new(pe).current_dir(dir).output().unwrap();
        assert!(!run.status.success(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stderr).contains("index out of bounds"), "{run:?}");
    }
}

#[test]
fn scoped_read_window_matches_vm_archive_and_native() {
    let project = AppScratch(scratch("scoped-read-window"));
    let dir = &project.0;
    std::fs::write(dir.join("main.wang"), include_str!("../../../tests/F2ScopedWindow.test.wang")).unwrap();
    compare_vm_archive_native(dir, b"read window passed\n");
    std::fs::write(dir.join("only_window.wang"), r#"
fn count(view: memview) -> int32 { return view.Len(); }
fn main() {
    const owner = b"xy";
    Io.Println(Bytes.WithReadWindow(owner, 0, 1, count));
}
"#).unwrap();
    let pruned = wang().current_dir(dir)
        .args(["build-bin", "only_window.wang", "--no-plugins", "--prune=bytes", "-o", "pruned"])
        .output().unwrap();
    assert!(!pruned.status.success(), "{pruned:?}");
    assert!(String::from_utf8_lossy(&pruned.stderr).contains("pruned"), "{pruned:?}");
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn scoped_window_bounds_and_reader_traps_stop_the_default_pe() {
    let project = AppScratch(scratch("scoped-read-window-bounds"));
    let dir = &project.0;
    for (label, range, message) in [
        ("bad-range", "-1, 2", "read window range out of bounds"),
        ("bad-index", "4, 4", "index"),
    ] {
        let source = format!(r#"
fn read(w: memview) -> int32 {{ return w.Get(0); }}
fn main() {{
    const owner = b"ABCD";
    Io.Println(Bytes.WithReadWindow(owner, {range}, read));
}}
"#);
        std::fs::write(dir.join("main.wang"), source).unwrap();
        let result = wang().current_dir(dir).args(["run", "main.wang"]).output().unwrap();
        assert!(!result.status.success() && result.stdout.is_empty(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(message), "{result:?}");
        let build = wang().current_dir(dir)
            .args(["build-bin", "main.wang", "--no-plugins", "-o", label]).output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let pe = dir.join(label).join("main.exe");
        assert!(std::fs::read(&pe).unwrap().starts_with(b"MZ"));
        let run = Command::new(pe).current_dir(dir).output().unwrap();
        assert!(!run.status.success() && run.stdout.is_empty(), "{run:?}");
        assert!(String::from_utf8_lossy(&run.stderr).contains(message), "{run:?}");
    }
}

#[test]
fn specialized_scalar_sums_match_in_wbc_archive_and_native_artifacts() {
    let project = AppScratch(scratch("specialized-scalar-sums"));
    let dir = &project.0;
    std::fs::write(dir.join("numeric_sums.wang"), r#"
pub fn tagged(error: bool) -> Result<int8, uint32> {
    if (error) { return Result.Error(4294967295); }
    return Result.Ok(-128);
}
pub fn view(tag: Result<int8, uint32>) -> int64 {
    return match (tag) {
        Result.Ok(signed) => signed as int64,
        Result.Error(unsigned) => unsigned as int64,
    };
}
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "numeric_sums.wang" as Nums;
fn read(value: Option<uint32>) -> uint32 {
    return match (value) { Option.None() => 1, Option.Some(payload) => payload };
}
fn main() {
    Io.Println(read(Option.None()));
    Io.Println(read(Option.Some(0)));
    Io.Println(Nums.view(Nums.tagged(false)));
    Io.Println(Nums.view(Nums.tagged(true)));
}
"#).unwrap();
    let expected = b"1\n0\n-128\n4294967295\n";
    compare_vm_archive_native(dir, expected);
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let build = wang().current_dir(dir)
            .args(["build-bin", "main.wang", "--no-plugins", "-o", "default-pe"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let pe = dir.join("default-pe/main.exe");
        assert!(std::fs::read(&pe).unwrap().starts_with(b"MZ"));
        let run = Command::new(pe).current_dir(dir).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, expected);
    }
}

#[test]
fn signed_inline_result_crosses_wang_modules_in_vm_archive_and_native() {
    let project = AppScratch(scratch("inline-int32-result"));
    let dir = &project.0;
    std::fs::write(dir.join("result_api.wang"), r#"
pub fn choose(ok: bool, value: int32) -> Result<int32, int32> {
    if (ok) { return Result.Ok(value); }
    return Result.Error(value);
}
pub fn read(value: Result<int32, int32>) -> int32 {
    return match (value) {
        Result.Ok(payload) => payload,
        Result.Error(error) if (error == 0) => 1,
        Result.Error(error) => error,
    };
}
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "result_api.wang" as Api;
fn main() {
    Io.Println(Api.read(Api.choose(true, 0)));
    Io.Println(Api.read(Api.choose(false, 0)));
    Io.Println(Api.read(Api.choose(false, -2147483648)));
    Io.Println(Api.read(Api.choose(true, 2147483647)));
}
"#).unwrap();
    compare_vm_archive_native(dir, b"0\n1\n-2147483648\n2147483647\n");
}

#[test]
fn inline_bool_option_crosses_wang_modules_in_vm_archive_and_native() {
    let project = AppScratch(scratch("inline-bool-option"));
    let dir = &project.0;
    std::fs::write(dir.join("optional_api.wang"), r#"
pub fn choose(present: bool, payload: bool) -> Option<bool> {
    if (present) { return Option.Some(payload); }
    return Option.None();
}
pub fn read(value: Option<bool>) -> int32 {
    return match (value) {
        Option.Some(payload) if (payload) => 2,
        Option.Some(_) => 1,
        Option.None() => 0,
    };
}
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "optional_api.wang" as Api;
fn main() {
    var slot: Option<bool> = Option.None();
    Io.Println(Api.read(slot));
    slot = Api.choose(true, false);
    Io.Println(Api.read(slot));
    slot = Api.choose(true, true);
    Io.Println(Api.read(slot));
    Io.Println(Api.read(Api.choose(false, true)));
}
"#).unwrap();
    compare_vm_archive_native(dir, b"0\n1\n2\n0\n");
}

#[test]
fn imported_match_variants_use_their_defining_module() {
    let project = AppScratch(scratch("match_import"));
    let dir = &project.0;
    std::fs::write(dir.join("state.wang"), "pub enum Status { Busy = 3, Ready = 4 }").unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "state.wang" as State;
fn status(value: State.Status) -> string {
    return match (value) {
        State.Status.Busy => "busy",
        State.Status.Ready => "ready",
    };
}
fn main() { Io.Println(status(State.Status.Ready)); }
"#).unwrap();
    let doc = compare_vm_archive_native(dir, b"ready\n");
    assert_import(&doc["retention"], "state.wang", None, false);
}

#[test]
fn enum_constants_cross_module_and_backend_boundaries() {
    let project = AppScratch(scratch("enum_constants"));
    let dir = &project.0;
    std::fs::write(dir.join("states.wang"), r#"
pub fn Echo(value: State) -> State { return value; }
pub enum State { Error = -7, Ready = 12 }
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "states.wang" as States;
var current: States.State = States.State.Ready;
class Job { state: States.State; }
fn reset() -> local { return local.New; }
enum local { New = 5, Old = 6, }
fn main() {
    const job = new Job { state: States.Echo(current) };
    Io.Println(job.state);
    job.state = States.State.Error;
    Io.Println(job.state == States.State.Error);
    Io.Println(ToString(States.Echo(job.state)));
    Io.Println(reset());
}
"#).unwrap();
    compare_vm_archive_native(dir, b"12\ntrue\n-7\n5\n");
}

#[test]
fn imported_global_writes_and_ordered_snapshots() {
    let project = AppScratch(scratch("global_order"));
    let dir = &project.0;
    std::fs::write(dir.join("counter.wang"), r#"
pub var Total: int = 0;
pub fn Replace() -> int {
    Total = 100;
    return 2;
}
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "counter.wang" as Counter;
var selected: int = 0;
fn change_index() -> int {
    selected = 1;
    return 3;
}
fn main() {
    const Total: int = 99;
    Counter.Total = 7;
    Io.Println(Counter.Total + Counter.Replace());
    Io.Println(Counter.Total);
    Counter.Total = 5;
    Counter.Total += Counter.Replace();
    Io.Println(Counter.Total);
    Io.Println(Total);
    const items: List<int> = List.New();
    items.Push(10);
    items.Push(20);
    items[selected] += change_index();
    Io.Println(items.Get(0));
    Io.Println(items.Get(1));
}
"#).unwrap();
    compare_vm_archive_native(dir, b"9\n100\n7\n99\n10\n13\n");
}

#[test]
fn source_extension_template_and_native_edges() {
    use std::fs;
    let project = AppScratch(scratch("extension"));
    let dir = &project.0;
    let invoke = |args: &[&str]| wang().current_dir(dir).args(args).output().unwrap();
    for args in [
        &["new", "labels", "--template", "extension"][..],
        &["test", "labels"],
        &["init", "alternate", "--template", "extension"],
    ] {
        let out = invoke(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
    }
    fs::create_dir_all(dir.join("protected/src")).unwrap();
    fs::write(dir.join("protected/src/lib.wang"), "keep").unwrap();
    assert!(!invoke(&["init", "protected", "--template", "extension"]).status.success());
    assert_eq!(fs::read_to_string(dir.join("protected/src/lib.wang")).unwrap(), "keep");
    assert!(!dir.join("protected/wang.toml").exists());

    fs::write(dir.join("wang.toml"), r#"[package]
name = "probe"
entry = "main.wang"
[dependencies]
Labels = { path = "labels" }
"#).unwrap();
    let lib = dir.join("labels/src/Lib.wang");
    let source = fs::read_to_string(&lib).unwrap();
    fs::write(lib, format!("{source}\n@Extension\npub fn unused(x: string) -> string {{ return x; }}\n")).unwrap();
    fs::write(dir.join("main.wang"), r#"
import Labels as Tags;
var trace: string = "";
fn mark(x: string) -> string { trace = trace + x; return x; }
fn main() {
    Io.Println(mark("X").Wrap(mark("L"), mark("R")).Wrap("[", "]"));
    Io.Println(trace);
}
"#).unwrap();
    let doc = compare_vm_archive_native(dir, b"[LXR]\nXLR\n");
    assert_import(&doc["retention"], "Lib.wang", Some("Labels"), false);
}

#[test]
fn explicit_extensions_are_scoped_and_ambiguous_calls_are_actionable() {
    use std::fs;
    let project = AppScratch(scratch("extension-scope"));
    let dir = &project.0;
    let run = |source: &str| {
        fs::write(dir.join("main.wang"), source).unwrap();
        wang().current_dir(dir).args(["run", "main.wang"]).output().unwrap()
    };
    for name in ["a", "b"] {
        fs::write(dir.join(format!("{name}.wang")), format!(r#"
@Extension("Tag")
pub fn tag_text(x: string) -> string {{ return "{name}" + x; }}
"#)).unwrap();
    }
    fs::write(dir.join("bridge.wang"), r#"
import "a.wang" as A;
pub fn tagged(x: string) -> string { return x.Tag(); }
"#).unwrap();
    let indirect = run(r#"import "bridge.wang" as Bridge; fn main() { Io.Println("x".Tag()); }"#);
    assert!(!indirect.status.success());
    assert!(String::from_utf8_lossy(&indirect.stderr).contains("no method"));
    let dual = r#"import "b.wang" as B; import "a.wang" as A;"#;
    let conflict = run(&format!(r#"{dual} fn main() {{ Io.Println("x".Tag()); }}"#));
    assert!(!conflict.status.success());
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("A.tag_text, B.tag_text"));
    let ok = run(&format!(r#"{dual}
fn Tag(x: string) -> string {{ return "local" + x; }}
fn main() {{ Io.Println(A.tag_text("x") + B.tag_text("x") + "x".Tag()); }}
"#));
    assert!(ok.status.success(), "{ok:?}");
    assert_eq!(ok.stdout, b"axbxlocalx\n");
    let aliases = run(r#"import "a.wang" as One; import "a.wang" as Two;
fn main() { Io.Println("x".Tag()); }"#);
    assert!(aliases.status.success(), "{aliases:?}");
    assert_eq!(aliases.stdout, b"ax\n");
    for bad in [
        r#"@Extension("fn") pub fn label(x: string) {}"#,
        r#"@Extension("x.y") pub fn label(x: string) {}"#,
        "@Extension pub fn label() {}",
        "@Extension fn label(x: string) {}",
        "@Extension @Extension pub fn label(x: string) {}",
        "@Extension class Bad {}",
    ] {
        let out = run(&format!("{bad}\nfn main() {{}}"));
        assert!(!out.status.success(), "{bad}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("@Extension"), "{out:?}");
    }
}

#[test]
fn reflection_projections_match_vm_and_archive() {
    let project = AppScratch(scratch("reflection-schema"));
    let dir = &project.0;
    std::fs::copy(repo_root().join("examples/ReflectionSchema.wang"), dir.join("main.wang")).unwrap();
    let doc = compare_vm_archive_native(dir, concat!(
        "type\nglobal\nmethod\n/account\nUsers\nusers\n[Entity, Entity]\ntrue\nfalse\n",
        "[name, active]\nstring\ntags=[Column]\nu_name\n用户名\ntrue\ntrue\nabc\n"
    ).as_bytes());
    let r = &doc["retention"]["reflection"];
    assert!(r["folded_calls"].as_u64().unwrap() > 0);
    assert!(r["dynamic_calls"].as_u64().unwrap() > 0);
    assert!(r["table_bytes"].as_u64().unwrap() > 0);
    assert!(!r.to_string().contains("u_name"));
}

#[test]
fn metadata_respects_the_pruned_module_boundary() {
    use std::fs;
    let project = AppScratch(scratch("reflection-trim"));
    let dir = &project.0;
    fs::write(dir.join("hidden.wang"), r#"
@Route("ONLY_PUBLIC_ROUTE_42")
@Unrelated("HIDDEN_METADATA_42")
pub fn action() { Io.Println("HIDDEN_BODY_42"); }
pub class Hidden { name: string; }
"#).unwrap();
    let main = dir.join("main.wang");
    let app = |body: &str| fs::write(&main, format!(
        r#"import "hidden.wang" as Hidden; fn main() {{ {body} }}"#
    )).unwrap();
    app(r#"Io.Println(Reflect.Get("fn:action", "Route", "value"));"#);
    let doc = compare_vm_archive_native(dir, b"ONLY_PUBLIC_ROUTE_42\n");
    let report = &doc["retention"];
    assert_eq!(report["reflection"]["folded_calls"], 1);
    assert_eq!(report["reflection"]["table_bytes"], 0);
    assert_import(report, "hidden.wang", None, false);

    let build = |backend: &str| {
        let mut command = wang();
        command.current_dir(dir)
            .args(["build-bin", "main.wang", "--no-plugins", "--prune=hidden", "-o", "trim"]);
        if backend == "native" {
            command.args(["--backend", backend]);
        }
        command.output().unwrap()
    };
    for body in [
        r#"Io.Println(Reflect.Get("fn:action", "unused", "value"));"#,
        r#"const key = "anything"; Io.Println(Reflect.Has(key, "Route"));"#,
        r#"Reflect.New("Hidden");"#,
    ] {
        app(body);
        for backend in ["native", "default"] {
            let rejected = build(backend);
            assert!(!rejected.status.success(), "{body} {backend}");
            let message = String::from_utf8_lossy(&rejected.stderr);
            assert!(message.contains("E_TRIM_REFLECTION") && message.contains("hidden"), "{message}");
        }
    }
    app(r#"const key = "anything"; Io.Println(Reflect.Has(key, "absent"));"#);
    let filtered = build("native");
    assert!(filtered.status.success(), "{filtered:?}");
    let trimmed: serde_json::Value = serde_json::from_slice(
        &fs::read(dir.join("trim/wang.pack.json")).unwrap()
    ).unwrap();
    let report = module_report(&trimmed);
    assert_import(report, "hidden.wang", None, true);
    for kind in ["object", "image"] {
        let bytes = fs::read(dir.join("trim").join(report[kind]["file"].as_str().unwrap())).unwrap();
        for marker in ["ONLY_PUBLIC_ROUTE_42", "HIDDEN_METADATA_42", "HIDDEN_BODY_42"] {
            assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()), "{kind}: {marker}");
        }
    }
    let run = Command::new(dir.join("trim").join(report["image"]["file"].as_str().unwrap()))
        .current_dir(dir).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"false\n");
}

#[derive(Debug)]
enum App<'a> {
    Run(&'a Path),
    Native(&'a Path),
}

impl App<'_> {
    fn command(&self) -> Command {
        match self {
            Self::Run(path) => {
                let mut command = wang();
                command.arg("run").arg(path).arg("--");
                command
            }
            Self::Native(exe) => Command::new(exe),
        }
    }
}

#[test]
fn json_root_writes_match_across_backends() {
    let project = AppScratch(scratch("json-root"));
    let dir = &project.0;
    std::fs::copy(repo_root().join("tests/JsonPaths.test.wang"), dir.join("paths.wang")).unwrap();
    std::fs::write(dir.join("probe.wang"), r#"
import "paths.wang" as Paths;

fn main() {
    const args = Os.Args();
    const doc = Json.Null();
    if (args.Len() > 0) {
        if (args[0] == "push") {
            doc.Push(Json.Null());
        } else if (args[0] == "bool") {
            doc.AsBool();
        } else if (args[0] == "put") {
            Json.Put(doc, "key", Json.Null());
        } else {
            doc.Set(args[0], Json.FromI64(42));
        }
        return;
    }
    Paths.verify_paths();
    doc.Set("items[1].id", Json.FromString("A"));
    doc.Put("count", Json.FromI64(2));
    Io.Println(doc);
}
"#).unwrap();
    let exercise = |exe: App<'_>| {
        let run = |args: &[&str]| {
            exe.command().current_dir(dir).args(args).output().unwrap()
        };
        let ok = run(&[]);
        assert!(ok.status.success(), "{exe:?}: {ok:?}");
        assert_eq!(ok.stdout, b"{\"count\":2,\"items\":[null,{\"id\":\"A\"}]}\n");
        let too_deep = "a.".repeat(129);
        for (arg, message) in [
            ("push", "json.push requires an array"),
            ("bool", "json value is not a bool"),
            ("put", "json.put requires an object"),
            ("a[524288].b[524288]", "json set array growth limit exceeded"),
            ("[18446744073709551615]", "json set array growth limit exceeded"),
            (too_deep.as_str(), "json set path too deep"),
        ] {
            let bad = run(&[arg]);
            assert!(!bad.status.success(), "{exe:?} accepted {arg}");
            assert!(String::from_utf8_lossy(&bad.stderr).contains(message), "{exe:?}: {bad:?}");
        }
    };
    exercise(App::Run(Path::new("probe.wang")));
    let archive = support::wbc_archive(dir, "probe.wang", "app.wanglib");
    exercise(App::Run(&archive));
    if cfg!(all(target_arch = "x86_64", any(windows, all(target_os = "linux", target_env = "musl")))) {
        let build = wang().current_dir(dir)
            .args(["build-bin", "probe.wang", "--backend=native", "--no-plugins", "-o", "native"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let exe = dir.join("native").join(format!("probe{}", std::env::consts::EXE_SUFFIX));
        exercise(App::Native(&exe));
    }
}

fn check_standalone_app(name: &str, source: &str, expected: &[u8]) {
    let project = AppScratch(scratch(name));
    let dir = &project.0;
    std::fs::write(dir.join("probe.wang"), source).unwrap();
    let check = |cmd: &mut Command| {
        let out = cmd.current_dir(dir).output().unwrap();
        assert!(out.status.success(), "{cmd:?}: {out:?}");
        assert_eq!(out.stdout, expected, "{name}: {cmd:?}");
    };
    check(wang().args(["run", "probe.wang"]));
    support::wbc_archive(dir, "probe.wang", "probe.wanglib");
    check(wang().args(["run", "probe.wanglib"]));
    if cfg!(all(target_arch = "x86_64", any(windows, all(target_os = "linux", target_env = "musl")))) {
        let build = wang().current_dir(dir)
            .args(["build-bin", "probe.wang", "--backend=native", "--no-plugins", "-o", "native"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let exe = dir.join("native").join(format!("probe{}", std::env::consts::EXE_SUFFIX));
        check(&mut Command::new(exe));
    }
}

#[test]
fn order_link_uses_identical_escaped_bytes_across_artifacts() {
    check_standalone_app(
        "order-link", include_str!("../../../examples/OrderLink.wang"),
        b"https://shop.test/v1/orders/%E8%8C%B6%2F42?tag=new+arrivals&tag=C%2B%2B\nnew arrivals | C++\n",
    );
}

#[test]
fn checksum_combination_across_artifacts() {
    check_standalone_app(
        "part-checksum", include_str!("../../../examples/PartChecksum.wang"),
        b"3808858755\n",
    );
}

#[test]
fn inventory_frames_are_identical_across_artifacts() {
    check_standalone_app(
        "stock-delta", include_str!("../../../examples/StockDelta.wang"),
        b"item=300 change=-150\nitem=42 change=64\n",
    );
}

#[test]
fn full_width_wire_values_across_artifacts() {
    check_standalone_app("wire-values", r#"
import Binary;
import Framing;
fn main() {
    const min: int64 = -9223372036854775807 - 1;
    const high = Binary.uvarint(min as uint64);
    const low = Binary.varint(min);
    AssertEq(Binary.read_uvarint(high, 0).value as int64, min);
    AssertEq(Binary.read_varint(low, 0).value, min);
    const d = Framing.decoder("varint", 16);
    AssertEq(d.next(high, 0).code, "too_large");
    Io.Println(Crypto.HexEncode(high));
    Io.Println(Crypto.HexEncode(low));
    Io.Println(Crypto.HexEncode(Framing.frame_be(b"hi")));
}"#, b"80808080808080808001\nffffffffffffffffff01\n000000026869\n");
}

#[test]
fn room_timers_use_identical_frame_budgets_across_artifacts() {
    let project = AppScratch(scratch("room-timers"));
    let dir = &project.0;
    let sample = repo_root().join("examples/room_timers");
    std::fs::create_dir(dir.join("src")).unwrap();
    for file in ["wang.toml", "src/Main.wang", "src/Room.wang"] {
        std::fs::copy(sample.join(file), dir.join(file)).unwrap();
    }
    let expected = concat!(
        r#"{"at_ms":100,"players":[{"grace_ms":-1,"id":"alice"},{"grace_ms":50,"id":"bob"}],"skipped":0}"#, "\n",
        r#"{"at_ms":410,"players":[{"grace_ms":-1,"id":"alice"}],"skipped":2}"#, "\n",
    );
    let check = |cmd: &mut Command| {
        let out = cmd.current_dir(dir).output().unwrap();
        assert!(out.status.success(), "{cmd:?}: {out:?}");
        assert_eq!(out.stdout, expected.as_bytes(), "{cmd:?}");
    };
    check(wang().args(["run", "."]));
    // to WBC executable `main` yet.
    support::wbc_archive(dir, ".", "room.wanglib");
    check(wang().args(["run", "room.wanglib"]));
    if cfg!(all(target_arch = "x86_64", any(windows, all(target_os = "linux", target_env = "musl")))) {
        let build = wang().current_dir(dir)
            .args(["build-bin", ".", "--backend=native", "--no-plugins", "-o", "native"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let exe = dir.join("native").join(format!("room-timers{}", std::env::consts::EXE_SUFFIX));
        check(&mut Command::new(exe));
    }
}

#[test]
fn order_report_cli_contract() {
    let project = AppScratch(scratch("order-report"));
    let dir = &project.0;
    let sample = repo_root().join("examples/order_report");
    std::fs::create_dir(dir.join("src")).unwrap();
    for file in ["wang.toml", "src/Main.wang", "src/Cli.wang", "src/Report.wang", "orders.yaml", "orders.csv"] {
        std::fs::copy(sample.join(file), dir.join(file)).unwrap();
    }
    let ledger = std::fs::read_to_string(dir.join("orders.yaml")).unwrap();
    let csv = std::fs::read_to_string(dir.join("orders.csv")).unwrap();
    std::fs::write(dir.join("mixed.csv"), csv.replace("CNY,0002", "USD,0002")).unwrap();
    std::fs::write(dir.join("broken.csv"), format!("{}\r\nCNY,\"incomplete", csv.trim_end())).unwrap();
    std::fs::write(dir.join("bad.yaml"), ledger.replace("quantity: 1", "quantity: 1.5")).unwrap();
    let exercise = |exe: App<'_>, dest: &str| {
        let run = |args: &[&str], code: i32| {
            let out = exe.command().current_dir(dir).env_remove("WANG_SANDBOX").args(args).output().unwrap();
            assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
            if code != 0 {
                assert!(out.stdout.is_empty());
                assert!(String::from_utf8_lossy(&out.stderr).contains("order-report:"));
            }
            out.stdout
        };
        let compact = run(&["orders.yaml"], 0);
        assert_eq!(run(&["--csv", "orders.csv"], 0), compact);
        let json: serde_json::Value = serde_json::from_slice(&compact).unwrap();
        assert_eq!(json["paid"], "60.17");
        assert_eq!(json["refunded"], "4.20");
        assert_eq!(json["net"], "55.97");
        assert_eq!(json["orders"][0]["id"], "0001");
        let pretty = run(&["-pspaid", "--status=refunded", "--", "orders.yaml"], 0);
        assert_eq!(run(&["-cp", "orders.csv"], 0), pretty);
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&pretty).unwrap(), json);
        assert_ne!(compact, pretty);
        assert!(run(&["-o", dest, "-spaid", "orders.yaml"], 0).is_empty());
        let path = dir.join(dest);
        let saved = std::fs::read(&path).unwrap();
        let csv_paid = run(&["--csv", "-spaid", "orders.csv"], 0);
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&csv_paid).unwrap(),
                   serde_json::from_slice::<serde_json::Value>(&saved).unwrap());
        let paid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        assert_eq!(paid["net"], "60.17");
        assert_eq!(paid["orders"].as_array().unwrap().len(), 2);
        run(&["-o", dest, "orders.yaml"], 1);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        run(&["-pp", "orders.yaml"], 2);
        run(&["--status=other", "orders.yaml"], 2);
        run(&["--output", "invalid.json", "-spaid", "bad.yaml"], 1);
        for file in ["mixed.csv", "broken.csv"] {
            run(&["--csv", "--output", "invalid.json", "-spaid", file], 1);
        }
        assert!(!dir.join("invalid.json").exists());
        (compact, pretty, saved)
    };
    let expected = exercise(App::Run(Path::new(".")), "vm output.json");
    // lowered by WBC.
    let archive = support::wbc_archive(dir, ".", "app.wanglib");
    assert_eq!(exercise(App::Run(&archive), "报表 output.json"), expected);
    if cfg!(all(target_arch = "x86_64", any(windows, all(target_os = "linux", target_env = "musl")))) {
        let build = wang().current_dir(dir)
            .args(["build-bin", ".", "--backend=native", "--no-plugins", "-o", "out"])
            .output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let exe = dir.join("out").join(format!("order-report{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(exercise(App::Native(&exe), "native output.json"), expected);
    }
}

#[test]
fn source_and_archive_observe_the_same_app_io_sandbox() {
    use std::fs;
    let project = AppScratch(scratch("app-io"));
    let dir = &project.0;
    // Never run os.exit inside the test runner. The child exercises the
    // real argv, permission state, output streams and OS exit status.
    fs::write(dir.join("probe.wang"), r#"
import FileSystem;
import OperatingSystem;

fn rejected(result: json, kind: string, path: string) {
    Assert(!Json.AsBool(Json.Get(result, "ok")));
    AssertEq(Json.AsString(Json.Get(result, "kind")), kind);
    AssertEq(Json.AsString(Json.Get(result, "path")), path);
    AssertEq(Json.Type(Json.Get(result, "value")), "null");
}

fn main() {
    const args = OperatingSystem.args();
    AssertEq(args.Get(0), "数据 report");
    AssertEq(args.Get(1), "");
    const absolute_outside = args.Get(2);
    AssertEq(OperatingSystem.env("WANG_APP_IO_FIXTURE"), "测试=a b");
    AssertEq(OperatingSystem.env("WANG_APP_IO_MISSING"), "");
    AssertEq(OperatingSystem.locale(), "C");
    AssertEq(OperatingSystem.platform(), Os.Platform());
    Assert(OperatingSystem.cwd().Len() > 0);
    Assert(OperatingSystem.now_ms() > 0);
    const before = OperatingSystem.monotonic_ms();
    Assert(OperatingSystem.monotonic_ms() >= before);
    const pairs = OperatingSystem.env_all();
    var found = false;
    var i: int32 = 0;
    while (i < Json.Len(pairs)) {
        const pair = Json.Get(pairs, "[" + ToString(i) + "]");
        if (Json.AsString(Json.Get(pair, "[0]")) == "WANG_APP_IO_FIXTURE") {
            found = Json.AsString(Json.Get(pair, "[1]")) == "测试=a b";
        }
        i += 1;
    }
    Assert(found);
    const path = args.Get(0) + "/items.txt";
    AssertEq(FileSystem.caps().Join(","), "read,write,traverse");
    Assert(!FileSystem.exists(path));
    FileSystem.write_text_atomic(path, "旧");
    Assert(FileSystem.exists(path));
    FileSystem.write_text_atomic(path, "新🙂\n");
    AssertEq(FileSystem.read_text(path), "新🙂\n");
    FileSystem.revoke("read");
    rejected(Sys.FsExists(path), "PermissionDenied", path);
    rejected(FileSystem.read_text_result(path), "PermissionDenied", path);
    FileSystem.grant("read");
    FileSystem.revoke("write");
    rejected(Sys.FsWriteTextAtomic(path, "denied"), "PermissionDenied", path);
    FileSystem.grant("write");
    AssertEq(FileSystem.read_text(path), "新🙂\n");
    rejected(FileSystem.read_text_result("../outside"), "SandboxViolation", "../outside");
    rejected(Sys.FsWriteTextAtomic("../outside", "denied"), "SandboxViolation", "../outside");
    rejected(FileSystem.read_text_result(absolute_outside), "SandboxViolation", absolute_outside);
    rejected(Sys.FsWriteTextAtomic(absolute_outside, "denied"), "SandboxViolation", absolute_outside);
    rejected(FileSystem.read_text_result("missing"), "NotFound", "missing");
    rejected(FileSystem.read_text_result("invalid"), "IoError", "invalid");
    Assert(!Json.AsBool(Json.Get(Sys.FsWriteTextAtomic("directory", "bad"), "ok")));
    if (args.Len() == 4) {
        rejected(FileSystem.read_text_result("link/items.txt"), "SandboxViolation", "link/items.txt");
        rejected(Sys.FsWriteTextAtomic("link/new", "denied"), "SandboxViolation", "link/new");
        rejected(FileSystem.read_text_result("alias"), "SandboxViolation", "alias");
        rejected(Sys.FsWriteTextAtomic("alias", "denied"), "SandboxViolation", "alias");
    }
    OperatingSystem.stdio_write("stdout", "output\n");
    OperatingSystem.stdio_write("stderr", "error\n");
    OperatingSystem.exit(7);
}
"#).unwrap();
    fs::write(dir.join("outside"), b"keep").unwrap();
    let archive = support::wbc_archive(dir, "probe.wang", "app.wanglib");
    for (backend, input) in [("vm", Path::new("probe.wang")), ("archive", archive.as_path())] {
        let root = dir.join(format!("{backend} 数据"));
        fs::create_dir_all(root.join("directory")).unwrap();
        #[cfg(unix)]
        let root = root.canonicalize().unwrap();
        let sibling = root.with_file_name(format!("{backend} 数据-other"));
        fs::write(&sibling, b"untouched").unwrap();
        fs::write(root.join("invalid"), [0xff_u8]).unwrap();
        let mut command = App::Run(input).command();
        command.current_dir(dir).env("WANG_SANDBOX", &root)
            .env("WANG_APP_IO_FIXTURE", "测试=a b").env_remove("WANG_APP_IO_MISSING")
            .env("LC_ALL", "C").env("LC_MESSAGES", "fallback").args(["数据 report", ""]).arg(&sibling);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("数据 report", root.join("link")).unwrap();
            std::os::unix::fs::symlink("../outside", root.join("alias")).unwrap();
            command.arg("links");
        }
        #[cfg(windows)]
        {
            // Windows may require Developer Mode or permission to create links.
            match std::os::windows::fs::symlink_dir("数据 report", root.join("link")) {
                Ok(()) => {
                    std::os::windows::fs::symlink_file("../outside", root.join("alias")).unwrap();
                    command.arg("links");
                }
                Err(e) if e.raw_os_error() == Some(1314) => {
                    eprintln!("{backend}: symlink cases NOT RUN: {e}");
                }
                Err(e) => panic!("create test link: {e}"),
            }
        }
        let result = command.output().unwrap();
        assert_eq!(result.status.code(), Some(7), "{backend}: {result:?}");
        assert_eq!(result.stdout, b"output\n");
        assert_eq!(result.stderr.as_slice(), b"error\n");
        assert_eq!(fs::read(dir.join("outside")).unwrap(), b"keep");
        assert_eq!(fs::read(&sibling).unwrap(), b"untouched");
        let data = root.join("数据 report");
        assert_eq!(fs::read(data.join("items.txt")).unwrap(), "新🙂\n".as_bytes());
        assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
        assert!(root.join("directory").is_dir());
        assert!(!fs::read_dir(&root).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().contains(".tmp-")));
    }
}

#[test]
fn explicit_pruning_never_silently_produces_a_vm_bundle() {
    for flag in ["--backend=vm", "--vm", "--runtime=fake"] {
        let result = wang().args(["build-bin", "--prune=json", flag]).output().unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("requires the native backend"));
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn native_pruning_removes_global_data_and_rejects_reachable_calls() {
    let dir = scratch("native-prune");
    std::fs::write(
        dir.join("extra.wang"),
        r#"var flag: string = "WANG_PRUNED_DATA_942E"; pub fn show() { Io.Println(flag); }"#,
    ).unwrap();
    let main = dir.join("main.wang");
    std::fs::write(&main, r#"import "extra.wang" as Extra; fn main() { Io.Println("kept"); }"#).unwrap();
    let build = |dest: &str, options: &[&str]| {
        wang().current_dir(&dir)
            .args(["build-bin", "main.wang", "--no-plugins", "-o", dest])
            .args(options).output().unwrap()
    };
    let marker = b"WANG_PRUNED_DATA_942E";
    for (dest, prune) in [("plain", false), ("trimmed", true)] {
        let result = build(dest, if prune { &["--prune=ExTra,json"] } else { &["--backend=native"] });
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let exe = dir.join(dest).join("main.exe");
        let bytes = std::fs::read(&exe).unwrap();
        assert_eq!(bytes.windows(marker.len()).any(|w| w == marker), !prune);
        let manifest: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join(dest).join("wang.pack.json")).unwrap()
        ).unwrap();
        let report = module_report(&manifest);
        assert_import(report, "extra.wang", None, prune);
        assert_eq!(report["image"]["bytes"], bytes.len() as u64);
        if prune {
            assert_eq!(report["requested_pruning"], serde_json::json!(["extra", "json"]));
        }
        let run = Command::new(exe).output().unwrap();
        assert!(run.status.success());
        assert_eq!(run.stdout, b"kept\n");
    }
    // A same-name function in another module is not a spawn root.
    std::fs::write(dir.join("extra.wang"), r#"
        pub fn show() { Io.Println(0); }
        pub fn worker() { Io.Println(1234); }
    "#).unwrap();
    std::fs::write(&main, r#"import "extra.wang" as Extra;
        fn worker() { Io.Println(1); }
        fn main() { wang func worker(); }
    "#).unwrap();
    let spawn = build("spawn", &["--prune=extra"]);
    assert!(spawn.status.success(), "{spawn:?}");
    let doc: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("spawn/wang.pack.json")).unwrap()
    ).unwrap();
    let report = module_report(&doc);
    assert_import(report, "extra.wang", None, true);
    let run = Command::new(dir.join("spawn").join(report["image"]["file"].as_str().unwrap()))
        .current_dir(&dir).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert!(!String::from_utf8_lossy(&run.stdout).contains("1234"), "{run:?}");
    for (source, module) in [
        (r#"import "extra.wang" as Extra; fn main() { Extra.show(); }"#, "extra"),
        (r#"fn main() { Io.Println("blocked"); }"#, "io"),
    ] {
        std::fs::write(&main, source).unwrap();
        let result = build("refused", &["--prune=extra,io"]);
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success());
        assert!(error.contains(&format!("`{module}` is pruned")), "{error}");
        assert!(!dir.join("refused/main.exe").exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn run_coroutine_example_joins_both_workers() {
    let source = repo_root().join("examples").join("Coroutine.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run coroutine example");
    assert!(
        out.status.success(),
        "coroutine failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for expected in [
        "main start",
        "worker 1 tick 0",
        "worker 1 tick 1",
        "worker 1 tick 2",
        "worker 1 done",
        "worker 2 tick 0",
        "worker 2 tick 1",
        "worker 2 tick 2",
        "worker 2 done",
        "main end",
    ] {
        assert!(stdout.contains(expected), "missing {expected:?}: {stdout}");
    }
}

#[test]
fn run_linq_example_filters_and_maps() {
    let source = repo_root().join("examples").join("Linq.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run linq example");
    assert!(
        out.status.success(),
        "linq failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "[2, 4]\n[4, 16]\ntrue\nfalse\n2\n2\nWANG!"
    );
}

#[test]
fn run_mn_example_completes_more_goroutines_than_workers() {
    let source = repo_root().join("examples").join("Mn.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run M:N example");
    assert!(
        out.status.success(),
        "M:N failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let workers = stdout
        .lines()
        .filter(|line| line.starts_with("worker "))
        .count();
    assert_eq!(workers, 32, "{stdout}");
    assert!(stdout.contains("main end"), "{stdout}");
}

#[test]
fn run_thread_example_reports_distinct_workers() {
    let source = repo_root().join("examples").join("Thread.wang");
    let out = wang()
        .arg("run")
        .arg(&source)
        .output()
        .expect("run thread example");
    assert!(
        out.status.success(),
        "thread failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("main thread="), "{stdout}");
    assert!(stdout.contains("parallelism="), "{stdout}");
    assert!(stdout.contains("worker 1 thread="), "{stdout}");
    assert!(stdout.contains("worker 2 thread="), "{stdout}");
}

#[test]
fn pprof_prints_json_report() {
    let hello = repo_root().join("examples").join("Hello.wang");
    let out = wang()
        .arg("pprof")
        .arg(&hello)
        .arg("--json")
        .output()
        .expect("run wang pprof");
    assert!(
        out.status.success(),
        "pprof failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"format\": \"wang-pprof/1\""), "{stdout}");
    assert!(stdout.contains("\"name\": \"m0::main\""), "{stdout}");
    assert!(stdout.contains("hello wang"), "{stdout}");
}

#[test]
fn build_lib_mode_writes_archive_and_manifest() {
    let dir = scratch("pack-lib");
    let archive = dir.join("hotpatch.wanglib");
    let hotpatch = repo_root().join("examples").join("hotpatch");
    let out = wang()
        .arg("build")
        .arg(&hotpatch)
        .arg("--mode")
        .arg("lib")
        .arg("-o")
        .arg(&archive)
        .output()
        .expect("run wang build --mode lib");
    assert!(
        out.status.success(),
        "build --mode lib failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(archive.is_file(), "archive missing");
    let bytes = std::fs::read(&archive).unwrap();
    assert_eq!(&bytes[..8], b"WANGWBC1", "build --mode lib emits final WBC");
    let image = wang_core::hybrid::Lib2Image::decode(&bytes).expect("decodable WBC library");
    assert_eq!(image.target, wang_core::wanglib::ArchiveTarget::Server);
    let manifest =
        std::fs::read_to_string(archive.with_extension("pack.json")).expect("pack manifest");
    let doc: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(doc["mode"], "lib");
    assert_eq!(doc["target"], "wanglib-server");
    assert_eq!(doc["archive_format"], 1);
    assert_eq!(doc["archive"], "wanglib/1");

    let archive = support::wbc_archive_to(
        &hotpatch,
        ".",
        dir.join("hotpatch-wbc.wanglib"),
        "server",
    );
    let run = wang()
        .arg("run")
        .arg(&archive)
        .output()
        .expect("run archive");
    assert!(run.status.success(), "archive does not run: {:?}", run);
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("server room-42"),
        "{:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analysis_json_report_is_single_document() {
    let hello = repo_root().join("examples").join("Hello.wang");
    let out = wang()
        .arg("analysis")
        .arg(&hello)
        .arg("--json")
        .arg("--top")
        .arg("3")
        .output()
        .expect("run wang analysis");
    assert!(
        out.status.success(),
        "analysis failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("pure JSON report");
    assert_eq!(doc["format"], "wang-analysis/1");
    assert_eq!(doc["status"], "exited");
    assert!(doc["stdout"].as_str().unwrap_or("").contains("hello wang"));
    assert!(doc["profile"]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .any(|row| row["name"] == "m0::main"));
}

#[test]
fn build_rejects_unknown_mode() {
    let hello = repo_root().join("examples").join("Hello.wang");
    let out = wang()
        .arg("build")
        .arg(&hello)
        .arg("--mode")
        .arg("nonsense")
        .output()
        .expect("run wang build");
    assert!(!out.status.success(), "unknown mode must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unknown build mode"), "{stderr}");
}

#[test]
fn build_bin_rejects_lib_mode() {
    let hello = repo_root().join("examples").join("Hello.wang");
    let out = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("--mode")
        .arg("lib")
        .output()
        .expect("run wang build-bin");
    assert!(!out.status.success(), "build-bin --mode lib must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("build-lib"), "{stderr}");
}

#[test]
fn build_defaults_and_explicit_native_produce_cranelift_apps() {
    let project = AppScratch(scratch("native-build"));
    let dir = &project.0;
    // Exercise FS and OS in child processes; each gets a fresh default sandbox.
    std::fs::write(dir.join("main.wang"), r#"
import FileSystem;
import OperatingSystem;
fn main() {
    FileSystem.write_text_atomic("marker", "old");
    FileSystem.write_text_atomic("marker", "new");
    OperatingSystem.set_cwd("child");
    Assert(OperatingSystem.cwd().EndsWith("child"));
    AssertEq(FileSystem.read_text("marker"), "new");
    FileSystem.revoke("read");
    AssertEq(Json.AsString(Json.Get(FileSystem.read_text_result("marker"), "kind")), "PermissionDenied");
    FileSystem.grant("read");
    AssertEq(Json.AsString(Json.Get(FileSystem.read_text_result("../outside"), "kind")), "SandboxViolation");
    OperatingSystem.stdio_write("stdout", "output\n");
    OperatingSystem.stdio_write("stderr", "error\n");
    OperatingSystem.exit(7);
}
"#).unwrap();
    let exercise = |label: &str, program: App<'_>| {
        let root = dir.join(label);
        std::fs::create_dir_all(root.join("child")).unwrap();
        let output = program.command().current_dir(&root)
            .env_remove("WANG_SANDBOX").env_remove("WANG_PLUGIN").output().unwrap();
        assert_eq!(output.status.code(), Some(7), "{label}: {output:?}");
        assert_eq!(output.stdout, b"output\n");
        assert_eq!(output.stderr.as_slice(), b"error\n");
        assert_eq!(std::fs::read(root.join("marker")).unwrap(), b"new");
        assert!(!root.join("child/marker").exists());
    };
    exercise("source", App::Run(&dir.join("main.wang")));
    exercise("archive", App::Run(&support::wbc_archive(dir, "main.wang", "app.wanglib")));
    for (label, mode) in [("default", "server"), ("native", "app")] {
        let out = dir.join(format!("dist-{label}"));
        let mut command = wang();
        command.current_dir(dir).args(["build", "main.wang"]);
        if label == "native" {
            command.args(["--target", "native", "--mode", "app"]);
        }
        let build = command.args(["--no-plugins", "-o"]).arg(&out).output().unwrap();
        assert!(build.status.success(), "{label}: {build:?}");
        let doc: serde_json::Value = serde_json::from_slice(
            &std::fs::read(out.join("wang.pack.json")).unwrap(),
        ).unwrap();
        assert_eq!(doc["target"], "bin-aot");
        assert_eq!(doc["mode"], mode);
        let report = module_report(&doc);
        assert_eq!(report["plugins"], false);
        let exe = out.join(report["image"]["file"].as_str().unwrap());
        assert_eq!(report["image"]["bytes"], std::fs::metadata(&exe).unwrap().len());
        exercise(label, App::Native(&exe));
    }
}

#[test]
fn invalid_column_and_vector_windows_fail_in_vm_and_native() {
    let project = AppScratch(scratch("column-bounds"));
    let dir = &project.0;
    for (expr, message) in [
        ("const raw = Bytes.New(39); Soa.int32_get(Soa.int32_layout(5, 2), raw, 0, 0)", "inconsistent buffer size"),
        ("Soa.int32_table(-1, 2)", "invalid shape"),
        ("Soa.int32_table(536870912, 2)", "table too large"),
        ("Soa.int32_table(5, 2).load4(0, 2)", "column or row out of bounds"),
        ("Soa.int32_table(5, 2).store4(0, 3, v)", "column or row out of bounds"),
        ("Soa.int32_table(5, 2).get(2, 0)", "column or row out of bounds"),
        ("Simd.Load(Bytes.New(16), -1)", "byte range out of bounds"),
        ("Simd.Store(Bytes.New(16), 1, v)", "byte range out of bounds"),
    ] {
        std::fs::write(dir.join("main.wang"), format!(
            "import Soa; fn main() {{ const v = Simd.Int32x4(1, 2, 3, 4); {expr}; }}"
        )).unwrap();
        let vm = wang().current_dir(dir).args(["run", "main.wang"]).output().unwrap();
        let build = wang().current_dir(dir).args(["build", "main.wang", "--no-plugins", "-o", "bin"])
            .output().unwrap();
        assert!(build.status.success(), "{expr}: {build:?}");
        let doc: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("bin/wang.pack.json")).unwrap(),
        ).unwrap();
        let exe = dir.join("bin").join(module_report(&doc)["image"]["file"].as_str().unwrap());
        let native = Command::new(exe).current_dir(dir).output().unwrap();
        for result in [vm, native] {
            assert!(!result.status.success(), "{expr}: {result:?}");
            assert!(String::from_utf8_lossy(&result.stderr).contains(message), "{expr}: {result:?}");
        }
    }
}

#[test]
fn removed_cpp_entry_points_are_rejected() {
    let project = AppScratch(scratch("removed-backend"));
    let dir = &project.0;
    std::fs::write(dir.join("main.wang"), "fn main() {}").unwrap();
    for (args, removed) in [
        (&["build-cpp", "main.wang"][..], "build-cpp"),
        (&["build", "main.wang", "--emit-cpp"][..], "--emit-cpp"),
    ] {
        let output = wang().current_dir(dir).args(args).args(["-o", "out"]).output().unwrap();
        assert!(!output.status.success(), "{args:?} should be rejected");
        assert!(String::from_utf8_lossy(&output.stderr).contains(removed), "{output:?}");
        assert!(!dir.join("out").exists(), "unexpected build for {args:?}");
    }
}

#[test]
fn build_bin_outputs_a_standalone_executable() {
    let dir = scratch("build-bin");
    let hello = repo_root().join("examples").join("Hello.wang");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("-o")
        .arg(&out_dir)
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "build-bin failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("Hello{}", std::env::consts::EXE_SUFFIX));
    assert!(exe.is_file(), "missing {}", exe.display());
    let run = Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run build-bin output");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "hello wang, total = 10");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_rejects_invalid_source_without_rewriting() {
    let dir = scratch("format-invalid");
    let file = dir.join("broken.wang");
    let original = "fn main() {\nconst a = ;\n}\n";
    std::fs::write(&file, original).expect("write probe");
    let out = wang()
        .arg("format")
        .arg(&file)
        .output()
        .expect("run wang format");
    assert!(!out.status.success(), "invalid source must fail");
    assert_eq!(
        std::fs::read_to_string(&file).expect("read probe"),
        original,
        "formatter must not rewrite unparsable source"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_preserves_raw_string_contents() {
    let dir = scratch("format-raw");
    let file = dir.join("raw.wang");
    let original = "fn main() {\n    const s = r#\"line1\n  line2\n      line3\"#;\n    Io.Println(s);\n}\n";
    std::fs::write(&file, original).expect("write probe");
    let out = wang()
        .arg("format")
        .arg(&file)
        .output()
        .expect("run wang format");
    assert!(
        out.status.success(),
        "format failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("read probe"),
        original,
        "raw string indentation must be byte-for-byte preserved"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(all(target_arch = "x86_64", any(windows, all(target_os = "linux", target_env = "musl"))))]
#[test]
fn native_retention_paths_artifacts_and_vm_replacement() {
    use std::fs;
    use serde_json::Value;
    let project = AppScratch(scratch("native-retention"));
    let dir = &project.0;
    fs::write(dir.join("main.wang"), r#"
var cache: int = warm();
fn warm() -> int { Io.Println(7); return 1; }
fn leaf(n: int) -> int {
    if (n < 1) { return 42; }
    return leaf(n - 1);
}
fn alpha() -> int { return leaf(2); }
fn beta() -> int { return leaf(3); }
fn unused() { Io.Println("NOT_A_RUNTIME_ROOT_942"); }
fn main() { Io.Println(beta() + alpha()); }
"#).unwrap();
    let pack = dir.join("out/wang.pack.json");
    let build = |backend: &str| -> Value {
        let out = wang().current_dir(dir)
            .args(["build-bin", "main.wang", "--backend", backend, "--no-plugins", "-o", "out"])
            .output().unwrap();
        assert!(out.status.success(), "{out:?}");
        let text = fs::read_to_string(&pack).unwrap();
        assert!(!text.contains("NOT_A_RUNTIME_ROOT_942"));
        assert!(!text.contains(dir.file_name().unwrap().to_str().unwrap()));
        serde_json::from_str(&text).unwrap()
    };
    let doc = build("native");
    assert_eq!(doc["target"], "bin-aot");
    let r = module_report(&doc);
    let entry = module_decision(r, "main.wang", false);
    assert_eq!(entry["id"], 0);
    assert!(entry["imports"].as_array().unwrap().is_empty());
    assert!(entry["packages"].as_array().unwrap().is_empty());
    let artifact = |kind: &str| dir.join("out").join(r[kind]["file"].as_str().unwrap());
    for kind in ["object", "image"] {
        let bytes = fs::read(artifact(kind)).unwrap();
        assert_eq!(r[kind]["bytes"], bytes.len() as u64);
        assert!(!r[kind]["sections"].as_array().unwrap().is_empty());
    }
    assert_eq!(r["image"]["appended_bytes"], 0);
    assert_eq!(r["image"]["bytes"], r["image"]["linked_bytes"]);
    #[cfg(windows)]
    assert!(r["image"]["imports"]["libraries"].as_array().unwrap().iter()
        .any(|v| v.as_str().unwrap().eq_ignore_ascii_case("kernel32.dll")));
    let run = Command::new(artifact("image")).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"7\n84\n");
    let inspect = || wang().current_dir(dir).env_remove("WANG_SANDBOX")
        .arg("run").arg(repo_root().join("tools/retention"))
        .args(["--", "--why", "m0", "--imports", "out/wang.pack.json"])
        .output().unwrap();
    let query = inspect();
    assert!(query.status.success(), "{query:?}");
    let output = String::from_utf8_lossy(&query.stdout);
    assert!(output.contains("m0 main.wang included"), "{output}");
    assert!(output.contains("module path: m0"), "{output}");
    let again = build("native");
    assert_eq!(module_report(&again)["modules"], r["modules"]);
    let vm = build("vm");
    assert_eq!(vm["target"], "bin");
    assert!(vm.get("retention").is_none());
    assert!(!inspect().status.success());
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn pe_runtime_domains_do_not_pull_in_unrelated_dlls_or_data() {
    use std::collections::BTreeSet;
    use std::fs;
    use object::{Object, ObjectSection};
    let project = AppScratch(scratch("pe-domains"));
    let dir = &project.0;
    let cases: &[(&str, &str, &[&str])] = &[
        ("empty", "fn main() {}", &[]),
        ("integer", "fn main() { Io.Println(42); }", &[]),
        ("clock", "import OperatingSystem; fn main() { Assert(OperatingSystem.now_ms() > 0); }", &["os"]),
        ("exec", r#"import OperatingSystem; fn main() {
            const argv: List<string> = List.New();
            const result = OperatingSystem.exec("wang-absent-native-fs-command-7fd964.exe", argv, "");
            AssertEq(Json.AsI64(Json.Get(result, "code")), -1);
            Assert(Json.AsString(Json.Get(result, "stderr")).Len() > 0);
        }"#, &["exec"]),
        ("atomic", r#"import Sync; fn main() {
            const a = Sync.atomic_i64(7);
            AssertEq(a.add(3, "seq_cst"), 7);
        }"#, &["sync"]),
        ("buffer", "fn main() { const b = Bytes.New(3); b[1] = 35; AssertEq(b[1], 35); }", &[]),
        ("file", r#"import FileSystem; fn main() {
            const data = Crypto.HexDecodeBytes("0041ff00");
            FileSystem.write_byte_buf("probe", data);
            AssertEq(FileSystem.read_byte_buf("probe"), data);
        }"#, &["fs"]),
        ("frame", r#"import Server; fn main() {
            const p = Server.pack_i64(-42, 1);
            AssertEq(Server.unpack_i64(p), -42);
            AssertEq(Server.frame_len(Server.frame(p)), 16);
        }"#, &[]),
        ("sysframe", r#"fn main() {
            const p = Sys.ServerPackI64(-42, 1);
            AssertEq(Sys.ServerUnpackI64(p), -42);
            AssertEq(Sys.ServerFrameLen(Sys.ServerFrame(p)), 16);
        }"#, &["frame_codec"]),
        ("udp", r#"fn main() {
            const s = Net.UdpBind("127.0.0.1:0");
            Net.SetTimeout(s, 3000);
            Net.UdpSendBytes(s, Net.LocalAddr(s), b"abc");
            const buffer = Bytes.New(5);
            AssertEq(Net.UdpRecvInto(s, buffer, 1, 3), 3);
            AssertEq(buffer[2], 98);
            Net.Close(s);
        }"#, &["net"]),
        ("rpc", r#"import Server; fn main() {
            const s = Server.bind("127.0.0.1:0");
            const addr = Server.addr(s);
            Server.start(s, "echo");
            const client = Server.rpc_client(addr);
            Net.SetTimeout(client.handle, 3000);
            AssertEq(client.call(b"echo"), b"echo");
            client.close();
            Server.shutdown(s, 0);
            AssertEq(Server.count(s), 0);
        }"#, &["net", "server"]),
    ];
    let mut empty_size = 0;
    for &(name, src, domains) in cases {
        let source = format!("{name}.wang");
        fs::write(dir.join(&source), src).unwrap();
        let vm = wang().current_dir(dir).env_remove("WANG_SANDBOX")
            .args(["run", &source]).output().unwrap();
        assert!(vm.status.success(), "{name}: {vm:?}");
        let build = wang().current_dir(dir).env_remove("WANG_AOT_CC")
            .args(["build-bin", &source, "--backend=native", "--no-plugins", "-o", "out"])
            .output().unwrap();
        assert!(build.status.success(), "{name}: {build:?}");
        let doc: serde_json::Value = serde_json::from_slice(
            &fs::read(dir.join("out/wang.pack.json")).unwrap()
        ).unwrap();
        let r = module_report(&doc);
        let stats = &r["pe_runtime"];
        assert!(stats["kept_chunks"].as_u64().unwrap() > 0);
        assert!(stats["omitted_raw_bytes"].as_u64().unwrap() > 0);
        let kept: BTreeSet<_> = stats["domains"].as_array().unwrap().iter()
            .map(|s| s.as_str().unwrap()).collect();
        assert_eq!(kept, domains.iter().copied().collect::<BTreeSet<_>>(), "{name}");
        let path = dir.join("out").join(format!("{name}.exe"));
        let bytes = fs::read(&path).unwrap();
        let net = domains.contains(&"net");
        assert_eq!(bytes.windows(10).any(|s| s.eq_ignore_ascii_case(b"ws2_32.dll")), net, "{name}");
        assert_eq!(bytes.windows(10).any(|s| s == b"WSAStartup"), net, "{name}");
        let marker = b"server: unknown handle";
        assert_eq!(bytes.windows(marker.len()).any(|s| s == marker), domains.contains(&"server"), "{name}");
        if name == "empty" { empty_size = bytes.len(); }
        if name == "rpc" { assert!(bytes.len() > empty_size); }
        let file = object::File::parse(bytes.as_slice()).unwrap();
        let imports = file.imports().unwrap().collect::<object::Result<Vec<_>>>().unwrap();
        assert_eq!(imports.iter().any(|s| s.library().eq_ignore_ascii_case(b"ws2_32.dll")), net);
        let pdata = file.section_by_name(".pdata").expect("MSVC unwind table");
        let word = |data: &[u8]| u32::from_le_bytes(data[..4].try_into().unwrap());
        let pe = word(&bytes[0x3c..]) as usize;
        let exception_dir = pe + 24 + 112 + 3 * 8;
        assert_eq!(u64::from(word(&bytes[exception_dir..])) + file.relative_address_base(), pdata.address());
        let count = word(&bytes[exception_dir + 4..]) as usize;
        assert!(count > 0 && count % 12 == 0);
        let mut previous = 0;
        for row in pdata.data().unwrap()[..count].chunks_exact(12) {
            let start = word(row);
            let end = word(&row[4..]);
            let info = word(&row[8..]);
            assert!(start >= previous && end > start && info != 0, "{name}: {row:?}");
            previous = end;
        }
        let native = Command::new(path).current_dir(dir).env_remove("WANG_SANDBOX").output().unwrap();
        assert_eq!(native.status.code(), vm.status.code(), "{name}: {native:?}");
        assert_eq!(native.stdout, vm.stdout, "{name}");
    }
}

#[test]
fn build_bin_aot_compiles_recursion_and_control_flow() {
    let dir = scratch("build-bin-aot-flow");
    let source = dir.join("main.wang");
    std::fs::write(
        &source,
        r#"fn fib(n: int) -> int {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn main() {
    var total = 0;
    for i in 0..5 {
        total += i;
    }
    Io.Println("fib={fib(10)} total={total}");
}
"#,
    )
    .expect("write AOT source");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&source)
        .arg("-o")
        .arg(&out_dir)
        .arg("--no-plugins")
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "AOT build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).output().expect("run AOT binary");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "fib=55 total=10");
    assert!(!out_dir.join("wang_host.dll").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_appends_the_plugin_host_without_a_sidecar() {
    let dir = scratch("build-bin-embedded-host");
    let source = dir.join("main.wang");
    std::fs::write(&source, "fn main() {\n    Io.Println(\"embedded\");\n}\n")
        .expect("write AOT source");
    let host = dir.join("fake_wang_host.bin");
    std::fs::write(&host, vec![0x5au8; 4096]).expect("write fake host");
    let out_dir = dir.join("out");
    let refused = wang().arg("build-bin").arg(&source).arg("-o").arg(dir.join("stock-refused"))
        .arg("--plugins").env("CWANG","0").env("WANG_HOST_RUNTIME",&host).output().unwrap();
    assert!(!refused.status.success() && String::from_utf8_lossy(&refused.stderr).contains("stock native plugin host is not admitted"),"{refused:?}");
    assert!(!dir.join("stock-refused").join(format!("main{}",std::env::consts::EXE_SUFFIX)).exists());
    let build = wang()
        .arg("build-bin")
        .arg(&source)
        .arg("-o")
        .arg(&out_dir)
        .arg("--plugins")
        .env("CWANG", "1")
        .env("WANG_HOST_RUNTIME", &host)
        .output()
        .expect("run wang build-bin");
    assert!(
        build.status.success(),
        "AOT build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(!out_dir.join("wang_host.dll").exists());
    assert!(!out_dir.join("libwang_host.so").exists());
    assert!(!out_dir.join("libwang_host.dylib").exists());
    let exe = out_dir.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(out_dir.join("wang.pack.json")).unwrap()
    ).unwrap();
    let image = &manifest["retention"]["image"];
    assert_eq!(image["appended_bytes"], 4096 + 16);
    assert_eq!(image["bytes"], std::fs::metadata(&exe).unwrap().len());
    assert_eq!(image["linked_bytes"].as_u64().unwrap() + 4096 + 16, image["bytes"].as_u64().unwrap());
    let run = Command::new(&exe).output().expect("run AOT binary");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "embedded");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_unsupported_feature_fails_in_default_and_explicit_native() {
    // Probe selection: the native AOT backend has no reflection runtime, so
    // `reflect.new` (which needs reflected type metadata to construct an
    // object at runtime) has no Cranelift lowering. It is a stable
    // unsupported feature: both the default and explicit native build
    // must report the error without producing a VM bundle.
    // (Earlier probes `class` instances and `math.pow` are now lowered and
    // were swapped out once implemented; do not leave a feature unimplemented
    // just to keep this probe green.)
    let dir = scratch("build-bin-aot-unsupported");
    let source = dir.join("main.wang");
    std::fs::write(
        &source,
        "class ReflectProbe {\n    hp: int;\n}\n\nfn main() {\n    const p = Reflect.New(\"ReflectProbe\");\n    Io.Println(p);\n}\n",
    )
    .expect("write unsupported source");
    for backend in ["native", "default"] {
        let out_dir = dir.join(format!("out-{backend}"));
        let mut command = wang();
        command.arg("build-bin").arg(&source).arg("-o").arg(&out_dir);
        if backend == "native" {
            command.args(["--backend", backend]);
        }
        let build = command.output().expect("run wang build-bin");
        assert!(
            !build.status.success(),
            "unsupported feature must fail loudly under {backend}"
        );
        let stderr = String::from_utf8_lossy(&build.stderr);
        assert!(stderr.contains("native AOT backend failed"), "{stderr}");
        assert!(stderr.contains("does not support"), "{stderr}");
        assert!(!out_dir.join("wang.pack.json").exists());
    }
    // The explicit vm backend still bundles the interpreter directly.
    let vm_source = dir.join("vm.wang");
    std::fs::write(
        &vm_source,
        "class Player {\n    hp: int;\n}\n\nfn main() {\n    const p = new Player { hp: 1 };\n    Io.Println(p.hp);\n}\n",
    )
    .expect("write vm source");
    let vm_dir = dir.join("out-vm");
    let vm = wang()
        .arg("build-bin")
        .arg(&vm_source)
        .arg("-o")
        .arg(&vm_dir)
        .arg("--backend")
        .arg("vm")
        .output()
        .expect("run wang build-bin --backend vm");
    assert!(
        vm.status.success(),
        "vm bundle failed: {}",
        String::from_utf8_lossy(&vm.stderr)
    );
    let exe = vm_dir.join(format!(
        "{}{}",
        vm_source.file_stem().unwrap().to_string_lossy(),
        std::env::consts::EXE_SUFFIX
    ));
    let run = Command::new(&exe).output().expect("run vm bundle");
    assert!(run.status.success(), "{:?}", run);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "1");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_rejects_implicit_vm_and_retired_backend_options() {
    let dir = scratch("build-bin-strict-options");
    for (args, expected) in [
        (&["build-bin", "--backend", "auto"][..], "use native or vm"),
        (&["build-bin", "--runtime", "ignored"][..], "requires an explicit VM bundle"),
        (&["build-bin", "--backend", "native", "--vm"][..], "cannot be used"),
        (&["build-bin", "--backend", "vm", "--target", "abc"][..], "VM bundles are host-only"),
        (&["build-bin", "--emit-cpp"][..], "unexpected argument"),
        (&["build-cpp"][..], "unrecognized subcommand"),
    ] {
        let result = wang().current_dir(&dir).args(args).output().unwrap();
        assert!(!result.status.success(), "{args:?}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(expected), "{args:?}: {result:?}");
        assert!(!dir.join("build").exists(), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_bin_vm_flag_keeps_the_embedded_bundle() {
    let dir = scratch("build-bin-vm");
    let hello = repo_root().join("examples").join("Hello.wang");
    let out_dir = dir.join("out");
    let build = wang()
        .arg("build-bin")
        .arg(&hello)
        .arg("-o")
        .arg(&out_dir)
        .arg("--vm")
        .output()
        .expect("run wang build-bin --vm");
    assert!(
        build.status.success(),
        "VM bundle failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let exe = out_dir.join(format!("Hello{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&exe).output().expect("run VM bundle");
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "hello wang, total = 10");
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn ownership_check_flags_use_after_move() {
    let dir = scratch("ownership");
    let bad = dir.join("bad.wang");
    std::fs::write(
        &bad,
        "class Ctx {\n    n: int;\n}\n\nfn touch(c: Ctx) -> int {\n    return 1;\n}\n\nfn main() {\n    var a = new Ctx { n: 0 };\n    var b = a;\n    Io.Println(\"{touch(a)}\");\n}\n",
    )
    .expect("write bad.wang");
    let out = wang()
        .arg("check")
        .arg(&bad)
        .arg("--ownership")
        .output()
        .expect("run wang check --ownership");
    assert!(!out.status.success(), "expected owned-mode violation to fail");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("E_MOVE_USE"), "missing E_MOVE_USE: {text}");

    let good = dir.join("good.wang");
    std::fs::write(
        &good,
        "class Ctx {\n    n: int;\n}\n\nfn touch(c: Ctx) -> int {\n    return 1;\n}\n\nfn main() {\n    var a = new Ctx { n: 0 };\n    var b = a;\n    Io.Println(\"{touch(b)}\");\n}\n",
    )
    .expect("write good.wang");
    let ok = wang()
        .arg("check")
        .arg(&good)
        .arg("--ownership")
        .output()
        .expect("run wang check --ownership");
    assert!(
        ok.status.success(),
        "clean program rejected: {}{}",
        String::from_utf8_lossy(&ok.stdout),
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(String::from_utf8_lossy(&ok.stdout).contains("ownership: ok"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_new_text_publish_never_replaces_destination() {
    use std::fs;
    let scratch = AppScratch(scratch("atomic-new-text"));
    let dir = &scratch.0;
    fs::write(dir.join("Main.wang"), r#"
import OperatingSystem;
fn main() {
    const args = OperatingSystem.args();
    const result = Sys.FsWriteTextNewAtomic(args.Get(0), args.Get(1));
    if (Json.AsBool(Json.Get(result, "ok"))) { Io.Println("winner"); }
    else { Io.Println(Json.AsString(Json.Get(result, "kind"))); }
}
"#).unwrap();
    let build = wang().current_dir(dir)
        .args(["build-bin", "Main.wang", "--backend=native", "--no-plugins", "-o", "out"])
        .output().unwrap();
    assert!(build.status.success(), "{build:?}");
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("out/wang.pack.json")).unwrap()).unwrap();
    let executable = dir.join("out").join(module_report(&doc)["image"]["file"].as_str().unwrap());
    support::wbc_archive(dir, "Main.wang", "probe.wanglib");
    for mode in ["vm", "wbc", "native"] {
        let invoke = |path: &str, value: &str| {
            let mut cmd = if mode == "native" { Command::new(&executable) } else {
                let mut cmd = wang();
                cmd.args(["run", if mode == "wbc" { "probe.wanglib" } else { "Main.wang" }, "--"]);
                cmd
            };
            cmd.current_dir(dir).args([path, value]).stdout(std::process::Stdio::piped()).spawn().unwrap()
        };
        let owned_name = format!("{mode}.txt");
        let name = owned_name.as_str();
        let root_rejected = invoke(".", "not-a-file").wait_with_output().unwrap();
        assert_eq!(String::from_utf8(root_rejected.stdout).unwrap().trim(), "InvalidPath");
        #[cfg(unix)]
        {
            let alias = format!("{name}.alias");
            let referent = format!("{name}.missing");
            std::os::unix::fs::symlink(&referent, dir.join(&alias)).unwrap();
            let rejected = invoke(&alias, "must-not-create").wait_with_output().unwrap();
            assert_eq!(String::from_utf8(rejected.stdout).unwrap().trim(), "SandboxViolation");
            assert!(!dir.join(&referent).exists());
            assert_eq!(fs::read_link(dir.join(&alias)).unwrap(), PathBuf::from(&referent));
        }
        let first = invoke(name, "one🙂");
        let second = invoke(name, "two");
        let first = first.wait_with_output().unwrap();
        let second = second.wait_with_output().unwrap();
        assert!(first.status.success() && second.status.success(), "{first:?} {second:?}");
        let first = String::from_utf8(first.stdout).unwrap();
        let second = String::from_utf8(second.stdout).unwrap();
        assert!((first.trim() == "winner" && second.trim() == "AlreadyExists") ||
                (second.trim() == "winner" && first.trim() == "AlreadyExists"), "{first:?} {second:?}");
        let expected = if first.trim() == "winner" { "one🙂" } else { "two" };
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), expected);
        let rejected = invoke(name, "overwrite").wait_with_output().unwrap();
        assert_eq!(String::from_utf8(rejected.stdout).unwrap().trim(), "AlreadyExists");
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), expected);
        assert!(fs::read_dir(dir).unwrap().all(|entry| {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            !name.starts_with(".tmp-") && !name.starts_with(".wang-tmp-") && !name.contains(".txt.tmp-")
        }));
    }
}

#[test]
fn yamlconfig_checked_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("yamlconfig-checked"));
    std::fs::write(scratch.0.join("main.wang"), r#"
import YamlConfig;
fn main() {
    const valid = YamlConfig.try_parse_number_text("a: 18446744073709551615", 64, 32, 4, 8);
    Assert(valid.ok);
    Assert(Json.AsString(Json.Get(valid.value, "a")) == "18446744073709551615");
    const invalid = YamlConfig.try_parse_number_text("a: 1\na: 2", 64, 32, 4, 8);
    Assert(!invalid.ok);
    Assert(invalid.code == "duplicate_key");
    Assert(invalid.line == 2);
    Assert(Json.Type(invalid.value) == "null");
    Io.Println("yaml checked");
}
"#).unwrap();
    compare_vm_archive_native(&scratch.0, b"yaml checked\n");
}

#[test]
fn watch_result_contract_runs_vm_archive_native_and_rejects_root_drift() {
    let scratch = AppScratch(scratch("watch-result-archive"));
    let dir = &scratch.0;
    std::fs::create_dir(dir.join("other")).unwrap();
    std::fs::write(dir.join("watch.txt"), "baseline").unwrap();
    std::fs::write(dir.join("other/watch.txt"), "different").unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import FileSystem;
import IoStreams;
fn main() {
    const root = FileSystem.root();
    const before = IoStreams.watch_snapshot_result("watch.txt");
    Assert(before.ok && before.exists);
    FileSystem.set_root_for_test(FileSystem.join(root, "other"));
    const drift = IoStreams.watch_poll_result(before);
    FileSystem.set_root_for_test(root);
    Assert(!drift.ok);
    Assert(drift.kind == "InvalidSnapshot");
    Assert(IoStreams.watch_poll_result(before).event == "unchanged");
    const absent = IoStreams.watch_snapshot_result("new.txt");
    Assert(absent.ok && !absent.exists);
    FileSystem.write_text("new.txt", "created");
    const created = IoStreams.watch_poll_result(absent);
    Assert(created.event == "created");
    FileSystem.grant("delete");
    FileSystem.remove("new.txt");
    FileSystem.revoke("delete");
    const deleted = IoStreams.watch_poll_result(created.current);
    Assert(deleted.event == "deleted");
    Assert(!deleted.current.exists);
    Io.Println("watch checked");
}
"#).unwrap();
    let strict = wang().current_dir(dir).args(["check", "main.wang", "--ownership"]).output().unwrap();
    assert!(strict.status.success(), "watch strict ownership: {}", String::from_utf8_lossy(&strict.stderr));
    compare_vm_archive_native(dir, b"watch checked\n");
}

#[test]
fn jsonwire_structured_log_page_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("jsonwire-log-archive"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r###"
import FileSystem;
import JsonWire;
fn main() {
    Log.SetClock(1765372800000);
    Log.Configure("events.log", "info", 4096, 1);
    Log.SetAppender("file");
    Log.SetFormat("json");
    Log.SetLogger("journal");
    Log.SetMaxLines(0);
    Log.InfoFields("created", Json.Parse(r##"{"id":42}"##));
    Log.Event("warn", "deleted", Json.Parse(r##"{"id":42}"##));
    Log.Flush();
    const input = FileSystem.read_byte_buf_limited("events.log", 4096);
    Assert(input.ok);
    const page = JsonWire.scan_log_lines_window(input.data, 0, input.data.Len(), 4096, 1024, 2, 8, 128, 16);
    Assert(page.ok);
    Assert(page.records.Len() == 2);
    const second = page.records.Get(1);
    const record = Json.Parse(page.data.Slice(second.start, second.end).AsString());
    Assert(Json.AsString(Json.Get(record, "message")) == "deleted");
    Assert(Json.AsString(Json.Get(record, "level")) == "WARN");
    const torn = JsonWire.scan_log_lines_window(input.data, 0, input.data.Len() - 1, 4096, 1024, 2, 8, 128, 16);
    Assert(!torn.ok && torn.code == "unterminated_line");
    Assert(torn.records.Len() == 0);
    Log.SetAppender("console");
    FileSystem.grant("delete");
    FileSystem.remove("events.log");
    FileSystem.revoke("delete");
    Io.Println("structured log page");
}
"###).unwrap();
    compare_vm_archive_native(dir, b"structured log page\n");
}

#[test]
fn timer_snapshot_restore_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("timer-snapshot"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import Timer;
fn main() {
    const source = Timer.schedule(0, 4);
    Assert(source.at("a", 5));
    Assert(source.every("b", 5, 10));
    Assert(source.at("c", 6));
    Assert(source.move_to("c", 5));
    Assert(source.cancel("b"));
    Assert(source.every("b", 5, 10));
    const saved = source.snapshot(3);
    Assert(saved.ok);
    Assert(saved.entries.Get(0).key == "a");
    Assert(saved.entries.Get(1).key == "c");
    Assert(saved.entries.Get(2).key == "b");
    const receiver = Timer.schedule(1, 1);
    Assert(receiver.at("keep", 2));
    Assert(!receiver.restore(saved, 3, 3).ok);
    Assert(receiver.has("keep") && receiver.len() == 1);
    Assert(receiver.restore(saved, 4, 3).ok);
    Assert(receiver.at("new", 5));
    const events = receiver.advance(5, 4).events;
    Assert(events.Get(0).key == "a");
    Assert(events.Get(1).key == "c");
    Assert(events.Get(2).key == "b");
    Assert(events.Get(2).next_ms == 15);
    Assert(events.Get(3).key == "new");
    Io.Println("timer snapshot");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"timer snapshot\n");
}

#[test]
fn uri_origin_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("uri-origin"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import Uri;
fn main() {
    Assert(Uri.same_origin("HTTPS://EXAMPLE.TEST:00443/path", "https://example.test", 128));
    Assert(Uri.same_origin("http://[::ffff:192.0.2.1]", "http://[0:0:0:0:0:ffff:c000:0201]", 128));
    Assert(!Uri.same_origin("http://[::ffff:192.0.2.1]", "http://192.0.2.1", 128));
    Assert(!Uri.same_origin("http://example.test.", "http://example.test", 128));
    const refused = Uri.origin("http://0x7f000001", 128);
    Assert(!refused.ok && refused.code == "ambiguous_numeric_host");
    Assert(Uri.parse("http://0x7f000001").ok);
    Assert(Uri.origin("http://user@example.test", 128).code == "userinfo");
    Assert(Uri.origin("http://[::1::2]", 128).code == "bad_host");
    Io.Println("origin checked");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"origin checked\n");
}

#[test]
fn bigint_bounded_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("bigint-bounded"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import BigInt;
fn main() {
    const product = BigInt.try_multiply_limited("-999999999999999999", "999999999999999999", 19, 9);
    Assert(product.ok && product.value == "-999999999999999998000000000000000001");
    const division = BigInt.try_div_rem_limited("-17", "5", 3, 6);
    Assert(division.ok && division.quotient == "-3" && division.remainder == "-2");
    const refused = BigInt.try_div_rem_limited("999999999999999999", "1000000000", 18, 10);
    Assert(!refused.ok && refused.code == "work_limit" && refused.quotient == "" && refused.remainder == "");
    Assert(BigInt.try_div_rem_limited("1", "-00", 3, 10).code == "division_by_zero");
    Assert(BigInt.try_multiply_limited("000001", "0", 5, 9).code == "input_limit");
    Assert(BigInt.mul("2", "3") == "6");
    Io.Println("bigint bounded");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"bigint bounded\n");
}

#[test]
fn csv_bounded_export_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("csv-bounded-export"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import CsvStream;
fn main() {
    const rows: List<CsvStream.Row> = List.New();
    const fields: List<string> = List.New();
    fields.Push("\"🧾\r\n");
    fields.Push("中");
    rows.Push(new CsvStream.Row { fields: fields });
    const empty: List<string> = List.New();
    empty.Push("");
    rows.Push(new CsvStream.Row { fields: empty });
    const accepted = CsvStream.try_encode_rows_limited(rows, "界", 2, 2, 17);
    Assert(accepted.ok && accepted.chars == 17 && accepted.text == CsvStream.encode_rows(rows, "界"));
    const refused = CsvStream.try_encode_rows_limited(rows, "界", 2, 2, 16);
    Assert(!refused.ok && refused.code == "output_limit" && refused.record == 2 && refused.text == "");
    Assert(CsvStream.try_encode_rows_limited(rows, "\r", 2, 2, 17).code == "invalid_delimiter");
    Assert(CsvStream.try_encode_rows_limited(rows, ",", 1, 2, 17).code == "record_limit");
    Io.Println("csv bounded export");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"csv bounded export\n");
}

#[test]
fn calendar_wire_gate_cron_horizon_vm_archive_native() {
    let scratch = AppScratch(scratch("cron-bounded-horizon"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import Cron;
fn main() {
    const every = Cron.parse("* * * * *");
    const first = every.try_next_after(-1, 1);
    Assert(first.ok && first.epoch_ms == 0);
    const all = every.try_next_matches(-1, 3, 3);
    Assert(all.ok && all.times.Len() == 3 && all.times.Get(2) == 120000);
    const fail = every.try_next_matches(-1, 3, 2);
    Assert(!fail.ok && fail.code == "no_match_within_horizon" && fail.times.Len() == 0);
    const last: int64 = 9223372036854720000;
    Assert(every.try_next_after(last - 1, 1).epoch_ms == last);
    Assert(every.try_next_after(last, 1).code == "range_exhausted");
    const weekly = Cron.parse_at("15 0 * * 0,SUN,7", 480);
    Assert(weekly.try_next_after(1704557700000, 10079).code == "no_match_within_horizon");
    Assert(weekly.try_next_after(1704557700000, 10080).epoch_ms == 1705162500000);
    Assert(every.next_after(0) == 60000);
    Io.Println("cron bounded");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"cron bounded\n");
}

#[test]
fn calendar_wire_gate_datetime_rfc3339_vm_archive_native() {
    let scratch = AppScratch(scratch("datetime-strict-rfc3339"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import DateTime;
fn main() {
    const east = DateTime.try_parse_rfc3339("1970-01-01T05:30:00.987+05:30");
    Assert(east.ok && east.epoch_ms == 987 && east.offset_minutes == 330);
    const west = DateTime.try_parse_rfc3339("1969-12-31T18:29:59.9-05:30");
    Assert(west.ok && west.epoch_ms == -100 && west.offset_minutes == -330);
    Assert(DateTime.try_parse_rfc3339("2023-02-29T00:00:00Z").code == "invalid_date");
    Assert(DateTime.try_parse_rfc3339("2024-01-01T00:00:60Z").code == "invalid_time");
    Assert(DateTime.try_parse_rfc3339("2024-01-01T00:00:00.1234Z").code == "fraction_precision");
    const unknown = DateTime.try_parse_rfc3339("2024-01-01T00:00:00-00:00");
    Assert(!unknown.ok && unknown.code == "unknown_offset" && unknown.epoch_ms == 0);
    Assert(DateTime.parse_iso("1970-01-01 05:30:00.98765+0530").to_epoch_ms() == 987);
    Io.Println("rfc3339 checked");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"rfc3339 checked\n");
}

#[test]
fn asset_ascii_case_consistent_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("asset-case-consistent"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import FileSystem;
fn main() {
    const files: List<string> = List.New();
    files.Push("Art/Hero.png");
    files.Push("Art/Villain.png");
    const good = FileSystem.index_virtual_files_ascii_case_consistent("Pack/./Game", files, 2, 128, 128);
    Assert(good.ok && good.keys.Get(0) == "Pack/Game/Art/Hero.png");
    files.Push("art/图.mesh");
    Assert(FileSystem.index_virtual_files("Pack/./Game", files, 3, 128, 128).ok);
    const refused = FileSystem.index_virtual_files_ascii_case_consistent("Pack/./Game", files, 3, 128, 128);
    Assert(!refused.ok && refused.code == "ascii_case_collision" && refused.at == 2 && refused.other == 0 && refused.keys.Len() == 0);
    files.Set(2, "Art/Hero.png");
    Assert(FileSystem.index_virtual_files_ascii_case_consistent("Pack/./Game", files, 3, 128, 128).code == "duplicate_file");
    Io.Println("asset case checked");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"asset case checked\n");
}

#[test]
fn wav_bounded_peak_blocks_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("wav-peak-blocks"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import Wav;
fn main() {
    const pcm = Crypto.HexDecodeBytes("ff0080ff7fff7f00801100f7ff55");
    const before = Crypto.HexEncode(pcm);
    const accepted = Wav.peak_blocks_pcm16(pcm, 1, 3, 2, 2, 2, 3);
    Assert(accepted.ok && accepted.blocks.Len() == 2 && accepted.channels == 2);
    const first = accepted.blocks.Get(0);
    Assert(first.left_minimum == -32768 && first.left_maximum == 32767);
    Assert(first.right_minimum == -32768 && first.right_maximum == 32767);
    const last = accepted.blocks.Get(1);
    Assert(last.frame_offset == 2 && last.frames == 1 && last.left_minimum == 17 && last.right_maximum == -9);
    const refused = Wav.peak_blocks_pcm16(pcm, 1, 3, 2, 2, 1, 3);
    Assert(!refused.ok && refused.code == "block_limit" && refused.blocks.Len() == 0);
    Assert(Wav.peak_blocks_pcm16(pcm, 0, 2147483647, 2, 1, 2, 2147483647).code == "invalid_window");
    Assert(Crypto.HexEncode(pcm) == before);
    Io.Println("wav peak blocks");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"wav peak blocks\n");
}

#[test]
fn wav_stream_peaks_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("wav-stream-peaks"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import Wav;
fn main() {
    const pcm = Crypto.HexDecodeBytes("ff0080ff7fff7f00801100f7ff55");
    const accum = Wav.new_peak_accumulator(2, 2, 3, 2);
    Assert(accum.feed(pcm, 1, 1, 0, 1).ok);
    const refused = accum.feed(pcm, 5, 2, 0, 2);
    Assert(!refused.ok && refused.code == "batch_block_limit" && refused.next_frame == 1 && refused.blocks.Len() == 0);
    const accepted = accum.feed(pcm, 5, 2, 1, 2);
    Assert(accepted.ok && accepted.blocks.Len() == 1 && accepted.next_frame == 3);
    const first = accepted.blocks.Get(0);
    Assert(first.frame_offset == 0 && first.frames == 2 && first.left_minimum == -32768 && first.right_maximum == 32767);
    Assert(accum.finish(0).code == "batch_block_limit");
    const final = accum.finish(1);
    Assert(final.ok && final.finished && final.blocks.Len() == 1);
    Assert(final.blocks.Get(0).frame_offset == 2 && final.blocks.Get(0).right_minimum == -9);
    Assert(accum.finish(0).blocks.Len() == 0);
    Assert(accum.feed(pcm, 1, 1, 1, 1).code == "finished");
    Io.Println("wav streaming peaks");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"wav streaming peaks\n");
}

#[test]
fn scoped_soa_owner_mutation_matches_vm_archive_native() {
    let scratch = AppScratch(scratch("soa-scoped-owner"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), include_str!("../../../tests/SoaAddScaledAlias.test.wang")).unwrap();
    let checked = wang().current_dir(dir).args(["check", "main.wang", "--ownership"]).output().unwrap();
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));
    compare_vm_archive_native(dir, concat!(
        "6f000000010000800000008015cd5b0700000000ffffffff01000000ffffffbf22ffffffb3feffff0700000000000080ffffff7ff5ffffff21000000b3ffffff8ed73e0dbc0100005b0000005c0000005d0000005e0000005f00000060000000610000006200000063000000\n",
        "6f000000faffffff0000000016cd5b070b000080deffff7f4e0000807128c1b222ffffffb3feffff0700000000000080ffffff7ff5ffffff21000000b3ffffff8ed73e0dbc0100005b0000005c0000005d0000005e0000005f00000060000000610000006200000063000000\n",
    ).as_bytes());
}

#[test]
fn stdlib_ownership_repair_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("stdlib-ownership-repair"));
    let dir = &scratch.0;
    let strict_imports = dir.join("StrictImports.wang");
    let packages = [
        "BaseEnc", "BigInt", "Binary", "BinaryFloat", "Checksum", "Cli", "Cron",
        "CsvBytes", "CsvStream", "DateTime", "Decimal", "Flags", "Framing", "FileSystem",
        "Heap", "Hit2D", "IoStreams", "JsonWire", "MinStd", "OperatingSystem", "Png", "PngCompressed", "Server", "Soa", "SoaFloat",
        "Stopwatch", "Sync", "TickTrace", "Timer", "Uri", "Utf8", "Wav", "YamlConfig", "Zlib",
    ];
    let mut source = packages.iter().map(|name| format!("import {name};\n")).collect::<String>();
    source.push_str("fn main() {}\n");
    std::fs::write(&strict_imports, source).unwrap();
    let strict = wang().current_dir(dir).arg("check").arg(&strict_imports).arg("--ownership").output().unwrap();
    assert!(strict.status.success(), "34 strict builtin imports: {}", String::from_utf8_lossy(&strict.stderr));

    std::fs::write(dir.join("main.wang"), r#"
import YamlConfig;
import Heap;
import Wav;
import Cron;
import BigInt;
import CsvStream;
import CsvBytes;
import Framing;
import Cli;
fn main() {
    const yaml = YamlConfig.try_parse_number_text("a:\n  b: 2", 12, 10, 2, 2);
    Assert(yaml.ok);
    const q = Heap.min_queue();
    Assert(q.push("a", 4) && q.push("b", 2) && q.change("a", 1));
    Assert(q.pop().key == "a" && q.pop().key == "b");
    Assert(BigInt.add("-17", "5") == "-12" && BigInt.add("5", "-17") == "-12");
    Assert(BigInt.gcd("48", "18") == "6" && BigInt.lcm("48", "18") == "144");
    const schedule = Cron.parse("5 * * * *");
    const shifted = schedule.with_offset(60);
    shifted.minutes.Set(0, 15);
    Assert(schedule.minutes.Get(0) == 5 && shifted.minutes.Get(0) == 15);
    const reader = CsvStream.reader(",", 2, 32, 3);
    const batch = reader.feed("a,b\r\nx,\"bad");
    Assert(batch.ok && batch.rows.Len() == 1 && batch.rows.Get(0).fields.Get(1) == "b");
    Assert(reader.finish().code == "unterminated_quote");
    Assert(batch.rows.Get(0).fields.Get(0) == "a");
    const bad = CsvStream.parse("a,b\r\nx,y,z", ",", 2, 32, 3);
    Assert(!bad.ok && bad.rows.Len() == 0);
    const byte_reader = CsvBytes.reader(",", 2, 32, 3);
    Assert(byte_reader.feed_window(b"a,b\n", 0, 4, 4).batch.rows.Len() == 1);
    const frame = Framing.decoder("varint", 2);
    Assert(!frame.next(Crypto.HexDecodeBytes("0200"), 0).ready);
    const complete = frame.next(Crypto.HexDecodeBytes("ff"), 0);
    Assert(complete.ready && Crypto.HexEncode(complete.payload) == "00ff");
    const empty = frame.next(Crypto.HexDecodeBytes("00"), 0);
    Assert(empty.ready && empty.payload.Len() == 0 && Crypto.HexEncode(complete.payload) == "00ff");
    const labels: [string] = ["A", "B"];
    const table = Cli.table(labels, true);
    labels[0] = "changed";
    Assert(table.headers[0] == "A");
    const accumulator = Wav.new_peak_accumulator(1, 1, 1, 1);
    const peak = accumulator.feed(Crypto.HexDecodeBytes("0080"), 0, 1, 1, 1);
    Assert(peak.ok && peak.blocks.Get(0).left_minimum == -32768);
    Io.Println("stdlib ownership checked");
}
"#).unwrap();
    let strict = wang().current_dir(dir).args(["check", "main.wang", "--ownership"]).output().unwrap();
    assert!(strict.status.success(), "ownership consumer: {}", String::from_utf8_lossy(&strict.stderr));
    compare_vm_archive_native(dir, b"stdlib ownership checked\n");
}

#[test]
fn wbc_duplicate_module_nominals_survive_field_and_container_rehydration() {
    let scratch = AppScratch(scratch("wbc-duplicate-nominals"));
    let dir = &scratch.0;
    std::fs::write(dir.join("Left.wang"), r#"
pub class Reader {
    value: int32;
    pub fn read() -> int32 { return self.value + 10; }
    pub fn only_left() -> int32 { return self.value + 100; }
}
pub fn make() -> Reader { return new Reader { value: 1 }; }
"#).unwrap();
    std::fs::write(dir.join("Right.wang"), r#"
pub class Reader {
    value: int32;
    pub fn read() -> int32 { return self.value + 20; }
    pub fn only_right() -> int32 { return self.value + 200; }
}
pub fn make() -> Reader { return new Reader { value: 2 }; }
"#).unwrap();
    std::fs::write(dir.join("main.wang"), r#"
import "./Left.wang" as Left;
import "./Right.wang" as Right;
class Pair {
    a: Left.Reader;
    b: Right.Reader;
}
fn main() {
    const pair = new Pair { a: Left.make(), b: Right.make() };
    Assert(pair.a.read() == 11 && pair.a.only_left() == 101);
    Assert(pair.b.read() == 22 && pair.b.only_right() == 202);
    const ls: List<Left.Reader> = List.New();
    const rs: Map<string, Right.Reader> = Map.New();
    ls.Push(Left.make());
    rs.Set("r", Right.make());
    Assert(ls.Get(0).only_left() == 101 && rs.Get("r").only_right() == 202);
    Assert(ls.Get(0).read() == 11 && rs.Get("r").read() == 22);
    Io.Println("nominal receivers checked");
}
"#).unwrap();
    compare_vm_archive_native(dir, b"nominal receivers checked\n");
}

#[test]
fn virtual_asset_guid_index_contract_runs_vm_archive_native() {
    let scratch = AppScratch(scratch("virtual-asset-guid-index"));
    let dir = &scratch.0;
    std::fs::write(dir.join("main.wang"), r#"
import FileSystem;
fn main() {
    const paths: List<string> = List.New();
    const ids: List<string> = List.New();
    paths.Push("Art/Hero.png");
    ids.Push("F1234567-89AB-CDEF-0123-456789ABCDEF");
    paths.Push("Scene/Main");
    ids.Push("00000000000000000000000000000001");
    const first = FileSystem.index_virtual_assets("Pack", paths, ids, 2, 128, 128);
    Assert(first.ok && first.keys.Len() == 2);
    const found = first.lookup_guid("F123456789ABCDEF0123456789ABCDEF");
    Assert(found.ok && found.at == 0 && found.key == "Pack/Art/Hero.png");
    Assert(first.lookup_guid("00000000-0000-0000-0000-000000000001").at == 1);
    paths.Set(0, "Art/HeroRenamed.png");
    const next = FileSystem.index_virtual_assets("Pack", paths, ids, 2, 128, 128);
    Assert(next.lookup_guid(found.guid).key == "Pack/Art/HeroRenamed.png");
    Assert(first.lookup_guid(found.guid).key == "Pack/Art/Hero.png");
    ids.Set(1, "F123456789ABCDEF0123456789ABCDEF");
    const rejected = FileSystem.index_virtual_assets("Pack", paths, ids, 2, 128, 128);
    Assert(!rejected.ok && rejected.code == "duplicate_guid" && rejected.at == 1 && rejected.other == 0 && rejected.keys.Len() == 0);
    Io.Println("asset guid checked");
}
"#).unwrap();
    let strict = wang().current_dir(dir).args(["check", "main.wang", "--ownership"]).output().unwrap();
    assert!(strict.status.success(), "GUID strict ownership: {}", String::from_utf8_lossy(&strict.stderr));
    compare_vm_archive_native(dir, b"asset guid checked\n");
}
