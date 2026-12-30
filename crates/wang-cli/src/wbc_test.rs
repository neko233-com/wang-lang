//! Strict whole-image WBC test execution. The child uses bytecode only;
//! process isolation keeps WBC globals, tasks and direct stdio out of the
//! JSON-producing parent, and a timeout bounds each invocation.
use std::collections::BTreeMap;
use std::cell::RefCell;
use std::io::Write;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wang_core::driver::Build;
use wang_core::hybrid::{build::build_wbc_test_executable, image::ExportKind, ExecutionContract, Lib2Image, TypeHandle};
use wang_core::testing::TestCase;
use wang_core::wanglib::ArchiveTarget;
use wang_core::{host::StdHost, Diagnostic, Vm};

const STREAM_BYTES: usize = 1024 * 1024;
const DIAGNOSTIC_DETAIL_BYTES: usize = 8 * 1024;

fn execution_error(code: &str, message: impl Into<String>, stderr: &[u8]) -> Diagnostic {
    let mut diagnostic = Diagnostic::error_plain(message);
    diagnostic.code = Some(code.into());
    if !stderr.is_empty() {
        // The exit status/capture supervisor establishes failure; captured
        // child stderr is useful context, not an authenticated result.
        let detail = String::from_utf8_lossy(&stderr[..stderr.len().min(DIAGNOSTIC_DETAIL_BYTES)]);
        diagnostic.notes.push(format!("Captured child stderr (untrusted): {detail}{}",
            if stderr.len() > DIAGNOSTIC_DETAIL_BYTES { " [truncated]" } else { "" }));
    }
    diagnostic
}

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
    batch_ids: BTreeMap<u32,usize>,
    batches: Vec<Vec<u32>>,
    completed: RefCell<BTreeMap<u32,CaseExecution>>,
}
impl Prepared {
    pub fn build(build: &mut Build, cases: &[TestCase]) -> Result<Self, PrepareError> {
        // Resolve the exact already-checked test identities. The builder
        // receives roots separately; never rewrite shared source visibility.
        let mut roots=Vec::new();
        for case in cases.iter().filter(|case| case.skip_reason.is_none()) {
            let mut matched = build.program.functions.values()
                .filter(|f| f.module == case.module && f.name == case.name && f.params.is_empty());
            let f = matched.next().ok_or_else(|| PrepareError::failed("checked test function disappeared"))?;
            if matched.next().is_some() { return Err(PrepareError::failed("ambiguous checked test function")); }
            roots.push(f.key.clone());
        }
        let (lib, bytes, report) = build_wbc_test_executable(build, &roots)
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
        let ordered:Vec<u32>=cases.iter().filter(|case|case.skip_reason.is_none())
            .filter_map(|case|handles.get(&(case.module,case.name.clone())).copied()).collect();
        let eligible=wang_core::hybrid::vm::pure_test_handles(&lib,&ordered);
        let batch_handles:Vec<u32>=ordered.into_iter().filter(|h|eligible.contains(h)).collect();
        let batches:Vec<Vec<u32>>=batch_handles.chunks(wang_core::hybrid::vm::PURE_TEST_BATCH_LIMIT)
            .filter(|batch|batch.len()>1).map(|batch|batch.to_vec()).collect();
        let batch_ids=batches.iter().enumerate().flat_map(|(i,batch)|batch.iter().map(move |h|(*h,i))).collect::<BTreeMap<_,_>>();
        if std::env::var_os("WANG_TEST_BATCH_TRACE").is_some(){eprintln!("[wang] pure-batch eligible={} planned={} chunks={}",eligible.len(),batch_ids.len(),batches.len());}
        let scratch = Scratch::new()?;
        std::fs::write(scratch.archive(), bytes).map_err(|error| PrepareError::failed(format!("write WBC test image: {error}")))?;
        Ok(Self { scratch, handles, batch_ids, batches, completed:RefCell::new(BTreeMap::new()) })
    }

