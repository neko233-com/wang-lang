//! Synchronous, bounded checks for one trusted local input. The protocol
//! carries no source paths, package settings, commands or program arguments.
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Instant;

use serde::Deserialize;
use serde_json::{json, Value};
use wang_core::driver::{Build, SourceWatchSession};
use wang_core::checker::CheckedProject;
use wang_core::manifest::Project;
use wang_core::Diagnostic;

use super::{check_result, document, Input, CHECK_FORMAT};

mod workspace;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod wbc_build;

pub(crate) fn run_wbc_build(path:&std::path::Path,out:Option<&std::path::Path>,target:&str,profile:Option<String>,provenance:bool)->i32{
    if target!="server"||provenance{
        eprintln!("E_WBC_BUILD_SESSION_OPTIONS: use --session --target server with a new direct-child --out; no provenance signing options");
        return 2;
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {return wbc_build::run(path,out,profile);}
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {let _=(path,out,profile);eprintln!("E_WBC_BUILD_SESSION_PLATFORM: held no-replace WBC generation publication unavailable on this target");2}
}
pub(crate) use workspace::bounded_source_diagnostics;

const FORMAT: &str = "wang-check-session/1";
const MAX_LINE: usize = 256; // includes LF or CRLF
const MAX_CHECKS: usize = 128;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    format: String,
    op: String,
}

#[derive(Clone, Copy, Default)]
struct OwnershipMemoStats {
    hits: u64,
    checks: u64,
    elapsed_us: u64,
}

// Only a successful projection over the exact immutable checked Arc may be
// reused. The loader/graph/lock/profile admission always precedes this lookup.
// Weak identity prevents retaining obsolete checked generations or reusing an
// allocator address after the graph dies. Ownership mode is part of the key.
struct OwnershipMemo {
    reuse: bool,
    remembered: Option<(Weak<CheckedProject>, super::OwnershipMode, Value)>,
    stats: OwnershipMemoStats,
}

impl Default for OwnershipMemo {
    fn default() -> Self {
        Self { reuse: reuse_enabled("WANG_CHECK_OWNERSHIP_MEMO"), remembered: None, stats: OwnershipMemoStats::default() }
    }
}

fn reuse_enabled(name: &str) -> bool {
    std::env::var_os(name).as_deref() != Some(std::ffi::OsStr::new("0"))
}

fn session_checker() -> SourceWatchSession {
    SourceWatchSession::local_only_with_body_replay_mode(reuse_enabled("WANG_CHECK_BODY_REPLAY"))
}

impl OwnershipMemo {
    fn clear(&mut self) { self.remembered = None; }

    fn check(&mut self, program: &Arc<CheckedProject>, mode: super::OwnershipMode) -> Result<Value, Vec<Diagnostic>> {
        let generation = Arc::downgrade(program);
        if let Some((previous, previous_mode, value)) = &self.remembered {
            if self.reuse && *previous_mode == mode && previous.ptr_eq(&generation) {
                self.stats.hits = self.stats.hits.saturating_add(1);
                return Ok(value.clone());
            }
        }
        self.stats.checks = self.stats.checks.saturating_add(1);
        let start = Instant::now();
        let result = check_result(program, mode);
        self.stats.elapsed_us = self.stats.elapsed_us.saturating_add(elapsed_us(start));
        match &result {
            Ok(value) if self.reuse => self.remembered = Some((generation, mode, value.clone())),
            Ok(_) | Err(_) => self.clear(),
        }
        result
    }
}

fn elapsed_us(start: Instant) -> u64 {
    start.elapsed().as_micros().min(u64::MAX as u128) as u64
}

struct Session {
    checker: SourceWatchSession,
    project: Option<(PathBuf, bool)>,
    // The checker's reuse proof is weak. Only keep the last success alive;
    // never read this field to answer a failed or unvalidated request.
    last_success: Option<Build>,
    ownership_memo: OwnershipMemo,
}

