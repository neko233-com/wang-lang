//! Multi-project workspaces described by `wang.project.toml`.
//!
//! A workspace file sits at the repository root and lists member package
//! globs. By default, discovery recursively collects nested packages under
//! those bases. With `[workspace] recursive = false`, the resolved directories
//! must directly contain their package manifests and are never descended into.
//! A single-segment glob still enumerates its immediate parent. Without a
//! workspace file the CLI uses ordinary single-package discovery.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::manifest::{Manifest, Project};

mod local_boundary;
pub mod local_plan;
use local_boundary::ordinary_metadata;
pub use local_boundary::LocalWorkspaceRoot;
#[cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_arch = "x86_64")))]
mod wbc_generation;
#[cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_arch = "x86_64")))]
#[doc(hidden)]
pub use wbc_generation::{WbcGenerationPublisher,WbcGenerationReceipt};

/// File name that marks a workspace root.
pub const PROJECT_FILE: &str = "wang.project.toml";

#[derive(Default, Deserialize)]
struct WorkspaceFile {
    #[serde(default)]
    workspace: WorkspaceSection,
}

#[derive(Deserialize)]
struct WorkspaceSection {
    #[serde(default)]
    members: Vec<String>,
    #[serde(default = "recursive_default")]
    recursive: bool,
    #[serde(default)]
    discovery_limits: LegacyDiscoveryLimits,
}

fn recursive_default() -> bool { true }

impl Default for WorkspaceSection {
    fn default() -> Self { Self { members: Vec::new(), recursive: recursive_default(), discovery_limits: LegacyDiscoveryLimits::default() } }
}

/// Configurable work and retention budgets for legacy recursive discovery.
/// Exact/nonrecursive and editor-specific admission keep their own limits.
#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LegacyDiscoveryLimits {
    max_directories: u64,
    max_entries: u64,
    max_members: u64,
    max_pending: u64,
}
impl Default for LegacyDiscoveryLimits {
    fn default() -> Self {
        Self { max_directories: 1_000_000, max_entries: 8_000_000,
            max_members: 512_000, max_pending: 262_144 }
    }
}
struct LegacyScan {
    limits: LegacyDiscoveryLimits,
    visited: BTreeSet<PathBuf>,
    directories: u64,
    entries: u64,
    members: u64,
}
impl LegacyScan {
    fn new(limits: LegacyDiscoveryLimits) -> Result<Self, String> {
        if [limits.max_directories, limits.max_entries, limits.max_members, limits.max_pending].contains(&0) {
            return Err("workspace discovery_limits must be positive".into());
        }
        Ok(Self { limits, visited: BTreeSet::new(), directories: 0, entries: 0, members: 0 })
    }
    fn charge(counter: &mut u64, limit: u64, kind: &str, path: &Path) -> Result<(), String> {
        *counter = counter.checked_add(1).filter(|&value| value <= limit)
            .ok_or_else(|| format!("workspace discovery {kind} limit ({limit}) exceeded at {}", path.display()))?;
        Ok(())
    }
    fn entry(&mut self, path: &Path) -> Result<(), String> {
        Self::charge(&mut self.entries, self.limits.max_entries, "entry", path)
    }
    fn pending(&self, count: usize, path: &Path) -> Result<(), String> {
        if u64::try_from(count).map_or(true, |count| count > self.limits.max_pending) {
            return Err(format!("workspace discovery pending limit ({}) exceeded at {}", self.limits.max_pending, path.display()));
        }
        Ok(())
    }
}

/// A discovered workspace: its root and every member package, ordered by path.
pub struct Workspace {
    pub root: PathBuf,
    pub members: Vec<Project>,
}

/// Search upwards from `start` for `wang.project.toml`.
///
/// Returns `Ok(None)` when no workspace file exists; callers must fall back to
/// single-package discovery. Returns `Err` when a workspace file exists but
/// cannot be parsed or its members cannot be resolved.
pub fn discover(start: &Path) -> Result<Option<Workspace>, String> {
    let start = if start.as_os_str().is_empty() {
        Path::new(".")
    } else {
        start
    };
    let mut current = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    if !current.is_dir() {
        if let Some(parent) = current.parent() {
            current = parent.to_path_buf();
        }
    }
    loop {
        let candidate = current.join(PROJECT_FILE);
        if candidate.exists() {
            return Ok(Some(load_file(&current, &candidate, None)?));
        }
        if !current.pop() {
            return Ok(None);
        }
    }
}

