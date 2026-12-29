//! Bounded metadata-only inventory of the explicitly configured package cache.
//! This is not a deletion plan or a concurrent-adversary filesystem sandbox.
use std::{fs::{self, Metadata}, io::ErrorKind, path::{Path, PathBuf}};
use serde::Serialize;
use wang_core::{manifest::wang_home, project::LocalWorkspaceRoot};

const FORMAT: &str = "wang-cache-inspect/1";
const MAX_DEPTH: usize = 64;

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Report observed logical file bytes and cache slots; never delete or read file contents.
    Inspect {
        /// Maximum reported top-level slots or individual installed generations.
        #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..=4096))]
        max_slots: u32,
        /// Maximum directory entries whose metadata may be examined.
        #[arg(long, default_value_t = 100_000, value_parser = clap::value_parser!(u32).range(1..=1_000_000))]
        max_nodes: u32,
        /// Compact JSON output for agents.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Default, Serialize)]
struct Counts {
    logical_bytes_seen: u64,
    files_seen: u64,
    directories_seen: u64,
    skipped_redirects: u64,
    skipped_special: u64,
    skipped_other_device: u64,
    skipped_depth: u64,
    io_errors: u64,
    size_overflow: bool,
}

impl Counts {
    fn add_bytes(&mut self, bytes: u64) {
        match self.logical_bytes_seen.checked_add(bytes) {
            Some(sum) => self.logical_bytes_seen = sum,
            None => { self.logical_bytes_seen = u64::MAX; self.size_overflow = true; }
        }
    }
    fn add(&mut self, other: &Self) {
        self.add_bytes(other.logical_bytes_seen);
        self.files_seen += other.files_seen;
        self.directories_seen += other.directories_seen;
        self.skipped_redirects += other.skipped_redirects;
        self.skipped_special += other.skipped_special;
        self.skipped_other_device += other.skipped_other_device;
        self.skipped_depth += other.skipped_depth;
        self.io_errors += other.io_errors;
        self.size_overflow |= other.size_overflow;
    }
    fn complete(&self) -> bool {
        self.skipped_redirects == 0 && self.skipped_special == 0 && self.skipped_other_device == 0
            && self.skipped_depth == 0 && self.io_errors == 0 && !self.size_overflow
    }
}

#[derive(Serialize)]
struct Slot {
    /// Relative display path, never a deletion authority. Null for non-UTF-8 paths.
    relative_path: Option<String>,
    kind: &'static str,
    complete: bool,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Serialize)]
struct Report {
    format: &'static str,
    ok: bool,
    cache_root: String,
    exists: bool,
    complete: bool,
    truncated: bool,
    max_slots: u32,
    max_nodes: u32,
    nodes_examined: u32,
    max_depth: usize,
    byte_measurement: &'static str,
    deletion_performed: bool,
    safe_to_delete: Option<bool>,
    totals: Counts,
    slots: Vec<Slot>,
    diagnostic: Option<&'static str>,
}

struct Budget {
    max_slots: u32,
    max_nodes: u32,
    nodes: u32,
    truncated: bool,
    truncation_events: u64,
}

impl Budget {
    fn limit(&mut self) { self.truncated = true; self.truncation_events += 1; }
    fn node(&mut self) -> bool {
        if self.nodes == self.max_nodes { self.limit(); false }
        else { self.nodes += 1; true }
    }
    fn slot(&mut self, count: usize) -> bool {
        if count == self.max_slots as usize { self.limit(); false }
        else { true }
    }
}

fn redirected(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Includes junctions, mounted folders and other reparse points,
        // including those not classified as ordinary symlinks.
        if meta.file_attributes() & 0x400 != 0 { return true; }
    }
    false
}

fn other_device(root: &Metadata, meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        root.dev() != meta.dev()
    }
    #[cfg(not(unix))]
    { let _ = (root, meta); false }
}

fn ordinary_dir(root: &Path, path: &Path) -> bool {
    // Recheck the current ordinary path before enumerating it. On a
    // quiescent private cache this does not traverse symlinks/reparse points.
    fs::symlink_metadata(path).ok().is_some_and(|meta| meta.is_dir() && !redirected(&meta))
        && path.canonicalize().ok().as_deref() == Some(path)
        && path.starts_with(root)
}

fn walk(root: &Path, root_meta: &Metadata, path: &Path, depth: usize, budget: &mut Budget, counts: &mut Counts) {
    let Ok(meta) = fs::symlink_metadata(path) else { counts.io_errors += 1; return; };
    if redirected(&meta) { counts.skipped_redirects += 1; return; }
    if other_device(root_meta, &meta) { counts.skipped_other_device += 1; return; }
    if meta.is_file() {
        counts.files_seen += 1;
        counts.add_bytes(meta.len());
        return;
    }
    if !meta.is_dir() { counts.skipped_special += 1; return; }
    counts.directories_seen += 1;
    if depth >= MAX_DEPTH {
        counts.skipped_depth += 1;
        budget.limit();
        return;
    }
    if !ordinary_dir(root, path) { counts.io_errors += 1; return; }
    let Ok(entries) = fs::read_dir(path) else { counts.io_errors += 1; return; };
    for entry in entries {
        if !budget.node() { return; }
        match entry {
            Ok(entry) => walk(root, root_meta, &entry.path(), depth + 1, budget, counts),
            Err(_) => counts.io_errors += 1,
        }
        if budget.nodes == budget.max_nodes && budget.truncated { return; }
    }
}

