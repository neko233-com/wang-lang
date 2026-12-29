#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
}
fn wang(dir:&Path,args:&[&str])->Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env_remove("WANG_AOT_CC").args(args).output().unwrap()
}
#[test]
fn aligned_wide_value_records_three_backend_and_layout_query() {
    let dir=Scratch(support::exclusive_temp_dir("aligned-wide"));
    fs::write(dir.0.join("Main.wang"),include_str!("../../../tests/WideAlignedValueRecords.test.wang")).unwrap();
    let check=wang(&dir.0,&["check","--ownership","Main.wang"]);
    assert!(check.status.success(),"{check:?}");
    let layout=wang(&dir.0,&["layout","Main.wang","--type","AlignedHoles","--json"]);
    assert!(layout.status.success(),"{layout:?}");
    let info:serde_json::Value=serde_json::from_slice(&layout.stdout).unwrap();
    assert_eq!(info["types"][0]["size"],32);
    assert_eq!(info["types"][0]["align"],8);
    assert_eq!(info["types"][0]["fields"][1]["offset"],8);
    assert_eq!(info["types"][0]["fields"][3]["offset"],24);
    let vm=wang(&dir.0,&["run","Main.wang"]);
    assert!(vm.status.success(),"{vm:?}");
    assert_eq!(vm.stdout,b"aligned wide local value records passed\n");
    assert!(vm.stderr.is_empty(),"{vm:?}");
    let archive=support::try_wbc_archive_to(&dir.0,"Main.wang","case.wanglib","server").unwrap();
    let wbc=wang(&dir.0,&["run",archive.to_str().unwrap()]);
    assert!(wbc.status.success(),"{wbc:?}");
    assert_eq!(wbc.stdout,vm.stdout);
    assert_eq!(wbc.stderr,vm.stderr);
    let build=wang(&dir.0,&["build-bin","Main.wang","--no-plugins","-o","native"]);
    assert!(build.status.success(),"{build:?}");
    let filename=if cfg!(windows) {"Main.exe"} else {"Main"};
    let native=Command::new(dir.0.join("native").join(filename)).current_dir(&dir.0).output().unwrap();
    assert!(native.status.success(),"{native:?}");
    assert_eq!(native.stdout,vm.stdout);
    assert_eq!(native.stderr,vm.stderr);
}
