//! One dependency selection per load/get. The application's lock and an
//! independently maintained declaring package lock are distinct inputs.
use super::{
    ambiguous_git_pin, ensure_commit, git_head, load_lock, ref_tip, resolve_dependency, update,
    Dependency, LockFile, LockPackage, LockSelector, Manifest, Project, LOCK_VERSION, MEMBER_LOCK_VERSION,
};
use super::install::{self, ExactSource, PreparedSource};
use crate::project::LocalWorkspaceRoot;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

mod closure_plan;
pub(super) fn plan_exact_closure(project:&Path,requested:&[(&str,&str)],reachable:bool)->Result<serde_json::Value,String>{
    closure_plan::plan(project,requested,reachable)
}
pub(super) fn apply_exact_closure(project:&Path,requested:&[(&str,&str)],reachable:bool,plan_path:&Path,policy_path:&Path)->Result<Vec<PathBuf>,String>{
    closure_plan::apply(project,requested,reachable,plan_path,policy_path)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Load,
    Get,
    Update,
}

struct Checkout {
    origin: String,
    reference: Option<String>,
    is_tag: bool,
    // Unpinned source loading does not require a Git query. If a later
    // parent demands a pin, compare to this checkout, never replace it.
    commit: Option<String>,
}

/// A physical Git object and the package path that imports may use are
/// deliberately separate. The loader verifies member-prefixed tree entries.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SelectedPin {
    pub(crate) checkout: PathBuf,
    pub(crate) commit: String,
    pub(crate) strict: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MemberKey {
    origin: String,
    subdir: String,
}

#[derive(Default)]
pub(crate) struct Selections {
    installed_only: bool,
    // Separate explicit local-owner v3 graph. Do not change existing exact
    // application loading or legacy cache behavior.
    strict_snapshot_only: bool,
    strict_origins: HashMap<String, (LockSelector, String, String)>,
    by_location: HashMap<PathBuf, Checkout>,
    by_key: HashMap<(String, String, Option<String>), PathBuf>,
    member_locations: HashMap<MemberKey, PathBuf>,
    prepared_sources: Vec<(ExactSource, PathBuf)>,
    closure_prepared_only: bool,
    closure_entry_bounds: Option<(u64,u64)>,
    updates: update::UpdateRollback,
}

pub(super) fn conflict(name: &str) -> String {
    format!("conflicting wang.lock pins for dependency {name}; align the application and declaring package locks")
}

pub(super) fn select<'a>(
    lock: Option<&'a LockFile>,
    name: &str,
    origin: &str,
) -> Result<Option<&'a LockPackage>, String> {
    select_at(lock, name, origin, None)
}

fn select_at<'a>(
    lock: Option<&'a LockFile>,
    name: &str,
    origin: &str,
    subdir: Option<&str>,
) -> Result<Option<&'a LockPackage>, String> {
    let Some(lock) = lock else { return Ok(None); };
    let row = lock.git_entry_at(name, origin, subdir)?;
    if row.is_some_and(|p| !p.commit.as_deref().is_some_and(super::is_commit_id)) {
        return Err(format!("invalid wang.lock commit for dependency {name}"));
    }
    Ok(row)
}

fn declared_selector(name: &str, dep: &Dependency) -> Result<LockSelector, String> {
    if dep.tag.as_deref().or(dep.branch.as_deref())
        .is_some_and(|reference| !super::valid_lock_ref_name(reference)) {
        return Err(format!("invalid Git reference for dependency {name}"));
    }
    Ok(match (&dep.tag, &dep.branch) {
        (Some(_), _) => LockSelector::Tag,
        (None, Some(_)) => LockSelector::Branch,
        (None, None) => LockSelector::Head,
    })
}

/// Legacy default HEAD is unambiguous; a named v1 pin cannot prove its kind.
pub(super) fn check_reference(
    name: &str, selected: Option<&LockPackage>, dependency: &Dependency,
) -> Result<(), String> {
    let reference = dependency.tag.as_deref().or(dependency.branch.as_deref());
    let kind = declared_selector(name, dependency)?;
    if selected.is_some_and(|pin| pin.tag.as_deref() != reference
        || pin.selector.is_some_and(|selector| selector != kind)) {
        return Err(format!(
            "wang.lock reference does not match dependency {name}; align its declaring lock or explicitly update the application lock"
        ));
    }
    if selected.is_some_and(|pin| pin.selector.is_none() && pin.tag.is_some()) {
        return Err(format!(
            "legacy named Git pin for dependency {name} has no selector kind; run wang get --update in the lock-owning package"
        ));
    }
    Ok(())
}

// This legacy graph has no captured explicit workspace member plan. Refuse
// the whole declaring owner before choosing any of its dependency routes.
fn require_legacy_owner(manifest: &Manifest) -> Result<(), String> {
    if manifest.dependencies.values().any(|dep| dep.local_package.is_some()) {
        return Err("E_WORKSPACE_LOCAL_SCOPE: versioned local dependencies require an explicit checked workspace member".into());
    }
    Ok(())
}

fn range_coordinates(dep: &Dependency) -> Option<(&str, Option<&str>, &str)> {
    if let Some(member) = &dep.git_package {
        return member.require.as_deref().map(|requirement| (member.origin.as_str(), Some(member.subdir.as_str()), requirement));
    }
    Some((dep.git.as_deref()?, None, dep.require.as_deref()?))
}

impl Selections {
    pub(crate) fn for_application(manifest: &Manifest, lock: Option<&LockFile>) -> Self {
        Self { installed_only: manifest.uses_git_packages() || lock.is_some_and(LockFile::uses_exact_snapshots), ..Self::default() }
    }

    fn exact_application() -> Self { Self { installed_only: true, ..Self::default() } }

    pub(crate) fn is_installed_only(&self) -> bool { self.installed_only }

    /// Disarm cache rollback only after the graph and lock publish succeed.
    pub(super) fn commit_updates(&mut self) {
        self.updates.commit();
    }

    /// The loader supplies the same validated snapshots it uses for watch
    /// baselines. An edge from the application has no separate parent lock.
    pub(crate) fn load(
        &mut self,
        root: &Path,
        name: &str,
        dep: &Dependency,
        app: Option<&LockFile>,
        parent: Option<&LockFile>,
    ) -> Result<(PathBuf, Option<SelectedPin>), String> {
        self.edge(root, name, dep, app, parent, Mode::Load)
            .map(|(path, _, pin)| (path, pin))
    }

    /// Refuse divergent locked range peers before reading or acquiring any
    /// dependency checkout. A freshly prepared source may supply an unpinned
    /// peer only at the exact same compatible tag and commit.
    fn check_installed_range_peers(
        &self, manifest: &Manifest, app: Option<&LockFile>, parent: Option<&LockFile>,
    ) -> Result<(), String> {
        if !self.installed_only { return Ok(()); }
        let mut peers: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        for (name, dep) in &manifest.dependencies {
            let Some((origin, subdir, requirement)) = range_coordinates(dep) else { continue; };
            let record = |tag: &str, commit: &str| {
                super::version_select::locked_tag_matches(name, requirement, tag)?;
                if peers.get(origin).is_some_and(|pin| *pin != (tag, commit)) {
                    return Err(format!("E_GIT_VERSION_CONFLICT: direct repository range peers disagree on the exact tag or commit for dependency {name}"));
                }
                Ok(())
            };
            let project = select_at(app, name, origin, subdir)?;
            let declaring = select_at(parent, name, origin, subdir)?;
            let mut selection = None;
            for pin in [project, declaring].into_iter().flatten() {
                if pin.selector != Some(LockSelector::Tag) { return Err(conflict(name)); }
                let tag = pin.tag.as_deref().ok_or_else(|| conflict(name))?;
                let commit = pin.commit.as_deref().ok_or_else(|| conflict(name))?;
                record(tag, commit)?;
                if selection.is_some_and(|pin| pin != (tag, commit)) { return Err(conflict(name)); }
                selection = Some((tag, commit));
            }
            if selection.is_none() {
                if let Some((source, _)) = self.prepared_sources.iter().find(|(source, _)| source.selected_tag(origin).is_some()) {
                    if let Some(tag) = source.selected_tag(origin) {
                        record(tag, &source.commit)?;
                        selection = Some((tag, source.commit.as_str()));
                    }
                }
            }
            if let Some(pin) = selection { peers.insert(origin, pin); }
        }
        Ok(())
    }

    fn version_tag(
        &self,
        name: &str,
        origin: &str,
        subdir: Option<&str>,
        requirement: &str,
        app: Option<&LockFile>,
        parent: Option<&LockFile>,
        mode: Mode,
    ) -> Result<String, String> {
        if mode != Mode::Update {
            let project = select_at(app, name, origin, subdir)?;
            let declaring = select_at(parent, name, origin, subdir)?;
            if project.is_some() || declaring.is_some() {
                let tag = project.and_then(|row| row.tag.as_deref())
                    .or_else(|| declaring.and_then(|row| row.tag.as_deref()))
                    .ok_or_else(|| format!(
                        "wang.lock reference does not match dependency {name}; align its declaring lock or explicitly update the application lock"
                    ))?;
                super::version_select::locked_tag_matches(name, requirement, tag)?;
                return Ok(tag.to_owned());
            }
        }
        if self.installed_only {
            // An explicit acquisition has selected a single exact source. A
            // transitive range may reuse that tag only when it is compatible.
            // Ordinary installed graph load/get must never query remote tags.
            let tag = self.prepared_sources.iter().find_map(|(source, _)| source.selected_tag(origin))
                .ok_or_else(|| format!("E_GIT_PACKAGE_PIN: dependency {name} has no locked compatible Git package tag; install it explicitly"))?;
            super::version_select::locked_tag_matches(name, requirement, tag)?;
            return Ok(tag.to_owned());
        }
        super::version_select::select_shared_tag(name, origin, &[requirement])
    }

