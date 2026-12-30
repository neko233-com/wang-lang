use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::driver::{check_loaded, Build};
use crate::host::{BufferHost, Host};
use crate::manifest::Project;
use crate::source::render_diagnostics;
use crate::value::Value;
use crate::Vm;

// Preserve the isolated input/output and deterministic wall clock of a
// captured test. Native root tests must honor SleepMs just like workers.
// BufferHost itself remains nonblocking for embedders and browser VMs.
#[derive(Default)]
struct TestHost(BufferHost, Arc<crate::host::TestOutput>);

impl Host for TestHost {
    fn print(&mut self, text: &str) { self.1.write(false, text); }
    fn eprint(&mut self, text: &str) { self.1.write(true, text); }
    fn now_ms(&mut self) -> i64 { self.0.now_ms() }
    fn read_line(&mut self) -> Option<String> { self.0.read_line() }
    fn args(&self) -> Vec<String> { self.0.args() }
    fn env(&self, key: &str) -> Option<String> { self.0.env(key) }

    #[cfg(target_arch = "wasm32")]
    fn sleep_ms(&mut self, ms: u64) { self.0.sleep_ms(ms); }
}

mod member;
pub use member::{prepare_member_tests, ExcludedMemberCase, PreparedMemberTests};

// A VM has private globals but the OS working directory belongs to the
// process. A file resolving Sys.OsSetCwd (including via imports) must run
// exclusively against both execution and loading of other test files.
static CWD: std::sync::RwLock<()> = std::sync::RwLock::new(());

struct RestoreCwd(PathBuf);
impl Drop for RestoreCwd {
    fn drop(&mut self) {
        if let Err(e) = std::env::set_current_dir(&self.0) {
            if !std::thread::panicking() {
                panic!("cannot restore test working directory: {e}");
            }
        }
    }
}

/// The process CWD lock used by every ordinary VM test loader.
#[doc(hidden)]
pub fn lock_test_cwd_read() -> Result<std::sync::RwLockReadGuard<'static, ()>, String> {
    CWD.read().map_err(|_| "test directory lock poisoned".into())
}

#[doc(hidden)]
pub fn test_program_changes_cwd(program: &crate::checker::CheckedProject) -> bool {
    program.resolutions.iter()
        .any(|r| matches!(r, crate::checker::Res::Builtin { name } if name == "Sys.OsSetCwd"))
}

/// Shared text/JSON VM case execution: each case owns its VM, uses the same
/// native sleep policy, and restores process CWD before another loader runs.
#[doc(hidden)]
pub struct VmTestExecution {
    pub elapsed_ms: u128,
    pub output: String,
    pub diagnostics: Option<Vec<crate::Diagnostic>>,
}

#[doc(hidden)]
pub fn execute_vm_test_case(
    program: &Arc<crate::checker::CheckedProject>,
    allowed: Option<&BTreeSet<String>>,
    case: &TestCase,
    changes_cwd: bool,
) -> VmTestExecution {
    let _write = changes_cwd.then(|| CWD.write().unwrap());
    let _read = (!changes_cwd).then(|| CWD.read().unwrap());
    let _restore = changes_cwd.then(|| RestoreCwd(std::env::current_dir().unwrap()));
    let started = Instant::now();
    let output = Arc::new(crate::host::TestOutput::default());
    let mut vm = Vm::new(TestHost(BufferHost::default(), output.clone()));
    #[cfg(not(target_arch = "wasm32"))]
    vm.begin_test_task_scope(output.clone());
    let setup = vm.set_allowed_modules(allowed).map_err(|message| vec![crate::Diagnostic::error_code(None, crate::Span::default(), "E_MODULE_POLICY_NAME", message)]);
    let diagnostics = match setup.and_then(|()| vm.load(program.clone(), false)) {
        Ok(()) => vm.run_function(case.module, &case.name, Vec::<Value>::new()).err(),
        Err(diags) => Some(diags),
    };
    #[cfg(not(target_arch = "wasm32"))]
    let diagnostics = {
        let debt = vm.finish_test_task_scope();
        if debt == 0 { diagnostics }
        else {
            let mut errors = diagnostics.unwrap_or_default();
            errors.push(crate::Diagnostic::error_code(None, crate::Span::default(),
                "E_TEST_UNOBSERVED_TASK", format!("{debt} root task failure(s) were not observed with Join, await or IsFailed")));
            Some(errors)
        }
    };
    let (output, exceeded) = output.take();
    let diagnostics = if exceeded {
        let mut errors = diagnostics.unwrap_or_default();
        errors.push(crate::Diagnostic::error_code(None, crate::Span::default(),
            "E_TEST_OUTPUT_LIMIT", "VM test and owned worker capture exceeded 1 MiB per stream"));
        Some(errors)
    } else { diagnostics };
    let elapsed_ms = started.elapsed().as_millis();
    VmTestExecution { elapsed_ms, output, diagnostics }
}

