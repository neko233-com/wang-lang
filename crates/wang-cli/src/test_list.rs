//! Read-only test discovery for IDEs and Wang tools. No lifecycle, VM, or AOT.
use super::{validate_profile, Project};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use wang_core::driver::{Build, SourceWatchSession};
use wang_core::{testing::{self, SelectedTestFile}, Diagnostic};

#[derive(Serialize)]
struct Test {
    file: String,
    group: String,
    function: String,
    module: usize,
    platform: Option<String>,
    skip_reason: Option<&'static str>,
}

#[derive(Serialize)]
struct Excluded {
    file: String,
    function: String,
    module: usize,
    reason: &'static str,
}

#[derive(Serialize)]
struct Manifest {
    format: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace_member: Option<String>,
    ok: bool,
    host: &'static str,
    files: usize,
    total: usize,
    skipped: usize,
    runnable: usize,
    tests: Vec<Test>,
    excluded: Vec<Excluded>,
    diagnostics: Vec<Value>,
}

fn failure(message: String) -> Vec<Diagnostic> {
    vec![Diagnostic::error_plain(message)]
}

fn collect(
    root: &Path,
    filter: Option<&str>,
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    let selected = catalog_paths(root, group, None)?;
    collect_checked(selected, filter, exact, profile, testing::build_test_project)
}

fn catalog_paths(
    root: &Path,
    group: Option<&str>,
    workspace_roots: Option<&BTreeSet<PathBuf>>,
) -> Result<Vec<SelectedTestFile>, Vec<Diagnostic>> {
    let files = testing::preflight_test_files(root, workspace_roots)
        .map_err(|error| failure(error.into_message()))?;
    testing::filter_test_group(files, group).map_err(failure)
}

fn collect_checked(
    selected: Vec<SelectedTestFile>,
    filter: Option<&str>,
    exact: bool,
    profile: Option<&str>,
    load: impl FnMut(&Project, Option<&str>) -> Result<Build, Vec<Diagnostic>>,
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    collect_checked_observed(selected, filter, exact, profile, load, |_, _, _, _, _| {})
}

fn collect_checked_observed(
    selected: Vec<SelectedTestFile>, filter: Option<&str>, exact: bool, profile: Option<&str>,
    mut load: impl FnMut(&Project, Option<&str>) -> Result<Build, Vec<Diagnostic>>,
    mut observe: impl FnMut(&str, &Build, usize, usize, usize),
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    let mut tests = Vec::new();
    let mut excluded = Vec::new();
    let count = selected.len();
    for SelectedTestFile { path, file, group } in selected {
        let project = Project::discover(&path).map_err(failure)?;
        validate_profile(&project, profile).map_err(failure)?;
        let build = load(&project, profile)?;
        let first = excluded.len();
        let mut cases = testing::discover_cases_matching(&build.program, filter, exact, |name, module, reason| {
            excluded.push(Excluded {
                file: file.clone(),
                function: name.to_owned(),
                module,
                reason,
            });
        })
        .map_err(|e| failure(format!("{file}: {e}")))?;
        observe(&file, &build, cases.len(), cases.iter().filter(|c| c.skip_reason.is_some()).count(), excluded.len() - first);
        cases.sort_by(|a, b| (&a.name, a.module).cmp(&(&b.name, b.module)));
        excluded[first..].sort_by(|a, b| (&a.function, a.module).cmp(&(&b.function, b.module)));
        tests.extend(cases.into_iter().map(|case| Test {
            file: file.clone(),
            group: group.clone(),
            function: case.name,
            module: case.module,
            platform: case.platform,
            skip_reason: case.skip_reason,
        }));
    }
    Ok((count, tests, excluded))
}

/// Deliberately fail safe for unknown authority. Only known pure operations
/// and harmless console output can narrow the current source dependency graph.
fn dynamic_authority(build: &Build) -> bool {
    use wang_core::checker::Res;
    build.program.functions.values().any(|f| f.is_extern)
        || !build.program.static_paths.is_empty()
        || build.program.resolutions.iter().any(|r| match r {
            Res::Fn { is_extern: true, .. } => true,
            Res::Builtin { name } => {
                !matches!(name.as_str(), "Assert" | "AssertEq" | "AssertNe" | "Panic" |
                    "Io.Print" | "Io.Println" | "Io.Eprintln")
                    && !matches!(name.split('.').next(), Some("Math" | "String" | "List" | "Map" |
                        "Set" | "Bytes" | "Decimal" | "Option" | "Result" | "Json"))
            }
            _ => false,
        })
}

#[derive(Serialize)]
struct AffectedFile {
    file: String,
    selected: bool,
    reasons: Vec<String>,
    total: usize,
    skipped: usize,
    runnable: usize,
    excluded: usize,
}

#[derive(Serialize)]
struct AffectedChange {
    path: String,
    reason: &'static str,
}