    fn edge(
        &mut self,
        root: &Path,
        name: &str,
        dep: &Dependency,
        app: Option<&LockFile>,
        parent: Option<&LockFile>,
        mode: Mode,
    ) -> Result<(PathBuf, Option<LockPackage>, Option<SelectedPin>), String> {
        if dep.local_package.is_some() {
            return Err("E_WORKSPACE_LOCAL_SCOPE: a versioned local dependency cannot use the legacy dependency graph".into());
        }
        let version_dep;
        let dep = if let Some(requirement) = dep.require.as_deref() {
            let origin = dep.git.as_deref().ok_or_else(|| format!("E_GIT_VERSION_REQUIREMENT: dependency {name} has no Git origin"))?;
            let tag = self.version_tag(name, origin, None, requirement, app, parent, mode)?;
            version_dep = Dependency { tag: Some(tag), require: None, ..dep.clone() };
            &version_dep
        } else {
            dep
        };
        let member = dep.git_package.as_ref();
        if member.is_some() {
            dep.validate_source(name)?;
            if !self.installed_only || mode == Mode::Update {
                return Err("E_GIT_PACKAGE_SCOPE: use an explicit exact v3 Git graph and offline wang get with its separately installed named checkout".into());
            }
        }
        let member_dep;
        let dep = match member {
            Some(member) => {
                // Reuse exact named-selector/cache validation, never the
                // declaring-package path resolver or acquiring root fallback.
                let tag = match member.require.as_deref() {
                    Some(requirement) => Some(self.version_tag(name, &member.origin, Some(&member.subdir),
                        requirement, app, parent, mode)?),
                    None => member.tag.clone(),
                };
                member_dep = Dependency {
                    git: Some(member.origin.clone()),
                    tag,
                    branch: member.branch.clone(),
                    ..Dependency::default()
                };
                &member_dep
            }
            None => dep,
        };
        let Some(origin) = dep.git.as_deref().filter(|_| dep.path.is_none()) else {
            return resolve_dependency(root, dep).map(|p| (p, None, None));
        };
        let subdir = member.map(|p| p.subdir.as_str());
        // Select both exact keys before any access to this dependency cache.
        let project = select_at(app, name, origin, subdir)?;
        let declaring = select_at(parent, name, origin, subdir)?;
        check_reference(name, declaring, dep)?;
        if mode != Mode::Update {
            check_reference(name, project, dep)?;
        }
        let owner = declaring.and_then(|p| p.commit.as_deref());
        let old = project.and_then(|p| p.commit.as_deref());
        if mode != Mode::Update && owner.is_some() && old.is_some() && owner != old {
            return Err(conflict(name));
        }
        let required = if mode == Mode::Update {
            owner
        } else {
            old.or(owner)
        };
        let tag = dep.tag.as_deref();
        let branch = dep.branch.as_deref();
        let prepared = self.prepared_sources.iter().find(|(source, _)| source.matches(origin, tag, branch));
        if self.closure_prepared_only&&prepared.is_none(){
            return Err("E_GIT_CLOSURE_PIN: exact closure validation has no prepared source".into());
        }
        let required = match prepared {
            Some((source, _)) if required.is_some_and(|pin| pin != source.commit.as_str()) => {
                return Err(conflict(name));
            }
            Some((source, _)) => Some(source.commit.as_str()),
            None => required,
        };
        let selector = declared_selector(name, dep)?;
        let named = selector != LockSelector::Head;
        if self.installed_only {
            if !named {
                return Err(format!("E_GIT_PACKAGE_SCOPE: offline Git member graph requires a named Git ref for dependency {name}"));
            }
            if mode == Mode::Load && required.is_none() {
                return Err(format!("E_GIT_PACKAGE_PIN: dependency {name} is not locked for this Git package; run wang get offline"));
            }
        }
        if self.strict_snapshot_only {
            let reference=tag.or(branch).ok_or_else(||conflict(name))?;
            let commit=required.ok_or_else(||conflict(name))?;
            if mode!=Mode::Load||!self.installed_only||!named||project.is_none()||
                [project,declaring].into_iter().flatten().any(|pin|pin.selector!=Some(selector)||pin.tag.as_deref()!=Some(reference)||pin.commit.as_deref()!=Some(commit)){
                return Err(conflict(name));
            }
            let coordinate=(selector,reference.to_owned(),commit.to_owned());
            if self.strict_origins.get(origin).is_some_and(|prior|prior!=&coordinate){return Err(conflict(name));}
            self.strict_origins.insert(origin.to_owned(),coordinate);
        }
        let legacy_cache = || super::package_cache_dir_under(&super::wang_home(), origin, tag, branch);
        let cache = match prepared {
            Some((_, repo)) => repo.clone(),
            None if self.strict_snapshot_only => {
                let exact=ExactSource::new(origin,tag,branch,required.ok_or_else(||conflict(name))?)?;
                exact.lookup_for_plan(name)?.ok_or_else(||format!("E_GIT_PACKAGE_PATH: exact installed snapshot missing for dependency {name}; provision its declaring owner"))?
            }
            None if self.installed_only && named && required.is_some() => {
                let exact = ExactSource::new(origin, tag, branch, required.expect("checked exact pin"))?;
                exact.lookup(name)?.unwrap_or_else(legacy_cache)
            }
            None => legacy_cache(),
        };

        let source = (mode == Mode::Update)
            .then(|| update::remote_ref(name, dep))
            .transpose()?;
        if mode == Mode::Update && source.is_some() {
            // Refuse a foreign cache before reading HEAD for rollback. Even a
            // newly initialized repository can point at an unrelated origin.
            if named && cache.join(".git").is_dir() {
                update::installed_named_slot(&cache, name)?;
                update::check_named_origin(&cache, name, origin)?;
            }
            // Snapshot before clone/checkout/fetch. Any later validation,
            // graph or lock-publish failure restores the prior cache states.
            self.updates.watch(&cache)?;
        }
        let path = if named && mode != Mode::Update {
            // No acquiring resolver here: a vanished or unsafe slot is an
            // offline refusal, not a reason to clone or use an ancestor Git dir.
            if self.installed_only {
                LocalWorkspaceRoot::open(&cache).map_err(|_| {
                    format!("E_GIT_PACKAGE_PATH: missing or redirected installed Git slot for {name}")
                })?;
            }
            update::installed_named_slot(&cache, name)?
        } else {
            let acquired = resolve_dependency(root, dep)?;
            if named { update::installed_named_slot(&acquired, name)? } else { acquired }
        };
        let location = path.canonicalize().map_err(|e| {
            format!("cannot identify Git checkout for dependency {name}: {e}")
        })?;
        let key = (name.to_owned(), origin.to_owned(), subdir.map(str::to_owned));
        if self.by_key.get(&key).is_some_and(|prior| prior != &location) {
            return Err(ambiguous_git_pin(name));
        }
        let reference = dep.tag.as_ref().or(dep.branch.as_ref());
        let commit = if let Some(first) = self.by_location.get_mut(&location) {
            if first.origin != origin
                || first.reference.as_ref() != reference
                || first.is_tag != dep.tag.is_some()
            {
                return Err(conflict(name));
            }
            if required.is_some() && first.commit.is_none() {
                first.commit = Some(git_head(&path)?);
            }
            if required.is_some() && required != first.commit.as_deref() {
                return Err(conflict(name));
            }
            if mode == Mode::Update {
                // A second alias may itself have an immutable tag constraint.
                let tip = first.commit.as_deref().ok_or("missing verified Git update")?;
                update::check_tag(name, dep, project, tip)?;
            }
            first.commit.clone()
        } else {
            let commit = if let Some(source) = source {
                let tip = update::refresh_to_tip(&path, name, dep, project, &source, owner)?;
                Some(tip)
            } else if let Some(pin) = required {
                if self.installed_only {
                    update::require_installed_pin(&path, name, origin, pin)?;
                } else if named {
                    update::ensure_named_pin(&path, name, origin, pin)?;
                } else {
                    ensure_commit(&path, pin, origin)?;
                }
                if let Some(reference) = reference.filter(|_| !self.installed_only) {
                    if ref_tip(&path, reference).is_some_and(|tip| tip != pin) {
                        eprintln!(
                            "[wang] lock: `{name}` reference `{reference}` moved; keeping pinned commit {pin} (use `wang get --update` to advance)"
                        );
                    }
                }
                Some(pin.to_owned())
            } else if named {
                Some(update::admitted_named_tip(&path, name, origin)?)
            } else if mode == Mode::Get {
                Some(git_head(&path)?)
            } else {
                None
            };
            self.by_location.insert(location.clone(), Checkout {
                origin: origin.to_owned(),
                reference: reference.cloned(),
                is_tag: dep.tag.is_some(),
                commit: commit.clone(),
            });
            commit
        };
        let package = match subdir {
            Some(subdir) => {
                let key = MemberKey { origin: origin.to_owned(), subdir: subdir.to_owned() };
                if self.member_locations.get(&key).is_some_and(|prior| prior != &location) {
                    return Err(format!("E_GIT_PACKAGE_PIN: one Git package selects incompatible checkouts for {name}"));
                }
                let boundary = LocalWorkspaceRoot::open(&location)
                    .map_err(|_| format!("E_GIT_PACKAGE_PATH: cannot identify the checkout for {name}"))?;
                let root = boundary.admit_dir(&location.join(subdir))
                    .map_err(|_| format!("E_GIT_PACKAGE_PATH: missing or redirected Git package subdir for {name}"))?;
                if root.canonicalize().ok().as_deref() != Some(root.as_path()) {
                    return Err(format!("E_GIT_PACKAGE_PATH: Git package subdir is not exact for {name}"));
                }
                self.member_locations.insert(key, location.clone());
                root
            }
            None => path,
        };
        let consumed_pin = if mode == Mode::Load || self.installed_only {
            required.map(str::to_owned).or_else(|| if named { commit.clone() } else { None })
                .map(|commit| SelectedPin { checkout: location.clone(), commit, strict: self.installed_only })
        } else {
            None
        };
        let first_key = self.by_key.insert(key, location).is_none();
        let row = if first_key && (mode != Mode::Load || self.strict_snapshot_only) {
            let commit = commit.ok_or("cannot record an unverified Git checkout")?;
            Some(LockPackage {
                name: name.to_owned(),
                git: Some(origin.to_owned()),
                selector: Some(selector),
                tag: reference.cloned(),
                subdir: subdir.map(str::to_owned),
                commit: Some(commit),
            })
        } else {
            None
        };
        Ok((package, row, consumed_pin))
    }
}