/// One candidate included in VM test totals, whether runnable or skipped.
pub struct TestCase {
    pub name: String,
    pub module: usize,
    pub platform: Option<String>,
    pub skip_reason: Option<&'static str>,
}

struct TestResult {
    name: String,
    passed: bool,
    skipped: bool,
    elapsed_ms: u128,
    output: String,
    error: String,
}

/// Per-file aggregated counters returned to the directory-mode driver.
#[derive(Default, Clone, Copy)]
struct FileStats {
    passed: usize,
    skipped: usize,
    failed: usize,
    total: usize,
}

/// Directory names that test discovery never recurses into.
const SKIPPED_DIR_NAMES: &[&str] = &[
    ".wang-tmp",
    "target",
    "build",
    "dist",
    "node_modules",
    ".git",
    ".worktrees",
];

pub(crate) fn skipped_dir(name: &str) -> bool {
    SKIPPED_DIR_NAMES.contains(&name) || name.starts_with("build-")
}

/// Recursively collect `*.test.wang` files under `root`.
///
/// - `root` is a file: returns that file verbatim (single-file backward
///   compatibility, suffix not enforced).
/// - `root` is a directory: walks recursively, skipping `target`, `build`,
///   `build-*`, `dist`, `node_modules`, `.git`, `.worktrees`; results are
///   sorted by path string and deduplicated.
pub fn discover_test_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    discover_files(root, None)
}

fn discover_files(
    root: &Path,
    workspace_roots: Option<&BTreeSet<PathBuf>>,
) -> Result<Vec<PathBuf>, String> {
    if !root.exists() {
        return Err(format!("path not found: {}", root.display()));
    }
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut out = Vec::new();
    walk_dir(root, workspace_roots, &mut out)?;
    // Compare path components, not platform-specific slash bytes.
    out.sort();
    out.dedup();
    Ok(out)
}

/// Directory traversal must not cross links, including Windows junctions.
pub fn regular_entry(entry: &std::fs::DirEntry) -> Result<Option<std::fs::FileType>, String> {
    let kind = entry.file_type().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if entry
            .metadata()
            .map_err(|e| e.to_string())?
            .file_attributes()
            & 0x400
            != 0
        {
            return Ok(None);
        }
    }
    Ok((!kind.is_symlink()).then_some(kind))
}

fn walk_dir(
    dir: &Path,
    workspace_roots: Option<&BTreeSet<PathBuf>>,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read directory {}: {}", dir.display(), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("directory entry error: {e}"))?;
        let path = entry.path();
        let Some(kind) = regular_entry(&entry)? else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Workspace ownership comes only from the already discovered
            // member roots; never discover manifests during this walk.
            if skipped_dir(&name) || workspace_roots.is_some_and(|roots| roots.contains(&path)) {
                continue;
            }
            walk_dir(&path, workspace_roots, out)?;
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".test.wang") {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn relative_label(root: &Path, file: &Path) -> Result<String, String> {
    let relative = if file == root {
        Path::new(file.file_name().ok_or(INVALID_TEST_LABEL)?)
    } else {
        file.strip_prefix(root).map_err(|_| INVALID_TEST_LABEL)?
    };
    let file = portable_test_label(relative)?;
    if file.is_empty() { return Err(INVALID_TEST_LABEL.into()); }
    Ok(file)
}

#[derive(Clone, Copy, Default)]
pub struct TestOptions<'a> {
    pub group: Option<&'a str>,
    pub strict: bool,
    pub exact: bool,
    pub profile: Option<&'a str>,
    pub quiet: bool,
}

const INVALID_TEST_LABEL: &str = "test paths must use unambiguous UTF-8 relative labels";

