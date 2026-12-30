use serde_json::Value;
use std::{collections::BTreeSet, process::Command};

fn targets(mode:Option<&str>,override_wins: bool) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wang"));
    cmd.args(["targets", "--json"])
        .env_remove("WANG_AOT_CC")
        .env_remove("TARGET_CC")
        .env_remove("CC")
        .env_remove("CC_x86_64_unknown_linux_gnu")
        .env(
            "CC_aarch64_linux_android",
            "never-execute-this-specific-compiler",
        );
    cmd.env_remove("CWANG");
    if let Some(mode)=mode{cmd.env("CWANG",mode);}
    if override_wins {
        cmd.env("TARGET_CC", "never-execute-this-global-override");
    }
    let output = cmd.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("never-execute"));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn target_query_reports_only_native_scope_and_actual_selector_configuration() {
    let document=targets(None,false);
    assert_eq!(document,targets(Some("0"),true),"default stock configuration must ignore external compiler settings");
    assert_eq!(document["format"], "wang-targets/1");
    assert_eq!(document["inspection"], "configuration-only");
    assert_eq!(document["reserved"][0], "console");
    assert_eq!(document["outside_current_native_scope"][0], "wasm");
    let rows = document["native"].as_array().unwrap();
    assert_eq!(rows.len(), 9);
    let macs: Vec<_> = rows.iter().filter(|r| r["platform"] == "macos").collect();
    assert_eq!(macs.len(), 1);
    assert_eq!(macs[0]["triple"], "aarch64-apple-darwin");
    let platforms: BTreeSet<_> = rows
        .iter()
        .map(|target| target["platform"].as_str().unwrap())
        .collect();
    assert_eq!(
        platforms,
        BTreeSet::from(["windows", "macos", "linux", "ios", "android"])
    );
    let android = rows.iter().find(|r| r["name"] == "android").unwrap();
    assert_eq!(android["compiler_setting"], Value::Null);
    assert_eq!(android["sdk"], "ndk");
    assert_eq!(android["toolchain"], "stock-unsupported");
    for row in rows {
        assert_eq!(row["cwang"], "0");
        assert_eq!(row["compiler_setting"], Value::Null);
    }
    let windows = rows.iter().find(|r| r["name"] == "windows").unwrap();
    assert_eq!(windows["aliases"], serde_json::json!(["win", "win64"]));
    // This is configuration-only; cross asset qualification is a separate
    // positive gate. Stale stock assets must report unsupported, never hosted.
    assert!(matches!(windows["toolchain"].as_str(),Some("in-tree-pe"|"stock-unsupported")));
    let windows_gnu = rows.iter().find(|r| r["name"] == "windows-gnu").unwrap();
    assert_eq!(windows_gnu["triple"], "x86_64-pc-windows-gnu");
    // GNU names the x64 Windows frontend target, sharing the stock x64 PE
    // provider. Missing/stale assets still fail closed for either spelling.
    assert!(matches!(windows_gnu["toolchain"].as_str(),Some("in-tree-pe"|"stock-unsupported")));
    let linux = rows.iter().find(|r| r["name"] == "linux").unwrap();
    assert_eq!(linux["triple"], "x86_64-unknown-linux-musl");
    let linux_arm64 = rows.iter().find(|r| r["name"] == "linux-arm64").unwrap();
    assert_eq!(linux_arm64["triple"], "aarch64-unknown-linux-musl");
    let document=targets(Some("1"),false);
    let rows=document["native"].as_array().unwrap();
    let android=rows.iter().find(|r|r["name"]=="android").unwrap();
    if !cfg!(target_os="android"){
        assert_eq!(android["compiler_setting"],"CC_aarch64_linux_android");
        assert_eq!(android["toolchain"],"configured-cross-compiler");
    }
    let document = targets(Some("1"),true);
    let rows = document["native"].as_array().unwrap();
    let android = rows.iter().find(|r| r["name"] == "android").unwrap();
    assert_eq!(android["compiler_setting"], "TARGET_CC");
}
