//! Exact stock0 native typed class collection/root ownership fixture.
#![cfg(all(target_os="macos",target_arch="aarch64"))]
use std::{fs,path::PathBuf,process::Command};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn checked_heap_class_collection_roots_native(){
 let s=Scratch(support::exclusive_temp_dir("native-shared-class-collection"));
 fs::write(s.0.join("ManagedClassContainers.test.wang"),include_str!("../../../tests/fixtures/ManagedClassContainers.test.wang.txt")).unwrap();
 let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0).env("CWANG","0").env("WANG_SANDBOX",&s.0).env("TMPDIR",&s.0).env("TEMP",&s.0).env("TMP",&s.0).args(["test","ManagedClassContainers.test.wang","--strict","--native","-j1"]).output().unwrap();
 let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
 assert!(out.status.success()&&text.contains("10 passed, 0 failed, 0 unsupported"),"{text}");
}

#[test]
fn checked_typed_container_moves_source(){
 let s=Scratch(support::exclusive_temp_dir("source-shared-class-collection"));
 fs::write(s.0.join("ManagedClassContainers.test.wang"),include_str!("../../../tests/fixtures/ManagedClassContainers.test.wang.txt")).unwrap();
 let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0).env("CWANG","0").env("WANG_SANDBOX",&s.0).args(["test","ManagedClassContainers.test.wang","--strict","-j1"]).output().unwrap();
 let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
 assert!(out.status.success()&&text.contains("10 passed, 0 skipped, 0 failed"),"{text}");
}
