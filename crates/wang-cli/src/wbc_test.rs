//! Strict whole-image WBC test execution. The child uses bytecode only;
//! process isolation keeps WBC globals, tasks and direct stdio out of the
//! JSON-producing parent, and a timeout bounds each invocation.
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wang_core::driver::Build;
use wang_core::hybrid::{build::build_wbc_executable, image::ExportKind, ExecutionContract, Lib2Image, TypeHandle};
use wang_core::testing::TestCase;
use wang_core::wanglib::ArchiveTarget;
use wang_core::{host::StdHost, Vm};

const STREAM_BYTES: usize = 1024 * 1024;

pub struct PrepareError {
    pub unsupported: bool,
    pub message: String,
}
impl PrepareError {
    fn failed(message: impl Into<String>) -> Self {
        Self { unsupported: false, message: message.into() }
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Result<Self, PrepareError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| PrepareError::failed(error.to_string()))?.as_nanos();
        let path = std::env::temp_dir().join(format!("wang-wbc-test-{}-{nonce}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).map_err(|error| PrepareError::failed(format!("WBC test scratch: {error}")))?;
        Ok(Self(path))
    }
    fn archive(&self) -> PathBuf { self.0.join("test.wanglib") }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.archive());
        let _ = std::fs::remove_dir(&self.0);
    }
}

pub struct Prepared {
    scratch: Scratch,
    handles: BTreeMap<(usize, String), u32>,
}
impl Prepared {
    pub fn build(build: &mut Build, cases: &[TestCase]) -> Result<Self, PrepareError> {
        // Publish only selected runnable test functions in this ephemeral
        // image, never the user's module declaration.
        for case in cases.iter().filter(|case| case.skip_reason.is_none()) {
            let mut matched = std::sync::Arc::make_mut(&mut build.program).functions.values_mut()
                .filter(|f| f.module == case.module && f.name == case.name && f.params.is_empty());
            let f = matched.next().ok_or_else(|| PrepareError::failed("checked test function disappeared"))?;
            f.is_pub = true;
            if matched.next().is_some() { return Err(PrepareError::failed("ambiguous checked test function")); }
        }
        let (lib, bytes, report) = build_wbc_executable(build, ArchiveTarget::Server)
            .map_err(PrepareError::failed)?;
        let contract = ExecutionContract::for_wbc_build(&report, ArchiveTarget::Server);
        contract.require_strict_wbc().map_err(|mut message| {
            let unsupported = message.starts_with("E_WBC_INCOMPLETE:");
            // Stable bounded sample of unresolved entries; do not turn other
            // verifier, loader or execution errors into unsupported passes.
            for entry in report.aot_only.iter().take(8) {
                message.push_str(&format!("; {}: {}", entry.key, entry.reason));
            }
            PrepareError { unsupported, message }
        })?;
        if lib.native_slab.is_some() || lib.source.is_some() {
            return Err(PrepareError::failed("WBC test image has a native/source carrier"));
        }
        let mut handles = BTreeMap::new();
        for case in cases.iter().filter(|case| case.skip_reason.is_none()) {
            // Module IDs are checked image TypeHandles. Exact owner and method
            // signature, never an export suffix guessing across modules.
            let owner = TypeHandle(u32::try_from(case.module).map_err(|_| PrepareError::failed("module ID overflow"))?);
            let module = lib.image.types.iter().find(|t| t.id == owner)
                .ok_or_else(|| PrepareError::failed("WBC test owner absent"))?;
            let export_name = format!("{}.{}", module.name, case.name);
            let mut exports = lib.image.exports.iter().filter(|e| {
                e.kind == ExportKind::Method && e.name == export_name
                    && lib.image.methods.iter().any(|m| m.handle.0 == e.handle && m.owner == owner
                        && m.name == case.name && m.params.is_empty() && m.code.is_some())
            });
            let export = exports.next().ok_or_else(|| PrepareError::failed(format!("WBC test export missing: {export_name}")))?;
            if exports.next().is_some() { return Err(PrepareError::failed(format!("ambiguous WBC test export: {export_name}"))); }
            handles.insert((case.module, case.name.clone()), export.handle);
        }
        let scratch = Scratch::new()?;
        std::fs::write(scratch.archive(), bytes).map_err(|error| PrepareError::failed(format!("write WBC test image: {error}")))?;
        Ok(Self { scratch, handles })
    }