/// Discover only the explicitly selected workspace, under the editor's
/// pre-read local admission. Unlike ordinary discovery, do not search parents.
pub fn discover_local_workspace(root: &LocalWorkspaceRoot) -> Result<Workspace, String> {
    let file = root.admit_file(&root.path().join(PROJECT_FILE))?;
    load_file(root.path(), &file, Some(root))
}

const EDITOR_MAX_MEMBERS: usize = 16;
const EDITOR_MAX_DIRS: usize = 4096;
const EDITOR_MAX_DEPTH: usize = 64;

struct LocalScan<'a> {
    root: &'a LocalWorkspaceRoot,
    visited: BTreeSet<PathBuf>,
}

fn load_file(
    root: &Path, file: &Path, boundary: Option<&LocalWorkspaceRoot>,
) -> Result<Workspace, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
    let parsed: WorkspaceFile =
        toml::from_str(&text).map_err(|e| format!("invalid {}: {}", file.display(), e))?;

    let exact = !parsed.workspace.recursive;
    // Exact mode accepts only ordinary selected paths in the workspace;
    // legacy discovery keeps its explicit-base scope and uses bounded iterative traversal.
    let exact_boundary = if exact && boundary.is_none() {
        Some(LocalWorkspaceRoot::open(root)?)
    } else {
        None
    };
    let selected_boundary = boundary.or(exact_boundary.as_ref());
    let selected_root = exact_boundary.as_ref().map(LocalWorkspaceRoot::path).unwrap_or(root);
    let mut bases: BTreeSet<PathBuf> = BTreeSet::new();
    let mut legacy = if !exact && boundary.is_none() { Some(LegacyScan::new(parsed.workspace.discovery_limits)?) } else { None };
    for pattern in &parsed.workspace.members {
        resolve_pattern(selected_root, pattern, &mut bases, selected_boundary, exact, legacy.as_mut())?;
    }

    let mut members: Vec<Project> = Vec::new();
    if exact {
        let selected = selected_boundary.expect("exact discovery has local admission");
        let mut exact_bases = BTreeSet::new();
        for base in bases {
            let base = selected.admit_dir(&base)?;
            let canonical = base.canonicalize()
                .map_err(|error| format!("cannot identify exact workspace member {}: {error}", base.display()))?;
            let canonical = selected.admit_dir(&canonical)?;
            if boundary.is_some()
                && canonical.strip_prefix(selected.path()).expect("admitted root")
                    .components().count() > EDITOR_MAX_DEPTH
            {
                return Err("workspace editor directory limit exceeded".into());
            }
            exact_bases.insert(canonical);
        }
        if boundary.is_some() && exact_bases.len() > EDITOR_MAX_MEMBERS {
            return Err("workspace editor member limit exceeded".into());
        }
        for base in exact_bases {
            members.push(load_exact_package(selected, &base)?);
        }
    } else {
        if let Some(scan) = legacy.as_mut() {
            collect_legacy_projects(bases, &mut members, scan)?;
        } else {
            let mut scan = LocalScan { root: boundary.expect("editor recursive discovery"), visited: BTreeSet::new() };
            for base in bases { collect_projects(&base, &mut members, &mut scan)?; }
        }
    }
    members.sort_by(|a, b| a.root.cmp(&b.root));
    members.dedup_by(|a, b| a.root == b.root);
    Ok(Workspace {
        root: root.to_path_buf(),
        members,
    })
}

fn load_exact_package(boundary: &LocalWorkspaceRoot, dir: &Path) -> Result<Project, String> {
    let root = boundary.admit_dir(dir)?;
    let manifest_path = boundary.admit_file(&root.join("wang.toml"))?;
    if !ordinary_metadata(&manifest_path)?.is_some_and(|entry| entry.is_file()) {
        return Err(format!("exact workspace member is missing its direct manifest: {}", manifest_path.display()));
    }
    // Manifest::load opens only this directory's file; it has no synthetic
    // or ancestor fallback even if the selected manifest disappears.
    let manifest = Manifest::load(&root)?;
    let entry = manifest.entry_path(&root);
    Ok(Project { root, entry, manifest, single_file: false })
}