pub(super) fn direct(
    root: &Path,
    name: &str,
    dep: &Dependency,
    update: bool,
) -> Result<PathBuf, String> {
    if dep.local_package.is_some() || dep.git_package.is_some() || dep.path.is_some() || dep.git.is_none() {
        return resolve_dependency(root, dep);
    }
    let mode = if update { Mode::Update } else { Mode::Load };
    let app = load_lock(root)?;
    let mut selections = Selections::default();
    let result = selections
        .edge(root, name, dep, app.as_ref(), None, mode)
        .map(|v| v.0);
    if result.is_ok() {
        selections.commit_updates();
    }
    result
}

/// Exact named routes and the already validated declaring manifests. Ordinary
/// source loading may consume this graph, never resolve a second route.
#[derive(serde::Serialize)]
pub(crate) struct ExactOwnerEdge {
    pub(crate) declaring: PathBuf,
    pub(crate) alias: String,
    pub(crate) package: PathBuf,
    pub(crate) origin: String,
    pub(crate) selector: &'static str,
    pub(crate) reference: String,
    pub(crate) commit: String,
    pub(crate) subdir: Option<String>,
}

pub(crate) struct InstalledSourceGraph {
    pub(crate) pins: HashMap<PathBuf, SelectedPin>,
    pub(crate) manifests: HashMap<PathBuf, Manifest>,
    pub(crate) edges: HashMap<PathBuf, HashMap<String, PathBuf>>,
    pub(crate) exact_edges: Vec<ExactOwnerEdge>,
}

pub(crate) fn installed_application_root(root: &Path) -> Result<LocalWorkspaceRoot, String> {
    let app = LocalWorkspaceRoot::open(root)
        .map_err(|_| "E_GIT_PACKAGE_PATH: cannot identify application package directory")?;
    // Validate the original configured chain, not a spelling recovered after
    // canonicalization. The application file owner must be disjoint from the
    // whole cache, even before the source has granted an import.
    let pkg = LocalWorkspaceRoot::open(&super::wang_home().join("pkg"))
        .map_err(|_| "E_GIT_PACKAGE_PATH: missing or redirected configured Wang package cache")?;
    if app.path().starts_with(pkg.path()) || pkg.path().starts_with(app.path()) {
        return Err("E_GIT_PACKAGE_SCOPE: application source root overlaps the installed package cache".into());
    }
    for name in ["wang.toml", "wang.lock"] {
        let file = app.path().join(name);
        app.admit_file(&file).map_err(|_| "E_GIT_PACKAGE_PATH: invalid application package input")?;
        match file.canonicalize() {
            Ok(actual) if actual == file => {}
            Err(error) if name == "wang.lock" && error.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("E_GIT_PACKAGE_PATH: application package input is not exact".into()),
        }
    }
    Ok(app)
}

pub(crate) fn installed_source_graph(
    root: &Path, manifest: &Manifest, lock: Option<&LockFile>,
) -> Result<InstalledSourceGraph, String> {
    let mut walk = Walk::new(root, Selections::for_application(manifest, lock), Mode::Load, lock)?;
    walk.visit(root, manifest, None, false)?;
    walk.verify_installed_entries()?;
    Ok(InstalledSourceGraph {
        pins: walk.owners.into_iter().filter_map(|(path, pin)| pin.map(|pin| (path, pin))).collect(),
        manifests: walk.manifests,
        edges: walk.edges,
        exact_edges: walk.exact_edges,
    })
}

/// A separately declared local owner's real v3 lock authorizes only its
/// checked immutable Git graph; never a legacy slot, remote request or path
/// owner inherited from the outer application.
pub(crate) fn installed_source_graph_exact_owner(
    root:&Path, manifest:&Manifest, lock:&LockFile,
)->Result<InstalledSourceGraph,String>{
    let walk=exact_owner_walk(root,manifest,lock,None)?;
    Ok(InstalledSourceGraph{
        pins:walk.owners.into_iter().filter_map(|(path,pin)|pin.map(|pin|(path,pin))).collect(),
        manifests:walk.manifests,edges:walk.edges,exact_edges:walk.exact_edges,
    })
}

/// Shared budget charges actual per-owner traversal, including repeated
/// validations of a shared pin, rather than multiplying old per-graph caps.
pub(crate) struct ExactOwnerBudget{metadata:usize,owners:usize,edges:usize}
impl ExactOwnerBudget{
    pub(crate) fn new(local_owners:usize,local_edges:usize)->Result<Self,String>{
        if local_owners==0||local_owners>4096||local_edges>16_384{
            return Err("E_GIT_PACKAGE_SCOPE: mixed exact aggregate local owner/edge limit".into());
        }
        Ok(Self{metadata:0,owners:local_owners,edges:local_edges})
    }
    pub(crate) fn remaining_metadata(&self)->usize{32*1024*1024-self.metadata}
    pub(crate) fn charge_metadata(&mut self,bytes:usize)->Result<(),String>{
        self.metadata=self.metadata.checked_add(bytes)
            .filter(|n|*n<=32*1024*1024)
            .ok_or("E_GIT_PACKAGE_SCOPE: mixed exact aggregate metadata limit")?;
        Ok(())
    }
}
pub(crate) struct BoundedExactOwnerGraph{graph:InstalledSourceGraph,entries:BTreeMap<PathBuf,PathBuf>}
pub(crate) fn installed_source_graph_exact_owner_bounded(
    root:&Path,manifest:&Manifest,lock:&LockFile,budget:&mut ExactOwnerBudget,
)->Result<BoundedExactOwnerGraph,String>{
    let walk=exact_owner_walk(root,manifest,lock,Some(budget))?;
    // The declaring local root was already counted before any Git walk.
    budget.owners=budget.owners.checked_add(walk.owners.len().checked_sub(1)
        .ok_or("E_GIT_PACKAGE_SCOPE: missing exact declaring owner")?)
        .filter(|n|*n<=4096).ok_or("E_GIT_PACKAGE_SCOPE: mixed exact aggregate owner limit")?;
    budget.edges=walk.installed_edges;
    budget.metadata=walk.exact_metadata_bytes;
    Ok(BoundedExactOwnerGraph{
        graph:InstalledSourceGraph{
            pins:walk.owners.into_iter().filter_map(|(path,pin)|pin.map(|pin|(path,pin))).collect(),
            manifests:walk.manifests,edges:walk.edges,exact_edges:walk.exact_edges,
        },
        entries:walk.entries,
    })
}
fn exact_owner_walk<'a>(
    root:&Path,manifest:&Manifest,lock:&'a LockFile,budget:Option<&ExactOwnerBudget>,
)->Result<Walk<'a>,String>{
    if !lock.uses_exact_snapshots(){return Err("E_GIT_PACKAGE_SCOPE: exact local owner requires its own v3 lock".into());}
    let boundary=installed_application_root(root)?;
    if boundary.path()!=root{return Err("E_GIT_PACKAGE_PATH: exact local owner root changed".into());}
    let mut selections=Selections::for_application(manifest,Some(lock));
    selections.strict_snapshot_only=true;
    let mut walk=Walk::new(root,selections,Mode::Load,Some(lock))?;
    if let Some(budget)=budget{
        walk.owner_budget_offset=budget.owners.checked_sub(1).ok_or("E_GIT_PACKAGE_SCOPE: missing mixed exact local owner")?;
        walk.installed_edges=budget.edges;walk.exact_metadata_bytes=budget.metadata;
    }
    walk.visit(root,manifest,None,false)?;
    walk.verify_installed_entries()?;
    // A real complete flat v3 owner lock must account for the same rows,
    // never provide dormant permissions or rely on a missing root pin.
    let actual=LockFile{version:MEMBER_LOCK_VERSION,packages:std::mem::take(&mut walk.rows)};
    lock.encode()?;actual.encode()?;
    let canonical_rows=|file:&LockFile|->Result<Vec<String>,String>{
        let mut rows=file.packages.iter().map(|row|serde_json::to_string(row).map_err(|_|"E_GIT_PACKAGE_LOCK: cannot compare exact owner row".to_owned())).collect::<Result<Vec<_>,_>>()?;
        rows.sort();Ok(rows)
    };
    if canonical_rows(lock)?!=canonical_rows(&actual)?{
        return Err("E_GIT_PACKAGE_LOCK: local v3 lock does not match its complete exact Git graph".into());
    }
    Ok(walk)
}

