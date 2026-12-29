//! Actual stock0 lexical resource cleanup, bounded synthetic one-byte file.
#![cfg(any(target_os="macos",all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("checked-using-reader"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli(dir:&Path,args:&[&str])->Output{
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir)
        .env("CWANG","0").env("WANG_SANDBOX",dir).env("TMPDIR",dir).env("TEMP",dir).env("TMP",dir)
        .args(args).output().unwrap()
}
fn combined(o:&Output)->String{format!("{}{}",String::from_utf8_lossy(&o.stdout),String::from_utf8_lossy(&o.stderr))}
#[test]
fn using_readers_close_every_actual_lexical_exit_and_report_cleanup_failure(){
    let s=Scratch::new();let root=&s.0;fs::write(root.join("asset.bin"),b"x").unwrap();
    fs::write(root.join("UsingHeldReaders.test.wang"),include_str!("../../../tests/fixtures/UsingHeldReaders.test.wang.txt")).unwrap();
    for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
        let mut args=vec!["test","UsingHeldReaders.test.wang"];args.extend_from_slice(flags);let out=cli(root,&args);
        assert!(out.status.success(),"{}",combined(&out));
        if flags.contains(&"--result-json"){
            let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(report["counts"]["passed"],1);assert_eq!(report["counts"]["unsupported"],0);assert_eq!(report["counts"]["skipped"],0);
        }else{assert!(combined(&out).contains("1 passed, 0 failed, 0 unsupported"),"{}",combined(&out));}
    }
    fs::write(root.join("UsingCleanupFailure.test.wang"),r#"
fn bad()->Result<int64,string>{
    using const first=Result.Try(Sys.FsOpenByteReader("asset.bin"));
    using const second=Result.Try(Sys.FsOpenByteReader("asset.bin"));
    const root=Json.AsString(Json.Get(Sys.FsRoot(),"value"));
    const changed=Sys.FsSetRoot(root);
    Assert(Json.AsBool(Json.Get(changed,"ok")));
    return Result.Error("primary");
}
@Test fn CleanupFailure(){const ignored=bad();}
"#).unwrap();
    for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
        let mut args=vec!["test","UsingCleanupFailure.test.wang"];args.extend_from_slice(flags);let out=cli(root,&args);
        let text=combined(&out);assert!(!out.status.success()&&text.contains("E_RESOURCE_CLEANUP"),"{text}");
        if flags.contains(&"--result-json"){
            assert!(text.contains("2 finalizer(s) failed")&&text.contains("primary"),"{text}");
        }else{assert!(text.contains("failed lexical finalizers=2"),"{text}");}
    }
}