    pub fn run(&self, case: &TestCase, timeout: Duration) -> CaseExecution {
        let Some(&handle) = self.handles.get(&(case.module, case.name.clone())) else {
            return ("fail", String::new(), Some(execution_error("E_WBC_TEST_EXPORT", "WBC test has no exact export", &[])),None);
        };
        // One ordinary timeout budget per batch is conservative: no partial
        // results are accepted. For short custom budgets retain the old lane.
        if timeout>=Duration::from_secs(1){
            if let Some(index)=self.batch_ids.get(&handle){
                if !self.completed.borrow().contains_key(&handle){
                    let batch=&self.batches[*index];
                    self.completed.borrow_mut().extend(run_batch(&self.scratch.archive(),batch,timeout));
                }
                return self.completed.borrow_mut().remove(&handle).expect("exact batch receipt");
            }
        }
        match capture(&self.scratch.archive(), handle, timeout) {
            Ok((passed, out, err, issue)) => {
                let output = format!("{}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err));
                if passed && issue.is_none() { ("pass", output, None, None) }
                else {
                    let diagnostic = match issue {
                        Some(message) => execution_error("E_WBC_TEST_CAPTURE", message, &err),
                        None => execution_error("E_WBC_TEST_CHILD", "WBC test child failed", &err),
                    };
                    ("fail", output, Some(diagnostic), None)
                }
            }
            Err(error) => ("fail", String::new(), Some(execution_error("E_WBC_TEST_CAPTURE",
                format!("WBC child capture: {error}"), &[])),None),
        }
    }
}

type BatchCapture=(Option<i32>,Vec<u8>,Vec<u8>,Option<String>);
type CaseExecution=(&'static str,String,Option<Diagnostic>,Option<u128>);
const BATCH_FRAME:&str="\x1ewang-wbc-test-batch/1\t";
#[derive(serde::Serialize,serde::Deserialize)]
struct BatchRow{handle:u32,elapsed_ms:u128,error:Option<String>}
#[derive(serde::Serialize,serde::Deserialize)]
struct BatchReceipt{complete:bool,rows:Vec<BatchRow>}
fn check_batch_receipt(bytes:&[u8],handles:&[u32],passed:bool,timeout:Duration)->Result<BatchReceipt,String>{
    let text=std::str::from_utf8(bytes).map_err(|_|"batch receipt is not UTF-8")?;
    let body=text.strip_prefix(BATCH_FRAME).and_then(|s|s.strip_suffix('\n')).ok_or("missing exact batch frame")?;
    if body.contains('\n') || body.contains('\r'){return Err("multiple batch result lines".into());}
    let receipt:BatchReceipt=serde_json::from_str(body).map_err(|e|e.to_string())?;
    if !receipt.complete || receipt.rows.len()!=handles.len() ||
        receipt.rows.iter().zip(handles).any(|(r,h)|r.handle!=*h || r.elapsed_ms>timeout.as_millis() || r.error.as_ref().is_some_and(|e|e.len()>1024)) ||
        passed!=receipt.rows.iter().all(|r|r.error.is_none()) {
        return Err("incomplete, unordered or inconsistent pure batch receipt".into());
    }
    Ok(receipt)
}
fn run_batch(archive:&Path,handles:&[u32],timeout:Duration)->BTreeMap<u32,CaseExecution>{
    if std::env::var_os("WANG_TEST_BATCH_TRACE").is_some(){eprintln!("[wang] pure-batch executing={}",handles.len());}
    let result=capture_batch(archive,handles,timeout).map_err(|e|e.to_string())
        .and_then(|(exit,out,err,issue)|{
            if let Some(issue)=issue{return Err(issue);}
            let passed=match exit{Some(0)=>true,Some(1)=>false,_=>return Err("abnormal pure batch process exit".into())};
            check_batch_receipt(&out,handles,passed,timeout).map_err(|e|format!("{e}; {}",String::from_utf8_lossy(&err[..err.len().min(1024)])))
        });
    match result{
        Ok(receipt)=>receipt.rows.into_iter().map(|r|{
            let elapsed=Some(r.elapsed_ms);
            let outcome=match r.error{
                None=>("pass",String::new(),None,elapsed),
                Some(error)=>("fail",error.clone(),Some(execution_error("E_WBC_TEST_CHILD","WBC pure test case failed",error.as_bytes())),elapsed),
            };
            (r.handle,outcome)
        }).collect(),
        Err(error)=>handles.iter().map(|h|(*h,("fail",String::new(),Some(execution_error("E_WBC_TEST_CAPTURE",format!("WBC pure batch capture: {error}"),&[])),None))).collect(),
    }
}
pub fn run_batch_child(archive:&Path,handles:&[u32])->Result<(),String>{
    let bytes=std::fs::read(archive).map_err(|e|e.to_string())?;
    let batch=wang_core::hybrid::vm::PureTestBatch::decode(&bytes,handles)?;
    let mut rows=Vec::with_capacity(handles.len());
    for &handle in handles{
        let start=std::time::Instant::now();
        let error=batch.run(handle).err().map(|mut e|{
            if e.len()>1024{let mut end=1024;while !e.is_char_boundary(end){end-=1;}e.truncate(end);}
            e
        });
        rows.push(BatchRow{handle,elapsed_ms:start.elapsed().as_millis(),error});
    }
    let failed=rows.iter().any(|r|r.error.is_some());
    let mut stdout=io::stdout().lock();
    stdout.write_all(BATCH_FRAME.as_bytes()).map_err(|e|e.to_string())?;
    serde_json::to_writer(&mut stdout,&BatchReceipt{complete:true,rows}).map_err(|e|e.to_string())?;
    stdout.write_all(b"\n").and_then(|_|stdout.flush()).map_err(|e|e.to_string())?;
    if failed{Err("WBC pure batch contains failed case(s)".into())}else{Ok(())}
}
#[cfg(any(target_os="macos",target_os="linux"))]
fn capture_batch(archive:&Path,handles:&[u32],timeout:Duration)->io::Result<BatchCapture>{
    let mut command=std::process::Command::new(std::env::current_exe()?);
    command.arg("wbc-test-batch-child").arg(archive).args(handles.iter().map(u32::to_string));
    let outcome=crate::unix_test_capture::capture(command,timeout,STREAM_BYTES)?;
    let issue=(!outcome.issues.is_empty()).then(||outcome.issues.join("; "));
    Ok((outcome.status.and_then(|s|s.code()),outcome.stdout,outcome.stderr,issue))
}
#[cfg(all(windows,target_arch="x86_64"))]
fn capture_batch(archive:&Path,handles:&[u32],timeout:Duration)->io::Result<BatchCapture>{
    crate::native_test::capture_wbc_batch_child(archive,handles,timeout,STREAM_BYTES)
}
#[cfg(not(any(target_os="macos",target_os="linux",all(windows,target_arch="x86_64"))))]
fn capture_batch(_archive:&Path,_handles:&[u32],_timeout:Duration)->io::Result<BatchCapture>{
    Err(io::Error::other("WBC batch child capture unsupported on this host"))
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
    wang_core::hybrid::bytecode::begin_wbc_test_tasks();
    let result = vm.load_hybrid_module(&bytes).map_err(|error| format!("WBC load: {}", error.message))
        .and_then(|_| vm.call_hybrid_export(name, &[]).map_err(|error| format!("WBC test failed: {}", error.message)));
    let debt = wang_core::hybrid::bytecode::finish_wbc_test_tasks();
    result?;
    let debt = debt.map_err(|error| format!("WBC test drain failed: {error:?}"))?;
    if debt != 0 { return Err(format!("E_TEST_UNOBSERVED_TASK: {debt} root task failure(s) were not observed with Join, await or IsFailed")); }
    Ok(())
}

type Outcome = (bool, Vec<u8>, Vec<u8>, Option<String>);

#[cfg(all(windows, target_arch = "x86_64"))]
fn capture(archive: &Path, handle: u32, timeout: Duration) -> io::Result<Outcome> {
    crate::native_test::capture_wbc_child(archive, handle, timeout, STREAM_BYTES)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn capture(archive: &Path, handle: u32, timeout: Duration) -> io::Result<Outcome> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command.arg("wbc-test-child").arg(archive).arg(handle.to_string());
    let outcome = crate::unix_test_capture::capture(command, timeout, STREAM_BYTES)?;
    let issue = (!outcome.issues.is_empty()).then(|| outcome.issues.join("; "));
    Ok((outcome.status.is_some_and(|status| status.success()), outcome.stdout, outcome.stderr, issue))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", all(windows, target_arch = "x86_64"))))]
fn capture(_archive: &Path, _handle: u32, _timeout: Duration) -> io::Result<Outcome> {
    Err(io::Error::other("WBC child capture unsupported on this host"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_detail_is_bounded_and_not_result_authority() {
        let mut stderr = vec![b'x'; DIAGNOSTIC_DETAIL_BYTES];
        stderr.extend_from_slice(b"not captured beyond cap");
        let diagnostic = execution_error("E_WBC_TEST_CHILD", "WBC test child failed", &stderr);
        assert_eq!(diagnostic.code.as_deref(), Some("E_WBC_TEST_CHILD"));
        assert_eq!(diagnostic.message, "WBC test child failed");
        assert_eq!(diagnostic.notes.len(), 1);
        assert!(diagnostic.notes[0].starts_with("Captured child stderr (untrusted): "));
        assert!(diagnostic.notes[0].ends_with(" [truncated]"));
        assert!(!diagnostic.notes[0].contains("not captured beyond cap"));
        assert!(execution_error("E_WBC_TEST_CAPTURE", "capture failure", &[]).notes.is_empty());
    }
}