/// Serialize separators only between actual normal components; never turn
/// ambiguous or non-Unicode names into apparent portable path identities.
pub fn portable_test_label(relative: &Path) -> Result<String, String> {
    let mut pieces = Vec::new();
    for part in relative.components() {
        let std::path::Component::Normal(name) = part else {
            return Err(INVALID_TEST_LABEL.into());
        };
        let name = name.to_str().ok_or(INVALID_TEST_LABEL)?;
        if name.contains([':', '\\']) || name.chars().any(char::is_control) {
            return Err(INVALID_TEST_LABEL.into());
        }
        pieces.push(name);
    }
    Ok(pieces.join("/"))
}

pub struct SelectedTestFile {
    pub path: PathBuf,
    pub file: String,
    pub group: String,
}

pub enum TestDiscoveryError {
    Walk(String),
    Label(String),
}

impl TestDiscoveryError {
    pub fn into_message(self) -> String {
        match self {
            Self::Walk(message) | Self::Label(message) => message,
        }
    }
}

/// Preflight all identities even if a later group filter could exclude one.
/// Filesystem walk errors retain separate workspace failure semantics.
pub fn preflight_test_files(
    root: &Path,
    workspace_roots: Option<&BTreeSet<PathBuf>>,
) -> Result<Vec<SelectedTestFile>, TestDiscoveryError> {
    let paths = discover_files(root, workspace_roots).map_err(TestDiscoveryError::Walk)?;
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let file = relative_label(root, &path).map_err(TestDiscoveryError::Label)?;
        let group = file.strip_suffix(".test.wang").unwrap_or(&file).to_owned();
        files.push(SelectedTestFile { path, file, group });
    }
    Ok(files)
}

pub fn filter_test_group(
    mut files: Vec<SelectedTestFile>,
    group: Option<&str>,
) -> Result<Vec<SelectedTestFile>, String> {
    if let Some(group) = group {
        // Both query separators remain accepted. They never rewrite a file name.
        let group = group.replace('\\', "/");
        let group = group.trim_end_matches('/');
        let prefix = format!("{group}/");
        files.retain(|entry| entry.group == group || entry.group.starts_with(&prefix));
        if files.is_empty() {
            return Err(format!("unknown test group: {group}"));
        }
    }
    Ok(files)
}

pub fn selected_files(root: &Path, group: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let files = preflight_test_files(root, None).map_err(TestDiscoveryError::into_message)?;
    Ok(filter_test_group(files, group)?.into_iter().map(|entry| entry.path).collect())
}

/// Select tests for an already discovered workspace member. The walk stops
/// only at other enrolled member roots; group names remain relative to root.
pub fn selected_member_files(
    root: &Path,
    group: Option<&str>,
    workspace_roots: &BTreeSet<PathBuf>,
) -> Result<Vec<PathBuf>, String> {
    let files = preflight_test_files(root, Some(workspace_roots))
        .map_err(TestDiscoveryError::into_message)?;
    Ok(filter_test_group(files, group)?.into_iter().map(|entry| entry.path).collect())
}

pub fn build_test(path: &Path, profile: Option<&str>) -> Result<Build, String> {
    let project = Project::discover(path)?;
    build_test_project(&project, profile).map_err(|diags| render_diagnostics(&diags))
}

/// Build the ordinary selected test file with its exact application owner.
/// This is the shared route for VM/native/WBC/list and JSON test commands,
/// not an authority to run arbitrary script or editor/session inputs.
#[doc(hidden)]
pub fn build_test_project(project: &Project, profile: Option<&str>) -> Result<Build, Vec<crate::Diagnostic>> {
    let loaded = crate::loader::load_test_file(project, profile)?;
    check_loaded(project, profile, loaded)
}

/// Local worker cache for exact test syntax only. Source retention budgets
/// are divided over actual worker count; no worker can retain another
/// worker's graph. High parallelism and one-wave batches keep zero retention.
#[doc(hidden)]
pub fn test_syntax_worker_cache(files: usize, jobs: usize) -> crate::loader::ParseCache {
    const ENTRIES: usize = 128;
    const SOURCE_BYTES: usize = 4 * 1024 * 1024;
    let workers = jobs.clamp(1, 256).min(files);
    if workers == 0 || workers >= files || workers > 16
        || std::env::var_os("WANG_TEST_SYNTAX_REUSE").as_deref() == Some(std::ffi::OsStr::new("0"))
    {
        return crate::loader::ParseCache::new(0, 0);
    }
    crate::loader::ParseCache::new(ENTRIES / workers, SOURCE_BYTES / workers)
}