/// Merge only independently checked exact owner graphs. Local owners are
/// registered first, and shared Git roots retain one exact nominal identity.
pub(crate) struct ExactOwnerMerge{
    graph:InstalledSourceGraph,
    owners:HashMap<PathBuf,Option<SelectedPin>>,
    prefix:OwnerPrefixIndex,
    entries:BTreeMap<PathBuf,PathBuf>,
    origins:HashMap<String,(&'static str,String,String)>,
}
impl ExactOwnerMerge{
    pub(crate) fn new<'a>(local_roots:impl Iterator<Item=&'a Path>)->Result<Self,String>{
        let mut merged=Self{
            graph:InstalledSourceGraph{pins:HashMap::new(),manifests:HashMap::new(),edges:HashMap::new(),exact_edges:Vec::new()},
            owners:HashMap::new(),prefix:OwnerPrefixIndex::default(),entries:BTreeMap::new(),origins:HashMap::new(),
        };
        for root in local_roots{
            if merged.owners.contains_key(root)||merged.prefix.conflicts(root,None){
                return Err("E_GIT_PACKAGE_SCOPE: mixed exact owner overlap".into());
            }
            // Only local roots are registered at construction. Equal None
            // pins do not distinguish local owners in the trie; require
            // the separately checked disjoint relative local roots.
            if merged.owners.keys().any(|prior|prior.starts_with(root)||root.starts_with(prior)){
                return Err("E_GIT_PACKAGE_SCOPE: mixed exact local owner overlap".into());
            }
            merged.prefix.record(root,None)?;merged.owners.insert(root.to_owned(),None);
        }
        Ok(merged)
    }
    pub(crate) fn add(&mut self,incoming:BoundedExactOwnerGraph)->Result<Vec<ExactOwnerEdge>,String>{
        let BoundedExactOwnerGraph{graph,entries}=incoming;
        if graph.pins.is_empty()||graph.exact_edges.is_empty(){
            return Err("E_GIT_PACKAGE_SCOPE: mixed exact owner graph lacks Git edges".into());
        }
        for edge in &graph.exact_edges{
            let tuple=(edge.selector,edge.reference.clone(),edge.commit.clone());
            if let Some(prior)=self.origins.get(&edge.origin){
                if prior!=&tuple{return Err("E_GIT_PACKAGE_PIN: mixed exact owners select conflicting source snapshots".into());}
            }else{self.origins.insert(edge.origin.clone(),tuple);}
        }
        for (path,pin) in graph.pins{
            if !pin.strict||self.prefix.conflicts(&path,Some(&pin)){
                return Err("E_GIT_PACKAGE_SCOPE: conflicting mixed exact Git owner".into());
            }
            if let Some(prior)=self.owners.get(&path){
                if prior.as_ref()!=Some(&pin){return Err("E_GIT_PACKAGE_SCOPE: conflicting mixed exact Git pin".into());}
            }else{
                if self.owners.len()>=4096{return Err("E_GIT_PACKAGE_SCOPE: mixed exact owner count".into());}
                self.prefix.record(&path,Some(&pin))?;
                self.owners.insert(path.clone(),Some(pin.clone()));
                self.graph.pins.insert(path,pin);
            }
        }
        for (path,manifest) in graph.manifests{
            if let Some(prior)=self.graph.manifests.get(&path){
                let encode=|m:&Manifest|serde_json::to_value(m).map_err(|_|"E_GIT_PACKAGE_SCOPE: cannot compare shared manifest");
                if encode(prior)?!=encode(&manifest)?{return Err("E_GIT_PACKAGE_SCOPE: shared exact owner manifest differs".into());}
            }else{self.graph.manifests.insert(path,manifest);}
        }
        for (path,edges) in graph.edges{
            if let Some(prior)=self.graph.edges.get(&path){
                if prior!=&edges{return Err("E_GIT_PACKAGE_SCOPE: shared exact owner edge map differs".into());}
            }else{self.graph.edges.insert(path,edges);}
        }
        for (path,entry) in entries{
            if let Some(prior)=self.entries.get(&path){
                if prior!=&entry{return Err("E_GIT_PACKAGE_SCOPE: shared exact owner entry differs".into());}
            }else{self.entries.insert(path,entry);}
        }
        Ok(graph.exact_edges)
    }
    pub(crate) fn finish(self)->Result<InstalledSourceGraph,String>{
        // Final global ownership, not just each separately admitted walk:
        // no newly merged child can shadow a prior exact owner's entry.
        if self.entries.iter().any(|(path,entry)|entry_is_owned_by_child(&self.owners,path,entry)){
            return Err("E_GIT_PACKAGE_SCOPE: merged exact owner entry shadowed".into());
        }
        Ok(self.graph)
    }
}

/// A native-component trie of installed ownership, with one summary per
/// actually observed prefix. No full prefix PathBuf is duplicated in the
/// index and pin identities are shared by Arc. The checked owner map below
/// remains the authoritative source of pins and exact duplicate decisions.
#[derive(Eq, PartialEq, Hash)]
enum OwnerComponent {
    Prefix(PathBuf), Root, Current, Parent, Normal(std::ffi::OsString),
}
impl OwnerComponent {
    fn from_component(component: Component<'_>) -> Self {
        match component {
            // Native Path equality preserves platform prefix semantics;
            // do not lowercase ordinary components or compare lossy display.
            Component::Prefix(prefix) => Self::Prefix(PathBuf::from(prefix.as_os_str())),
            Component::RootDir => Self::Root,
            Component::CurDir => Self::Current,
            Component::ParentDir => Self::Parent,
            Component::Normal(name) => Self::Normal(name.to_owned()),
        }
    }
    fn retained_bytes(&self) -> usize {
        match self {
            Self::Prefix(path) => path.as_os_str().len(),
            Self::Normal(name) => name.len(),
            _ => 0,
        }
    }
}
type SharedOwner = Option<Arc<SelectedPin>>;
#[derive(Default)]
enum OwnerSummary {
    #[default] Empty,
    Uniform(SharedOwner),
    Mixed,
}
impl OwnerSummary {
    fn conflicts(&self, pin: Option<&SelectedPin>) -> bool {
        match self {
            Self::Empty => false,
            Self::Uniform(previous) => previous.as_deref() != pin,
            Self::Mixed => true,
        }
    }
    fn observe(&mut self, pin: &SharedOwner) {
        match self {
            Self::Empty => *self = Self::Uniform(pin.clone()),
            Self::Uniform(previous) if previous != pin => *self = Self::Mixed,
            _ => {}
        }
    }
}
#[derive(Default)]
struct OwnerNode {
    children: HashMap<OwnerComponent, usize>,
    // Outer Some is an actual owner; inner None is the application owner.
    owner: Option<SharedOwner>,
    summary: OwnerSummary,
}
struct OwnerPrefixIndex {
    nodes: Vec<OwnerNode>,
    component_bytes: usize,
}
impl Default for OwnerPrefixIndex {
    fn default() -> Self { Self { nodes: vec![OwnerNode::default()], component_bytes: 0 } }
}
impl OwnerPrefixIndex {
    fn conflicts(&self, path: &Path, pin: Option<&SelectedPin>) -> bool {
        let mut index = 0;
        for component in path.components() {
            let node = &self.nodes[index];
            if node.owner.as_ref().is_some_and(|prior| prior.as_deref() != pin) { return true; }
            let key = OwnerComponent::from_component(component);
            let Some(&next) = node.children.get(&key) else { return false; };
            index = next;
        }
        self.nodes[index].summary.conflicts(pin)
    }
    fn record(&mut self, path: &Path, pin: Option<&SelectedPin>) -> Result<(), String> {
        let exhausted = || "E_GIT_PACKAGE_SCOPE: installed package owner prefix index exhausted".to_owned();
        let pin = pin.cloned().map(Arc::new);
        let mut index = 0;
        self.nodes[index].summary.observe(&pin);
        for component in path.components() {
            let key = OwnerComponent::from_component(component);
            let next = match self.nodes[index].children.get(&key) {
                Some(&next) => next,
                None => {
                    let bytes = self.component_bytes.checked_add(key.retained_bytes()).ok_or_else(exhausted)?;
                    self.nodes.len().checked_add(1).ok_or_else(exhausted)?;
                    self.nodes.try_reserve(1).map_err(|_| exhausted())?;
                    self.nodes[index].children.try_reserve(1).map_err(|_| exhausted())?;
                    let next = self.nodes.len();
                    self.nodes.push(OwnerNode::default());
                    self.nodes[index].children.insert(key, next);
                    self.component_bytes = bytes;
                    next
                }
            };
            index = next;
            self.nodes[index].summary.observe(&pin);
        }
        self.nodes[index].owner = Some(pin);
        Ok(())
    }
}

/// A newly declared child must not shadow an already admitted parent entry.
fn shadows_parent_entry(entries: &BTreeMap<PathBuf, PathBuf>, path: &Path) -> bool {
    path.ancestors().skip(1).any(|owner| entries.get(owner).is_some_and(|entry| entry.starts_with(path)))
}