/// Resolve one `members` entry into concrete base directories. Entries without
/// a glob are treated as an explicit relative directory; entries containing
/// `*` match one path segment against immediate children.
fn resolve_pattern(
    root: &Path, pattern: &str, out: &mut BTreeSet<PathBuf>, boundary: Option<&LocalWorkspaceRoot>,
    exact: bool, mut legacy: Option<&mut LegacyScan>,
) -> Result<(), String> {
    let admit = |path: PathBuf| match boundary {
        Some(boundary) => boundary.admit(&path),
        None => Ok(path),
    };
    let normalized = pattern.replace('\\', "/");
    if exact {
        let path = Path::new(&normalized);
        let relative = !normalized.is_empty()
            && !normalized.contains(':')
            && path.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        let glob_parent = normalized.rsplit_once('/').map_or("", |(parent, _)| parent);
        if !relative || glob_parent.contains('*') {
            return Err(format!("invalid exact workspace member '{pattern}': expected a relative directory or one final-segment glob"));
        }
    }
    if !normalized.contains('*') {
        let dir = admit(root.join(&normalized))?;
        // Drop redundant trailing separators/dot before no-follow metadata.
        let dir = if legacy.is_some() { dir.components().collect::<PathBuf>() } else { dir };
        if let Some(scan) = legacy.as_deref_mut() {
            // A declared base may be outside the workspace (legacy behavior),
            // but a final-component redirect is not a discoverable directory.
            let metadata = std::fs::symlink_metadata(&dir)
                .map_err(|error| format!("cannot read workspace member {}: {error}", dir.display()))?;
            if discovery_redirect(&metadata) || !metadata.is_dir() {
                return Err(format!("workspace member is not an ordinary directory: {}", dir.display()));
            }
            out.insert(dir);
            scan.pending(out.len(), root)?;
            return Ok(());
        }
        if !dir.exists() {
            return Err(format!(
                "workspace member `{}` does not exist: {}",
                pattern,
                dir.display()
            ));
        }
        out.insert(dir);
        return Ok(());
    }

    let (parent, glob) = match normalized.rfind('/') {
        Some(idx) => (
            root.join(&normalized[..idx]),
            normalized[idx + 1..].to_string(),
        ),
        None => (root.to_path_buf(), normalized.clone()),
    };
    let parent = admit(parent)?;
    let parent = if legacy.is_some() { parent.components().collect::<PathBuf>() } else { parent };
    if legacy.is_some() {
        let meta = std::fs::symlink_metadata(&parent)
            .map_err(|error| format!("cannot read workspace glob parent {}: {error}", parent.display()))?;
        if discovery_redirect(&meta) || !meta.is_dir() {
            return Err(format!("workspace glob parent is not an ordinary directory: {}", parent.display()));
        }
    }
    if !parent.exists() {
        return Err(format!(
            "workspace glob parent `{}` does not exist: {}",
            pattern,
            parent.display()
        ));
    }
    let mut found = false;
    for entry in std::fs::read_dir(&parent)
        .map_err(|e| format!("cannot read {}: {}", parent.display(), e))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        if let Some(scan) = legacy.as_deref_mut() { scan.entry(&parent)?; }
        let name = entry.file_name().to_string_lossy().to_string();
        if glob_match(&glob, &name) {
            let matched = admit(entry.path())?;
            if let Some(scan) = legacy.as_deref_mut() {
                let meta = std::fs::symlink_metadata(&matched)
                    .map_err(|error| format!("cannot read workspace glob match {}: {error}", matched.display()))?;
                if !discovery_redirect(&meta) && meta.is_dir() {
                    found = true;
                    out.insert(matched);
                    scan.pending(out.len(), &parent)?;
                }
                continue;
            }
            if matched.is_dir() {
                found = true;
                out.insert(matched);
            }
        }
    }
    if exact && !found {
        return Err(format!("exact workspace glob `{pattern}` matched no package directories"));
    }
    Ok(())
}

/// Wildcard match for a single path segment; `*` matches any run of
/// characters except a path separator.
fn glob_match(pattern: &str, name: &str) -> bool {
    let segments: Vec<&str> = pattern.split('*').collect();
    if segments.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    if !rest.starts_with(segments[0]) {
        return false;
    }
    rest = &rest[segments[0].len()..];
    for seg in &segments[1..segments.len() - 1] {
        match rest.find(seg) {
            Some(idx) => rest = &rest[idx + seg.len()..],
            None => return false,
        }
    }
    rest.ends_with(segments[segments.len() - 1])
}

fn discovery_redirect(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Directory junctions and other reparse points need not report symlink.
        if meta.file_attributes() & 0x400 != 0 { return true; }
    }
    false
}