#[doc(hidden)]
pub fn build_test_cached(path: &Path, profile: Option<&str>, cache: &mut crate::loader::ParseCache) -> Result<Build, String> {
    let project = Project::discover(path)?;
    build_test_project_cached(&project, profile, cache).map_err(|diags| render_diagnostics(&diags))
}

/// Re-read all current source and resolve the real test owner graph with
/// the ordinary TestFile loader. Only byte-identical parsed ASTs are reused;
/// every resulting module graph, types, effects and diagnostics are checked.
#[doc(hidden)]
pub fn build_test_project_cached(project: &Project, profile: Option<&str>, cache: &mut crate::loader::ParseCache) -> Result<Build, Vec<crate::Diagnostic>> {
    let stats = cache.stats();
    let started = Instant::now();
    let loaded = crate::loader::load_test_file_with_cache(project, profile, Some(cache));
    let loader_us = started.elapsed().as_micros();
    let check_started = Instant::now();
    let did_check = loaded.is_ok();
    let result = loaded.and_then(|loaded| check_loaded(project, profile, loaded));
    if std::env::var_os("WANG_AOT_TIMING").is_some() {
        let now = cache.stats();
        eprintln!("[timing] test-syntax hits={} misses={} loader-us={} check-us={} checked={}",
            now.hits.saturating_sub(stats.hits), now.misses.saturating_sub(stats.misses), loader_us,
            if did_check { check_started.elapsed().as_micros() } else { 0 }, u8::from(did_check));
    }
    result
}

/// Host selection is shared by VM execution and native test root discovery.
pub fn test_platform_matches(name: &str, annotations: &[crate::ast::Annotation]) -> Result<bool, String> {
    Ok(test_platform(name, annotations)?.is_none_or(|os| os == std::env::consts::OS))
}

fn test_platform<'a>(
    name: &str,
    annotations: &'a [crate::ast::Annotation],
) -> Result<Option<&'a str>, String> {
    use crate::ast::{test_annotation, AnnoArg, AnnoValue};
    let mut platforms = annotations.iter().filter(|a| a.name == test_annotation::PLATFORM);
    let Some(platform) = platforms.next() else { return Ok(None) };
    if platforms.next().is_some() {
        return Err(format!("test {name}: duplicate @Platform"));
    }
    match platform.args.as_slice() {
        [AnnoArg::Pos(AnnoValue::Str(os))] if matches!(os.as_str(), "windows" | "linux" | "macos") => {
            Ok(Some(os.as_str()))
        }
        _ => Err(format!("test {name}: @Platform expects one of: windows, linux, macos")),
    }
}