    pub fn run(&self, case: &TestCase, timeout: Duration) -> (&'static str, String, Option<String>) {
        let Some(&handle) = self.handles.get(&(case.module, case.name.clone())) else {
            return ("fail", String::new(), Some("WBC test has no exact export".into()));
        };
        match capture(&self.scratch.archive(), handle, timeout) {
            Ok((passed, out, err, issue)) => {
                let output = format!("{}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err));
                if passed && issue.is_none() { ("pass", output, None) }
                else { ("fail", output, Some(issue.unwrap_or_else(|| "WBC test child failed".into()))) }
            }
            Err(error) => ("fail", String::new(), Some(format!("WBC child capture: {error}"))),
        }
    }
}

pub fn run_child(archive: &Path, handle: u32) -> Result<(), String> {
    let bytes = std::fs::read(archive).map_err(|error| error.to_string())?;
    let lib = Lib2Image::decode(&bytes).map_err(|error| format!("WBC decode: {error}"))?;
    if lib.native_slab.is_some() || lib.source.is_some() {
        return Err("WBC-only test child refuses native/source carrier".into());
    }
    let method = lib.image.methods.iter().find(|method| method.handle.0 == handle && method.params.is_empty() && method.code.is_some())
        .ok_or_else(|| "WBC test handle not a lowered nullary method".to_string())?;
    let mut exports = lib.image.exports.iter().filter(|e| e.kind == ExportKind::Method && e.handle == method.handle.0);
    let name = &exports.next().ok_or_else(|| "WBC method is not exported".to_string())?.name;
    if exports.next().is_some() { return Err("ambiguous WBC test export".into()); }
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    vm.load_hybrid_module(&bytes).map_err(|error| format!("WBC load: {}", error.message))?;
    vm.call_hybrid_export(name, &[]).map_err(|error| format!("WBC test failed: {}", error.message))?;
    wang_core::hybrid::bytecode::drain_wbc_tasks();
    Ok(())
}

type Outcome = (bool, Vec<u8>, Vec<u8>, Option<String>);

#[cfg(all(windows, target_arch = "x86_64"))]
fn capture(archive: &Path, handle: u32, timeout: Duration) -> io::Result<Outcome> {
    crate::native_test::capture_wbc_child(archive, handle, timeout, STREAM_BYTES)
}

#[cfg(unix)]
fn capture(archive: &Path, handle: u32, timeout: Duration) -> io::Result<Outcome> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    use std::time::Instant;
    fn read_capped(mut reader: impl Read, overflow: &AtomicBool) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let count = reader.read(&mut chunk)?;
            if count == 0 { return Ok(data); }
            let remaining = STREAM_BYTES.saturating_sub(data.len());
            data.extend_from_slice(&chunk[..count.min(remaining)]);
            if count > remaining {
                overflow.store(true, Ordering::Release);
                return Ok(data);
            }
        }
    }
    let mut child = Command::new(std::env::current_exe()?)
        .arg("wbc-test-child").arg(archive).arg(handle.to_string())
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let started = Instant::now();
    let overflow = Arc::new(AtomicBool::new(false));
    let out = child.stdout.take().expect("piped stdout");
    let err = child.stderr.take().expect("piped stderr");
    let (out_flag, err_flag) = (overflow.clone(), overflow.clone());
    let out_reader = std::thread::spawn(move || read_capped(out, &out_flag));
    let err_reader = std::thread::spawn(move || read_capped(err, &err_flag));
    let result = loop {
        if overflow.load(Ordering::Acquire) || started.elapsed() >= timeout {
            let reason = if overflow.load(Ordering::Acquire) { "WBC output limit exceeded" } else { "WBC case timed out" };
            let _ = child.kill();
            break child.wait().map(|status| (status, Some(reason.to_string())));
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok((status, None)),
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(error) => { let _ = child.kill(); let _ = child.wait(); break Err(error); }
        }
    };
    let out = out_reader.join().map_err(|_| io::Error::other("WBC stdout reader panicked"))??;
    let err = err_reader.join().map_err(|_| io::Error::other("WBC stderr reader panicked"))??;
    let (status, mut issue) = result?;
    if overflow.load(Ordering::Acquire) { issue = Some("WBC output limit exceeded".into()); }
    Ok((status.success(), out, err, issue))
}

#[cfg(not(any(unix, all(windows, target_arch = "x86_64"))))]
fn capture(_archive: &Path, _handle: u32, _timeout: Duration) -> io::Result<Outcome> {
    Err(io::Error::other("WBC child capture unsupported on this host"))
}
