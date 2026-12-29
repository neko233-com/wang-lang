#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self){let _=fs::remove_dir_all(&self.0);} }
fn wang(dir:&Path,args:&[&str])->Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env_remove("WANG_AOT_CC").args(args).output().unwrap()
}
#[test]
fn scoped_scalar_closure_three_backend_snapshot_parity() {
    let dir=Scratch(support::exclusive_temp_dir("scoped-closure"));
    fs::write(dir.0.join("Main.wang"),include_str!("../../../tests/ScopedScalarClosure.test.wang")).unwrap();
    let check=wang(&dir.0,&["check","--ownership","Main.wang"]);
    assert!(check.status.success(),"{check:?}");
    let vm=wang(&dir.0,&["run","Main.wang"]);
    assert!(vm.status.success(),"{vm:?}");
    assert_eq!(vm.stdout,b"scoped scalar closure snapshots passed\n");
    assert!(vm.stderr.is_empty(),"{vm:?}");
    let archive=support::try_wbc_archive_to(&dir.0,"Main.wang","case.wanglib","server").unwrap();
    let wbc=wang(&dir.0,&["run",archive.to_str().unwrap()]);
    assert!(wbc.status.success(),"{wbc:?}");
    assert_eq!(wbc.stdout,vm.stdout);assert_eq!(wbc.stderr,vm.stderr);
    let build=wang(&dir.0,&["build-bin","Main.wang","--no-plugins","-o","native"]);
    assert!(build.status.success(),"{build:?}");
    let filename=if cfg!(windows){"Main.exe"}else{"Main"};
    let native=Command::new(dir.0.join("native").join(filename)).current_dir(&dir.0).output().unwrap();
    assert!(native.status.success(),"{native:?}");
    assert_eq!(native.stdout,vm.stdout);assert_eq!(native.stderr,vm.stderr);
}