/// Discover from checked reflection, without instantiating a VM. Invalid
/// signatures are warnings, not skipped tests, in the historical VM report.
pub fn discover_cases(
    program: &crate::checker::CheckedProject,
    filter: Option<&str>,
    excluded: impl FnMut(&str, usize, &'static str),
) -> Result<Vec<TestCase>, String> {
    discover_cases_matching(program, filter, false, excluded)
}

#[doc(hidden)]
pub fn test_name_matches(name: &str, filter: Option<&str>, exact: bool) -> bool {
    filter.is_none_or(|part| if exact { name == part } else { name.contains(part) })
}

#[doc(hidden)]
pub fn discover_cases_matching(
    program: &crate::checker::CheckedProject,
    filter: Option<&str>,
    exact: bool,
    excluded: impl FnMut(&str, usize, &'static str),
) -> Result<Vec<TestCase>, String> {
    discover_cases_in(program, filter, exact, None, excluded)
}

fn discover_cases_in(
    program: &crate::checker::CheckedProject,
    filter: Option<&str>,
    exact: bool,
    owner: Option<usize>,
    mut excluded: impl FnMut(&str, usize, &'static str),
) -> Result<Vec<TestCase>, String> {
    if exact && filter.is_none() { return Err("exact test matching requires a name".into()); }
    let mut cases = Vec::new();
    let mut exact_matches = Vec::new();
    for meta in &program.reflection.functions {
        if !meta.annotations.iter().any(|a| a.name == crate::ast::test_annotation::TEST)
            || !test_name_matches(&meta.name, filter, exact)
        {
            continue;
        }
        let Some(f) = program.functions.get(&meta.key) else { continue };
        if owner.is_some_and(|entry| f.module != entry) { continue; }
        if exact { exact_matches.push(f.module); }
        let platform = test_platform(&meta.name, &meta.annotations)?;
        let skip_reason = if platform.is_some_and(|os| os != std::env::consts::OS) {
            Some("platform")
        } else {
            meta.annotations.iter().find_map(|a| match a.name.as_str() {
                crate::ast::test_annotation::SKIP => Some("skip"),
                crate::ast::test_annotation::IGNORE => Some("ignore"),
                _ => None,
            })
        };
        if skip_reason.is_none() {
            if !f.params.is_empty() {
                excluded(&meta.name, f.module, "test functions must take no parameters");
                continue;
            }
            if f.is_extern || f.body.is_none() {
                excluded(&meta.name, f.module, "test function has no body");
                continue;
            }
        }
        cases.push(TestCase {
            name: meta.name.clone(),
            module: f.module,
            platform: platform.map(str::to_owned),
            skip_reason,
        });
    }
    if exact_matches.len() > 1 {
        exact_matches.sort_unstable();
        return Err(format!("ambiguous exact test name {} in modules {:?}", filter.unwrap_or_default(), exact_matches));
    }
    Ok(cases)
}

/// Test workers run full VM programs, including self-hosted compiler passes.
/// Match a native main-thread-sized stack instead of the 2 MiB OS thread default.
pub const TEST_WORKER_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Bounded file-level work queue shared with native. Drain every worker even
/// after a panic. The caller prints reports in discovery order, not finish order.
pub fn parallel_files<T: Send>(
    files: &[PathBuf],
    jobs: usize,
    run: impl Fn(&Path) -> T + Sync,
) -> Result<Vec<(usize, T)>, String> {
    parallel_files_with_state(files, jobs, || (), |_, file| run(file))
}

/// Create bounded state inside each worker, never behind a loader-wide
/// mutex. The same worker retains its state between selected files.
#[doc(hidden)]
pub fn parallel_files_with_state<T: Send, S>(
    files: &[PathBuf],
    jobs: usize,
    make_state: impl Fn() -> S + Sync,
    run: impl Fn(&mut S, &Path) -> T + Sync,
) -> Result<Vec<(usize, T)>, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let mut reports = std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..jobs.clamp(1, 256).min(files.len()) {
            workers.push(
                std::thread::Builder::new()
                    .stack_size(TEST_WORKER_STACK_BYTES)
                    .spawn_scoped(scope, || {
                        let mut batch = Vec::new();
                        let mut state = make_state();
                        loop {
                            let index = next.fetch_add(1, Ordering::Relaxed);
                            let Some(file) = files.get(index) else { break };
                            batch.push((index, run(&mut state, file)));
                        }
                        batch
                    })
                    .map_err(|e| format!("cannot spawn test worker: {e}"))?,
            );
        }
        let mut reports = Vec::with_capacity(files.len());
        for worker in workers {
            if let Ok(batch) = worker.join() {
                reports.extend(batch);
            }
        }
        if reports.len() != files.len() {
            return Err("test worker panicked; incomplete results".to_owned());
        }
        Ok(reports)
    })?;
    reports.sort_unstable_by_key(|(index, _)| *index);
    Ok(reports)
}

pub fn run_tests(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
) -> Result<(), String> {
    run_selected(path, filter, jobs, verbose, TestOptions::default())
}

pub fn run_selected(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
    options: TestOptions<'_>,
) -> Result<(), String> {
    let files = selected_files(path, options.group)?;
    run_selected_files(path, &files, filter, jobs, verbose, options)
}

