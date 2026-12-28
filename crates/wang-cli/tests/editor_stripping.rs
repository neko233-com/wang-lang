mod support;
use std::fs;
use std::process::Command;

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

const EDITOR_HOST: &str = r#"
    @Editor.Host
    pub fn Open() -> Request {
        return new Request { message: "callback ran" };
    }
    pub class Request {
        message: string;
        pub fn Trigger(name: string, id: string) -> bool {
            return name == "Preview" && id == "preview";
        }
    }
"#;

#[test]
fn explicit_and_inferred_editor_entries_dispatch_without_writing_sources() {
    let dir = support::exclusive_temp_dir("editor-host");
    let file = dir.join("Extensions.wang");
    let sdk = dir.join("Api.wang");
    let source = r#"
        import "Api.wang" as ui;
        @Editor.Toolbar("Preview", id="preview")
        fn Preview(r:ui.Request) { Io.Println(r.message); }
        @Editor.Toolbar("Other", id="other")
        fn Other() { Panic("unselected callback executed"); }
    "#;
    fs::write(&sdk, EDITOR_HOST).unwrap();
    fs::write(&file, source).unwrap();
    for explicit in [false, true] {
        let mut cmd = wang();
        cmd.arg("run").arg(&file);
        if explicit {
            // Arguments after -- belong to the program, even when spelled like flags.
            cmd.args(["--editor-entry", "--", "--strip-editor"]);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "callback ran");
    }
    assert_eq!(fs::read_to_string(&sdk).unwrap(), EDITOR_HOST);
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    let sources = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "wang"))
        .count();
    assert_eq!(sources, 2);
}

#[test]
fn button_uses_the_bound_handlers_signature() {
    let dir = support::exclusive_temp_dir("editor-handler-arity");
    let file = dir.join("Extensions.wang");
    fs::write(dir.join("Api.wang"), EDITOR_HOST).unwrap();
    fs::write(
        &file,
        r#"
        import "Api.wang" as ui;
        @Editor.Button("Preview", id="preview", onClick=Handle)
        fn Preview() { Panic("must use the bound handler"); }
        fn Handle(request:ui.Request) { Io.Println(request.message); }
        "#,
    )
    .unwrap();
    let out = wang()
        .args(["--editor-entry", "run"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "callback ran");
}

#[test]
fn required_host_and_manual_main_are_mutually_exclusive() {
    let dir = support::exclusive_temp_dir("editor-main");
    let file = dir.join("Extensions.wang");
    fs::write(dir.join("Api.wang"), EDITOR_HOST).unwrap();
    for import in ["", r#"import "Api.wang" as ui;"#] {
        fs::write(
            &file,
            format!(
                r#"{import}
            fn main() {{ Io.Println("manual main ran"); }}"#
            ),
        )
        .unwrap();
        let out = wang()
            .arg("run")
            .arg(&file)
            .arg("--editor-entry")
            .output()
            .unwrap();
        let message = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && message.contains("Editor.Host"),
            "{message}"
        );
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn player_cannot_request_editor_execution() {
    let dir = support::exclusive_temp_dir("incompatible-editor-flags");
    let file = dir.join("main.wang");
    fs::write(&file, r#"fn main() { Io.Println("unexpected"); }"#).unwrap();
    for (first, second) in [
        ("--editor-entry", "--strip-editor"),
        ("--strip-editor", "--editor-entry"),
    ] {
        for before in 0..=2 {
            let mut cmd = wang();
            let flags = [first, second];
            cmd.args(&flags[..before])
                .arg("run")
                .arg(&file)
                .args(&flags[before..]);
            let out = cmd.output().unwrap();
            let message = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && message.contains(first) && message.contains(second),
                "flags before subcommand={before}: {message}"
            );
            assert!(out.stdout.is_empty());
        }
    }
}

#[test]
fn precompiled_archives_reject_source_only_editor_flags_before_execution() {
    let dir = support::exclusive_temp_dir("editor-archive-flags");
    fs::write(
        dir.join("main.wang"),
        r#"@Editor.Only fn Tool(){ Io.Println("archive ran"); } fn main(){ Tool(); }"#,
    )
    .unwrap();
    let archive = support::wbc_archive(&dir, "main.wang", "game.wanglib");
    for flag in ["--editor-entry", "--strip-editor"] {
        for options in [
            &[][..],
            &["--watch"],
            &["--watch", "--watch-batch"],
            &["--error-format", "json"],
            &["--watch", "--error-format", "json"],
        ] {
            let out = wang()
                .arg("run")
                .arg(&archive)
                .args(options)
                .arg(flag)
                .output()
                .unwrap();
            let message = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{flag} {options:?}: {out:?}"
            );
            assert!(
                message.contains(flag) && message.contains(".wanglib"),
                "{message}"
            );
            assert!(!message.contains("[wanglib] watching"));
            if options.contains(&"json") {
                serde_json::from_str::<serde_json::Value>(&message).unwrap();
            }
        }
    }
    // Arguments after the separator still belong to the archived program.
    for options in [&[][..], &["--", "--editor-entry", "--strip-editor"]] {
        let out = wang()
            .arg("run")
            .arg(&archive)
            .args(options)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "archive ran");
    }
}

