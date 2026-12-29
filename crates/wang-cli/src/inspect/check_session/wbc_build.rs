//! Bounded local check -> strict complete WBC generation session. The
//! request frame cannot carry paths, commands, source text or activation.
use super::{
    bounded_source_diagnostics, elapsed_us, serve_protocol, session_checker, Frame, OwnershipMemo,
    Protocol,
};
use crate::inspect::OwnershipMode;
use serde_json::{json, Value};
use std::{
    io::{self, Write},
    path::Path,
    time::Instant,
};
use wang_core::{
    driver::{Build, LocalWbcReadset, SourceWatchError, SourceWatchSession},
    hybrid::{build::build_lib2_checked_local, ExecutionContract, Lib2Image},
    project::{LocalWorkspaceRoot, WbcGenerationPublisher},
    wanglib::ArchiveTarget,
    Diagnostic,
};

const PROTOCOL: Protocol = Protocol {
    format: "wang-wbc-build-session/1",
    operations: &["check", "build"],
    limit: 8,
    frame_error: "E_WBC_BUILD_SESSION_FRAME",
    version_error: "E_WBC_BUILD_SESSION_VERSION",
    limit_error: "E_WBC_BUILD_SESSION_LIMIT",
};
const FORMAT: &str = "wang-wbc-build/1";

