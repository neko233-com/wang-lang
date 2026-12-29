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
    sync::{Arc,Weak},
    time::Instant,
};
use wang_core::{
    checker::CheckedProject,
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

// Single process-owned verified artifact; never read prior output as a cache.
// Compiler and target are fixed by this session. Exact local readset binds
// manifest bytes, profile, namespace, lock observation and all source bytes.
struct ArchiveMemo {
    generation:Weak<CheckedProject>,
    readset:[u8;32],
    bytes:Vec<u8>,
    pack:Vec<u8>,
    image_digest:String,
    pack_digest:String,
    contract:ExecutionContract,
}
impl ArchiveMemo {
    fn matches(&self,build:&Build,snapshot:&LocalWbcReadset)->bool{
        self.generation.ptr_eq(&Arc::downgrade(&build.program))&&self.readset==*snapshot.digest()&&snapshot.matches_checked_build(build)
    }
    fn lower(build:&Build,snapshot:&LocalWbcReadset)->Result<Self,Failure>{
        let (image,bytes,report)=build_lib2_checked_local(build,snapshot,ArchiveTarget::Server).map_err(|message|{
            if message.starts_with("E_WBC_BUILD_SESSION_SCHEMA:"){
                Failure::new("E_WBC_BUILD_SESSION_SCHEMA","root-local marked schema requires valid consumed stable_id and complete checked identity metadata")
            }else{Failure::new("E_WBC_BUILD_SESSION_LOWER","current checked source could not lower to WBC")}
        })?;
        let contract=ExecutionContract::for_wbc_build(&report,ArchiveTarget::Server);
        contract.require_strict_wbc().map_err(|_|Failure::new("E_WBC_INCOMPLETE","session requires complete WBC with no unresolved or skipped functions"))?;
        let image_digest=crate::sha256_hex(&bytes);
        let pack=crate::pack_lib2_manifest(build,ArchiveTarget::Server,&report,&contract,&image.static_paths,&image_digest,bytes.len(),false,None)
            .map_err(|_|Failure::new("E_WBC_BUILD_SESSION_VERIFY","could not produce checked artifact sidecar"))?;
        // Same published artifact bounds, one entry, no prior entry during a miss.
        if bytes.is_empty()||bytes.len()>32*1024*1024||pack.is_empty()||pack.len()>2*1024*1024{return Err(output_refused());}
        let pack_digest=crate::sha256_hex(&pack);
        Ok(Self{generation:Arc::downgrade(&build.program),readset:*snapshot.digest(),bytes,pack,image_digest,pack_digest,contract})
    }
    fn verify(&self,build:&Build,snapshot:&LocalWbcReadset)->Result<(),Failure>{
        let fail=||Failure::new("E_WBC_BUILD_SESSION_VERIFY","complete source-free WBC artifact identity did not verify");
        if !self.matches(build,snapshot)||crate::sha256_hex(&self.bytes)!=self.image_digest||crate::sha256_hex(&self.pack)!=self.pack_digest{return Err(fail());}
        self.contract.require_strict_wbc().map_err(|_|fail())?;
        let decoded=Lib2Image::decode(&self.bytes).map_err(|_|fail())?;
        let pack:Value=serde_json::from_slice(&self.pack).map_err(|_|fail())?;
        if decoded.target!=ArchiveTarget::Server||decoded.source.is_some()||decoded.native_slab.is_some()||decoded.program.is_none()
            ||decoded.selected_profile!=build.profile||pack["format"]!="wang-pack/1"
            ||pack["compiler_version"]!=env!("CARGO_PKG_VERSION")||pack["package"]!=build.name||pack["package_version"]!=build.package_version
            ||pack["mode"]!="lib"||pack["target"]!="wanglib-server"||pack["module_profile"]!=json!(build.profile)
            ||pack["static_paths"]!=json!(decoded.static_paths)||pack["image"]["sha256"]!=self.image_digest||pack["image"]["bytes"]!=self.bytes.len()
            ||pack["stats"]["lowered"]!=self.contract.wbc_methods||pack["stats"]["aot_only"]!=0||pack["stats"]["skipped"]!=0
            ||pack["execution"]["wbc_complete"]!=true||pack["execution"]["native_slab_present"]!=false{return Err(fail());}
        Ok(())
    }
}

struct Session {
    root: LocalWorkspaceRoot,
    publisher: WbcGenerationPublisher,
    leaf: String,
    profile: Option<String>,
    checker: SourceWatchSession,
    memo: OwnershipMemo,
    last: Option<Build>,
    archive_memo:Option<ArchiveMemo>,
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
            archive_memo:None,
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
        archive_hits:&mut u64,
        lowering_runs:&mut u64,
    ) -> Result<Value, Failure> {
        let (build, snapshot, checked) = self.current()?;
        self.last = Some(build);
        let build = self.last.as_ref().expect("just retained");
        let mut result = json!({"format":FORMAT,"ok":true,"op":op,"checked":checked,
            "checked_source_sha256":hex(snapshot.digest()),"diagnostics":{"items":[],"truncated":false}});
        // Revoke stale artifact even on a check-only frame. Fresh check,
        // authorization, strict ownership and readset verification precede this.
        if !self.archive_memo.as_ref().is_some_and(|m|m.matches(build,&snapshot)){self.archive_memo=None;}
        if op == "check" {
            return Ok(result);
        }
        let started = Instant::now();
        let reused=self.archive_memo.is_some();if !reused{
            *lowering_runs=1;
            self.archive_memo=Some(ArchiveMemo::lower(build,&snapshot)?);
        }
        let artifact=self.archive_memo.as_ref().expect("complete artifact memo");
        artifact.verify(build,&snapshot)?;*archive_hits=u64::from(reused);
        *compile_us = elapsed_us(started);
        let started = Instant::now();
        let receipt = self
            .publisher
            .publish_checked(&artifact.bytes, &artifact.pack, &snapshot)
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
        let (mut archive_hits,mut lowering_runs)=(0,0);
        let result = self.work(op, &mut compile_us, &mut publish_us,&mut archive_hits,&mut lowering_runs);
        let ok = result.is_ok();
        let mut doc = result.unwrap_or_else(|failure| {
            self.memo.clear();
            self.archive_memo=None;
            json!({"format":FORMAT,"ok":false,"op":op,"code":failure.code,"message":failure.message,
                "diagnostics":bounded_source_diagnostics(self.root.path(),failure.diagnostics)})
        });
        let checked = self.checker.check_stats();
        let owned = self.memo.stats;
        doc["checked_reused"] = json!(ok && checked.hits > stats.hits);
        doc["ownership_reused"] = json!(ok && owned.hits > ownership.hits);
        let log=trace.then(||{let parsed=self.checker.parse_stats();let bodies=self.checker.body_stats().unwrap_or_default();
            format!("[wang] wbc-build-session n={count} op={op} syntax_hits={} syntax_misses={} ownership_hits={} ownership_checks={} ownership_us={} body_checks={} body_replays={} body_us={} semantic_hits={} checks={} archive_hits={archive_hits} lowering_runs={lowering_runs} compile_us={compile_us} publish_us={publish_us} request_us={}",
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