/// A newly admitted parent entry cannot be inside an existing child owner.
fn entry_is_owned_by_child(owners: &HashMap<PathBuf, Option<SelectedPin>>, path: &Path, entry: &Path) -> bool {
    entry.ancestors().any(|owner| owner != path && owner.starts_with(path) && owners.contains_key(owner))
}

fn closure_entry_read_cap(file_limit:u64,total_limit:u64,used:u64)->Result<usize,String>{
    let remaining=total_limit.checked_sub(used).ok_or("E_GIT_CLOSURE_BOUND: exact aggregate entry extent")?;
    usize::try_from(remaining.min(file_limit)).map_err(|_|"E_GIT_CLOSURE_BOUND: exact entry extent".into())
}

struct Walk<'a> {
    app: Option<&'a LockFile>,
    mode: Mode,
    selections: Selections,
    visited: HashSet<PathBuf>,
    active: HashSet<PathBuf>,
    owners: HashMap<PathBuf, Option<SelectedPin>>,
    owner_prefix: OwnerPrefixIndex,
    entries: BTreeMap<PathBuf, PathBuf>,
    manifests: HashMap<PathBuf, Manifest>,
    edges: HashMap<PathBuf, HashMap<String, PathBuf>>,
    installed_edges: usize,
    packages: Vec<PathBuf>,
    rows: Vec<LockPackage>,
    exact_edges: Vec<ExactOwnerEdge>,
    exact_metadata_bytes: usize,
    owner_budget_offset: usize,
}

impl<'a> Walk<'a> {
    fn new(root: &Path, selections: Selections, mode: Mode, app: Option<&'a LockFile>) -> Result<Self, String> {
        let mut owner_prefix = OwnerPrefixIndex::default();
        let owners = if selections.is_installed_only() {
            owner_prefix.record(root, None)?;
            HashMap::from([(root.to_owned(), None)])
        } else {
            HashMap::new()
        };
        Ok(Self {
            app, mode, selections, owners, owner_prefix,
            visited: HashSet::new(),
            active: HashSet::from([root.to_owned()]),
            entries: BTreeMap::new(), manifests: HashMap::new(), edges: HashMap::new(),
            installed_edges: 0, packages: Vec::new(), rows: Vec::new(), exact_edges: Vec::new(), exact_metadata_bytes: 0, owner_budget_offset: 0,
        })
    }

    fn verify_installed_entries(&self) -> Result<(), String> {
        let mut closure_entry_bytes=0u64;
        for (root, entry) in &self.entries {
            let pin = self.owners.get(root).and_then(Option::as_ref)
                .ok_or("E_GIT_PACKAGE_SCOPE: installed entry has no checked owner")?;
            let mut proof = super::identity_lock::PinnedCheckout::new_named(pin.commit.clone());
            // The loader will compare bytes for consumed source before
            // parsing. For an unused declaration prove the tree entry without
            // opening its source. The get transaction checks the live bytes.
            let present = if self.selections.closure_prepared_only{
                let (file_limit,total_limit)=self.selections.closure_entry_bounds
                    .ok_or("E_GIT_CLOSURE_BOUND: missing exact entry budget")?;
                let cap=closure_entry_read_cap(file_limit,total_limit,closure_entry_bytes)?;
                let text=proof.read_bounded_entry_text(&pin.checkout,entry,cap)?;
                if let Some(text)=&text{
                    closure_entry_bytes=closure_entry_bytes.checked_add(text.len() as u64)
                        .ok_or("E_GIT_CLOSURE_BOUND: exact aggregate entry extent")?;
                }
                text.is_some()
            }else if self.mode == Mode::Load {
                proof.has_regular_input(&pin.checkout, entry)?
            } else {
                proof.read_text(&pin.checkout, entry)?.is_some()
            };
            if !present {
                return Err("E_GIT_PACKAGE_PATH: package entry is not in the selected Git tree".into());
            }
        }
        Ok(())
    }

    fn claim_installed_owner(
        &mut self, name: &str, path: &Path, pin: Option<&SelectedPin>,
    ) -> Result<(), String> {
        if !self.selections.is_installed_only() {
            return Ok(());
        }
        let conflict = || format!("E_GIT_PACKAGE_SCOPE: dependency {name} has conflicting installed package ownership");
        if let Some(previous) = self.owners.get(path) {
            if previous.as_ref() != pin { return Err(conflict()); }
            return Ok(());
        }
        // Do not read a second overlapping manifest under a less restrictive
        // path authority. Two different logical Git roots may nest only inside
        // the same checked snapshot, e.g. repo root plus one member.
        if self.owner_prefix.conflicts(path, pin) { return Err(conflict()); }
        if shadows_parent_entry(&self.entries, path) {
            return Err(conflict());
        }
        if self.owners.len().checked_add(self.owner_budget_offset).is_none_or(|n|n>=4096) || self.active.len() >= crate::loader::MAX_IMPORT_DEPTH {
            return Err("E_GIT_PACKAGE_SCOPE: installed package graph exceeds its bounded size or depth".into());
        }
        self.owner_prefix.record(path, pin)?;
        self.owners.insert(path.to_owned(), pin.cloned());
        Ok(())
    }

    fn visit(
        &mut self,
        root: &Path,
        manifest: &Manifest,
        parent: Option<&LockFile>,
        pinned: bool,
    ) -> Result<(), String> {
        require_legacy_owner(manifest)?;
        let installed = self.selections.is_installed_only();
        self.selections.check_installed_range_peers(manifest, self.app, parent)?;
        for (name, dep) in &manifest.dependencies {
            if (installed || pinned) && dep.path.is_some() {
                return Err(format!("E_GIT_PACKAGE_SCOPE: path dependency {name} is not admitted in the installed Git graph"));
            }
            if installed {
                self.installed_edges += 1;
                if self.installed_edges > 16_384 {
                    return Err("E_GIT_PACKAGE_SCOPE: installed package graph has too many declared edges".into());
                }
            }
            let (path, row, selected) = self
                .selections
                .edge(root, name, dep, self.app, parent, self.mode)?;
            self.claim_installed_owner(name, &path, selected.as_ref())?;
            if installed && self.mode == Mode::Load {
                self.edges.entry(root.to_owned()).or_default().insert(name.to_owned(), path.clone());
            }
            if self.selections.strict_snapshot_only{
                // The complete flat v3 owner lock deduplicates one exact key;
                // the checked source receipt must preserve every declaring
                // edge even when another owner reaches that same key.
                let (origin,subdir)=if let Some(member)=&dep.git_package{
                    (member.origin.as_str(),Some(member.subdir.as_str()))
                }else{(dep.git.as_deref().ok_or_else(||conflict(name))?,None)};
                let locked=select_at(self.app,name,origin,subdir)?.ok_or_else(||conflict(name))?;
                let pin=selected.as_ref().ok_or("E_GIT_PACKAGE_SCOPE: exact owner edge has no selected pin")?;
                let commit=locked.commit.as_ref().ok_or("E_GIT_PACKAGE_PIN: missing exact owner commit")?;
                if !pin.strict||&pin.commit!=commit{return Err(conflict(name));}
                let selector=match locked.selector{Some(LockSelector::Tag)=>"tag",Some(LockSelector::Branch)=>"branch",_=>return Err(conflict(name))};
                self.exact_edges.push(ExactOwnerEdge{
                    declaring:root.to_owned(),alias:name.clone(),package:path.clone(),
                    origin:origin.to_owned(),selector,
                    reference:locked.tag.clone().ok_or_else(||conflict(name))?,
                    commit:commit.clone(),subdir:subdir.map(str::to_owned),
                });
            }
            if let Some(row) = row {
                // Different aliases need separate lock keys even when they
                // share the same already resolved checkout and module.
                self.rows.push(row);
            }
            if self.selections.is_installed_only() && self.active.contains(&path) {
                return Err(format!("E_GIT_PACKAGE_CYCLE: dependency {name} closes an installed package cycle"));
            }
            if !self.visited.insert(path.clone()) {
                continue;
            }
            let (child, child_lock) = if let Some(pin) = &selected {
                let (child, lock, entry) = validate_pinned_member(&path, pin, (self.selections.strict_snapshot_only||self.selections.closure_prepared_only).then_some(&mut self.exact_metadata_bytes))?;
                if entry_is_owned_by_child(&self.owners, &path, &entry)
                {
                    return Err(format!("E_GIT_PACKAGE_SCOPE: dependency {name} uses another package's entry"));
                }
                self.entries.insert(path.clone(), entry);
                (child, lock)
            } else {
                let child = Manifest::load(&path)?;
                require_legacy_owner(&child)?;
                let lock=load_lock(&path)?;
                if dep.path.is_some()&&lock.as_ref().is_some_and(LockFile::uses_exact_snapshots){
                    return Err("E_GIT_PACKAGE_SCOPE: a local v3 lock belongs to its declaring owner; run get inside that owner".into());
                }
                (child, lock)
            };
            if dep.path.is_some() {
                self.rows.push(LockPackage {
                    name: name.clone(),
                    git: None,
                    selector: None,
                    tag: None,
                    subdir: None,
                    commit: None,
                });
            }
            self.packages.push(path.clone());
            self.active.insert(path.clone());
            self.visit(&path, &child, child_lock.as_ref(), selected.is_some())?;
            self.active.remove(&path);
            if installed && self.mode == Mode::Load {
                self.manifests.insert(path, child);
            }
        }
        Ok(())
    }
}

