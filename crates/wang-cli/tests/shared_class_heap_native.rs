//! Exact stock0 native owning class payload/independent alias fixture.
#![cfg(all(target_os="macos",target_arch="aarch64"))]
use std::{fs,path::PathBuf,process::Command};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn checked_heap_class_payload_and_alias_native(){
 let s=Scratch(support::exclusive_temp_dir("native-shared-class-heap"));
 fs::write(s.0.join("ClassStrongOwnershipV2.test.wang"),include_str!("../../../tests/fixtures/ClassStrongOwnershipV2.test.wang.txt")).unwrap();
 let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0).env("CWANG","0").env("WANG_SANDBOX",&s.0).env("TMPDIR",&s.0).env("TEMP",&s.0).env("TMP",&s.0).args(["test","ClassStrongOwnershipV2.test.wang","--strict","--native","-j1"]).output().unwrap();
 let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
 assert!(out.status.success()&&text.contains("8 passed, 0 failed, 0 unsupported"),"{text}");
}
