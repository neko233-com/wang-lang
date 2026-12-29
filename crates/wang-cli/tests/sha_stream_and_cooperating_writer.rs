//! Affected desktop stock0 actual typed stream and ordinary Mac writer probe.
#![cfg(any(all(target_os="macos",target_arch="aarch64"),all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
use std::{fs,path::PathBuf,process::Command};
#[allow(dead_code)]mod support;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn run(root:&std::path::Path,file:&str,flags:&[&str],expected:u64){
    let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(root).env("CWANG","0").env("WANG_SANDBOX",root).env("TMPDIR",root).env("TEMP",root).env("TMP",root).args(["test",file]).args(flags).output().unwrap();
    let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));assert!(out.status.success(),"{text}");
    if flags.contains(&"--result-json"){let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();assert_eq!(report["counts"]["passed"],expected,"{text}");assert_eq!(report["counts"]["unsupported"],0,"{text}");assert_eq!(report["counts"]["skipped"],0,"{text}");}
    else{assert!(text.contains(&format!("{expected} passed, 0 failed, 0 unsupported")),"{text}");}
}
#[test]
fn sha_stream_typed_actual_vm_wbc_native(){
    let scratch=Scratch(support::exclusive_temp_dir("sha-stream"));
    fs::write(scratch.0.join("ShaStreamProbe.test.wang"),include_str!("../../../tests/fixtures/ShaStreamProbe.test.wang.txt")).unwrap();
    for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{run(&scratch.0,"ShaStreamProbe.test.wang",flags,2);}
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
#[test]
fn ordinary_mac_cooperating_writer_actual_vm_wbc_native(){
    use std::os::unix::fs::PermissionsExt;
    for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
        let scratch=Scratch(support::exclusive_temp_dir("mac-cooperating-writer").canonicalize().unwrap());
        fs::set_permissions(&scratch.0,fs::Permissions::from_mode(0o700)).unwrap();
        for (name,mode) in [("private",0o700),("public",0o755)]{let dir=scratch.0.join(name);fs::create_dir(&dir).unwrap();fs::set_permissions(dir,fs::Permissions::from_mode(mode)).unwrap();}
        let source=include_str!("../../../tests/fixtures/MacCooperatingWriterProbe.wang").replace("fn main(){","@Test fn CooperatingProbe(){");
        fs::write(scratch.0.join("CooperatingProbe.test.wang"),source).unwrap();
        run(&scratch.0,"CooperatingProbe.test.wang",flags,1);
        let private=scratch.0.join("private");assert_eq!(fs::read(private.join("asset")).unwrap(),b"abcd");assert_eq!(fs::read(private.join("occupied")).unwrap(),b"b");assert_eq!(fs::read(private.join("empty")).unwrap(),b"");
        let mut names:Vec<_>=fs::read_dir(private).unwrap().map(|e|e.unwrap().file_name().into_string().unwrap()).collect();names.sort();assert_eq!(names,["asset","empty","occupied"],"own uncommitted stage residue");
    }
}
