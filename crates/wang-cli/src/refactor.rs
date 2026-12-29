use std::{collections::BTreeSet, io::{self, Write}, path::{Path, PathBuf}};

use clap::Subcommand;
use serde_json::json;
use wang_core::editor::refactor::{
    find_usages, plan_rename, plan_rename_with_symbol, rename_patch, rename_patch_multi,
    plan_import_alias, lookup_module_type, lookup_qualified_module_type, ALIAS_FORMAT, TYPE_LOOKUP_FORMAT,
    plan_builtin_alias, BUILTIN_ALIAS_FORMAT,
    apply_import_alias, APPLY_ALIAS_FORMAT,
    rename_patch_with_plan, symbol_context, symbol_context_batch, Refusal, FORMAT, USAGES_FORMAT, CONTEXT_FORMAT,
    DEFAULT_CONTEXT_USAGES, DEFAULT_CONTEXT_SOURCE_BYTES,
};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use wang_core::editor::refactor::{export_navigation_index, navigation_hints, navigation_site};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Preview an exact local file-import alias rename; never writes a file.
    ImportNames {
        project: PathBuf,
        #[arg(long)]
        file: String,
        #[arg(long)]
        old: String,
        #[arg(long = "to")]
        replacement: String,
        #[arg(long)]
        expect_snapshot: Option<String>,
    },
    /// Preview canonical embedded package/alias migration in one local source.
    ImportBuiltin {
        project: PathBuf,
        #[arg(long)]
        file: String,
        #[arg(long)]
        old: String,
        #[arg(long = "to")]
        replacement: String,
        #[arg(long)]
        expect_snapshot: Option<String>,
    },
    /// Apply one reviewed local alias plan only with exact prior snapshot/plan SHA.
    ApplyImportNames {
        project: PathBuf,
        #[arg(long)]
        file: String,
        #[arg(long)]
        old: String,
        #[arg(long = "to")]
        replacement: String,
        #[arg(long)]
        expect_snapshot: String,
        #[arg(long)]
        expect_plan: String,
        /// Apply a reviewed import-builtin plan, never an external package.
        #[arg(long)]
        builtin: bool,
    },
    /// Look up exact checked nominal types, with all candidates if ambiguous.
    LookupType {
        project: PathBuf,
        /// Exact type name, or Module.Type with --from.
        #[arg(long)]
        name: String,
        /// Exact package-relative declaring source file.
        #[arg(long, conflicts_with = "from")]
        module_file: Option<String>,
        /// Source file in which the qualified alias is bound.
        #[arg(long, conflicts_with = "module_file")]
        from: Option<String>,
        #[arg(long)]
        expect_snapshot: Option<String>,
    },

    /// Preview const/var and PascalCase annotation migration of one Wang source on stdout. Never writes.
    MigrateSyntax {
        /// Explicit source file. Strings and comments are preserved; review metadata lookup strings.
        file: PathBuf,
    },
    /// Plan a free-function rename in one checked local file-import graph. Never writes.
    Rename {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset within the symbol token.
        #[arg(long)]
        at_byte: usize,
        /// New identifier.
        #[arg(long = "to")]
        replacement: String,
        /// Refuse if this prior checked graph's snapshot SHA-256 is stale.
        #[arg(long)]
        expect_snapshot: Option<String>,
        /// Require the exact snapshot_symbol_id from find-usages, not just the displayed name.
        #[arg(long, requires = "expect_snapshot")]
        expect_symbol: Option<String>,
    },
    /// Recheck a previewed rename and emit a text patch. One file by default; never applies it.
    RenamePatch {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset of the same selected symbol as the preview.
        #[arg(long)]
        at_byte: usize,
        /// Same new identifier as the preview.
        #[arg(long = "to")]
        replacement: String,
        /// Required checked source snapshot SHA-256 from rename preview.
        #[arg(long)]
        expect_snapshot: String,
        /// Also require the exact target and edits described by the preview's plan SHA-256.
        #[arg(long)]
        expect_plan: Option<String>,
        /// Permit multiple changed files in the same checked package and patch budget.
        #[arg(long)]
        multi_file: bool,
    },
    /// Export a bounded binary advisory index from ordinary local sources to redirected stdout.
    /// Use a quiescent, pre-materialized checkout. Never writes a file.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    IndexExport {
        /// Absolute fixed local NTFS package root, or . for the current directory.
        project: PathBuf,
    },
    /// Look up advisory declaration locations without opening any source file.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    NavHints {
        /// Absolute fixed local NTFS package root (or .) with matching manifest/lock bytes.
        project: PathBuf,
        /// Absolute path of one ordinary local index file. No pipe, device, or network path.
        #[arg(long)]
        index: PathBuf,
        /// Exact ASCII function name. Even no results do not prove absence.
        #[arg(long)]
        name: String,
    },
    /// Verify one explicit current declaration token, without resolving any usages.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    NavSite {
        /// Absolute fixed local NTFS package root, or . for the current directory.
        project: PathBuf,
        /// Explicit portable package-relative .wang path; no input packet is read.
        #[arg(long)]
        file: String,
        /// Exact inclusive UTF-8 byte start of the declaration name.
        #[arg(long)]
        start_byte: u32,
        /// Exact exclusive UTF-8 byte end of the declaration name.
        #[arg(long)]
        end_byte: u32,
        /// Exact ASCII function name.
        #[arg(long)]
        name: String,
    },
    /// Emit bounded checked source excerpts for a selected ordinary free function. Never writes or executes.
    Context {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset within the declaration or direct call token.
        #[arg(long)]
        at_byte: usize,
        /// Refuse if the checked graph no longer matches this snapshot.
        #[arg(long)]
        expect_snapshot: Option<String>,
        /// Maximum direct call excerpts (0..=64).
        #[arg(long, default_value_t = DEFAULT_CONTEXT_USAGES)]
        max_usages: usize,
        /// Shared UTF-8 source byte budget (128..=32768).
        #[arg(long, default_value_t = DEFAULT_CONTEXT_SOURCE_BYTES)]
        max_source_bytes: usize,
    },
    /// Collect bounded context for several distinct checked ordinary functions at one snapshot.
    ContextBatch {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Repeat FILE:UTF8_BYTE_OFFSET for each selected declaration or direct call (1..=16).
        #[arg(long = "site", required = true)]
        sites: Vec<String>,
        /// Refuse if any checked input differs from this snapshot.
        #[arg(long)]
        expect_snapshot: Option<String>,
        /// Maximum direct call excerpts per symbol (0..=64).
        #[arg(long, default_value_t = DEFAULT_CONTEXT_USAGES)]
        max_usages: usize,
        /// Shared decoded source byte budget (128 per symbol minimum; 32768 maximum).
        #[arg(long, default_value_t = DEFAULT_CONTEXT_SOURCE_BYTES)]
        max_source_bytes: usize,
    },
    /// Locate one checked free-function declaration and its direct calls before renaming.
    FindUsages {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset within the symbol token.
        #[arg(long)]
        at_byte: usize,
        /// Refuse if this prior checked graph's snapshot SHA-256 is stale.
        #[arg(long)]
        expect_snapshot: Option<String>,
    },
}

