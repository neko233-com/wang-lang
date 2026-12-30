//! Actual raw range I/O, a tiny sparse high-offset fixture and recoverable
//! errors. No whole-file copies, O(1 MiB) maximum window, no huge physical data.
#![cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64"), all(windows, target_arch = "x86_64")))]
use std::{fs, io::{Seek, SeekFrom, Write}, path::{Path, PathBuf}, process::{Command, Output}};
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
const PROBE: &str = r#"
import FileSystem;
fn Denied(path: string, offset: int64, length: int64, kind: string) {
    const range = FileSystem.read_byte_range(path, offset, length);
    Assert(Result.IsErr(range));
    const actual = Result.ErrorOr(range, "");
    if (kind != "") { AssertEq(actual, kind); }
    AssertEq(Result.UnwrapOr(range, b"").Len(), 0);
}
fn Read(path: string, offset: int64, length: int64, expected: bytes) {
    const range = FileSystem.read_byte_range(path, offset, length);
    Assert(Result.IsOk(range));
    const data = Result.UnwrapOr(range, b"");
    AssertEq(data, expected);
}
fn main() {
    Read("ordinary.bin", 1, 3, Crypto.HexDecodeBytes("ff0080"));
    Read("ordinary.bin", 3, 16, Crypto.HexDecodeBytes("800a"));
    Read("ordinary.bin", 5, 4, b"");
    Read("ordinary.bin", 20, 4, b"");
    Read("ordinary.bin", 0, 0, b"");
    Read("ordinary.bin", 0, 1048576, Crypto.HexDecodeBytes("42ff00800a"));
    Denied("missing.bin", 0, 1, "NotFound");
    Denied("missing.bin", 0, 1048577, "InvalidRange");
    Denied("ordinary.bin", -1, 1, "InvalidRange");
    Denied("ordinary.bin", 0, -1, "InvalidRange");
    Denied("ordinary.bin", 9223372036854775807, 1, "InvalidRange");
    Denied("ordinary.bin", 9223372036854775800, 8, "InvalidRange");
    Denied("directory", 0, 1, "InvalidPath");
    Denied("../outside.bin", 0, 1, "SandboxViolation");
    if (Os.Args().Len() == 1) {
        const offset: int64 = 4294967303;
        Read("sparse.bin", offset, 4, Crypto.HexDecodeBytes("00ff8042"));
        Read("sparse.bin", offset+2, 16, Crypto.HexDecodeBytes("8042"));
        Read("sparse.bin", offset+4, 1, b"");
        Read("sparse.bin", offset-1, 5, Crypto.HexDecodeBytes("0000ff8042"));
        Denied("link.bin", 0, 5, "SandboxViolation");
        Denied("alias/ordinary.bin", 0, 5, "SandboxViolation");
    }
    FileSystem.revoke("traverse");
    Denied("ordinary.bin", 0, 0, "PermissionDenied");
    FileSystem.grant("traverse");
    FileSystem.revoke("read");
    Denied("ordinary.bin", -1, 1, "PermissionDenied");
    FileSystem.grant("read");
    Read("ordinary.bin", 0, 1, b"B");
    Io.Println("raw range asset passed");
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
fn actual_raw_range_strict_vm_and_native() {
    let root = std::env::temp_dir().join(format!("wang-raw-range-proof-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scratch = Scratch(root.canonicalize().unwrap());
    let root = &scratch.0;
    fs::write(root.join("probe.wang"), PROBE).unwrap();
    fs::write(root.join("ordinary.bin"), [0x42,0xff,0,0x80,10]).unwrap();
    fs::create_dir(root.join("directory")).unwrap();
    #[cfg(unix)]
    let sparse_test = {
        use std::os::unix::fs::{symlink, MetadataExt};
        // Probe sparse allocation on this exact filesystem before setting
        // a >32-bit logical offset. Never allocate a physical 4 GiB file.
        let mut file = fs::File::create(root.join("sparse.bin")).unwrap();
        file.set_len(16 * 1024 * 1024).unwrap();
        if file.metadata().unwrap().blocks() * 512 <= 65536 {
            file.seek(SeekFrom::Start(4_294_967_303)).unwrap();
            file.write_all(&[0,255,128,66]).unwrap();
            file.sync_all().unwrap();
            let meta = file.metadata().unwrap();
            assert_eq!(meta.len(), 4_294_967_307);
            assert!(meta.blocks() * 512 <= 1_048_576, "sparse physical block budget exceeded");
            eprintln!("sparse range fixture logical={} allocated={}", meta.len(), meta.blocks() * 512);
            symlink("ordinary.bin", root.join("link.bin")).unwrap();
            symlink(".", root.join("alias")).unwrap();
            true
        } else {
            // The host did not prove sparse support; don't extend it.
            drop(file);
            fs::remove_file(root.join("sparse.bin")).unwrap();
            eprintln!("sparse proof skipped: filesystem allocated the 16MiB preflight");
            false
        }
    };
    #[cfg(not(unix))]
    let sparse_test = false; // Don't create a large logical file without proven sparseness.
    let wang = Path::new(env!("CARGO_BIN_EXE_wang"));
    ok(invoke(wang, root, &["check","probe.wang","--ownership"]));
    let mut args = vec!["run","probe.wang","--"];
    if sparse_test { args.push("links-and-sparse"); }
    let vm = ok(invoke(wang, root, &args));
    assert_eq!(String::from_utf8_lossy(&vm.stdout).trim(), "raw range asset passed");
    ok(invoke(wang, root, &["build-bin","probe.wang","--backend=native","--no-plugins","-o","native"]));
    let exe = root.join("native").join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    let native = ok(invoke(&exe, root, if sparse_test { &["links-and-sparse"] } else { &[] }));
    assert_eq!(native.stdout, vm.stdout);
    // Test the actual strict WBC runner, including the >32-bit sparse
    // case on proven-sparse hosts. Child CLI args are intentionally empty.
    let wbc_source = PROBE.replace("fn main() {", "@Test fn RawRange() {")
        .replace("if (Os.Args().Len() == 1) {", if sparse_test { "if (true) {" } else { "if (false) {" });
    fs::write(root.join("range.test.wang"), wbc_source).unwrap();
    let output = ok(invoke(wang, root, &["test","range.test.wang","--wbc","--strict","--result-json","-j","1"]));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["scope"], "executed-wbc-tests");
    assert_eq!(result["counts"]["passed"], 1, "{result}");
    assert_eq!(result["counts"]["unsupported"], 0, "{result}");
    assert!(result["files"][0]["cases"][0]["output"].as_str().unwrap().contains("raw range asset passed"));
    // Whole-image completeness must still allow a consumer that only
    // imports fs, even though it never invokes the new operation.
    fs::write(root.join("Existing.test.wang"), "import FileSystem; @Test fn Existing() { Assert(true); }").unwrap();
    let output = ok(invoke(wang, root, &["test","Existing.test.wang","--wbc","--strict","--result-json","-j","1"]));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["counts"]["passed"], 1, "{result}");
    assert_eq!(fs::read(root.join("ordinary.bin")).unwrap(), [0x42,0xff,0,0x80,10]);
}
