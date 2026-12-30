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
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use crate::wbc_test::Prepared;


use wang_core::manifest::Project;
use wang_core::testing::{self, SelectedTestFile};
use wang_core::Diagnostic;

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
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
    strict: bool,
    jobs: usize,
    compact: bool,
) {
    let outcome = collect(root, filter, exact, group, profile, strict, jobs, None);
    let failed = match &outcome {
        Ok(doc) => doc["ok"] != json!(true),
        Err(_) => true,
    };
    let doc = outcome.unwrap_or_else(|diagnostics| failure_document(&diagnostics, false, exact));
    print_document(doc, compact);
    if failed {
        std::process::exit(1);
    }
}

pub fn run_wbc(
    root: &Path, filter: Option<&str>, exact: bool, group: Option<&str>, profile: Option<&str>,
    strict: bool, jobs: usize, timeout: Duration, json_output: bool, verbose: bool, quiet: bool,
) {
    let outcome = collect(root, filter, exact, group, profile, strict, jobs, Some((strict, timeout)));
    let failed = outcome.as_ref().map_or(true, |doc| doc["ok"] != json!(true));
    let doc = outcome.unwrap_or_else(|diags| failure_document(&diags, true, exact));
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

const STREAM_FORMAT: &str = "wang-tests-jsonl/1";

fn write_stream_line(writer: &mut impl Write, row: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *writer, row).map_err(io::Error::other)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[derive(Serialize)]
struct StreamFile<'a> {
    kind: &'static str,
    file_id: &'a str,
    report: &'a FileRow,
}

pub fn run_stream(root: &Path, filter: Option<&str>, exact: bool, group: Option<&str>,
                  profile: Option<&str>, strict: bool, jobs: usize, wbc: Option<Duration>) {
    let mut stdout = io::stdout().lock();
    match stream(&mut stdout, root, filter, exact, group, profile, strict, jobs, wbc) {
        Ok(true) => {},
        Ok(false) => std::process::exit(1),
        Err(error) => {
            eprintln!("test JSONL stream incomplete: {error}");
            std::process::exit(1);
        }
    }
}

fn stream(writer: &mut impl Write, root: &Path, filter: Option<&str>, exact: bool,
          group: Option<&str>, profile: Option<&str>, strict: bool, jobs: usize,
          wbc: Option<Duration>) -> io::Result<bool> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let selected = testing::preflight_test_files(root, None)
        .map_err(|error| plain(error.into_message()))
        .and_then(|files| testing::filter_test_group(files, group).map_err(plain));
    let jobs = jobs.clamp(1, 8);
    let selected_count = selected.as_ref().ok().map(|files| files.len());
    write_stream_line(writer, &json!({
        "format": STREAM_FORMAT, "kind": "header", "scope": if wbc.is_some() { "executed-wbc-tests" } else { "executed-vm-tests" },
        "order": "file-completion", "selected_files": selected_count,
        "jobs": jobs, "file_identity": "portable-root-relative-test-file", "filter": filter,
        "exact": exact, "group": group, "profile": profile,
    }))?;
    let selected = match selected {
        Ok(files) => files,
        Err(diagnostics) => {
            write_stream_line(writer, &json!({"kind":"summary", "ok":false, "complete":false,
                "counts":Totals::default(), "diagnostics":crate::inspect::query_diagnostics(&diagnostics)}))?;
            return Ok(false);
        }
    };
    let mut counts = Totals::default();
    let mut failed = false;
    let mut diagnostics = Vec::new();
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let expected = selected.len();
    let wbc = wbc.map(|timeout| (strict, timeout));

    // At most jobs buffered file results plus one in-flight result per
    // worker. A slow writer blocks producers; it does not retain the suite.
    let (tx, rx) = std::sync::mpsc::sync_channel::<(FileRow, bool)>(jobs);
    let mut write_error = None;
    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..jobs.min(expected) {
            let sender = tx.clone();
            let selected = &selected;
            let next = &next;
            let stop = &stop;
            match std::thread::Builder::new().stack_size(testing::TEST_WORKER_STACK_BYTES).spawn_scoped(scope, move || {
                let mut syntax = testing::test_syntax_worker_cache(expected, jobs);
                while !stop.load(Ordering::Acquire) {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(entry) = selected.get(index) else { break };
                    let row = run_file(entry, filter, exact, strict, profile, wbc, &mut syntax);
                    if sender.send(row).is_err() { break; }
                }
            }) {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    stop.store(true, Ordering::Release);
                    diagnostics.push(Diagnostic::error_plain(format!("cannot spawn streaming test worker: {error}")));
                    break;
                }
            }
        }
        drop(tx);
        while let Ok((row, row_failed)) = rx.recv() {
            if write_error.is_some() { continue; }
            if let Err(error) = write_stream_line(writer, &StreamFile { kind: "file", file_id: &row.file, report: &row }) {
                write_error = Some(error);
                stop.store(true, Ordering::Release);
                continue;
            }
            failed |= row_failed;
            counts.files += 1;
            counts.passed += row.counts.passed;
            counts.failed += row.counts.failed;
            counts.skipped += row.counts.skipped;
            counts.unsupported += row.counts.unsupported;
            counts.total += row.counts.total;
        }
        for worker in workers {
            if worker.join().is_err() { diagnostics.push(Diagnostic::error_plain("streaming test worker panicked")); }
        }
    });
    if let Some(error) = write_error { return Err(error); }
    let complete = counts.files == expected && diagnostics.is_empty();
    if strict && counts.passed + counts.failed == 0 {
        failed = true;
        diagnostics.push(Diagnostic::error_plain("strict test run has no executed cases"));
    }
    let ok = complete && !failed;
    write_stream_line(writer, &json!({"kind":"summary", "ok":ok, "complete":complete,
        "counts":counts, "diagnostics":crate::inspect::query_diagnostics(&diagnostics)}))?;
    Ok(ok)
}