#[test]
fn callback_references_are_selected_by_namespace_and_argument_slot() {
    let dir = support::exclusive_temp_dir("callback-slots");
    let file = dir.join("main.wang");
    fs::write(
        &file,
        r#"
        @ShowIf(VendorFlag)
        @Button(onClick=VendorHandler)
        @Editor.ShowIf(Visible)
        @Editor.EnableIf(Visible)
        @Editor.Button(Reset, onClick=Execute)
        @Editor.OnValueChanged(Execute)
        class Gauge { x:int32; }
        fn Visible()->bool{return true;}
        fn Execute(){}
        fn main(){}
    "#,
    )
    .unwrap();
    let result = wang().arg("ast").arg(&file).arg("--json").output().unwrap();
    assert!(result.status.success());
    let ast: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let tags = &ast["items"][0]["annotations"];
    let kind = |tag: usize, arg: usize| &tags[tag]["args"][arg]["value"]["kind"];
    assert_eq!(kind(0, 0), "string");
    assert_eq!(kind(1, 0), "string");
    assert_eq!(kind(2, 0), "function_ref");
    assert_eq!(kind(3, 0), "function_ref");
    assert_eq!(kind(4, 0), "string");
    assert_eq!(kind(4, 1), "function_ref");
    assert_eq!(kind(5, 0), "function_ref");
}

#[test]
fn retired_marker_is_rejected_instead_of_leaking_into_a_player() {
    let dir = support::exclusive_temp_dir("retired-editor-marker");
    let file = dir.join("main.wang");
    for marker in ["EditorOnly", "Editor.Predicate", "Editor.OnChanged"] {
        fs::write(&file, format!("@{marker} fn Hook() {{}} fn main() {{}}")).unwrap();
        for stripped in [false, true] {
            let mut cmd = wang();
            cmd.arg("check").arg(&file);
            if stripped {
                cmd.arg("--strip-editor");
            }
            let out = cmd.output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && err.contains("Editor.Only"),
                "{err}"
            );
        }
    }
}

#[test]
fn player_is_opt_in_and_drops_metadata_code_and_globals() {
    let dir = support::exclusive_temp_dir("player-strip");
    let file = dir.join("main.wang");
    fs::write(
        &file,
        r#"
        pub @Editor.Only class PrivateTool { code: string; }
        @Editor.Only const editorSecret: string = "PrivateEditorMarker";
        @ThirdParty("kept") @Editor.Inspector("gauge","PrivateEditorMarker")
        class Gauge {
            @Editor.Only @Editor.Range(1, 7) @Button(label="Game", onClick=ApplicationCode)
            @ShowIf(VendorCondition)
            value:int32;
            @Editor.ShowIf(Gauge.Visible) active:bool;
            @Editor.Button("PrivateEditorMarker") fn Reset() { self.value = 1; }
            @Editor.Only fn Visible() -> bool { return self.active; }
        }
        @Editor.Toolbar("Tool") fn Tool() { Io.Println(editorSecret); }
        @Editor.Preview(".gauge","Picture") fn Picture() { Io.Println("PrivateEditorMarker"); }
        @Editor.Register fn RegisterGauge() { Io.Println(editorSecret); }
        @Editor.Inspect fn InspectGauge() { Io.Println(editorSecret); }
        @Editor.Only fn Changed() { Io.Println("PrivateEditorMarker"); }
        fn main() {
            const g = new Gauge {value: 2, active: true};
            AssertEq(g.value, 2);
            AssertEq(Reflect.Get(typeof(Gauge), "ThirdParty", "0"), "kept");
            AssertEq(Reflect.FieldGet(typeof(Gauge), nameof(Gauge.value), "Button", "label"), "Game");
            AssertEq(Reflect.FieldGet(typeof(Gauge), nameof(Gauge.value), "Button", "onClick"), "ApplicationCode");
            AssertEq(Reflect.FieldGet(typeof(Gauge), nameof(Gauge.value), "ShowIf", "0"), "VendorCondition");
            Io.Println(Reflect.Has(typeof(Gauge), "Editor.Inspector"));
        }
    "#,
    )
    .unwrap();
    for stripped in [false, true] {
        let mut cmd = wang();
        cmd.arg("run").arg(&file);
        if stripped {
            cmd.arg("--strip-editor");
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            if stripped { "false" } else { "true" }
        );
    }
    let out = wang()
        .args(["--strip-editor", "symbols"])
        .arg(&file)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let symbols = String::from_utf8_lossy(&out.stdout);
    for marker in [
        "PrivateTool",
        "Tool",
        "Reset",
        "Visible",
        "Picture",
        "RegisterGauge",
        "InspectGauge",
        "Changed",
        "editorSecret",
        "PrivateEditorMarker",
    ] {
        assert!(!symbols.contains(marker), "{marker}: {symbols}");
    }
}