impl Session {
    fn new() -> Self {
        Self { checker: session_checker(), project: None, last_success: None, ownership_memo: OwnershipMemo::default() }
    }

    fn check(&mut self, input: &Input, ownership: super::OwnershipMode) -> Result<Value, Vec<Diagnostic>> {
        let result = self.check_current(input, ownership);
        if result.is_err() { self.ownership_memo.clear(); }
        result
    }

    fn check_current(&mut self, input: &Input, ownership: super::OwnershipMode) -> Result<Value, Vec<Diagnostic>> {
        let plain = |message: String| vec![Diagnostic::error_plain(message)];
        let project = Project::discover(&input.path).map_err(plain)?;
        if project.single_file && !input.path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wang")) {
            return Err(plain("check sessions require a .wang file or package directory".into()));
        }
        let root = project.root.canonicalize().map_err(|e| plain(format!("cannot resolve project root: {e}")))?;
        let current = (root, project.single_file);
        let bound = self.project.get_or_insert_with(|| current.clone());
        if *bound != current {
            return Err(plain("check session project changed; start a new session".into()));
        }
        let profile = input.profile.as_deref();
        project.validate_profile(profile).map_err(plain)?;
        let build = self.checker.build_project(&project, profile)?;
        if build.root != bound.0 {
            return Err(plain("check session project changed during loading".into()));
        }
        let value = self.ownership_memo.check(&build.program, ownership)?;
        self.last_success = Some(build);
        Ok(value)
    }
}

fn send(output: &mut impl Write, value: Value) -> io::Result<()> {
    writeln!(output, "{value}")?;
    output.flush()
}

#[derive(Clone, Copy)]
struct Protocol {
    format: &'static str,
    operations: &'static [&'static str],
    limit: usize,
    frame_error: &'static str,
    version_error: &'static str,
    limit_error: &'static str,
}

const CHECK_PROTOCOL: Protocol = Protocol {
    format: FORMAT, operations: &["check"], limit: MAX_CHECKS,
    frame_error: "E_CHECK_SESSION_FRAME", version_error: "E_CHECK_SESSION_VERSION",
    limit_error: "E_CHECK_SESSION_LIMIT",
};

const BUILD_PROTOCOL: Protocol = Protocol {
    format: "wang-build-session/1", operations: &["build"], limit: 8,
    frame_error: "E_NATIVE_BUILD_SESSION_FRAME", version_error: "E_NATIVE_BUILD_SESSION_VERSION",
    limit_error: "E_NATIVE_BUILD_SESSION_LIMIT",
};

fn refuse(output: &mut impl Write, format: &str, code: &str) -> io::Result<i32> {
    send(output, json!({"format":format, "ok":false, "code":code}))?;
    Ok(2)
}

pub(crate) struct Frame {
    pub(crate) ok: bool,
    pub(crate) doc: Value,
    pub(crate) log: Option<String>,
}

fn serve_frames(
    reader: impl BufRead,
    output: impl Write,
    stats: Option<&mut dyn Write>,
    mut check: impl FnMut(usize, bool) -> Frame,
) -> io::Result<i32> {
    serve_protocol(CHECK_PROTOCOL, reader, output, stats, |_,count,trace|check(count,trace))
}

pub(crate) fn serve_build_frames(
    reader: impl BufRead,
    output: impl Write,
    mut build: impl FnMut(usize, bool) -> Frame,
) -> io::Result<i32> {
    serve_protocol(BUILD_PROTOCOL, reader, output, None, |_,count,trace|build(count,trace))
}

