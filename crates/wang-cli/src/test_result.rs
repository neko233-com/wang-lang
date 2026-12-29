//! Machine-readable execution result for `wang test --result-json`.
//!
//! Unlike the declaration-only `--list --json` manifest (`wang-tests/1`), this
//! path really loads each selected `*.test.wang` file and runs its `@Test`
//! functions on the reference VM or strict WBC image. The single result document is written to
//! stdout; runner progress and captured test output never leak onto stdout
//! outside the JSON fields. A non-zero exit code reports build errors or
//! failed cases. Discovery/check diagnostics are serialized through the
//! same stable-sorted shape as the other read-only agent queries.
//!
//! Boundary: this is the only agent query that executes user code, and only
//! test functions through the VM entry; it does not run lifecycle hooks,
//! plugins or a program entry point. Native (`--native`) unsupported
//! classification is not covered by this flag yet.

use serde::Serialize;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};
use crate::wbc_test::Prepared;


use wang_core::host::BufferHost;
use wang_core::manifest::Project;
use wang_core::testing::{self, SelectedTestFile};
use wang_core::value::Value as WangValue;
use wang_core::{Diagnostic, Vm};

const FORMAT: &str = "wang-tests-result/1";

#[derive(Serialize, Default, Clone, Copy)]
struct Totals {
    files: usize,
    passed: usize,
    failed: usize,
    skipped: usize,
    unsupported: usize,
    total: usize,
}

#[derive(Serialize, Default, Clone, Copy)]
struct CaseCounts {
    passed: usize,
    failed: usize,
    skipped: usize,
    unsupported: usize,
    total: usize,
}

#[derive(Serialize)]
struct CaseRow {
    name: String,
    module: usize,
    platform: Option<String>,
    status: &'static str,
    elapsed_ms: u128,
    skip_reason: Option<&'static str>,
    output: String,
    diagnostics: Vec<Value>,
}

#[derive(Serialize)]
struct ExcludedRow {
    function: String,
    module: usize,
    reason: &'static str,
}

#[derive(Serialize)]
struct FileRow {
    file: String,
    group: String,
    status: &'static str,
    counts: CaseCounts,
    cases: Vec<CaseRow>,
    excluded: Vec<ExcludedRow>,
    diagnostics: Vec<Value>,
}

fn plain(message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error_plain(message.into())]
}

pub fn run(
    root: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
    compact: bool,
) {
    let outcome = collect(root, filter, group, profile, None);
    let failed = match &outcome {
        Ok(doc) => doc["ok"] != json!(true),
        Err(_) => true,
    };
    let doc = outcome.unwrap_or_else(|diagnostics| failure_document(&diagnostics, false));
    print_document(doc, compact);
    if failed {
        std::process::exit(1);
    }
}

pub fn run_wbc(
    root: &Path, filter: Option<&str>, group: Option<&str>, profile: Option<&str>,
    strict: bool, jobs: usize, timeout: Duration, json_output: bool, verbose: bool, quiet: bool,
) {
    let outcome = collect(root, filter, group, profile, Some((strict, jobs, timeout)));
    let failed = outcome.as_ref().map_or(true, |doc| doc["ok"] != json!(true));
    let doc = outcome.unwrap_or_else(|diags| failure_document(&diags, true));
    if json_output {
        print_document(doc, false);
    } else {
        if let Some(files) = doc["files"].as_array() {
            for file in files {
                for case in file["cases"].as_array().into_iter().flatten() {
                    if quiet && case["status"] == "pass" && !verbose { continue; }
                    println!("{} {}::{}: {}", case["status"].as_str().unwrap_or("?"),
                        file["file"].as_str().unwrap_or("?"), case["name"].as_str().unwrap_or("?"),
                        if case["status"] == "pass" { "WBC" } else { case["status"].as_str().unwrap_or("?") });
                    if verbose || case["status"] == "fail" || case["status"] == "unsupported" {
                        if let Some(output) = case["output"].as_str() { if !output.is_empty() { print!("{output}"); } }
                        if let Some(diags) = case["diagnostics"].as_array() {
                            for diag in diags { eprintln!("{}", diag["message"].as_str().unwrap_or("?")); }
                        }
                    }
                }
                if let Some(diags) = file["diagnostics"].as_array() {
                    for diag in diags { eprintln!("{}", diag["message"].as_str().unwrap_or("?")); }
                }
            }
        }
        for diag in doc["diagnostics"].as_array().into_iter().flatten() {
            eprintln!("{}", diag["message"].as_str().unwrap_or("?"));
        }
        println!("WBC test result: {}", doc["counts"]);
    }
    if failed { std::process::exit(1); }
}