const BATCH_FORMAT: &str = "wang-refactor-context-batch/1";

fn context_batch(
    project: &Path, sites: &[String], expected: Option<&str>,
    max_usages: usize, max_source_bytes: usize,
) -> (serde_json::Value, i32) {
    let reject = |failure_index: Option<usize>, error: Refusal| (
        json!({ "format": BATCH_FORMAT, "ok": false, "report": null,
                "failure_index": failure_index, "diagnostics": [error] }), 1
    );
    let limit = Refusal { code: "E_REFACTOR_LIMIT", message: "batch requires 1..=16 sites and 128..=32768 total source bytes, at least 128 per site, up to 64 callers per site" };
    let input = Refusal { code: "E_REFACTOR_INPUT", message: "expected a distinct FILE:UTF8_BYTE_OFFSET selection" };
    if sites.is_empty() || sites.len() > 16 || max_source_bytes > 32768
        || max_source_bytes < 128 * sites.len() || max_usages > 64 {
        return reject(None, limit);
    }
    // Parse every selector before opening a project. A colon is not a valid
    // portable source path character in the checked refactor graph.
    let mut parsed = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, site) in sites.iter().enumerate() {
        let Some((file, offset)) = site.rsplit_once(':') else { return reject(Some(index), input); };
        if file.is_empty() || file.contains(':') || offset.is_empty()
            || !offset.bytes().all(|b| b.is_ascii_digit()) {
            return reject(Some(index), input);
        }
        let Ok(offset) = offset.parse::<usize>() else { return reject(Some(index), input); };
        if !seen.insert((file, offset)) { return reject(Some(index), input); }
        parsed.push((file, offset));
    }
    let reports = match symbol_context_batch(project, &parsed, expected, max_usages, max_source_bytes) {
        Ok(reports) => reports,
        Err(error) => return reject(error.failure_index, error.error),
    };
    let pin = &reports[0].snapshot_sha256;
    let source_bytes: usize = reports.iter().map(|report| report.source_bytes).sum();

    (json!({ "format": BATCH_FORMAT, "ok": true, "report": {
        "snapshot_sha256": pin, "source_bytes": source_bytes,
        "max_source_bytes": max_source_bytes, "symbols": reports
    }, "failure_index": null, "diagnostics": [] }), 0)
}

