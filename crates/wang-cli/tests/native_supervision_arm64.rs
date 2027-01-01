//! Explicit Windows ARM64 stock native CLI supervision witness.
#![cfg(all(windows, target_arch = "aarch64", target_env = "msvc"))]
#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};

struct Scratch(PathBuf);
impl Scratch {
    fn new()->Self{Self(support::exclusive_temp_dir("arm64-native-supervision"))}
}
impl Drop for Scratch {
    fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}
}
fn wang(root:&Path,file:&Path,timeout:Option<&str>)->Output{
    let mut command=Command::new(env!("CARGO_BIN_EXE_wang"));
    command.current_dir(root).env("CWANG","0")
        .env("TEMP",root).env("TMP",root).env("TMPDIR",root)
        .env("WANG_HOME",root.join("home")).env_remove("WANG_AOT_TIMING")
        .arg("test").arg(file).args(["--native","--strict","-v","-j1"]);
    if let Some(ms)=timeout{command.args(["--native-timeout-ms",ms]);}
    command.output().expect("start owned Wang CLI")
}
fn text(raw:&[u8])->String{String::from_utf8(raw.to_vec()).unwrap().replace("\r\n","\n")}
#[test]
fn arm64_stock_native_default_limit(){
    let scratch=Scratch::new();
    let file=scratch.0.join("NativePass.test.wang");
    fs::write(&file,"@Test fn NativePass(){ AssertEq(2+3,5); }\n").unwrap();
    let out=wang(&scratch.0,&file,None);
    assert!(out.status.success(),"{out:?}");
    let stdout=text(&out.stdout);
    assert!(stdout.lines().any(|line|line=="native: 1 passed, 0 failed, 0 unsupported, 1 file(s)"),"{stdout}");
    assert!(out.stderr.is_empty(),"{out:?}");
}
#[test]
fn arm64_stock_native_timeout_is_not_a_pass(){
    let scratch=Scratch::new();
    let file=scratch.0.join("NativeTimeout.test.wang");
    fs::write(&file,"@Test fn NativeTimeout(){ Time.SleepMs(2500); Io.Println(\"late-native-marker\"); }\n").unwrap();
    let out=wang(&scratch.0,&file,Some("200"));
    assert!(!out.status.success(),"{out:?}");
    let stdout=text(&out.stdout);let stderr=text(&out.stderr);
    assert!(stdout.lines().any(|line|line=="native: 0 passed, 0 failed, 0 unsupported, 1 file(s), 1 file error(s)"),"{stdout}");
    assert!(stderr.contains("native execution timed out after 200 ms"),"{stderr}");
    assert!(!stdout.contains("late-native-marker"),"{stdout}");
    assert!(!stderr.contains("native cleanup incomplete")&&!stderr.contains("cannot terminate owned Job")&&!stderr.contains("incomplete native capture"),"{stderr}");
}