/// Current checked graph only. A missing, outside, non-source or untracked
/// change cannot establish impact absence; it selects the full scoped catalog.
fn affected_plan(
    root: &Path, filter: Option<&str>, exact: bool, group: Option<&str>,
    profile: Option<&str>, changed: &[PathBuf],
) -> Result<Value, Vec<Diagnostic>> {
    let selected = catalog_paths(root, group, None)?;
    let scope = if root.is_file() { root.parent().unwrap_or(Path::new(".")) } else { root };
    let scope = std::fs::canonicalize(if scope.as_os_str().is_empty() { Path::new(".") } else { scope })
        .map_err(|e| failure(format!("cannot resolve test scope: {e}")))?;
    // Normalize supplied changes once; retain only their identities, not
    // every source dependency from every checked test graph.
    let mut global_fallback = false;
    let mut changes = Vec::new();
    let mut source_changes = std::collections::BTreeMap::<PathBuf, (String, usize)>::new();
    for input in changed.iter().collect::<BTreeSet<_>>() {
        let label = input.to_string_lossy().into_owned();
        let reason = match testing::portable_test_label(input) {
            Ok(portable) if !portable.is_empty() && input.extension().is_some_and(|ext| ext == "wang") => {
                let path = scope.join(input);
                match std::fs::canonicalize(&path) {
                    Ok(resolved) if resolved == path && resolved.starts_with(&scope) && resolved.is_file() => {
                        source_changes.insert(resolved, (portable, changes.len()));
                        "unknown-source"
                    }
                    _ => "missing-or-untrusted-source",
                }
            }
            _ => "non-source-or-outside-scope",
        };
        global_fallback |= reason != "unknown-source";
        changes.push(AffectedChange { path: label, reason });
    }
    let mut rows = Vec::<AffectedFile>::new();
    let mut cache = testing::test_syntax_worker_cache(selected.len(), 1);
    collect_checked_observed(selected, filter, exact, profile,
        |project, profile| testing::build_test_project_cached(project, profile, &mut cache),
        |file, build, total, skipped, excluded| {
            let mut matched = BTreeSet::new();
            let mut unknown = dynamic_authority(build);
            let mut check_path = |path: &Path| match std::fs::canonicalize(path) {
                Ok(path) => {
                    if let Some((portable, index)) = source_changes.get(&path) {
                        changes[*index].reason = "checked-source";
                        matched.insert(format!("changed:{portable}"));
                    }
                    true
                }
                Err(_) => false,
            };
            for path in &build.files {
                if !check_path(path) { unknown = true; }
            }
            for path in &build.watch_paths {
                // Missing optional watch inputs are handled by global fallback
                // when supplied as a change.
                check_path(path);
            }
            let mut reasons: Vec<String> = matched.into_iter().collect();
            if unknown { reasons.push("dynamic-or-unresolved-authority".into()); }
            rows.push(AffectedFile { file: file.to_owned(), selected: false, reasons,
                total, skipped, runnable: total - skipped, excluded });
        })?;
    global_fallback |= changes.iter().any(|change| change.reason != "checked-source");
    for row in &mut rows {
        if global_fallback { row.reasons.push("conservative-full-scope".into()); }
        row.selected = !row.reasons.is_empty();
    }
    let selected_files = rows.iter().filter(|row| row.selected).count();
    let selected_runnable: usize = rows.iter().filter(|row| row.selected).map(|row| row.runnable).sum();
    let runnable: usize = rows.iter().map(|row| row.runnable).sum();
    Ok(serde_json::json!({
        "format": "wang-tests-affected/1", "ok": true, "host": std::env::consts::OS,
        "scope": "current-checked-source-graph-conservative",
        "historical_dependencies_verified": false, "filter": filter, "exact": exact,
        "group": group, "profile": profile, "full_scope_fallback": global_fallback,
        "changes": changes, "files": rows.len(), "selected_files": selected_files,
        "runnable": runnable, "selected_runnable": selected_runnable,
        "test_files": rows, "diagnostics": [],
    }))
}

pub fn query_affected(root: &Path, filter: Option<&str>, exact: bool, group: Option<&str>,
                      profile: Option<&str>, changed: &[PathBuf]) {
    match affected_plan(root, filter, exact, group, profile, changed) {
        Ok(doc) => println!("{doc}"),
        Err(errors) => {
            let diagnostics: Vec<Value> = errors.iter().map(|d|
                serde_json::from_str(&d.json_line()).expect("valid diagnostic JSON")).collect();
            println!("{}", serde_json::json!({"format": "wang-tests-affected/1", "ok": false,
                "diagnostics": diagnostics, "test_files": []}));
            std::process::exit(1);
        }
    }
}

pub fn query(
    root: &Path,
    filter: Option<&str>,
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
    compact: bool,
) {
    emit(collect(root, filter, exact, group, profile), None, compact);
}