fn collect(
    root: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
    wbc: Option<(bool, usize, Duration)>,
) -> Result<Value, Vec<Diagnostic>> {
    let selected = testing::preflight_test_files(root, None)
        .map_err(|error| plain(error.into_message()))?;
    let selected = testing::filter_test_group(selected, group).map_err(plain)?;

    let mut files = Vec::with_capacity(selected.len());
    let mut totals = Totals { files: selected.len(), ..Totals::default() };
    let mut any_failed = false;

    let reports = if let Some((strict, jobs, timeout)) = wbc {
        let paths: Vec<_> = selected.iter().map(|entry| entry.path.clone()).collect();
        let entries: std::collections::BTreeMap<_, _> = selected.iter().map(|entry| (entry.path.clone(), entry)).collect();
        let jobs = jobs.clamp(1, 8);
        testing::parallel_files_with_state(&paths, jobs,
            || testing::test_syntax_worker_cache(paths.len(), jobs), |syntax, path| {
                run_file(entries[path], filter, profile, Some((strict, timeout)), syntax)
        }).map_err(plain)?.into_iter().map(|(_, row)| row).collect::<Vec<_>>()
    } else {
        // Preserve the established sequential JSON execution path.
        let mut syntax = testing::test_syntax_worker_cache(selected.len(), 1);
        selected.iter().map(|entry| run_file(entry, filter, profile, None, &mut syntax)).collect()
    };
    for (row, failed) in reports {
        any_failed |= failed;
        totals.passed += row.counts.passed;
        totals.failed += row.counts.failed;
        totals.skipped += row.counts.skipped;
        totals.unsupported += row.counts.unsupported;
        totals.total += row.counts.total;
        files.push(row);
    }

    let mut diagnostics = Vec::new();
    if wbc.is_some_and(|(strict, _, _)| strict) && totals.passed + totals.failed == 0 {
        any_failed = true;
        diagnostics = crate::inspect::query_diagnostics(&plain("strict WBC test run has no executed cases"));
    }
    Ok(json!({
        "format": FORMAT,
        "ok": !any_failed,
        "host": std::env::consts::OS,
        "scope": if wbc.is_some() { "executed-wbc-tests" } else { "executed-vm-tests" },
        "root": root.display().to_string(),
        "filter": filter,
        "group": group,
        "counts": totals,
        "files": files,
        "diagnostics": diagnostics,
    }))
}