/// Run the exact files already selected by the common discovery rules.
pub fn run_selected_files(
    path: &Path,
    files: &[PathBuf],
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
    options: TestOptions<'_>,
) -> Result<(), String> {
    // Single-file mode: keep the historical output shape exactly.
    if path.is_file() {
        let [file] = files else { return Err("expected one selected test file".into()); };
        relative_label(path, file)?;
        let (stats, output) = run_one_file(file, filter, jobs, verbose, None, options, None)?;
        print!("{output}");
        if options.strict && stats.passed + stats.failed == 0 {
            return Err("no runnable tests selected".into());
        }
        if stats.total > 0 {
            print_summary(stats);
        }
        return if stats.failed == 0 {
            Ok(())
        } else {
            Err(format!("{} test(s) failed", stats.failed))
        };
    }

    if files.is_empty() {
        if options.strict {
            return Err("no runnable tests selected".into());
        }
        println!("no *.test.wang files found");
        return Ok(());
    }

    let mut total = FileStats::default();
    let mut any_failed = false;

    // One level of parallelism: avoid jobs * jobs simultaneous workers.
    let file_jobs = if files.len() == 1 { jobs } else { 1 };
    let labels: std::collections::BTreeMap<_, _> = files.iter()
        .map(|file| Ok((file.as_path(), relative_label(path, file)?)))
        .collect::<Result<_, String>>()?;
    let reports = parallel_files_with_state(files, jobs, || test_syntax_worker_cache(files.len(), jobs), |syntax, file| {
        let label = labels.get(file).expect("labels built for every selected file");
        run_one_file(file, filter, file_jobs, verbose, Some(label), options, Some(syntax))
    })?;
    for (index, result) in reports {
        let label = &labels[files[index].as_path()];
        if !options.quiet {
            println!("== {} ==", label);
        }
        match result {
            Ok((stats, output)) => {
                print!("{output}");
                total.passed += stats.passed;
                total.skipped += stats.skipped;
                total.failed += stats.failed;
                total.total += stats.total;
                if stats.failed > 0 {
                    any_failed = true;
                }
            }
            Err(err) => {
                any_failed = true;
                total.failed += 1;
                total.total += 1;
                eprintln!("{err}");
                println!("test {} ... FAILED (build)", label);
            }
        }
    }

    print_summary(total);
    if options.strict && total.passed + total.failed == 0 {
        return Err("no runnable tests selected".into());
    }
    if any_failed {
        Err(format!("{} test(s) failed", total.failed))
    } else {
        Ok(())
    }
}

fn print_summary(stats: FileStats) {
    println!(
        "\nresult: {} passed, {} skipped, {} failed, {} total",
        stats.passed, stats.skipped, stats.failed, stats.total
    );
}

#[allow(clippy::too_many_arguments)]
fn run_one_file(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
    prefix: Option<&str>,
    options: TestOptions<'_>,
    syntax: Option<&mut crate::loader::ParseCache>,
) -> Result<(FileStats, String), String> {
    let program = {
        let _read = lock_test_cwd_read()?;
        match syntax {
            Some(cache) => build_test_cached(path, options.profile, cache)?,
            None => build_test(path, options.profile)?,
        }.program
    };
    let mut invalid = Vec::new();
    let cases = discover_cases_matching(&program, filter, options.exact, |name, module, reason| {
        if options.strict {
            invalid.push(format!("{name} (module {module}): {reason}"));
        } else {
            eprintln!("[wang] skipping `{name}`: {reason}");
        }
    })?;
    if !invalid.is_empty() { return Err(format!("invalid selected @Test signature: {}", invalid.join("; "))); }
    run_checked_file(path, program, cases, jobs, verbose, prefix, options, None)
}

