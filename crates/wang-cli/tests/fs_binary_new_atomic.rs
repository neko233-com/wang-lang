#![cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_arch = "x86_64"), all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]

use std::{fs, path::{Path, PathBuf}, process::{Child, Command, Output, Stdio},
    thread, time::{Duration, Instant}};

mod support;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("atomic-byte-new"))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn finish(mut child: Child) -> Output {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        if child.try_wait().expect("owned child status").is_some() { break; }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            panic!("owned publication child timed out");
        }
        thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().expect("publication output");
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    output
}

fn start(command: &[&str], cwd: &Path, path: &str, mode: &str) -> Child {
    Command::new(command[0]).args(&command[1..]).args([path,mode])
        .current_dir(cwd).env("WANG_SANDBOX",cwd).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().expect("owned publisher")
}

#[test]
fn exclusive_raw_publication_is_complete_and_never_replaces() {
    let scratch=Scratch::new();
    let dir=&scratch.0;
    fs::write(dir.join("Main.wang"),include_str!("../../../tests/fixtures/AtomicByteNewPublication.wang")).unwrap();
    let wang=env!("CARGO_BIN_EXE_wang");
    let check=Command::new(wang).current_dir(dir).args(["check","Main.wang","--ownership"]).output().unwrap();
    assert!(check.status.success(),"{check:?}");
    let build=Command::new(wang).current_dir(dir)
        .args(["build-bin","Main.wang","--backend","native","--no-plugins","-o","native"])
        .output().unwrap();
    assert!(build.status.success(),"{build:?}");
    let pack:serde_json::Value=serde_json::from_slice(&fs::read(dir.join("native/wang.pack.json")).unwrap()).unwrap();
    assert_eq!(pack["target"],"bin-aot");
    let exe=dir.join("native").join(pack["retention"]["image"]["file"].as_str().unwrap());
    let archive=support::wbc_archive(dir,"Main.wang","probe.wanglib");
    assert!(fs::read(&archive).unwrap().starts_with(b"WANGWBC1"));
    let exe=exe.to_str().unwrap();
    let archive=archive.to_str().unwrap();
    for (label, cmd) in [("vm",vec![wang,"run","Main.wang","--"]),
                       ("wbc",vec![wang,"run",archive,"--"]),
                       ("native",vec![exe])] {
        let root=dir.join(format!("case-{label}"));
        fs::create_dir(&root).unwrap();
        // CLI input is absolute for VM; WBC and native artifacts are absolute.
        let source=dir.join("Main.wang");
        let cmd=if label=="vm" {vec![wang,"run",source.to_str().unwrap(),"--"]} else {cmd};
        let run=|path:&str, mode:&str| finish(start(&cmd,&root,path,mode)).stdout;
        assert_eq!(run(".","00ff"),b"InvalidPath\n");
        assert_eq!(run("absent/oversize.bin","oversized"),b"InvalidLimit\n");
        assert!(!root.join("absent").exists());
        assert_eq!(run("denied.bin","denied"),b"PermissionDenied\n");
        assert!(!root.join("denied.bin").exists());
        assert_eq!(run("parent/literal.bin","literal"),b"winner\n");
        assert_eq!(fs::read(root.join("parent/literal.bin")).unwrap(),b"literal");
        assert_eq!(run("empty.bin","empty"),b"winner\n");
        assert_eq!(fs::metadata(root.join("empty.bin")).unwrap().len(),0);
        fs::write(root.join("existing.bin"),[9,0,255]).unwrap();
        assert_eq!(run("existing.bin","aa"),b"AlreadyExists\n");
        assert_eq!(fs::read(root.join("existing.bin")).unwrap(),[9,0,255]);
        #[cfg(unix)] {
            use std::os::unix::fs::symlink;
            symlink("missing.bin",root.join("dangling")).unwrap();
            symlink("existing.bin",root.join("alias")).unwrap();
            assert_eq!(run("dangling","ff00"),b"SandboxViolation\n");
            assert_eq!(run("alias","ff00"),b"SandboxViolation\n");
            assert!(!root.join("missing.bin").exists());
            assert_eq!(fs::read_link(root.join("dangling")).unwrap(),PathBuf::from("missing.bin"));
            assert_eq!(fs::read(root.join("existing.bin")).unwrap(),[9,0,255]);
        }
        let a=start(&cmd,&root,"race.bin","00ff80");
        let b=start(&cmd,&root,"race.bin","fe0001");
        let a=finish(a).stdout;let b=finish(b).stdout;
        let expected=if a==b"winner\n"&&b==b"AlreadyExists\n" {[0,255,128]}
            else if b==b"winner\n"&&a==b"AlreadyExists\n" {[254,0,1]}
            else {panic!("{label} two publisher outcomes {a:?} {b:?}")};
        assert_eq!(fs::read(root.join("race.bin")).unwrap(),expected);
        assert_eq!(run("race.bin","ab"),b"AlreadyExists\n");
        assert_eq!(fs::read(root.join("race.bin")).unwrap(),expected);
        assert!(fs::read_dir(&root).unwrap().all(|entry| {
            let name=entry.unwrap().file_name().into_string().unwrap();
            !name.starts_with(".tmp-")&&!name.starts_with(".wang-tmp-")&&!name.contains(".tmp-")
        }));
    }
}

#[test]
fn exact_byte_carrier_is_required() {
    let scratch=Scratch::new();
    for source in [
        "fn main(){ Sys.FsWriteByteBufNewAtomic(\"x\",\"not bytes\"); }",
        "fn main(){ const x:any=b\"data\"; Sys.FsWriteByteBufNewAtomic(\"x\",x); }",
        "fn main(){ const x=b\"data\"; Sys.FsWriteByteBufNewAtomic(\"x\",x.View()); }",
    ] {
        fs::write(scratch.0.join("Main.wang"),source).unwrap();
        let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&scratch.0)
            .args(["check","Main.wang","--ownership"]).output().unwrap();
        assert!(!out.status.success(),"{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("E_FS_ATOMIC_BYTES_TYPE"),"{out:?}");
    }
}
