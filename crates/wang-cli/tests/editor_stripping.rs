mod support;
use std::fs;
use std::process::Command;

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

#[test]
fn player_is_opt_in_and_drops_metadata_code_and_globals() {
    let dir = support::exclusive_temp_dir("player-strip");
    let file = dir.join("main.wang");
    fs::write(
        &file,
        r#"
        pub @EditorOnly class PrivateTool { code: string; }
        @EditorOnly let editorSecret: string = "PrivateEditorMarker";
        @ThirdParty("kept") @Editor.Panel("PrivateEditorMarker")
        class Gauge {
            @EditorOnly @Editor.Range(1, 7) @Button(label="Game")
            value:int32;
            @Editor.ShowIf(Gauge.Visible) active:bool;
            @Editor.Button(label="PrivateEditorMarker") fn Reset() { self.value = 1; }
            @Editor.Predicate fn Visible() -> bool { return self.active; }
        }
        @Editor.Toolbar fn Tool() { Io.Println(editorSecret); }
        @Editor.Preview fn Picture() { Io.Println("PrivateEditorMarker"); }
        @Editor.OnChanged fn Changed() { Io.Println("PrivateEditorMarker"); }
        fn main() {
            let g = new Gauge {value: 2, active: true};
            AssertEq(g.value, 2);
            AssertEq(Reflect.Get("Gauge", "ThirdParty", "0"), "kept");
            AssertEq(Reflect.FieldGet("Gauge", "value", "Button", "label"), "Game");
            Io.Println(Reflect.Has("Gauge", "Editor.Panel"));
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
        "@EditorOnly fn Edit() {} fn main(){ Edit(); }",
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
        pub @EditorOnly fn RemovedMethod(){ Io.Println("SecretPrivateMarker"); }
        @EditorOnly let removedValue: string = "hiddenUnicode中文";
        class Data {
            @Editor.Title("SecretPrivateMarker") @Editor.ShowIf(Data.HasData)
            @ThirdParty("keepThis")
            value: int32;
            @Editor.Predicate fn HasData()->bool{return self.value>0;}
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
            "Editor.Title",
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
