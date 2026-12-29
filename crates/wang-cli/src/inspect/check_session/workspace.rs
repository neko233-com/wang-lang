//! The same editor protocol for a fixed, bounded trusted local workspace.
use serde::Serialize;
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use wang_core::driver::{Build, SourceWatchSession};
use wang_core::loader::ParseCache;
use wang_core::project::{discover_local_workspace, LocalWorkspaceRoot};
use wang_core::{Diagnostic, manifest::Project};

use super::{elapsed_us, OwnershipMemo, serve_frames, session_checker, Frame, Input};

const FORMAT: &str = "wang-workspace-check/1";

#[derive(Default)]
struct WorkspaceSession {
    root: Option<PathBuf>,
    members: Vec<MemberCheck>,
    // One bounded syntax cache, never a shared checked graph or authority.
    syntax:ParseCache,
}

struct MemberCheck {
    path: String,
    canonical: PathBuf,
    checker: SourceWatchSession,
    last_success: Option<Build>,
    ownership_memo: OwnershipMemo,
}

#[derive(Serialize)]
struct WorkspaceReply {
    format: &'static str,
    ok: bool,
    members: Vec<MemberReply>,
    diagnostics: Vec<DiagnosticRow>,
}

#[derive(Serialize)]
struct MemberReply {
    path: String,
    ok: bool,
    result: Option<serde_json::Value>,
    diagnostics: Vec<DiagnosticRow>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct DiagnosticRow {
    location: Option<SourceLocation>,
    severity: &'static str,
    code: Option<String>,
    message: &'static str,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct SourceLocation {
    file: String,
    start: u32,
    end: u32,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
}

impl DiagnosticRow {
    fn fixed(code: &'static str, message: &'static str) -> Self {
        Self { location: None, severity: "error", code: Some(code.into()), message }
    }

    fn from_source(root: &Path, diagnostic: Diagnostic) -> Self {
        let location = diagnostic.file.as_ref().zip(diagnostic.span).and_then(|(source, span)| {
            let file = relative(root, &source.path)?;
            if span.start > span.end || !source.text.is_char_boundary(span.start as usize)
                || !source.text.is_char_boundary(span.end as usize)
            {
                return None;
            }
            let (line, column) = source.line_col(span.start);
            let (end_line, end_column) = source.line_col(span.end);
            Some(SourceLocation { file, start: span.start, end: span.end,
                line, column, end_line, end_column })
        });
        let code = diagnostic.code.filter(|code| code.starts_with("E_") && code.len() <= 64
            && code.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'));
        // Loader errors and arbitrary checker notes can contain workstation
        // paths and config text. Do not serialize raw messages or notes here.
        let message = match code.as_deref() {
            Some("E_CHECK_SESSION_NONLOCAL") => "the imported dependency is not an admitted local path",
            Some("E_CHECK_SESSION_WORKSPACE_PATH") => "the input is not an ordinary path in the workspace",
            Some("E_PACKAGE_LOCK") => "the package lock could not be checked",
            _ if diagnostic.message.starts_with("type mismatch:") => "type mismatch",
            _ => "the current member did not pass source checking",
        };
        let severity = match diagnostic.severity {
            wang_core::source::Severity::Error => "error",
            wang_core::source::Severity::Warning => "warning",
        };
        Self { location, code, message, severity }
    }
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let mut pieces = Vec::new();
    for part in path.strip_prefix(root).ok()?.components() {
        let Component::Normal(name) = part else { return None };
        let name = name.to_str()?;
        if name.contains([':', '\\']) || name.chars().any(char::is_control) {
            return None;
        }
        pieces.push(name);
    }
    Some(if pieces.is_empty() { ".".into() } else { pieces.join("/") })
}

type MemberInput = (String, PathBuf, Project);

impl WorkspaceSession {
    fn discover(&mut self, input: &Input) -> Result<(LocalWorkspaceRoot, Vec<MemberInput>), DiagnosticRow> {
        let invalid = || DiagnosticRow::fixed("E_CHECK_SESSION_WORKSPACE",
            "cannot discover an admitted local workspace within the editor limits");
        let changed = || DiagnosticRow::fixed("E_CHECK_SESSION_WORKSPACE_CHANGED",
            "workspace root or member set changed; start a new session");
        let root = LocalWorkspaceRoot::open(&input.path).map_err(|_| invalid())?;
        if self.root.as_deref().is_some_and(|previous| previous != root.path()) {
            return Err(changed());
        }
        let workspace = discover_local_workspace(&root).map_err(|_| invalid())?;
        let mut current = Vec::with_capacity(workspace.members.len());
        for member in workspace.members {
            let path = relative(root.path(), &member.root).ok_or_else(invalid)?;
            let canonical = member.root.clone();
            current.push((path, canonical, member));
        }
        current.sort_by(|left, right| left.0.cmp(&right.0));
        if self.root.is_some() {
            if self.members.len() != current.len() || self.members.iter().zip(&current)
                .any(|(slot, (path, canonical, _))| slot.path != *path || slot.canonical != *canonical)
            {
                return Err(changed());
            }
        } else {
            if current.is_empty() { return Err(invalid()); }
            self.members = current.iter().map(|(path, canonical, _)| MemberCheck {
                path: path.clone(), canonical: canonical.clone(),
                checker: session_checker(), last_success: None, ownership_memo: OwnershipMemo::default(),
            }).collect();
            // Preserve the previous aggregate retention ceiling (not eager
            // allocation), with one deterministic LRU across all members.
            // discover_local_workspace already limits member count.
            self.syntax=ParseCache::new(current.len().saturating_mul(256),
                current.len().saturating_mul(16*1024*1024));
            self.root = Some(root.path().to_owned());
        }
        Ok((root, current))
    }