fn serve_protocol(
    protocol: Protocol,
    mut reader: impl BufRead,
    mut output: impl Write,
    mut stats: Option<&mut dyn Write>,
    mut check: impl FnMut(&str, usize, bool) -> Frame,
) -> io::Result<i32> {
    let mut status = 0;
    let mut count = 0;
    let mut line = Vec::with_capacity(MAX_LINE + 1);
    loop {
        line.clear();
        let n = reader.by_ref().take((MAX_LINE + 1) as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(status);
        }
        // Derived structs can deserialize from a JSON sequence too. Only an
        // object is a frame, with exactly one format and one operation.
        if n > MAX_LINE || line.last() != Some(&b'\n')
            || line.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{')
        {
            return refuse(&mut output, protocol.format, protocol.frame_error);
        }
        let Ok(request) = serde_json::from_slice::<Request>(&line) else {
            return refuse(&mut output, protocol.format, protocol.frame_error);
        };
        if request.format != protocol.format {
            return refuse(&mut output, protocol.format, protocol.version_error);
        }
        match request.op.as_str() {
            "quit" => return Ok(status),
            op if protocol.operations.contains(&op) && count < protocol.limit => count += 1,
            op if protocol.operations.contains(&op) => return refuse(&mut output, protocol.format, protocol.limit_error),
            _ => return refuse(&mut output, protocol.format, protocol.frame_error),
        }

        let frame = check(request.op.as_str(), count, stats.is_some());
        if !frame.ok {
            status = 1;
        }
        send(&mut output, frame.doc)?;
        if let (Some(out), Some(line)) = (stats.as_deref_mut(), frame.log) {
            writeln!(out, "{line}")?;
        }
    }
}

fn serve(
    input: &Input,
    ownership: super::OwnershipMode,
    reader: impl BufRead,
    output: impl Write,
    stats: Option<&mut dyn Write>,
) -> io::Result<i32> {
    let mut session = Session::new();
    serve_frames(reader, output, stats, |count, trace| {
        let syntax = session.checker.parse_stats();
        let semantic = session.checker.check_stats();
        let body = session.checker.body_stats().unwrap_or_default();
        let ownership_before = session.ownership_memo.stats;
        let start = Instant::now();
        let result = session.check(input, ownership);
        let log = trace.then(|| {
            let parsed = session.checker.parse_stats();
            let checked = session.checker.check_stats();
            let owned = session.ownership_memo.stats;
            let bodies = session.checker.body_stats().unwrap_or_default();
            format!("[wang] check-session n={count} syntax_hits={} syntax_misses={} ownership_hits={} ownership_checks={} ownership_us={} body_checks={} body_replays={} body_us={} request_us={} semantic_hits={} checks={}",
                parsed.hits - syntax.hits, parsed.misses - syntax.misses,
                owned.hits - ownership_before.hits, owned.checks - ownership_before.checks,
                owned.elapsed_us - ownership_before.elapsed_us,
                bodies.checked - body.checked, bodies.replayed - body.replayed, bodies.elapsed_us - body.elapsed_us,
                elapsed_us(start), checked.hits - semantic.hits, checked.checks - semantic.checks)
        });
        Frame { ok: result.is_ok(), doc: document(CHECK_FORMAT, result), log }
    })
}

pub(crate) fn run(input: Input, ownership: super::OwnershipMode) -> i32 {
    run_mode(input, ownership, false)
}

pub(crate) fn run_workspace(input: Input, ownership: super::OwnershipMode) -> i32 {
    run_mode(input, ownership, true)
}

fn run_mode(input: Input, ownership: super::OwnershipMode, all: bool) -> i32 {
    let trace = std::env::var("WANG_WATCH_STATS").as_deref() == Ok("1");
    let mut stderr = io::stderr();
    let stats = trace.then_some(&mut stderr as &mut dyn Write);
    let stdin = io::stdin().lock();
    let stdout = io::stdout().lock();
    let result = if all {
        workspace::serve(&input, ownership, stdin, stdout, stats)
    } else {
        serve(&input, ownership, stdin, stdout, stats)
    };
    match result {
        Ok(status) => status,
        Err(error) => {
            let _ = writeln!(stderr, "check session I/O failed: {error}");
            2
        }
    }
}

#[cfg(test)]
mod tests;