fn read_member_metadata(
    proof:&mut super::identity_lock::PinnedCheckout,checkout:&Path,file:&Path,budget:&mut Option<&mut usize>,
)->Result<Option<String>,String>{
    if let Some(total)=budget.as_deref_mut(){
        let remaining=(32usize*1024*1024).checked_sub(*total).ok_or("E_GIT_CLOSURE_BOUND: strict owner metadata")?;
        if remaining==0{return Err("E_GIT_CLOSURE_BOUND: strict owner metadata budget".into());}
        let text=proof.read_bounded_text(checkout,file,remaining.min(1024*1024))?;
        *total=total.checked_add(text.as_ref().map_or(0,String::len)).ok_or("E_GIT_CLOSURE_BOUND: strict owner metadata arithmetic")?;
        Ok(text)
    }else{
        Ok(proof.read_text(checkout,file)?.map(|(text,_)|text))
    }
}

fn validate_pinned_member(
    path: &Path, pin: &SelectedPin, mut exact_budget:Option<&mut usize>,
) -> Result<(Manifest, Option<LockFile>, PathBuf), String> {
    let boundary = LocalWorkspaceRoot::open(path)
        .map_err(|_| "E_GIT_PACKAGE_PATH: cannot identify installed package root")?;
    if exact_budget.is_some()&&boundary.path()!=path{return Err("E_GIT_PACKAGE_PATH: strict owner redirected".into());}
    let mut proof = super::identity_lock::PinnedCheckout::new_named(pin.commit.clone());
    let manifest = path.join("wang.toml");
    let manifest = boundary.admit_file(&manifest)
        .map_err(|_| "E_GIT_PACKAGE_PATH: invalid installed package manifest path")?;
    let text = read_member_metadata(&mut proof,&pin.checkout,&manifest,&mut exact_budget)?
        .ok_or("E_GIT_PACKAGE_PATH: package wang.toml is not in the selected Git tree")?;
    let manifest = Manifest::parse(&manifest, &text)?;
    require_legacy_owner(&manifest)?;
    let requested = manifest.entry_path(path);
    let entry = boundary.admit_file(&requested)
        .map_err(|_| "E_GIT_PACKAGE_PATH: installed package entry escapes its package or is redirected")?;
    if entry != requested || entry.extension().and_then(|ext| ext.to_str()) != Some("wang")
        || entry.canonicalize().ok().as_deref() != Some(entry.as_path())
    {
        return Err("E_GIT_PACKAGE_PATH: package entry is not an exact in-package .wang file".into());
    }
    let lock = boundary.admit_file(&path.join("wang.lock"))
        .map_err(|_| "E_GIT_PACKAGE_PATH: invalid installed package lock path")?;
    let parsed = read_member_metadata(&mut proof,&pin.checkout,&lock,&mut exact_budget)?
        .map(|text| super::parse_lock(&lock, &text)).transpose()?;
    Ok((manifest, parsed, entry))
}

pub(super) fn collect(project: &Project, update: bool) -> Result<Vec<PathBuf>, String> {
    require_legacy_owner(&project.manifest)?;
    // Member manifests opt in before reading locks. Root-only graphs opt in
    // only through an actual v3 lock written by explicit exact acquisition.
    let early = if project.manifest.uses_git_packages() { None } else { Some(super::read_lock(&project.root)?) };
    let selections = Selections::for_application(&project.manifest, early.as_ref().and_then(|read| read.as_ref()).map(|(lock, _)| lock));
    if update && selections.is_installed_only() {
        return Err("E_GIT_PACKAGE_OFFLINE: exact Git graphs use installed named checkouts; provision reviewed pins explicitly, then run wang get without --update".into());
    }
    let installed_only = selections.is_installed_only();
    let boundary = installed_only.then(|| installed_application_root(&project.root)).transpose()?;
    let root = boundary.as_ref().map_or(project.root.as_path(), LocalWorkspaceRoot::path);
    let before = match early { Some(read) => read, None => super::read_lock(root)? };
    let mode = if update { Mode::Update } else { Mode::Get };
    let mut walk = Walk::new(root, selections, mode, before.as_ref().map(|(lock, _)| lock))?;
    walk.visit(root, &project.manifest, None, false)?;
    if installed_only {
        walk.verify_installed_entries()?;
    }
    // The only write follows graph validation and serialization. Cache
    // checkouts are rolled back on any earlier failure; lock publication stays
    // atomic and crash durability is not promised.
    if installed_only || walk.rows.iter().any(|row| row.git.is_some()) {
        let lock = LockFile {
            version: if installed_only { MEMBER_LOCK_VERSION } else { LOCK_VERSION },
            packages: walk.rows,
        };
        let text = lock.encode()?;
        if installed_only {
            write_member_lock(root, before.as_ref().map(|(_, text)| text.as_bytes()), &text, None)?;
        } else {
            write_root_lock(root, before.as_ref().map(|(_, text)| text.as_bytes()), &text)?;
        }
    }
    walk.selections.commit_updates();
    Ok(walk.packages)
}

/// Direct range peers in the same repository share one selected tag. Any
/// existing lock is authoritative and must agree with every peer and the
/// requested exact commit; only a wholly unpinned group queries remote tags.
/// Transitive requirements are checked on the prepared tree, not speculatively
/// searched or granted additional network acquisition.
fn install_shared_tag(
    manifest: &Manifest, alias: &str, origin: &str, commit: &str, lock: Option<&LockFile>,
) -> Result<String, String> {
    if !super::is_commit_id(commit) {
        return Err("E_GIT_INSTALL_PIN: supply a full lowercase commit ID".into());
    }
    let mut requirements = Vec::new();
    let mut pinned_tag = None;
    for (name, dep) in &manifest.dependencies {
        let Some((peer_origin, subdir, requirement)) = range_coordinates(dep) else { continue; };
        if peer_origin != origin { continue; }
        if requirements.len() >= 4096 {
            return Err("E_GIT_VERSION_REQUIREMENT: too many direct repository requirements".into());
        }
        requirements.push(requirement);
        if let Some(pin) = select_at(lock, name, origin, subdir)? {
            let tag = pin.tag.as_deref().ok_or_else(|| conflict(name))?;
            if pin.selector != Some(LockSelector::Tag)
                || pin.commit.as_deref() != Some(commit)
                || pinned_tag.is_some_and(|previous| previous != tag)
            {
                return Err(conflict(name));
            }
            pinned_tag = Some(tag);
        }
    }
    if let Some(tag) = pinned_tag {
        for requirement in &requirements {
            super::version_select::locked_tag_matches(alias, requirement, tag)?;
        }
        return Ok(tag.to_owned());
    }
    // Before tag discovery, enforce the same exact member origin admission
    // (including local file custody) as the subsequent acquisition. This
    // temporary selector only validates source policy; it is never acquired.
    ExactSource::new(origin, Some("v0.0.0"), None, commit)?.acquisition_protocol()?;
    super::version_select::select_shared_tag(alias, origin, &requirements)
}

pub(super) fn collect_install(project: &Project, alias: &str, commit: &str, reachable: bool) -> Result<Vec<PathBuf>, String> {
    collect_install_sources(project, &[(alias, commit)], reachable)
}