    fn check(&mut self, input: &Input, ownership: super::super::OwnershipMode, count: usize, trace: bool) -> Frame {
        let start = Instant::now();
        let (root, current) = match self.discover(input) {
            Ok(current) => current,
            Err(diagnostic) => {
                for slot in &mut self.members { slot.ownership_memo.clear(); }
                return reply(Vec::new(), vec![diagnostic], None);
            }
        };
        let mut rows = Vec::with_capacity(current.len());
        let mut syntax_hits = 0;
        let mut syntax_misses = 0;
        let mut semantic_hits = 0;
        let mut checks = 0;
        let (mut ownership_hits, mut ownership_checks, mut ownership_us) = (0, 0, 0);
        let (mut body_checks, mut body_replays, mut body_us) = (0, 0, 0);
        for (slot, (path, _, project)) in self.members.iter_mut().zip(current) {
            let syntax = self.syntax.stats();
            let semantic = slot.checker.check_stats();
            let body = slot.checker.body_stats().unwrap_or_default();
            let owned = slot.ownership_memo.stats;
            let checked = project.validate_profile(input.profile.as_deref())
                .map_err(|_| vec![DiagnosticRow::fixed("E_CHECK_SESSION_PROFILE", "the selected member profile is unavailable")])
                .and_then(|()| slot.checker.build_workspace_member_with_parse_cache(&root, &project, input.profile.as_deref(), &mut self.syntax)
                    .map_err(|errors| source_rows(root.path(), errors)))
                .and_then(|build| {
                    if build.root != slot.canonical {
                        return Err(vec![DiagnosticRow::fixed("E_CHECK_SESSION_WORKSPACE_CHANGED",
                            "workspace member changed during checking; start a new session")]);
                    }
                    let value = slot.ownership_memo.check(&build.program, ownership)
                        .map_err(|errors| source_rows(root.path(), errors))?;
                    slot.last_success = Some(build);
                    Ok(value)
                });
            if checked.is_err() { slot.ownership_memo.clear(); }
            let now = slot.ownership_memo.stats;
            ownership_hits += now.hits - owned.hits;
            ownership_checks += now.checks - owned.checks;
            ownership_us += now.elapsed_us - owned.elapsed_us;
            let bodies = slot.checker.body_stats().unwrap_or_default();
            body_checks += bodies.checked - body.checked;
            body_replays += bodies.replayed - body.replayed;
            body_us += bodies.elapsed_us - body.elapsed_us;
            let parsed = self.syntax.stats();
            let stats = slot.checker.check_stats();
            syntax_hits += parsed.hits - syntax.hits;
            syntax_misses += parsed.misses - syntax.misses;
            semantic_hits += stats.hits - semantic.hits;
            checks += stats.checks - semantic.checks;
            rows.push(match checked {
                Ok(result) => MemberReply { path, ok: true, result: Some(result), diagnostics: Vec::new() },
                Err(diagnostics) => MemberReply { path, ok: false, result: None, diagnostics },
            });
        }
        let log = trace.then(|| format!("[wang] workspace-check-session n={count} syntax_hits={syntax_hits} syntax_misses={syntax_misses} ownership_hits={ownership_hits} ownership_checks={ownership_checks} ownership_us={ownership_us} body_checks={body_checks} body_replays={body_replays} body_us={body_us} request_us={} semantic_hits={semantic_hits} checks={checks}", elapsed_us(start)));
        reply(rows, Vec::new(), log)
    }
}

/// Native editor sessions keep their existing leading diagnostic. These
/// additional rows share the workspace redaction contract and do not widen
/// the response beyond a small deterministic set.
pub(crate) fn bounded_source_diagnostics(
    root: &Path, errors: Vec<Diagnostic>,
) -> serde_json::Value {
    const MAX_ROWS: usize = 16;
    const MAX_RELATIVE_PATH_BYTES: usize = 512;
    let mut rows = std::collections::BTreeSet::new();
    let mut truncated = false;
    for error in errors {
        let mut row = DiagnosticRow::from_source(root, error);
        if row.location.as_ref().is_some_and(|at| at.file.len() > MAX_RELATIVE_PATH_BYTES) {
            row.location = None;
            truncated = true;
        }
        if rows.insert(row) && rows.len() > MAX_ROWS {
            rows.pop_last();
            truncated = true;
        }
    }
    serde_json::json!({ "items": rows, "truncated": truncated })
}

fn source_rows(root: &Path, errors: Vec<Diagnostic>) -> Vec<DiagnosticRow> {
    let mut rows: Vec<_> = errors.into_iter().map(|error| DiagnosticRow::from_source(root, error)).collect();
    rows.sort();
    if rows.is_empty() {
        rows.push(DiagnosticRow::fixed("E_CHECK_SESSION_MEMBER", "the current member did not pass source checking"));
    }
    rows
}

fn reply(members: Vec<MemberReply>, diagnostics: Vec<DiagnosticRow>, log: Option<String>) -> Frame {
    let ok = diagnostics.is_empty() && members.iter().all(|member| member.ok);
    Frame {
        ok,
        doc: serde_json::to_value(WorkspaceReply { format: FORMAT, ok, members, diagnostics })
            .expect("workspace reply is serializable"),
        log,
    }
}

pub(super) fn serve(
    input: &Input,
    ownership: super::super::OwnershipMode,
    reader: impl BufRead,
    output: impl Write,
    stats: Option<&mut dyn Write>,
) -> io::Result<i32> {
    let mut session = WorkspaceSession::default();
    serve_frames(reader, output, stats, |count, trace| session.check(input, ownership, count, trace))
}

#[cfg(test)]
mod tests;