pub(crate) fn run(command: Command) -> i32 {
    let (value, exit) = match command {
        Command::ImportNames { project, file, old, replacement, expect_snapshot } => {
            match plan_import_alias(&project, &file, &old, &replacement, expect_snapshot.as_deref()) {
                Ok(plan) => (json!({ "format": ALIAS_FORMAT, "ok": true, "plan": plan, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": ALIAS_FORMAT, "ok": false, "plan": null, "diagnostics": [error] }), 1),
            }
        }
        Command::ImportBuiltin { project, file, old, replacement, expect_snapshot } => {
            match plan_builtin_alias(&project, &file, &old, &replacement, expect_snapshot.as_deref()) {
                Ok(plan) => (json!({ "format": BUILTIN_ALIAS_FORMAT, "ok": true, "plan": plan, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": BUILTIN_ALIAS_FORMAT, "ok": false, "plan": null, "diagnostics": [error] }), 1),
            }
        }
        Command::ApplyImportNames { project, file, old, replacement, expect_snapshot, expect_plan, builtin } => {
            match apply_import_alias(&project, &file, &old, &replacement, &expect_snapshot, &expect_plan, builtin) {
                Ok(receipt) => {
                    let ok = receipt.status == "applied";
                    (json!({ "format": APPLY_ALIAS_FORMAT, "ok": ok, "receipt": receipt, "diagnostics": [] }), if ok { 0 } else { 1 })
                }
                Err(error) => (json!({ "format": APPLY_ALIAS_FORMAT, "ok": false, "receipt": null, "diagnostics": [error] }), 1),
            }
        }
        Command::LookupType { project, name, module_file, from, expect_snapshot } => {
            let result = match from {
                Some(file) => lookup_qualified_module_type(&project, &file, &name, expect_snapshot.as_deref()),
                None => lookup_module_type(&project, module_file.as_deref(), &name, expect_snapshot.as_deref()),
            };
            match result {
                Ok(report) => {
                    let exit = match report.status { "unique" => 0, "unknown" => 2, _ => 3 };
                    (json!({ "format": TYPE_LOOKUP_FORMAT, "ok": exit != 2, "report": report, "diagnostics": [] }), exit)
                }
                Err(error) => (json!({ "format": TYPE_LOOKUP_FORMAT, "ok": false, "report": null, "diagnostics": [error] }), 1),
            }
        }

        Command::MigrateSyntax { file } => {
            let source = match std::fs::read_to_string(&file) {
                Ok(text) => wang_core::SourceFile::new(file, text),
                Err(error) => { eprintln!("E_MIGRATE_SOURCE: {error}"); return 1; }
            };
            match wang_core::lexer::canonicalize_legacy_declarations_and_annotations(source) {
                Ok(text) => return if io::stdout().lock().write_all(text.as_bytes()).is_ok() { 0 } else { 1 },
                Err(errors) => {
                    for error in errors { eprintln!("{}", error.message); }
                    return 1;
                }
            }
        }
        Command::RenamePatch { project, file, at_byte, replacement, expect_snapshot, expect_plan, multi_file } => {
            let checked = if let Some(pin) = expect_plan.as_deref() {
                rename_patch_with_plan(&project, &file, at_byte, &replacement, &expect_snapshot, pin, multi_file)
            } else if multi_file {
                rename_patch_multi(&project, &file, at_byte, &replacement, &expect_snapshot)
            } else {
                rename_patch(&project, &file, at_byte, &replacement, &expect_snapshot)
            };
            return match checked {
                Ok(patch) => {
                    let mut out = io::stdout().lock();
                    if out.write_all(&patch).and_then(|()| out.flush()).is_ok() { 0 } else {
                        eprintln!("E_REFACTOR_OUTPUT: could not write the patch");
                        1
                    }
                }
                Err(error) => {
                    eprintln!("{}: {}", error.code, error.message);
                    1
                }
            };
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::IndexExport { project } => {
            let stdout = io::stdout();
            if std::io::IsTerminal::is_terminal(&stdout) {
                eprintln!("E_REFACTOR_INDEX_OUTPUT: redirect binary stdout");
                return 1;
            }
            let packet = match export_navigation_index(&project) {
                Ok(packet) => packet,
                Err(error) => {
                    eprintln!("{}: {}", error.code, error.message);
                    return 1;
                }
            };
            let mut out = stdout.lock();
            if out.write_all(&packet).and_then(|()| out.flush()).is_err() {
                eprintln!("E_REFACTOR_INDEX_OUTPUT: could not write the complete index");
                return 1;
            }
            return 0;
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::NavHints { project, index, name } => {
            let hints = navigation_hints(&project, &index, &name);
            let status = if hints.is_some() { "hint" } else { "unknown" };
            (json!({
                "format": "wang-refactor-nav-hints/1",
                "status": status,
                "complete": false,
                "current": false,
                "hints": hints,
            }), 0)
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::NavSite { project, file, start_byte, end_byte, name } => {
            let site = navigation_site(&project, &file, start_byte, end_byte, &name);
            let status = if site.is_some() { "site_present" } else { "unknown" };
            (json!({
                "format": "wang-refactor-nav-site/1",
                "status": status,
                "complete": false,
                "current": false,
                "resolved": false,
                "site": site,
            }), 0)
        }
        Command::Rename { project, file, at_byte, replacement, expect_snapshot, expect_symbol } => {
            let checked = match (expect_snapshot.as_deref(), expect_symbol.as_deref()) {
                (Some(snapshot), Some(symbol)) =>
                    plan_rename_with_symbol(&project, &file, at_byte, &replacement, snapshot, symbol),
                (snapshot, None) => plan_rename(&project, &file, at_byte, &replacement, snapshot),
                (None, Some(_)) => return 2, // rejected by clap before dispatch
            };
            match checked {
                Ok(plan) => (json!({ "format": FORMAT, "ok": true, "plan": plan, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": FORMAT, "ok": false, "plan": null, "diagnostics": [error] }), 1),
            }
        }
        Command::Context { project, file, at_byte, expect_snapshot, max_usages, max_source_bytes } => {
            match symbol_context(&project, &file, at_byte, expect_snapshot.as_deref(), max_usages, max_source_bytes) {
                Ok(report) => (json!({ "format": CONTEXT_FORMAT, "ok": true, "report": report, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": CONTEXT_FORMAT, "ok": false, "report": null, "diagnostics": [error] }), 1),
            }
        }
        Command::ContextBatch { project, sites, expect_snapshot, max_usages, max_source_bytes } =>
            context_batch(&project, &sites, expect_snapshot.as_deref(), max_usages, max_source_bytes),
        Command::FindUsages { project, file, at_byte, expect_snapshot } => {
            match find_usages(&project, &file, at_byte, expect_snapshot.as_deref()) {
                Ok(report) => (json!({ "format": USAGES_FORMAT, "ok": true, "report": report, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": USAGES_FORMAT, "ok": false, "report": null, "diagnostics": [error] }), 1),
            }
        }
    };
    println!("{value}");
    exit
}