#[allow(clippy::too_many_arguments)]
fn run_checked_file(
    path: &Path,
    program: Arc<crate::checker::CheckedProject>,
    cases: Vec<TestCase>,
    jobs: usize,
    verbose: bool,
    prefix: Option<&str>,
    options: TestOptions<'_>,
    allowed: Option<&BTreeSet<String>>,
) -> Result<(FileStats, String), String> {
    use std::fmt::Write;
    let mut report = String::new();
    let changes_cwd = test_program_changes_cwd(&program);

    let label = |name: &str| match prefix {
        Some(prefix) => format!("{prefix}::{name}"),
        None => name.to_string(),
    };

    if cases.is_empty() {
        if !options.quiet {
            report = match prefix {
                Some(label) => format!("no tests in {label}\n"),
                None => "no `@Test` functions found\n".into(),
            };
        }
        return Ok((FileStats::default(), report));
    }

    let skipped = cases.iter().filter(|case| case.skip_reason.is_some()).count();
    let total = cases.len();
    let jobs = jobs.clamp(1, 256).min(total.saturating_sub(skipped).max(1));
    if !options.quiet {
        writeln!(report, "running {total} test(s) with {jobs} thread(s)").unwrap();
    }

    let queue = Arc::new(Mutex::new(cases));
    let results = Arc::new(Mutex::new(Vec::<TestResult>::new()));
    let mut handles = Vec::new();
    for _ in 0..jobs {
        let queue = queue.clone();
        let results = results.clone();
        let program = program.clone();
        let allowed = allowed.cloned();
        let work = move || loop {
            let case = {
                let mut queue = queue.lock().unwrap();
                queue.pop()
            };
            let Some(case) = case else {
                break;
            };
            if case.skip_reason.is_some() {
                results.lock().unwrap().push(TestResult {
                    name: case.name,
                    passed: true,
                    skipped: true,
                    elapsed_ms: 0,
                    output: String::new(),
                    error: String::new(),
                });
                continue;
            }
            let execution = execute_vm_test_case(&program, allowed.as_ref(), &case, changes_cwd);
            results.lock().unwrap().push(TestResult {
                name: case.name,
                passed: execution.diagnostics.is_none(),
                skipped: false,
                elapsed_ms: execution.elapsed_ms,
                output: execution.output,
                error: execution.diagnostics.map(|diags| render_diagnostics(&diags)).unwrap_or_default(),
            });
        };
        if jobs == 1 {
            work();
        } else {
            handles.push(
                std::thread::Builder::new()
                    .stack_size(TEST_WORKER_STACK_BYTES)
                    .spawn(work)
                    .map_err(|e| format!("cannot spawn test worker: {e}"))?,
            );
        }
    }
    let mut panicked = false;
    for handle in handles {
        panicked |= handle.join().is_err();
    }
    if panicked {
        return Err(format!("test worker panicked in {}", path.display()));
    }

    let mut results = results.lock().unwrap().drain(..).collect::<Vec<_>>();
    if results.len() != total {
        return Err("incomplete test results".into());
    }
    results.sort_by(|a, b| a.name.cmp(&b.name));

    let mut failed = 0;
    for result in &results {
        if options.quiet && result.passed {
            continue;
        }
        let display = label(&result.name);
        if result.skipped {
            writeln!(report, "test {display} ... skipped").unwrap();
        } else if result.passed {
            writeln!(report, "test {display} ... ok ({} ms)", result.elapsed_ms).unwrap();
        } else {
            failed += 1;
            writeln!(
                report,
                "test {display} ... FAILED ({} ms)",
                result.elapsed_ms
            )
            .unwrap();
            if !result.error.is_empty() {
                eprintln!("{}", result.error);
            }
        }
        if (verbose || !result.passed) && !result.output.is_empty() {
            report.push_str(&result.output);
            if !result.output.ends_with('\n') {
                report.push('\n');
            }
        }
    }

    let stats = FileStats {
        passed: total - failed - skipped,
        skipped,
        failed,
        total,
    };
    Ok((stats, report))
}


#[cfg(test)]
mod bounded_test_output {
    use crate::host::bounded_append;
    #[test]
    fn shared_capture_preserves_per_stream_limit_and_overflow() {
        use crate::host::TestOutput;
        let capture = std::sync::Arc::new(TestOutput::default());
        let worker = capture.clone();
        std::thread::spawn(move || {
            worker.write(false, &"x".repeat(1024 * 1024));
            worker.write(false, "extra");
            worker.write(true, "stderr");
        }).join().unwrap();
        capture.write(true, "-root");
        let (output, overflow) = capture.take();
        assert!(overflow);
        assert_eq!(output.len(), 1024 * 1024 + 11);
        assert!(output.ends_with("stderr-root"));
        assert!(!output.contains("extra"));
    }

    #[test]
    fn capture_keeps_utf8_and_marks_overflow() {
        let mut text = String::new();
        assert!(!bounded_append(&mut text,"ab",5));
        assert!(bounded_append(&mut text,"猫狗",5));
        assert_eq!(text,"ab猫");
        assert!(bounded_append(&mut text,"z",5));
        assert_eq!(text.len(),5);
    }
}