fn digest_label(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn record(root: &Path, root_meta: &Metadata, path: PathBuf, kind: &'static str,
    budget: &mut Budget, slots: &mut Vec<Slot>, totals: &mut Counts) {
    if !budget.slot(slots.len()) { return; }
    let mut counts = Counts::default();
    let before = budget.truncation_events;
    walk(root, root_meta, &path, 0, budget, &mut counts);
    let complete = counts.complete() && budget.truncation_events == before;
    let relative_path = path.strip_prefix(root).ok().and_then(|relative| relative.to_str()).map(|name| name.replace(std::path::MAIN_SEPARATOR, "/"));
    totals.add(&counts);
    slots.push(Slot { relative_path, kind, complete, counts });
}

fn slots(root: &Path, root_meta: &Metadata, budget: &mut Budget, report: &mut Report) {
    let Ok(entries) = fs::read_dir(root) else {
        report.totals.io_errors += 1;
        report.diagnostic = Some("E_CACHE_INSPECT_READ");
        report.ok = false;
        return;
    };
    for entry in entries {
        if !budget.node() { break; }
        let Ok(entry) = entry else { report.totals.io_errors += 1; continue; };
        let path = entry.path();
        let name = entry.file_name();
        if name == "installed-v1" && ordinary_dir(root, &path) {
            let Ok(meta) = fs::symlink_metadata(&path) else { report.totals.io_errors += 1; continue; };
            if other_device(root_meta, &meta) { report.totals.skipped_other_device += 1; continue; }
            // Namespace itself represents no checkout; each generation is a
            // separate slot. It still consumes one examined node.
            let Ok(generations) = fs::read_dir(&path) else { report.totals.io_errors += 1; continue; };
            for generation in generations {
                if !budget.node() || !budget.slot(report.slots.len()) { return; }
                let Ok(generation) = generation else { report.totals.io_errors += 1; continue; };
                let name = generation.file_name();
                let kind = if name.to_str().is_some_and(digest_label) { "installed_generation" } else { "other" };
                record(root, root_meta, generation.path(), kind, budget, &mut report.slots, &mut report.totals);
                if budget.nodes == budget.max_nodes && budget.truncated { return; }
            }
        } else {
            if !budget.slot(report.slots.len()) { return; }
            let kind = if name.to_str().and_then(|name| name.strip_prefix("selector-v2-"))
                .is_some_and(digest_label) { "named_selector" } else { "legacy_or_other" };
            record(root, root_meta, path, kind, budget, &mut report.slots, &mut report.totals);
        }
        if budget.nodes == budget.max_nodes && budget.truncated { break; }
    }
}

fn inspect(configured: &Path, max_slots: u32, max_nodes: u32) -> Report {
    let mut report = Report {
        format: FORMAT, ok: true, cache_root: configured.to_string_lossy().into_owned(),
        exists: false, complete: true, truncated: false, max_slots, max_nodes,
        nodes_examined: 0, max_depth: MAX_DEPTH,
        byte_measurement: "logical_regular_file_bytes_per_directory_entry_not_allocated_disk_bytes",
        deletion_performed: false, safe_to_delete: None, totals: Counts::default(), slots: Vec::new(),
        diagnostic: None,
    };
    let meta = match fs::symlink_metadata(configured) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return report,
        Err(_) => {
            report.ok = false; report.complete = false; report.diagnostic = Some("E_CACHE_INSPECT_ROOT");
            return report;
        }
    };
    report.exists = true;
    if redirected(&meta) || !meta.is_dir() {
        report.ok = false; report.complete = false; report.diagnostic = Some("E_CACHE_INSPECT_ROOT");
        return report;
    }
    let Ok(boundary) = LocalWorkspaceRoot::open(configured) else {
        report.ok = false; report.complete = false; report.diagnostic = Some("E_CACHE_INSPECT_ROOT");
        return report;
    };
    let root = boundary.path();
    let Ok(root_meta) = fs::symlink_metadata(root) else {
        report.ok = false; report.complete = false; report.diagnostic = Some("E_CACHE_INSPECT_ROOT");
        return report;
    };
    if !ordinary_dir(root, root) {
        report.ok = false; report.complete = false; report.diagnostic = Some("E_CACHE_INSPECT_ROOT");
        return report;
    }
    report.cache_root = root.to_string_lossy().into_owned();
    let mut budget = Budget { max_slots, max_nodes, nodes: 0, truncated: false, truncation_events: 0 };
    slots(root, &root_meta, &mut budget, &mut report);
    report.slots.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    report.nodes_examined = budget.nodes;
    report.truncated = budget.truncated;
    report.complete = report.ok && !report.truncated && report.totals.complete();
    report
}

pub(crate) fn run(command: Command) {
    let Command::Inspect { max_slots, max_nodes, json } = command;
    let report = inspect(&wang_home().join("pkg"), max_slots, max_nodes);
    let text = if json { serde_json::to_string(&report) } else { serde_json::to_string_pretty(&report) };
    println!("{}", text.expect("cache inventory is serializable"));
    if !report.ok { std::process::exit(1); }
}