struct Failure {
    code: &'static str,
    message: &'static str,
    diagnostics: Vec<Diagnostic>,
}
impl Failure {
    fn new(code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            diagnostics: Vec::new(),
        }
    }
    fn checked(diags: Vec<Diagnostic>) -> Self {
        Self {
            code: "E_WBC_BUILD_SESSION_CHECK",
            message: "current local source did not pass checking",
            diagnostics: diags,
        }
    }
}
fn changed() -> Failure {
    Failure::new(
        "E_WBC_BUILD_SESSION_CHANGED",
        "current local source/configuration identity changed; retry",
    )
}
fn output_refused() -> Failure {
    Failure::new("E_WBC_BUILD_SESSION_OUTPUT","exclusive generation publication could not be proven; prior announced generations unchanged; use a new output if blocked")
}
fn hex(bytes: &[u8; 32]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

struct Session {
    root: LocalWorkspaceRoot,
    publisher: WbcGenerationPublisher,
    leaf: String,
    profile: Option<String>,
    checker: SourceWatchSession,
    memo: OwnershipMemo,
    last: Option<Build>,
}
impl Session {
    fn new(path: &Path, leaf: &Path, profile: Option<String>) -> Result<Self, Failure> {
        let root = LocalWorkspaceRoot::open(path).map_err(|_| {
            Failure::new(
                "E_WBC_BUILD_SESSION_INPUT",
                "explicit ordinary local package directory required",
            )
        })?;
        let publisher = WbcGenerationPublisher::new(&root, leaf).map_err(|_| output_refused())?;
        let leaf = leaf.to_str().ok_or_else(output_refused)?.to_owned();
        Ok(Self {
            root,
            publisher,
            leaf,
            profile,
            checker: session_checker(),
            memo: OwnershipMemo::default(),
            last: None,
        })
    }
    fn current(&mut self) -> Result<(Build, LocalWbcReadset, Value), Failure> {
        let build=self.checker.build_explicit_local_wbc_package(&self.root,self.profile.as_deref())
            .map_err(|error|match error{SourceWatchError::Setup(_)=>Failure::new("E_WBC_BUILD_SESSION_INPUT","explicit local package/profile required; declared dependencies or lifecycle hooks unsupported"),SourceWatchError::Checked(diags)=>Failure::checked(diags)})?;
        let snapshot = self
            .checker
            .checked_local_wbc_snapshot(&self.root, &build)
            .map_err(|_| changed())?;
        snapshot
            .verify_current(&self.publisher)
            .map_err(|_| changed())?;
        let checked = self
            .memo
            .check(&build.program, OwnershipMode::Strict)
            .map_err(Failure::checked)?;
        Ok((build, snapshot, checked))
    }
    fn work(
        &mut self,
        op: &str,
        compile_us: &mut u64,
        publish_us: &mut u64,
    ) -> Result<Value, Failure> {
        let (build, snapshot, checked) = self.current()?;
        self.last = Some(build);
        let build = self.last.as_ref().expect("just retained");
        let mut result = json!({"format":FORMAT,"ok":true,"op":op,"checked":checked,
            "checked_source_sha256":hex(snapshot.digest()),"diagnostics":{"items":[],"truncated":false}});
        if op == "check" {
            return Ok(result);
        }
        let started = Instant::now();
        let (image,bytes,report)=build_lib2_checked_local(build,&snapshot,ArchiveTarget::Server).map_err(|message|{
            if message.starts_with("E_WBC_BUILD_SESSION_SCHEMA:"){
                Failure::new("E_WBC_BUILD_SESSION_SCHEMA","scalar root-local schema requires valid consumed stable_id; graph/collection schema requires ordinary build-lib")
            }else{Failure::new("E_WBC_BUILD_SESSION_LOWER","current checked source could not lower to WBC")}
        })?;
        let contract = ExecutionContract::for_wbc_build(&report, ArchiveTarget::Server);
        contract.require_strict_wbc().map_err(|_| {
            Failure::new(
                "E_WBC_INCOMPLETE",
                "session requires complete WBC with no unresolved or skipped functions",
            )
        })?;
        let decoded = Lib2Image::decode(&bytes).map_err(|_| {
            Failure::new(
                "E_WBC_BUILD_SESSION_VERIFY",
                "constructed WBC image did not verify",
            )
        })?;
        if decoded.target != ArchiveTarget::Server
            || decoded.source.is_some()
            || decoded.native_slab.is_some()
            || decoded.program.is_none()
            || decoded.selected_profile != build.profile
            || decoded.static_paths != image.static_paths
        {
            return Err(Failure::new(
                "E_WBC_BUILD_SESSION_VERIFY",
                "constructed complete source-free WBC identity mismatch",
            ));
        }
        let image_digest = crate::sha256_hex(&bytes);
        let pack = crate::pack_lib2_manifest(
            build,
            ArchiveTarget::Server,
            &report,
            &contract,
            &image.static_paths,
            &image_digest,
            bytes.len(),
            false,
            None,
        )
        .map_err(|_| {
            Failure::new(
                "E_WBC_BUILD_SESSION_VERIFY",
                "could not produce checked artifact sidecar",
            )
        })?;
        *compile_us = elapsed_us(started);
        let started = Instant::now();
        let receipt = self
            .publisher
            .publish_checked(&bytes, &pack, &snapshot)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::Interrupted {
                    changed()
                } else {
                    output_refused()
                }
            })?;
        *publish_us = elapsed_us(started);
        let generation = format!("{}/{}", self.leaf, receipt.generation);
        result["artifact"] = json!({"generation":generation,"mode":"lib","target":"server",
            "image":{"path":format!("{generation}/program.wanglib"),"sha256":hex(&receipt.image_sha256),"bytes":receipt.image_bytes},
            "pack":{"path":format!("{generation}/program.pack.json"),"sha256":hex(&receipt.pack_sha256),"bytes":receipt.pack_bytes},
            "wbc_complete":true,"activated":false});
        Ok(result)
    }
    fn frame(&mut self, op: &str, count: usize, trace: bool) -> Frame {
        let stats = self.checker.check_stats();
        let syntax = self.checker.parse_stats();
        let ownership = self.memo.stats;
        let body = self.checker.body_stats().unwrap_or_default();
        let started = Instant::now();
        let mut compile_us = 0;
        let mut publish_us = 0;
        let result = self.work(op, &mut compile_us, &mut publish_us);
        let ok = result.is_ok();
        let mut doc = result.unwrap_or_else(|failure| {
            self.memo.clear();
            json!({"format":FORMAT,"ok":false,"op":op,"code":failure.code,"message":failure.message,
                "diagnostics":bounded_source_diagnostics(self.root.path(),failure.diagnostics)})
        });
        let checked = self.checker.check_stats();
        let owned = self.memo.stats;
        doc["checked_reused"] = json!(ok && checked.hits > stats.hits);
        doc["ownership_reused"] = json!(ok && owned.hits > ownership.hits);
        let log=trace.then(||{let parsed=self.checker.parse_stats();let bodies=self.checker.body_stats().unwrap_or_default();
            format!("[wang] wbc-build-session n={count} op={op} syntax_hits={} syntax_misses={} ownership_hits={} ownership_checks={} ownership_us={} body_checks={} body_replays={} body_us={} semantic_hits={} checks={} compile_us={compile_us} publish_us={publish_us} request_us={}",
                parsed.hits-syntax.hits,parsed.misses-syntax.misses,owned.hits-ownership.hits,owned.checks-ownership.checks,
                owned.elapsed_us-ownership.elapsed_us,bodies.checked-body.checked,bodies.replayed-body.replayed,bodies.elapsed_us-body.elapsed_us,
                checked.hits-stats.hits,checked.checks-stats.checks,elapsed_us(started))
        });
        Frame { ok, doc, log }
    }
}

pub(super) fn run(path: &Path, out: Option<&Path>, profile: Option<String>) -> i32 {
    let Some(leaf) = out else {
        eprintln!("E_WBC_BUILD_SESSION_OPTIONS: choose a new direct-child --out directory");
        return 2;
    };
    let mut session = match Session::new(path, leaf, profile) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("{}: {}", e.code, e.message);
            return 2;
        }
    };
    let trace = std::env::var("WANG_WATCH_STATS").as_deref() == Ok("1");
    let mut stderr = io::stderr();
    let stats = trace.then_some(&mut stderr as &mut dyn Write);
    let result = serve_protocol(
        PROTOCOL,
        io::stdin().lock(),
        io::stdout().lock(),
        stats,
        |op, count, trace| session.frame(op, count, trace),
    );
    match result {
        Ok(status) => status,
        Err(_) => {
            eprintln!("E_WBC_BUILD_SESSION_IO: session stream failed");
            2
        }
    }
}