pub fn query_member(member: String, prepared: Result<testing::PreparedMemberTests, String>, compact: bool) {
    let prepared = prepared.map_err(failure).map(|prepared| {
        let mut tests = Vec::new();
        let mut excluded = Vec::new();
        let mut count = 0;
        for (file, cases, skipped_signatures) in prepared.files() {
            count += 1;
            tests.extend(cases.iter().map(|case| Test {
                file: file.file.clone(), group: file.group.clone(), function: case.name.clone(),
                module: case.module, platform: case.platform.clone(), skip_reason: case.skip_reason,
            }));
            excluded.extend(skipped_signatures.iter().map(|case| Excluded {
                file: file.file.clone(), function: case.name.clone(), module: case.module, reason: case.reason,
            }));
        }
        (count, tests, excluded)
    });
    // A failing request need not echo its untrusted selector.
    let label = prepared.is_ok().then_some(member);
    emit(prepared, label, compact);
}

fn emit(
    prepared: Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>>,
    workspace_member: Option<String>,
    compact: bool,
) {
    let (ok, files, tests, excluded, diagnostics) = match prepared {
        Ok((files, tests, excluded)) => (true, files, tests, excluded, vec![]),
        Err(errors) => {
            let diagnostics = errors
                .iter()
                .map(|d| serde_json::from_str(&d.json_line()).expect("valid diagnostic JSON"))
                .collect();
            (false, 0, vec![], vec![], diagnostics)
        }
    };
    let skipped = tests
        .iter()
        .filter(|case| case.skip_reason.is_some())
        .count();
    let doc = Manifest {
        format: "wang-tests/1",
        workspace_member,
        ok,
        host: std::env::consts::OS,
        files,
        total: tests.len(),
        skipped,
        runnable: tests.len() - skipped,
        tests,
        excluded,
        diagnostics,
    };
    let text = if compact {
        serde_json::to_string(&doc)
    } else {
        serde_json::to_string_pretty(&doc)
    };
    println!("{}", text.expect("test manifest is serializable"));
    if !ok {
        std::process::exit(1);
    }
}

#[derive(Serialize)]
struct WorkspaceMember {
    path: String,
    package: String,
    files: usize,
    total: usize,
    skipped: usize,
    runnable: usize,
    tests: Vec<Test>,
    excluded: Vec<Excluded>,
}

#[derive(Serialize)]
struct WorkspaceManifest {
    format: &'static str,
    ok: bool,
    host: &'static str,
    members: Vec<WorkspaceMember>,
    diagnostics: Vec<Value>,
}

fn workspace_catalog(
    path: &Path,
    filter: Option<&str>,
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
) -> Result<Vec<WorkspaceMember>, Vec<Diagnostic>> {
    let workspace = wang_core::project::discover(path)
        .map_err(failure)?
        .ok_or_else(|| failure("workspace test discovery requires a wang.project.toml".into()))?;
    let roots: BTreeSet<_> = workspace.members.iter().map(|member| member.root.clone()).collect();
    let mut paths = Vec::with_capacity(workspace.members.len());
    for member in &workspace.members {
        let relative = member.root.strip_prefix(&workspace.root).map_err(|_| {
            failure("workspace test discovery requires member roots below the workspace".into())
        })?;
        let relative = testing::portable_test_label(relative).map_err(failure)?;
        let label = if relative.is_empty() { ".".into() } else { relative };
        // Preserve workspace member boundaries, but preflight all catalog
        // labels before loading any project for checking.
        let selected = catalog_paths(&member.root, group, Some(&roots))
            .map_err(|errors| member_diagnostics(member, &label, errors))?;
        paths.push((member, label, selected));
    }

    let mut catalog = Vec::with_capacity(paths.len());
    for (member, label, selected) in paths {
        let mut front = SourceWatchSession::local_only();
        let (files, tests, excluded) = collect_checked(selected, filter, exact, profile, |project, selected_profile| {
            front.build_project(project, selected_profile)
        }).map_err(|errors| member_diagnostics(member, &label, errors))?;
        let skipped = tests.iter().filter(|case| case.skip_reason.is_some()).count();
        catalog.push(WorkspaceMember {
            path: label,
            package: member.name().to_owned(),
            files,
            total: tests.len(),
            runnable: tests.len() - skipped,
            skipped,
            tests,
            excluded,
        });
    }
    Ok(catalog)
}

fn member_diagnostics(member: &Project, label: &str, mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let note = format!("workspace member {} ({label})", member.name());
    for diagnostic in &mut diagnostics {
        diagnostic.notes.push(note.clone());
    }
    diagnostics
}

pub fn query_workspace(
    path: &Path,
    filter: Option<&str>,
    exact: bool,
    group: Option<&str>,
    profile: Option<&str>,
    compact: bool,
) {
    let (ok, members, diagnostics) = match workspace_catalog(path, filter, exact, group, profile) {
        Ok(members) => (true, members, vec![]),
        Err(errors) => (false, vec![], errors.iter().map(|d| {
            serde_json::from_str(&d.json_line()).expect("valid diagnostic JSON")
        }).collect()),
    };
    let doc = WorkspaceManifest {
        format: "wang-workspace-tests/1",
        ok,
        host: std::env::consts::OS,
        members,
        diagnostics,
    };
    let text = if compact {
        serde_json::to_string(&doc)
    } else {
        serde_json::to_string_pretty(&doc)
    };
    println!("{}", text.expect("workspace test manifest is serializable"));
    if !ok {
        std::process::exit(1);
    }
}