/// Ordinary, iterative deterministic discovery, not adversarial filesystem
/// confinement. Explicit base ancestry is canonicalized once; descendants
/// must be ordinary directories and never follow final-component redirects.
fn collect_legacy_projects(
    bases: BTreeSet<PathBuf>, out: &mut Vec<Project>, scan: &mut LegacyScan,
) -> Result<(), String> {
    let mut pending: Vec<PathBuf> = bases.into_iter().rev().collect();
    while let Some(dir) = pending.pop() {
        let meta = std::fs::symlink_metadata(&dir)
            .map_err(|error| format!("cannot read workspace directory {}: {error}", dir.display()))?;
        if discovery_redirect(&meta) || !meta.is_dir() {
            return Err(format!("workspace directory changed or is not ordinary: {}", dir.display()));
        }
        let canonical = dir.canonicalize()
            .map_err(|error| format!("cannot identify workspace directory {}: {error}", dir.display()))?;
        if scan.visited.contains(&canonical) { continue; }
        LegacyScan::charge(&mut scan.directories, scan.limits.max_directories, "directory", &canonical)?;
        scan.visited.insert(canonical.clone());
        let manifest = canonical.join("wang.toml");
        match std::fs::symlink_metadata(&manifest) {
            Ok(meta) => {
                if discovery_redirect(&meta) || !meta.is_file() {
                    return Err(format!("workspace manifest is not an ordinary file: {}", manifest.display()));
                }
                LegacyScan::charge(&mut scan.members, scan.limits.max_members, "member", &canonical)?;
                let manifest = Manifest::load(&canonical)?;
                let entry = manifest.entry_path(&canonical);
                out.push(Project { root: canonical.clone(), entry, manifest, single_file: false });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot read workspace manifest {}: {error}", manifest.display())),
        }
        let children = std::fs::read_dir(&canonical)
            .map_err(|error| format!("cannot read workspace directory {}: {error}", canonical.display()))?;
        let mut dirs = Vec::new();
        for child in children {
            scan.entry(&canonical)?;
            let child = child.map_err(|error| format!("cannot enumerate workspace directory {}: {error}", canonical.display()))?;
            if matches!(child.file_name().to_str(), Some("build" | "dist" | "target" | ".git" | ".deploy")) { continue; }
            let path = child.path();
            let meta = std::fs::symlink_metadata(&path)
                .map_err(|error| format!("cannot read workspace entry {}: {error}", path.display()))?;
            if discovery_redirect(&meta) || !meta.is_dir() { continue; }
            let count = pending.len().checked_add(dirs.len()).and_then(|n| n.checked_add(1))
                .ok_or_else(|| "workspace discovery pending count overflow".to_owned())?;
            scan.pending(count, &canonical)?;
            dirs.push(path);
        }
        dirs.sort_unstable();
        pending.extend(dirs.into_iter().rev());
    }
    Ok(())
}

fn collect_projects(dir: &Path, out: &mut Vec<Project>, scan: &mut LocalScan<'_>) -> Result<(), String> {
    let local_dir = scan.root.admit_dir(dir)?;
    let canonical = local_dir.canonicalize().map_err(|_| "cannot identify a local workspace directory")?;
    let admitted = scan.root.admit_dir(&canonical)?;
    let depth = admitted.strip_prefix(scan.root.path()).expect("admitted root").components().count();
    if !scan.visited.insert(admitted.clone()) { return Ok(()); }
    if scan.visited.len() > EDITOR_MAX_DIRS || depth > EDITOR_MAX_DEPTH {
        return Err("workspace editor directory limit exceeded".into());
    }
    let manifest = admitted.join("wang.toml");
    scan.root.admit_file(&manifest)?;
    if manifest.exists() {
        if out.len() == EDITOR_MAX_MEMBERS { return Err("workspace editor member limit exceeded".into()); }
        out.push(Project::discover(&admitted)?);
    }
    let read_dir = std::fs::read_dir(&admitted).map_err(|_| "cannot read a local workspace directory")?;
    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let child = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), "build" | "dist" | "target" | ".git" | ".deploy") { continue; }
        if !entry.file_type().map_err(|e| e.to_string())?.is_dir() { continue; }
        if ordinary_metadata(&child)?.is_some_and(|metadata| metadata.is_dir()) {
            collect_projects(&child, out, scan)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod exact_tests;
