//! A small actual asset-sized file, a sparse over-limit file and redirects.
//! No huge fixture or full filesystem regression.
#![cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64"), all(windows, target_arch = "x86_64")))]
use std::{fs, path::{Path, PathBuf}, process::{Command, Output}};
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

const PROBE: &str = r#"
import FileSystem;
fn Denied(path: string, limit: int64, kind: string) {
    const result = FileSystem.read_byte_buf_limited_large(path, limit);
    Assert(!result.ok);
    AssertEq(result.data.Len(), 0);
    if (kind != "") { AssertEq(result.kind, kind); }
}
fn main() {
    const size: int64 = 1048593;
    const result = FileSystem.read_byte_buf_limited_large("asset.bin", size);
    Assert(result.ok);
    AssertEq(result.data.Len(), 1048593);
    AssertEq(result.data[0], 255);
    AssertEq(result.data[4096], 128);
    AssertEq(result.data[1048576], 42);
    AssertEq(result.data[1048592], 17);
    const old = FileSystem.read_byte_buf_limited("asset.bin", 1048577);
    Assert(!old.ok && old.kind == "InvalidLimit" && old.data.Len() == 0);
    const oldOver = FileSystem.read_byte_buf_limited("asset.bin", 1048576);
    Assert(!oldOver.ok && oldOver.kind == "LimitExceeded" && oldOver.data.Len() == 0);
    Denied("asset.bin", size - 1, "LimitExceeded");
    Denied("sparse.bin", 1048577, "LimitExceeded");
    Denied("missing.bin", 8388609, "InvalidLimit");
    Denied("missing.bin", -1, "InvalidLimit");
    Denied("missing.bin", 8, "NotFound");
    Denied("asset.bin", 0, "LimitExceeded");
    const empty = FileSystem.read_byte_buf_limited_large("empty.bin", 8388608);
    Assert(empty.ok && empty.data.Len() == 0);
    const zero = FileSystem.read_byte_buf_limited_large("empty.bin", 0);
    Assert(zero.ok && zero.data.Len() == 0);
    Denied("../outside.bin", 8, "SandboxViolation");
    Denied("directory", 8, "");
    if (Os.Args().Len() == 1) {
        Denied("link.bin", size, "");
        Denied("alias/asset.bin", size, "");
    }
    FileSystem.revoke("traverse");
    Denied("asset.bin", size, "PermissionDenied");
    FileSystem.grant("traverse");
    FileSystem.revoke("read");
    Denied("asset.bin", -1, "PermissionDenied");
    FileSystem.grant("read");
    Assert(FileSystem.read_byte_buf_limited_large("empty.bin", 0).ok);
    Io.Println("bounded asset read passed");
}
"#;

fn invoke(exe: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(exe).current_dir(root).env("WANG_SANDBOX", root).args(args).output().unwrap()
}
fn ok(output: Output) -> Output {
    assert!(output.status.success(), "{:?}\n{}", output.status, String::from_utf8_lossy(&output.stderr));
    output
}

#[test]
fn actual_large_bounds_strict_vm_and_native() {
    let root = std::env::temp_dir().join(format!("wang-bounded-large-proof-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root.canonicalize().unwrap());
    let root = &scratch.0;
    fs::write(root.join("probe.wang"), PROBE).unwrap();
    let mut asset = vec![0u8; 1_048_593];
    asset[0] = 255; asset[4096] = 128; asset[1_048_576] = 42; asset[1_048_592] = 17;
    fs::write(root.join("asset.bin"), &asset).unwrap();
    drop(asset);
    fs::File::create(root.join("sparse.bin")).unwrap().set_len(8_388_609).unwrap();
    fs::File::create(root.join("empty.bin")).unwrap();
    fs::create_dir(root.join("directory")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink("asset.bin", root.join("link.bin")).unwrap();
        symlink(".", root.join("alias")).unwrap();
    }
    let wang = Path::new(env!("CARGO_BIN_EXE_wang"));
    ok(invoke(wang, root, &["check","probe.wang","--ownership"]));
    let mut args = vec!["run","probe.wang","--"];
    if cfg!(unix) { args.push("links"); }
    let vm = ok(invoke(wang, root, &args));
    assert_eq!(String::from_utf8_lossy(&vm.stdout).trim(), "bounded asset read passed");
    ok(invoke(wang, root, &["build-bin","probe.wang","--backend=native","--no-plugins","-o","native"]));
    let exe = root.join("native").join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    let native = ok(invoke(&exe, root, if cfg!(unix) { &["links"] } else { &[] }));
    assert_eq!(native.stdout, vm.stdout);
    assert_eq!(fs::metadata(root.join("asset.bin")).unwrap().len(), 1_048_593);
    assert_eq!(fs::metadata(root.join("sparse.bin")).unwrap().len(), 8_388_609);
}