// Explicit bounded, reviewed source pairs. Each alias must be direct and
// declared in the exact application manifest; no transitive source acquisition.
pub(super) fn collect_install_sources(project: &Project, requested: &[(&str, &str)], reachable: bool) -> Result<Vec<PathBuf>, String> {
    install::require_stage_platform()?;
    if requested.is_empty() || requested.len() > 32 { return Err("E_GIT_INSTALL_SCOPE: provide 1 to 32 exact install alias/commit pairs".into()); }
    let application = LocalWorkspaceRoot::open(&project.root)
        .map_err(|_| "E_GIT_INSTALL_PATH: invalid application directory")?;
    let root = application.path();
    let manifest_bytes = read_install_manifest(root)?;
    let manifest = Manifest::parse(&root.join("wang.toml"), std::str::from_utf8(&manifest_bytes)
        .map_err(|_| "E_GIT_INSTALL_PATH: application manifest is not UTF-8")?)?;
    require_legacy_owner(&manifest)?;
    // Explicit installation opts this application into exact v3 snapshots;
    // existing v2 pins constrain migration and are never silently advanced.
    let before = super::read_lock(root)?;
    let lock = before.as_ref().map(|(lock, _)| lock);
    let mut aliases = HashSet::new();
    let mut descriptors = Vec::with_capacity(requested.len());
    // Validate all local pair shapes and declarations before even tag discovery.
    for &(alias, commit) in requested {
        if !aliases.insert(alias) { return Err("E_GIT_INSTALL_SCOPE: duplicate exact install alias".into()); }
        let dep = manifest.dependencies.get(alias).ok_or("E_GIT_INSTALL_SCOPE: install must select a direct named Git alias")?;
        let (origin, subdir, branch, declared_tag, requirement) = if let Some(member) = &dep.git_package {
            (member.origin.as_str(), Some(member.subdir.as_str()), member.branch.as_deref(), member.tag.as_deref(), member.require.as_deref())
        } else if let Some(origin) = dep.git.as_deref().filter(|_| dep.path.is_none() && dep.require.is_none()) {
            (origin, None, dep.branch.as_deref(), dep.tag.as_deref(), None)
        } else { return Err("E_GIT_INSTALL_SCOPE: install must select a direct named Git alias".into()); };
        if subdir.is_none() && (branch.is_some() == declared_tag.is_some() || branch.or(declared_tag).is_some_and(|name| !super::valid_lock_ref_name(name))) {
            return Err("E_GIT_INSTALL_SCOPE: exact root alias requires one valid named tag or branch".into());
        }
        if reachable && (branch.is_none() || declared_tag.is_some() || requirement.is_some()) {
            return Err("E_GIT_INSTALL_SCOPE: --reachable requires an explicit named branch, never a tag or version range".into());
        }
        if !super::is_commit_id(commit) || commit.bytes().any(|byte| byte.is_ascii_uppercase()) {
            return Err("E_GIT_INSTALL_PIN: supply a full lowercase commit ID".into());
        }
        // Validate the lexical origin shape without requiring live transport or file custody.
        let validation_tag = if requirement.is_some() { Some("v0.0.0") } else { declared_tag };
        ExactSource::new(origin, validation_tag, branch, commit)?.validate_origin_shape()?;
        descriptors.push((alias, commit, origin, subdir, branch, declared_tag, requirement));
    }
    let mut sources: Vec<(&str, &str, ExactSource)> = Vec::new();
    for (alias, commit, origin, subdir, branch, declared_tag, requirement) in descriptors {
        let tag = if requirement.is_some() { Some(install_shared_tag(&manifest, alias, origin, commit, lock)?) } else { declared_tag.map(str::to_owned) };
        let source = ExactSource::new(origin, tag.as_deref(), branch, commit)?;
        if let Some(pin) = select_at(lock, alias, origin, subdir)? {
            let expected = if tag.is_some() { LockSelector::Tag } else { LockSelector::Branch };
            if pin.selector != Some(expected) || pin.tag.as_deref() != tag.as_deref().or(branch)
                || pin.commit.as_deref() != Some(commit) { return Err(conflict(alias)); }
        }
        // Within one requested graph, aliases of one repository must agree on
        // exact named ref and commit; avoid ambiguous range peer selection.
        if let Some((_, _, existing)) = sources.iter().find(|(_, prior_origin, _)| *prior_origin == origin) {
            if !existing.matches(origin, tag.as_deref(), branch) || existing.commit != commit { return Err(conflict(alias)); }
        } else { sources.push((alias, origin, source)); }
    }
    let pkg = install::bootstrap_cache(&project.root)?;
    if installed_application_root(&project.root)?.path() != root {
        return Err("E_GIT_INSTALL_PATH: application package directory changed before installation".into());
    }
    let mut prepared = Vec::with_capacity(sources.len());
    for (alias, _, source) in sources { prepared.push((alias, PreparedSource::prepare(pkg.clone(), source, alias, reachable)?)); }
    let validate = |locations: &[(ExactSource, PathBuf)]| -> Result<(Vec<PathBuf>, String), String> {
        let mut selections = Selections::exact_application();
        selections.prepared_sources = locations.to_vec();
        let mut walk = Walk::new(root, selections, Mode::Get, lock)?;
        walk.visit(root, &manifest, None, false)?;
        walk.verify_installed_entries()?;
        let encoded = LockFile { version: MEMBER_LOCK_VERSION, packages: walk.rows }.encode()?;
        Ok((walk.packages, encoded))
    };
    let staging = prepared.iter().map(|(_, item)| (item.source.clone(), item.repo.clone())).collect::<Vec<_>>();
    let (_, encoded) = validate(&staging)?;
    // No partial graph lock. Complete immutable snapshots may become reusable
    // if another process wins or a later publication fails; never delete a
    // concurrently shared generation. Verify the entire published graph again.
    verify_install_manifest(root, &manifest_bytes)?;
    let mut published = Vec::with_capacity(prepared.len());
    for (alias, item) in &prepared { let (repo, _) = item.publish(alias)?; published.push((item.source.clone(), repo)); }
    let (packages, actual) = validate(&published)?;
    if actual != encoded { return Err("E_GIT_INSTALL_PIN: installed snapshots resolve a different package graph".into()); }
    write_member_lock(root, before.as_ref().map(|(_, text)| text.as_bytes()), &encoded, Some(&manifest_bytes))?;
    Ok(packages)
}

fn read_install_manifest(root: &Path) -> Result<Vec<u8>, String> {
    let boundary = LocalWorkspaceRoot::open(root)
        .map_err(|_| "E_GIT_INSTALL_PATH: invalid application manifest directory")?;
    let file = root.join("wang.toml");
    if boundary.path() != root || boundary.admit_file(&file).ok().as_deref() != Some(file.as_path())
        || file.canonicalize().ok().as_deref() != Some(file.as_path())
    {
        return Err("E_GIT_INSTALL_PATH: application manifest is not an exact ordinary file".into());
    }
    std::fs::read(&file).map_err(|_| "E_GIT_INSTALL_PATH: cannot read the exact application manifest".into())
}

fn verify_install_manifest(root: &Path, prior: &[u8]) -> Result<(), String> {
    if read_install_manifest(root).ok().as_deref() != Some(prior) {
        return Err("E_GIT_INSTALL_LOCK: application manifest changed while installing".into());
    }
    Ok(())
}

fn write_root_lock(root: &Path, prior: Option<&[u8]>, contents: &str) -> Result<(), String> {
    use std::io::{ErrorKind, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    let output = root.join("wang.lock");
    let unchanged = || -> Result<(), String> {
        let now = std::fs::read(&output);
        let matches = match (now, prior) {
            (Ok(now), Some(before)) => now.as_slice() == before,
            (Err(error), None) => error.kind() == ErrorKind::NotFound,
            _ => false,
        };
        if !matches {
            return Err("E_GIT_PACKAGE_LOCK: application lock changed while resolving".into());
        }
        Ok(())
    };
    unchanged()?;
    for _ in 0..16 {
        let leaf = format!(".wang-lock-stage-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let stage = root.join(leaf);
        let mut file = match std::fs::File::create_new(&stage) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("cannot create application lock stage: {error}")),
        };
        let written = file.write_all(contents.as_bytes()).and_then(|()| file.sync_all());
        drop(file);
        let result = written
            .map_err(|e| format!("cannot write application lock stage: {e}"))
            .and_then(|()| unchanged())
            .and_then(|()| std::fs::rename(&stage, &output).map_err(|e| format!("cannot publish wang.lock: {e}")));
        if result.is_err() {
            let _ = std::fs::remove_file(&stage);
        }
        result?;
        #[cfg(unix)]
        if let Ok(dir) = std::fs::File::open(root) {
            let _ = dir.sync_all();
        }
        return Ok(());
    }
    Err("cannot reserve an owned application lock stage".into())
}

#[cfg(test)]
mod root_lock_tests {
    use super::*;