fn collect(
    root: &Path,
    filter: Option<&str>,
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
    strict: bool,
    jobs: usize,
    wbc: Option<(bool, Duration)>,
) -> Result<Value, Vec<Diagnostic>> {
    let selected = testing::preflight_test_files(root, None)
        .map_err(|error| plain(error.into_message()))?;
    let selected = testing::filter_test_group(selected, group).map_err(plain)?;

    let mut files = Vec::with_capacity(selected.len());
    let mut totals = Totals { files: selected.len(), ..Totals::default() };
    let mut any_failed = false;

    // File-level parallelism, with bounded worker-local parse caches. Each
    // worker returns its report to the caller, which preserves file order.
    let jobs = jobs.clamp(1, 8);
    let reports = if jobs == 1 || selected.len() <= 1 {
        let mut syntax = testing::test_syntax_worker_cache(selected.len(), 1);
        selected.iter().map(|entry| run_file(entry, filter, exact, strict, profile, wbc, &mut syntax)).collect()
    } else {
        let paths: Vec<_> = selected.iter().map(|entry| entry.path.clone()).collect();
        let entries: std::collections::BTreeMap<_, _> = selected.iter().map(|entry| (entry.path.clone(), entry)).collect();
        testing::parallel_files_with_state(&paths, jobs,
            || testing::test_syntax_worker_cache(paths.len(), jobs), |syntax, path| {
                run_file(entries[path], filter, exact, strict, profile, wbc, syntax)
        }).map_err(plain)?.into_iter().map(|(_, row)| row).collect::<Vec<_>>()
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
    if strict && totals.passed + totals.failed == 0 {
        any_failed = true;
        diagnostics = crate::inspect::query_diagnostics(&plain(if wbc.is_some() {
            "strict WBC test run has no executed cases"
        } else { "strict VM test run has no executed cases" }));
    }
    Ok(json!({
        "format": FORMAT,
        "ok": !any_failed,
        "host": std::env::consts::OS,
        "scope": if wbc.is_some() { "executed-wbc-tests" } else { "executed-vm-tests" },
        "root": root.display().to_string(),
        "filter": filter,
        "exact": exact,
        "group": group,
        "counts": totals,
        "files": files,
        "diagnostics": diagnostics,
    }))
}

fn run_file(
    entry: &SelectedTestFile,
    filter: Option<&str>,
    exact: bool,
    strict: bool,
    profile: Option<&str>,
    wbc: Option<(bool, Duration)>,
    syntax: &mut wang_core::loader::ParseCache,
) -> (FileRow, bool) {
    // Relative project paths must be resolved while no test can change
    // the process CWD. Release the read lock before executing a test.
    let cwd_guard = match testing::lock_test_cwd_read() {
        Ok(guard) => guard,
        Err(message) => {
            return (FileRow {
                file: entry.file.clone(), group: entry.group.clone(),
                status: "build-error", counts: CaseCounts::default(),
                cases: Vec::new(), excluded: Vec::new(),
                diagnostics: crate::inspect::query_diagnostics(&plain(message)),
            }, true);
        }
    };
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

    drop(cwd_guard);
    let changes_cwd = testing::test_program_changes_cwd(&build.program);
    let mut excluded = Vec::new();
    let cases = match testing::discover_cases_matching(&build.program, filter, exact, |name, module, reason| {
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

    if strict && !excluded.is_empty() {
        let diagnostics: Vec<_> = excluded.iter().map(|row| Diagnostic::error_plain(format!(
            "invalid selected @Test signature: {} (module {}): {}", row.function, row.module, row.reason
        ))).collect();
        return (FileRow {
            file: entry.file.clone(), group: entry.group.clone(), status: "build-error",
            counts: CaseCounts::default(), cases: Vec::new(), excluded,
            diagnostics: crate::inspect::query_diagnostics(&diagnostics),
        }, true);
    }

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
            run_case(&build.program, build.allowed_modules.as_ref(), &case, changes_cwd)
        } else {
            let started = Instant::now();
            let (status, output, diagnostic,case_elapsed) = match prepared.as_ref().unwrap() {
                Ok(prepared) => prepared.run(&case, wbc.unwrap().1),
                Err(error) => {
                    let mut diagnostic = Diagnostic::error_plain(error.message.clone());
                    diagnostic.code = Some(if error.unsupported { "E_WBC_INCOMPLETE" } else { "E_WBC_TEST_PREPARE" }.into());
                    (if error.unsupported { "unsupported" } else { "fail" }, String::new(), Some(diagnostic),None)
                },
            };
            CaseRow {
                name: case.name.clone(), module: case.module, platform: case.platform.clone(),
                status, elapsed_ms: case_elapsed.unwrap_or_else(||started.elapsed().as_millis()), skip_reason: None, output,
                diagnostics: diagnostic.map(|diagnostic| crate::inspect::query_diagnostics(&[diagnostic])).unwrap_or_default(),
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
    changes_cwd: bool,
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

    let execution = testing::execute_vm_test_case(program, allowed, case, changes_cwd);
    CaseRow {
        name: case.name.clone(),
        module: case.module,
        platform: case.platform.clone(),
        status: if execution.diagnostics.is_none() { "pass" } else { "fail" },
        elapsed_ms: execution.elapsed_ms,
        skip_reason: None,
        output: execution.output,
        diagnostics: execution.diagnostics.map(|diags| crate::inspect::query_diagnostics(&diags)).unwrap_or_default(),
    }
}

fn failure_document(diagnostics: &[Diagnostic], wbc: bool, exact: bool) -> Value {
    json!({
        "format": FORMAT,
        "ok": false,
        "host": std::env::consts::OS,
        "scope": if wbc { "executed-wbc-tests" } else { "executed-vm-tests" },
        "root": Value::Null,
        "filter": Value::Null,
        "exact": exact,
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

#[cfg(test)]
mod streaming_tests {
    use super::*;
    struct SlowWriter {
        data: Vec<u8>,
        frames: usize,
        fail_after: Option<usize>,
    }
    impl Write for SlowWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.fail_after.is_some_and(|limit| self.frames >= limit) {
                return Err(io::Error::other("synthetic closed writer"));
            }
            self.data.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.frames += 1;
            std::thread::sleep(Duration::from_millis(1));
            Ok(())
        }
    }
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
    }
    #[test]
    fn streaming_slow_writer_and_incomplete_prefix() {
        let scratch = Scratch(std::env::temp_dir().join(format!("wang-jsonl-slow-{}", std::process::id())));
        std::fs::create_dir(&scratch.0).unwrap();
        for i in 0..16 { std::fs::write(scratch.0.join(format!("Case{i}.test.wang")), "@Test fn Good() { Assert(true); }").unwrap(); }
        let mut slow = SlowWriter { data: vec![], frames: 0, fail_after: None };
        assert!(stream(&mut slow, &scratch.0, None, false, None, None, true, 2, None).unwrap());
        assert_eq!(slow.frames, 18);
        let rows: Vec<Value> = String::from_utf8_lossy(&slow.data).lines().map(|row| serde_json::from_str(row).unwrap()).collect();
        assert_eq!(rows.last().unwrap()["counts"]["passed"], 16);
        let mut closed = SlowWriter { data: vec![], frames: 0, fail_after: Some(1) };
        assert!(stream(&mut closed, &scratch.0, None, false, None, None, true, 2, None).is_err());
        assert_eq!(String::from_utf8_lossy(&closed.data).lines().count(), 1);
    }
}