#[test]
fn editor_imports_and_references_from_game_are_rejected() {
    let dir = support::exclusive_temp_dir("player-missing");
    let file = dir.join("main.wang");
    fs::create_dir(dir.join("EDiTor")).unwrap();
    fs::write(dir.join("EDiTor/Tools.wang"), "pub fn Tool() {}").unwrap();
    for text in [
        "@Editor.Only fn Edit() {} fn main(){ Edit(); }",
        "import \"EDiTor/Tools.wang\" as t; fn main(){t.Tool();}",
    ] {
        fs::write(&file, text).unwrap();
        assert!(wang()
            .arg("check")
            .arg(&file)
            .output()
            .unwrap()
            .status
            .success());
        let out = wang()
            .arg("check")
            .arg(&file)
            .arg("--strip-editor")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("unexpected argument"));
    }
}

#[test]
fn wasm_and_ast_project_the_same_editor_free_source() {
    let dir = support::exclusive_temp_dir("player-web");
    let root = dir.join("Editor");
    fs::create_dir(&root).unwrap();
    let file = root.join("main.wang");
    let src = r#"
        pub @Editor.Only fn RemovedMethod(){ Io.Println("SecretPrivateMarker"); }
        @Editor.Only const removedValue: string = "hiddenUnicode中文";
        class Data {
            @Editor.Label("SecretPrivateMarker") @Editor.ShowIf(Data.HasData)
            @ThirdParty("keepThis")
            value: int32;
            @Editor.Only fn HasData()->bool{return self.value>0;}
        }
        fn main(){Io.Println("ok");}
    "#;
    fs::write(&file, src).unwrap();
    let out = root.join("web");
    let result = wang()
        .arg("build")
        .arg(&file)
        .args(["--target", "wasm", "--strip-editor", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let bundle = fs::read_to_string(out.join("bundle.json")).unwrap();
    let data: serde_json::Value = serde_json::from_str(&bundle).unwrap();
    let code = data["files"][0]["source"].as_str().unwrap();
    assert_eq!(code.as_bytes().len(), src.as_bytes().len());
    assert_eq!(code.lines().count(), src.lines().count());
    assert_eq!(code.find("fn main"), src.find("fn main"));
    assert!(code.contains("keepThis"));
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    let ast = wang()
        .arg("ast")
        .arg(&file)
        .args(["--strip-editor", "--json"])
        .output()
        .unwrap();
    assert!(ast.status.success());
    let projected: serde_json::Value = serde_json::from_slice(&ast.stdout).unwrap();
    assert_eq!(projected["source"]["player_text"], code);
    for artifact in [&bundle, &html, &String::from_utf8(ast.stdout).unwrap()] {
        for marker in [
            "SecretPrivateMarker",
            "hiddenUnicode",
            "RemovedMethod",
            "HasData",
            "removedValue",
            "Editor.Label",
        ] {
            assert!(!artifact.contains(marker), "{marker}");
        }
    }
    let source_ast = wang().arg("ast").arg(&file).arg("--json").output().unwrap();
    let src_query = String::from_utf8(source_ast.stdout).unwrap();
    assert!(src_query.contains("function_ref") && src_query.contains("Data.HasData"));
    assert!(!src_query.contains("player_text"));
    assert_eq!(fs::read_to_string(file).unwrap(), src);
}