    #[test]
    fn root_lock_publish_is_atomic_and_preserves_concurrent_bytes() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wang-root-lock-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("wang.lock");
        std::fs::write(&lock, b"old").unwrap();
        write_root_lock(&dir, Some(b"old"), "version = 2\n").unwrap();
        assert_eq!(std::fs::read(&lock).unwrap(), b"version = 2\n");
        let rejected = write_root_lock(&dir, Some(b"old"), "version = 2\n# stale\n").unwrap_err();
        assert!(rejected.contains("E_GIT_PACKAGE_LOCK"), "{rejected}");
        assert_eq!(std::fs::read(&lock).unwrap(), b"version = 2\n");
        std::fs::remove_file(&lock).unwrap();
        write_root_lock(&dir, None, "version = 2\n").unwrap();
        assert_eq!(std::fs::read(&lock).unwrap(), b"version = 2\n");
        assert!(!std::fs::read_dir(&dir)
            .unwrap()
            .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".wang-lock-stage-")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn member_lock_publish_preserves_concurrent_and_manifest_guards() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wang-member-lock-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let manifest = b"[package]\nname='app'\nentry='main.wang'\n";
        std::fs::write(dir.join("wang.toml"), manifest).unwrap();
        let lock = dir.join("wang.lock");
        std::fs::write(&lock, b"old").unwrap();
        write_member_lock(&dir, Some(b"old"), "new", Some(manifest)).unwrap();
        assert_eq!(std::fs::read(&lock).unwrap(), b"new");
        let manifest_changed = write_member_lock(&dir, Some(b"new"), "next", Some(b"other")).unwrap_err();
        assert!(manifest_changed.contains("E_GIT_INSTALL_LOCK"), "{manifest_changed}");
        assert_eq!(std::fs::read(&lock).unwrap(), b"new");
        std::fs::write(&lock, b"mutated").unwrap();
        let concurrent = write_member_lock(&dir, Some(b"new"), "next", Some(manifest)).unwrap_err();
        assert!(concurrent.contains("E_GIT_PACKAGE_LOCK"), "{concurrent}");
        assert_eq!(std::fs::read(&lock).unwrap(), b"mutated");
        assert!(!std::fs::read_dir(&dir)
            .unwrap()
            .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".wang-lock-stage-")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn write_member_lock(
    root: &Path, prior: Option<&[u8]>, contents: &str, manifest_before: Option<&[u8]>,
) -> Result<(), String> {
    write_member_lock_guarded(root,prior,contents,manifest_before,None)
}
fn write_member_lock_guarded(
    root: &Path, prior: Option<&[u8]>, contents: &str, manifest_before: Option<&[u8]>,
    closure_guard:Option<&dyn Fn()->Result<(),String>>,
) -> Result<(), String> {
    use std::io::{ErrorKind, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    let boundary = LocalWorkspaceRoot::open(root)
        .map_err(|_| "E_GIT_PACKAGE_PATH: cannot identify application package directory")?;
    let output = boundary.admit_file(&boundary.path().join("wang.lock"))
        .map_err(|_| "E_GIT_PACKAGE_PATH: invalid application lock path")?;
    let unchanged = || -> Result<(), String> {
        boundary.admit_file(&output).map_err(|_| "E_GIT_PACKAGE_PATH: invalid application lock path")?;
        // Exact closure caller separately checks bounded ordinary manifest,
        // prior lock and caller plan/policy raw identities before rename.
        if let Some(guard)=closure_guard{return guard();}
        let now = std::fs::read(&output);
        let matches = match (now, prior) {
            (Ok(now), Some(before)) => now.as_slice() == before,
            (Err(error), None) => error.kind() == ErrorKind::NotFound,
            _ => false,
        };
        if !matches { return Err("E_GIT_PACKAGE_LOCK: application lock changed while resolving".into()); }
        if let Some(manifest_before) = manifest_before {
            verify_install_manifest(root, manifest_before)?;
        }
        Ok(())
    };
    unchanged()?;
    for _ in 0..16 {
        let leaf = format!(".wang-lock-stage-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let stage = boundary.admit_direct_child(Path::new(&leaf))
            .map_err(|_| "E_GIT_PACKAGE_PATH: invalid application lock stage")?;
        let mut file = match std::fs::File::create_new(&stage) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("cannot create application lock stage: {error}")),
        };
        let written = file.write_all(contents.as_bytes()).and_then(|()| file.sync_all());
        drop(file);
        let result = written.map_err(|e| format!("cannot write application lock stage: {e}"))
            .and_then(|()| unchanged())
            .and_then(|()| std::fs::rename(&stage, &output).map_err(|e| format!("cannot publish application lock: {e}")));
        if result.is_err() { let _ = std::fs::remove_file(&stage); }
        return result;
    }
    Err("cannot reserve an owned application lock stage".into())
}

#[cfg(test)]
mod owner_prefix_tests {
    use super::*;
    fn merge_fixture(declaring:&str,package:&str,entry:&str,commit:&str)->BoundedExactOwnerGraph{
        let declaring=PathBuf::from(declaring);let package=PathBuf::from(package);
        let absolute_entry=PathBuf::from(entry);
        let relative=absolute_entry.strip_prefix(&package).unwrap().to_str().unwrap().replace('\\',"/");
        let manifest=Manifest::parse(&package.join("wang.toml"),
            &format!("[package]\nname='shared'\nentry='{relative}'\n")).unwrap();
        let selected=SelectedPin{checkout:PathBuf::from("cache/repo"),commit:commit.to_owned(),strict:true};
        BoundedExactOwnerGraph{
            graph:InstalledSourceGraph{
                pins:HashMap::from([(package.clone(),selected)]),
                manifests:HashMap::from([(package.clone(),manifest)]),
                edges:HashMap::from([(declaring.clone(),HashMap::from([("Shared".to_owned(),package.clone())])),
                    (package.clone(),HashMap::new())]),
                exact_edges:vec![ExactOwnerEdge{declaring,alias:"Shared".into(),package:package.clone(),
                    origin:"https://example.invalid/repo".into(),selector:"branch",reference:"main".into(),commit:commit.into(),subdir:None}],
            },
            entries:BTreeMap::from([(package,absolute_entry)]),
        }
    }
    #[test]
    fn mixed_exact_owner_merge_conflict_and_global_budget(){
        let roots=[Path::new("app"),Path::new("first"),Path::new("second")];
        let commit="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let other="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let mut budget=ExactOwnerBudget::new(3,2).unwrap();
        assert!(budget.charge_metadata(32*1024*1024-1).is_ok());
        assert_eq!(budget.remaining_metadata(),1);
        assert!(budget.charge_metadata(1).is_ok());
        assert!(budget.charge_metadata(1).is_err());
        assert!(ExactOwnerBudget::new(4097,2).is_err());
        assert!(ExactOwnerBudget::new(3,16385).is_err());
        let mut merge=ExactOwnerMerge::new(roots.into_iter()).unwrap();
        assert_eq!(merge.add(merge_fixture("first","cache/repo","cache/repo/main.wang",commit)).unwrap().len(),1);
        assert_eq!(merge.add(merge_fixture("second","cache/repo","cache/repo/main.wang",commit)).unwrap().len(),1);
        let graph=merge.finish().unwrap();assert_eq!(graph.pins.len(),1);
        assert_eq!(graph.edges[Path::new("first")]["Shared"],graph.edges[Path::new("second")]["Shared"]);
        let mut conflict=ExactOwnerMerge::new(roots.into_iter()).unwrap();
        conflict.add(merge_fixture("first","cache/repo","cache/repo/main.wang",commit)).unwrap();
        assert!(conflict.add(merge_fixture("second","cache/repo","cache/repo/main.wang",other)).is_err());
        let mut shadow=ExactOwnerMerge::new(roots.into_iter()).unwrap();
        shadow.add(merge_fixture("first","cache/repo","cache/repo/sub/main.wang",commit)).unwrap();
        shadow.add(merge_fixture("second","cache/repo/sub","cache/repo/sub/main.wang",commit)).unwrap();
        assert!(shadow.finish().is_err());
    }
    fn pin(checkout: &str, commit: &str, strict: bool) -> Option<SelectedPin> {
        Some(SelectedPin { checkout: checkout.into(), commit: commit.into(), strict })
    }
    fn old_pin_conflict(owners: &HashMap<PathBuf, Option<SelectedPin>>, path: &Path, pin: Option<&SelectedPin>) -> bool {
        owners.iter().any(|(other, previous)| (path.starts_with(other) || other.starts_with(path))
            && (pin.is_some() || previous.is_some()) && (pin.is_none() || pin != previous.as_ref()))
    }
    fn exact_differential(paths: &[PathBuf]) {
        let pins = [None, pin("cache/a", "a", true), pin("cache/a", "a", false),
            pin("cache/b", "a", true), pin("cache/a", "b", true)];
        let mut state = 1_u64;
        let mut next = |n: usize| { state = state.wrapping_mul(6364136223846793005).wrapping_add(1); ((state >> 32) as usize) % n };
        for _ in 0..256 {
            let mut index = OwnerPrefixIndex::default();
            let mut owners = HashMap::new();
            let mut entries = BTreeMap::new();
            for _ in 0..64 {
                let path = &paths[next(paths.len())];
                let pin = pins[next(pins.len())].as_ref();
                let old = old_pin_conflict(&owners, path, pin);
                assert_eq!(index.conflicts(path, pin), old, "{path:?}");
                let old_shadow = entries.iter().any(|(owner, entry): (&PathBuf, &PathBuf)| {
                    path != owner && path.starts_with(owner) && entry.starts_with(path)
                });
                assert_eq!(shadows_parent_entry(&entries, path), old_shadow, "{path:?}");
                if owners.contains_key(path) || old || old_shadow { continue; }
                index.record(path, pin).unwrap();
                owners.insert(path.clone(), pin.cloned());
                let entry = path.join(["Main.wang", "a/Main.wang", "b/Main.wang", "b/c/Main.wang"][next(4)]);
                let old_child = owners.keys().any(|owner| owner != path && owner.starts_with(path) && entry.starts_with(owner));
                assert_eq!(entry_is_owned_by_child(&owners, path, &entry), old_child, "{path:?} {entry:?}");
                if !old_child { entries.insert(path.clone(), entry); }
            }
        }
    }
    #[test]
    fn owner_prefix_differential_and_entry_shadow_preserve_exact_lexical_semantics() {
        let paths = ["/r", "/r/a", "/r/a/b", "/r/a/b/c", "/r/aa", "/r/aa/c", "/r/b", "/r/b/a",
            "/R/a", "/rr", "/r2/a", "/r/a/./d", "/r/a/../e", "relative", "relative/child"];
        exact_differential(&paths.into_iter().map(PathBuf::from).collect::<Vec<_>>());
        #[cfg(windows)]
        exact_differential(&[r"C:\repo", r"c:\repo\a", r"C:\repo\A", r"C:/repo/a", r"C:\repo\aa",
            r"D:\repo", r"D:\repo\a", r"\\server\share\repo", r"\\server\share\repo\child",
            r"\\SERVER\share\repo", r"\\?\C:\repo", r"\\?\C:\repo\a"].into_iter().map(PathBuf::from).collect::<Vec<_>>());
    }
    #[test]
    fn owner_prefix_virtual_width_retains_one_node_per_actual_component() {
        let mut index = OwnerPrefixIndex::default();
        let pin = pin("cache/root", "same", true);
        // The existing graph admission cap remains unchanged; these are
        // virtual component paths, no package checkout or filesystem operation.
        for i in 0..4096 {
            let path = PathBuf::from(format!("virtual/repo/member{i:04}"));
            assert!(!index.conflicts(&path, pin.as_ref()));
            index.record(&path, pin.as_ref()).unwrap();
        }
        assert_eq!(index.nodes.len(), 1 + 2 + 4096);
        assert_eq!(index.component_bytes, "virtual".len() + "repo".len() + 4096 * "member0000".len());
        assert!(!index.conflicts(Path::new("virtual/repo"), pin.as_ref()));
        assert!(index.conflicts(Path::new("virtual/repo"), None));
        assert!(!index.conflicts(Path::new("virtual/repository"), None));
        // A different sibling pin makes the parent summary mixed, never a
        // fallback to the first encountered pin.
        index.record(Path::new("virtual/repo/other"), None).unwrap();
        assert!(index.conflicts(Path::new("virtual/repo"), pin.as_ref()));
        assert!(index.conflicts(Path::new("virtual/repo"), None));
    }
}