fn run_file(
    entry: &SelectedTestFile,
    filter: Option<&str>,
    profile: Option<&str>,
    wbc: Option<(bool, Duration)>,
    syntax: &mut wang_core::loader::ParseCache,
) -> (FileRow, bool) {
    let project = match Project::discover(&entry.path) {
        Ok(project) => project,
        Err(message) => {
            let diagnostics = plain(message);
            let row = FileRow {
                file: entry.file.clone(),
                group: entry.group.clone(),
                status: "build-error",
                counts: CaseCounts::default(),
                cases: Vec::new(),
                excluded: Vec::new(),
                diagnostics: crate::inspect::query_diagnostics(&diagnostics),
            };
            return (row, true);
        }
    };
    if let Err(message) = project.validate_profile(profile) {
        let diagnostics = plain(message);
        let row = FileRow {
            file: entry.file.clone(),
            group: entry.group.clone(),
            status: "build-error",
            counts: CaseCounts::default(),
            cases: Vec::new(),
            excluded: Vec::new(),
            diagnostics: crate::inspect::query_diagnostics(&diagnostics),
        };
        return (row, true);
    }

    let mut build = match testing::build_test_project_cached(&project, profile, syntax) {
        Ok(build) => build,
        Err(diagnostics) => {
            let row = FileRow {
                file: entry.file.clone(),
                group: entry.group.clone(),
                status: "build-error",
                counts: CaseCounts::default(),
                cases: Vec::new(),
                excluded: Vec::new(),
                diagnostics: crate::inspect::query_diagnostics(&diagnostics),
            };
            return (row, true);
        }
    };

    let mut excluded = Vec::new();
    let cases = match testing::discover_cases(&build.program, filter, |name, module, reason| {
        excluded.push(ExcludedRow {
            function: name.to_owned(),
            module,
            reason,
        });
    }) {
        Ok(cases) => cases,
        Err(error) => {
            let diagnostics = plain(format!("{}: {error}", entry.file));
            let row = FileRow {
                file: entry.file.clone(),
                group: entry.group.clone(),
                status: "build-error",
                counts: CaseCounts::default(),
                cases: Vec::new(),
                excluded,
                diagnostics: crate::inspect::query_diagnostics(&diagnostics),
            };
            return (row, true);
        }
    };

    // Stable ordering: name first, module as the deterministic tie-break.
    let mut cases = cases;
    cases.sort_by(|a, b| (&a.name, a.module).cmp(&(&b.name, b.module)));

    let mut rows = Vec::with_capacity(cases.len());
    let mut counts = CaseCounts::default();
    let mut file_failed = false;

    let prepared = wbc.filter(|_| cases.iter().any(|case| case.skip_reason.is_none()))
        .map(|_| Prepared::build(&mut build, &cases));
    for case in cases {
        let row = if case.skip_reason.is_some() || prepared.is_none() {
            run_case(&build.program, build.allowed_modules.as_ref(), &case)
        } else {
            let started = Instant::now();
            let (status, output, diagnostic) = match prepared.as_ref().unwrap() {
                Ok(prepared) => prepared.run(&case, wbc.unwrap().1),
                Err(error) => (if error.unsupported { "unsupported" } else { "fail" },
                    String::new(), Some(error.message.clone())),
            };
            CaseRow {
                name: case.name.clone(), module: case.module, platform: case.platform.clone(),
                status, elapsed_ms: started.elapsed().as_millis(), skip_reason: None, output,
                diagnostics: diagnostic.map(|message| crate::inspect::query_diagnostics(&plain(message))).unwrap_or_default(),
            }
        };
        match row.status {
            "pass" => counts.passed += 1,
            "fail" => {
                counts.failed += 1;
                file_failed = true;
            }
            "skip" => counts.skipped += 1,
            "unsupported" => {
                counts.unsupported += 1;
                file_failed |= wbc.is_some_and(|(strict, _)| strict);
            }
            _ => unreachable!("unknown test case status"),
        }
        counts.total += 1;
        rows.push(row);
    }

    let status = if counts.failed > 0 { "fail" } else if counts.unsupported > 0 { "unsupported" } else if file_failed { "fail" } else { "pass" };
    (
        FileRow {
            file: entry.file.clone(),
            group: entry.group.clone(),
            status,
            counts,
            cases: rows,
            excluded,
            diagnostics: Vec::new(),
        },
        file_failed,
    )
}

fn run_case(
    program: &std::sync::Arc<wang_core::checker::CheckedProject>,
    allowed: Option<&std::collections::BTreeSet<String>>,
    case: &testing::TestCase,
) -> CaseRow {
    if let Some(reason) = case.skip_reason {
        return CaseRow {
            name: case.name.clone(),
            module: case.module,
            platform: case.platform.clone(),
            status: "skip",
            elapsed_ms: 0,
            skip_reason: Some(reason),
            output: String::new(),
            diagnostics: Vec::new(),
        };
    }

    let started = Instant::now();
    let mut vm = Vm::new(BufferHost::new());
    if let Some(allowed) = allowed {
        vm.set_allowed_modules(Some(allowed));
    }
    let (passed, diagnostics) = match vm.load(program.clone(), false) {
        Ok(()) => match vm.run_function(case.module, &case.name, Vec::<WangValue>::new()) {
            Ok(_) => (true, Vec::new()),
            Err(diags) => (false, crate::inspect::query_diagnostics(&diags)),
        },
        Err(diags) => (false, crate::inspect::query_diagnostics(&diags)),
    };
    let elapsed_ms = started.elapsed().as_millis();
    let host = vm.host();
    let output = format!("{}{}", host.out, host.err);

    CaseRow {
        name: case.name.clone(),
        module: case.module,
        platform: case.platform.clone(),
        status: if passed { "pass" } else { "fail" },
        elapsed_ms,
        skip_reason: None,
        output,
        diagnostics,
    }
}

fn failure_document(diagnostics: &[Diagnostic], wbc: bool) -> Value {
    json!({
        "format": FORMAT,
        "ok": false,
        "host": std::env::consts::OS,
        "scope": if wbc { "executed-wbc-tests" } else { "executed-vm-tests" },
        "root": Value::Null,
        "filter": Value::Null,
        "group": Value::Null,
        "counts": Totals::default(),
        "files": [],
        "diagnostics": crate::inspect::query_diagnostics(diagnostics),
    })
}

fn print_document(doc: Value, compact: bool) {
    if compact {
        println!("{doc}");
    } else {
        println!("{doc:#}");
    }
}
