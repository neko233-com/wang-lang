//! Explicit acquisition of one named Git source into an independent snapshot.
//! Ordinary dependency resolution never enters this acquisition path.
use super::{configure_transport_git, is_commit_id, package_cache_dir_under, update, wang_home};
use crate::project::LocalWorkspaceRoot;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

mod stage;
mod closure_budget;
use stage::OwnedStage;
pub(super) use closure_budget::Budget as ClosureBudget;

const PRIVATE_REF: &str = "refs/wang/install-selected";
const SNAPSHOTS: &str = "installed-v1";
// The generation key already encodes source and commit. Repeating its
// 76-character selector as the checkout leaf can exceed Git for Windows'
// fixed working-directory buffer before ordinary long-path handling applies.
const CHECKOUT: &str = "repo";
const HISTORICAL_MODE: &str = "reachable-branch-v1";
const HISTORICAL_DEPTHS: [&str; 3] = ["--depth=32", "--depth=128", "--depth=512"];

#[derive(Clone)]
pub(super) struct ExactSource {
    origin: String,
    tag: Option<String>,
    branch: Option<String>,
    pub(super) commit: String,
    slot: String,
}

impl ExactSource {
    pub(super) fn new(
        origin: &str, tag: Option<&str>, branch: Option<&str>, commit: &str,
    ) -> Result<Self, String> {
        if (tag.is_none() && branch.is_none()) || !is_commit_id(commit)
            || commit.bytes().any(|byte| byte.is_ascii_uppercase())
        {
            return Err("E_GIT_INSTALL_PIN: supply a named Git selector and full lowercase commit ID".into());
        }
        let branch = branch.filter(|_| tag.is_none());
        let cache = package_cache_dir_under(Path::new(""), origin, tag, branch);
        let slot = cache.file_name().and_then(|name| name.to_str())
            .ok_or("E_GIT_INSTALL_PIN: invalid typed Git selector slot")?.to_owned();
        Ok(Self {
            origin: origin.to_owned(), tag: tag.map(str::to_owned),
            branch: branch.map(str::to_owned), commit: commit.to_owned(), slot,
        })
    }

    pub(super) fn matches(&self, origin: &str, tag: Option<&str>, branch: Option<&str>) -> bool {
        self.origin == origin && self.tag.as_deref() == tag
            && self.branch.as_deref() == branch.filter(|_| tag.is_none())
    }

    pub(super) fn selected_tag(&self, origin: &str) -> Option<&str> {
        if self.origin == origin { self.tag.as_deref() } else { None }
    }

    fn full_ref(&self) -> String {
        match (&self.tag, &self.branch) {
            (Some(tag), _) => format!("refs/tags/{tag}"),
            (None, Some(branch)) => format!("refs/heads/{branch}"),
            _ => unreachable!("ExactSource requires a named selector"),
        }
    }

    fn generation(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"wang-git-generation-v1\0");
        hasher.update(self.slot.as_bytes());
        hasher.update(self.commit.as_bytes());
        hex::encode(hasher.finalize())
    }

    // Read-only planner: absence is a missing source, not permission to
    // create the configured cache or use a legacy checkout.
    pub(super) fn lookup_for_plan(&self,name:&str)->Result<Option<PathBuf>,String>{
        match fs::symlink_metadata(wang_home().join("pkg")){
            Err(e) if e.kind()==ErrorKind::NotFound=>Ok(None),
            Ok(m) if m.is_dir()&&!m.file_type().is_symlink()=>self.lookup(name),
            _=>Err("E_GIT_CLOSURE_PATH: invalid configured Git cache".into()),
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Result<Option<PathBuf>, String> {
        let pkg = LocalWorkspaceRoot::open(&wang_home().join("pkg"))
            .map_err(|_| "E_GIT_INSTALL_PATH: invalid configured Git cache")?;
        self.lookup_under(&pkg, name, None)
    }

    fn lookup_under(
        &self, pkg: &LocalWorkspaceRoot, name: &str, acquired_raw: Option<&str>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(namespace) = optional_child(pkg, SNAPSHOTS)? else { return Ok(None) };
        let Some(generation) = optional_child(&namespace, &self.generation())? else { return Ok(None) };
        let repo = generation.admit_dir(&generation.path().join(CHECKOUT))
            .map_err(|_| "E_GIT_INSTALL_PATH: incomplete or redirected installed Git snapshot")?;
        self.verify_checkout(repo.as_path(), name, acquired_raw).map(Some)
    }

    fn verify_checkout(&self, repo: &Path, name: &str, acquired_raw: Option<&str>) -> Result<PathBuf, String> {
        require_git_cwd(repo)?;
        let canonical = update::installed_named_slot(repo, name)?;
        if canonical != repo
            || update::admitted_named_tip_for_slot(repo, name, &self.origin, Some(&self.slot))? != self.commit
        {
            return Err("E_GIT_INSTALL_PIN: installed snapshot has a different origin, selector or commit".into());
        }
        let full_ref = self.full_ref();
        if read_git(repo, &["config", "--local", "--no-includes", "--get-all", "wang.install-full-ref"])? != full_ref {
            return Err("E_GIT_INSTALL_PIN: installed snapshot was not acquired from the exact named ref".into());
        }
        let raw = self.verify_selected_ref(repo)?;
        if read_git(repo, &["config", "--local", "--no-includes", "--get-all", "wang.install-raw-ref"])? != raw {
            return Err("E_GIT_INSTALL_PIN: installed snapshot raw ref object changed".into());
        }
        // Annotated tags can peel to the same commit after replacement.
        // A fresh acquisition cannot adopt a different raw ref object.
        if acquired_raw.is_some_and(|expected| expected != raw.as_str()) {
            return Err("E_GIT_INSTALL_PIN: snapshot raw ref object differs from this acquisition".into());
        }
        Ok(canonical)
    }

    // Validate the captured named ref's raw object independently of the
    // requested detached commit. Annotated tag identity remains exact.
    fn selected_ref(&self, repo: &Path) -> Result<(String, String), String> {
        let raw = read_git(repo, &["rev-parse", "--verify", PRIVATE_REF])?;
        if raw.len() != self.commit.len() || !is_commit_id(&raw) {
            return Err("E_GIT_INSTALL_PIN: selected Git ref is not a full object ID".into());
        }
        let kind = read_git(repo, &["cat-file", "-t", &raw])?;
        if kind != "commit" && !(self.tag.is_some() && kind == "tag") {
            return Err("E_GIT_INSTALL_PIN: selected Git ref does not name the required object kind".into());
        }
        let peeled = format!("{PRIVATE_REF}^{{commit}}");
        let tip = read_git(repo, &["rev-parse", "--verify", &peeled])?;
        if tip.len() != self.commit.len() || !is_commit_id(&tip) {
            return Err("E_GIT_INSTALL_PIN: selected Git ref has invalid peeled commit".into());
        }
        Ok((raw, tip))
    }

    fn is_ancestor(&self, repo: &Path, tip: &str) -> Result<bool, String> {
        // Refuse grafts (even empty/symlinked ones) and disable commit-graph
        // acceleration so proof follows the actual commit objects. Named
        // reads disable replacement refs, lazy fetch and injected Git config.
        let info = repo.join(".git/info");
        if !matches!(fs::symlink_metadata(info.join("grafts")), Err(error) if error.kind() == ErrorKind::NotFound)
            || fs::symlink_metadata(&info).is_ok_and(|metadata| !metadata.is_dir())
        {
            return Err("E_GIT_INSTALL_PIN: Git ancestry grafts or redirected history metadata are not admitted".into());
        }
        if read_git(repo, &["cat-file", "-t", &self.commit]).ok().as_deref() != Some("commit") {
            return Ok(false);
        }
        Ok(update::named_read(repo, &["-c", "core.commitGraph=false", "merge-base", "--is-ancestor", &self.commit, tip]).is_ok())
    }

    fn verify_selected_ref(&self, repo: &Path) -> Result<String, String> {
        let (raw, tip) = self.selected_ref(repo)?;
        if tip != self.commit {
            if self.branch.is_none() || self.tag.is_some()
                || read_git(repo, &["config", "--local", "--no-includes", "--get-all", "wang.install-history-mode"]).ok().as_deref() != Some(HISTORICAL_MODE)
                || !self.is_ancestor(repo, &tip)?
            {
                return Err("E_GIT_INSTALL_PIN: exact named Git ref does not match the requested commit or verified historical branch ancestry".into());
            }
        }
        Ok(raw)
    }

    fn acquire_selected_ref(&self, repo: &Path, protocol: &str, refspec: &str, reachable: bool, mut budget:Option<&mut ClosureBudget>,home:Option<&ClosureTransportHome>) -> Result<(String, bool), String> {
        let (raw, tip) = self.selected_ref(repo)?;
        if tip == self.commit { return Ok((raw, false)); }
        if !reachable || self.branch.is_none() || self.tag.is_some() {
            return Err("E_GIT_INSTALL_PIN: exact named Git ref does not match the requested commit".into());
        }
        if self.is_ancestor(repo, &tip)? { return Ok((raw, true)); }
        for depth in HISTORICAL_DEPTHS {
            if read_git(repo, &["rev-parse", "--is-shallow-repository"])? == "false" {
                return Err("E_GIT_INSTALL_UNREACHABLE: requested commit is not an ancestor of the authorized named branch".into());
            }
            // Re-fetch only the authorized named branch, with a fixed total
            // history depth. Never use a requester-supplied SHA as a refspec.
            invoke_git_scoped(repo, protocol, &self.origin, true,
                &["fetch", "--quiet", depth, "--no-tags", "--no-recurse-submodules",
                  "--no-write-fetch-head", "--refmap=", "origin", refspec],
                "deepen the selected Git branch within the history limit",budget.as_deref_mut(),home)?;
            let (next_raw, next_tip) = self.selected_ref(repo)?;
            if next_raw != raw || next_tip != tip {
                return Err("E_GIT_INSTALL_HISTORY_CHANGED: authorized named branch moved during bounded historical acquisition".into());
            }
            if self.is_ancestor(repo, &tip)? { return Ok((raw, true)); }
        }
        if read_git(repo, &["rev-parse", "--is-shallow-repository"])? == "false" {
            Err("E_GIT_INSTALL_UNREACHABLE: requested commit is not an ancestor of the authorized named branch".into())
        } else {
            Err("E_GIT_INSTALL_HISTORY_LIMIT: requested commit not proven within 512 commits of the authorized named branch".into())
        }
    }

    pub(super) fn validate_origin_shape(&self) -> Result<&'static str, String> {
        if let Some(url) = self.origin.strip_prefix("https://") {
            let (host, path) = url.split_once('/').ok_or("E_GIT_INSTALL_ORIGIN: invalid HTTPS Git origin")?;
            // Allow an explicit decimal port for loopback/self-hosted HTTPS.
            let (hostname, port_ok) = match host.split_once(':') {
                Some((name, port)) => {
                    let valid_port = !port.is_empty()
                        && port.len() <= 5
                        && port.bytes().all(|byte| byte.is_ascii_digit())
                        && port.parse::<u16>().is_ok_and(|value| value != 0);
                    (name, valid_port)
                }
                None => (host, true),
            };
            if hostname.is_empty()
                || !port_ok
                || !hostname.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
                || path.split('/').any(|segment| segment.is_empty() || segment == "." || segment == ".."
                    || !segment.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)))
            {
                return Err("E_GIT_INSTALL_ORIGIN: HTTPS Git origin is not admitted by the transport policy".into());
            }
            return Ok("https");
        }
        if let Some(file) = self.origin.strip_prefix("file:///") {
            exact_local_url_path(file)?;
            return Ok("file");
        }
        Err("E_GIT_INSTALL_ORIGIN: use an admitted HTTPS origin or explicitly allow a local file Git source".into())
    }
    // Transport permission and live file-source custody apply only when a new
    // snapshot must actually be acquired. Installed exact snapshots remain
    // usable offline even if their original source has been moved or disabled.
    pub(super) fn acquisition_protocol(&self) -> Result<&'static str, String> {
        let protocol = self.validate_origin_shape()?;
        let policy = std::env::var_os("GIT_ALLOW_PROTOCOL");
        let allowed = |name: &str| policy.as_deref().and_then(|value| value.to_str())
            .is_some_and(|value| value.split(':').any(|entry| entry == name));
        if protocol == "https" {
            if policy.is_some() && !allowed("https") { return Err("E_GIT_INSTALL_ORIGIN: HTTPS Git origin is not admitted by the transport policy".into()); }
        } else {
            if !allowed("file") { return Err("E_GIT_INSTALL_ORIGIN: use an admitted HTTPS origin or explicitly allow a local file Git source".into()); }
            let file = self.origin.strip_prefix("file:///").expect("validated file origin");
            let path = exact_local_url_path(file)?;
            LocalWorkspaceRoot::open(&path)
                .map_err(|_| "E_GIT_INSTALL_ORIGIN: local Git source path is redirected or not an ordinary directory")?;
        }
        Ok(protocol)
    }

}

fn exact_local_url_path(encoded: &str) -> Result<PathBuf, String> {
    let invalid = || "E_GIT_INSTALL_ORIGIN: file Git source requires an exact local absolute path";
    let mut decoded = Vec::with_capacity(encoded.len());
    let mut bytes = encoded.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let hi = bytes.next().and_then(|byte| char::from(byte).to_digit(16)).ok_or_else(invalid)?;
            let lo = bytes.next().and_then(|byte| char::from(byte).to_digit(16)).ok_or_else(invalid)?;
            let decoded_byte = (hi * 16 + lo) as u8;
            if matches!(decoded_byte, b'/' | b'\\' | b':' | 0) {
                return Err(invalid().into());
            }
            decoded.push(decoded_byte);
        } else {
            if matches!(byte, b'\\' | b'?' | b'#') {
                return Err(invalid().into());
            }
            decoded.push(byte);
        }
    }
    let decoded = String::from_utf8(decoded).map_err(|_| invalid())?;
    if decoded.chars().any(char::is_control)
        || decoded.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid().into());
    }
    #[cfg(windows)]
    let result = {
        let first = decoded.as_bytes();
        if first.len() < 4 || !first[0].is_ascii_alphabetic() || first[1] != b':' || first[2] != b'/' {
            return Err(invalid().into());
        }
        PathBuf::from(decoded)
    };
    #[cfg(not(windows))]
    let result = Path::new("/").join(decoded);
    Ok(result)
}

fn read_git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let bytes = update::named_read(repo, args)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "E_GIT_INSTALL_PIN: invalid local Git identity output")?;
    let mut rows = text.lines();
    let row = rows.next().filter(|row| !row.is_empty())
        .ok_or("E_GIT_INSTALL_PIN: missing local Git identity output")?;
    if rows.next().is_some() {
        return Err("E_GIT_INSTALL_PIN: ambiguous local Git identity output".into());
    }
    Ok(row.to_owned())
}

fn ordinary_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<PathBuf, String> {
    parent.admit_direct_child(Path::new(name))
        .map_err(|_| "E_GIT_INSTALL_PATH: redirected Git install path".into())
}

fn optional_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<Option<LocalWorkspaceRoot>, String> {
    let path = ordinary_child(parent, name)?;
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            let child = LocalWorkspaceRoot::open(&path)
                .map_err(|_| "E_GIT_INSTALL_PATH: redirected Git install directory")?;
            if child.path() != path.as_path() {
                return Err("E_GIT_INSTALL_PATH: Git install directory is not exact".into());
            }
            Ok(Some(child))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err("E_GIT_INSTALL_PATH: cannot inspect Git install directory".into()),
    }
}

fn shared_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<LocalWorkspaceRoot, String> {
    if let Some(existing) = optional_child(parent, name)? {
        return Ok(existing);
    }
    let path = ordinary_child(parent, name)?;
    match fs::create_dir(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(_) => return Err("E_GIT_INSTALL_PATH: cannot create Git cache directory".into()),
    }
    optional_child(parent, name)?.ok_or_else(|| "E_GIT_INSTALL_PATH: Git cache directory disappeared".into())
}

pub(super) fn require_stage_platform() -> Result<(), String> {
    if cfg!(any(windows, unix)) {
        Ok(())
    } else {
        Err("E_GIT_INSTALL_SCOPE: exact Git first install is unavailable on this target".into())
    }
}

pub(super) fn bootstrap_cache(app: &Path) -> Result<LocalWorkspaceRoot, String> {
    let app = LocalWorkspaceRoot::open(app)
        .map_err(|_| "E_GIT_INSTALL_PATH: invalid application directory")?;
    let home = wang_home();
    let absolute = if home.is_absolute() {
        home
    } else {
        std::env::current_dir().map_err(|_| "E_GIT_INSTALL_PATH: missing working directory")?.join(home)
    };
    let parent = LocalWorkspaceRoot::open(absolute.parent()
        .ok_or("E_GIT_INSTALL_PATH: invalid Wang home parent")?)
        .map_err(|_| "E_GIT_INSTALL_PATH: Wang home parent is redirected or absent")?;
    let leaf = absolute.file_name().and_then(|leaf| leaf.to_str())
        .ok_or("E_GIT_INSTALL_PATH: invalid Wang home directory")?;
    let pkg = ordinary_child(&parent, leaf)?.join("pkg");
    if app.path().starts_with(&pkg) || pkg.starts_with(app.path()) {
        return Err("E_GIT_INSTALL_PATH: application source root overlaps the configured Git cache".into());
    }
    let home = shared_child(&parent, leaf)?;
    shared_child(&home, "pkg")
}

pub(super) struct PreparedSource {
    pub(super) source: ExactSource,
    pub(super) repo: PathBuf,
    pkg: LocalWorkspaceRoot,
    stage: Option<(OwnedStage, String)>,
}

impl PreparedSource {
    pub(super) fn prepare(pkg: LocalWorkspaceRoot, source: ExactSource, name: &str, reachable: bool) -> Result<Self, String> {
        Self::prepare_inner(pkg,source,name,reachable,None)
    }

    /// Public-origin closure acquisition only. Exact caller policy authorizes
    /// each tuple before the caller enters this method, never a discovered URL.
    pub(super) fn reuse_exact(pkg:LocalWorkspaceRoot,source:ExactSource,name:&str)->Result<Option<Self>,String>{
        // A vanished cached source must not become an implicitly authorized
        // network acquisition. The caller separately authorizes prepare.
        Ok(source.lookup_under(&pkg,name,None)?.map(|repo|Self{source,repo,pkg,stage:None}))
    }
    pub(super) fn is_staged(&self)->bool{self.stage.is_some()}
    pub(super) fn prepare_supervised(pkg:LocalWorkspaceRoot,source:ExactSource,name:&str,reachable:bool,budget:&mut ClosureBudget)->Result<Self,String>{
        Self::prepare_inner(pkg,source,name,reachable,Some(budget))
    }

    fn prepare_inner(pkg:LocalWorkspaceRoot,source:ExactSource,name:&str,reachable:bool,mut budget:Option<&mut ClosureBudget>)->Result<Self,String>{
        if let Some(repo) = source.lookup_under(&pkg, name, None)? {
            return Ok(Self { source, repo, pkg, stage: None });
        }
        // Refuse an unusable destination before contacting the source.
        require_git_cwd(&pkg.path().join(SNAPSHOTS).join(source.generation()).join(CHECKOUT))?;
        let protocol = source.acquisition_protocol()?;
        if let Some(budget)=budget.as_deref_mut(){budget.begin_source()?;}
        let mut stage = OwnedStage::open(&pkg)?;
        let generation = stage.reserve_generation()?;
        let repo = stage.reserve_repo(&generation, CHECKOUT)?;
        require_git_cwd(&repo)?;
        let transport_home=if budget.is_some(){Some(ClosureTransportHome::create(&repo)?)}else{None};
        let format = if source.commit.len() == 40 { "--object-format=sha1" } else { "--object-format=sha256" };
        invoke_git_scoped(&repo, protocol, &source.origin, false, &["init", "--quiet", "--template=", format],
            "initialize the owned repository",budget.as_deref_mut(),transport_home.as_ref())?;
        invoke_git_scoped(&repo, protocol, &source.origin, true, &["config", "--local", "--add", "remote.origin.url", &source.origin],
            "bind the origin",budget.as_deref_mut(),transport_home.as_ref())?;
        let full = source.full_ref();
        invoke_git_scoped(&repo, protocol, &source.origin, false, &["check-ref-format", &full], "validate the named Git ref",budget.as_deref_mut(),transport_home.as_ref())?;
        let refspec = format!("{full}:{PRIVATE_REF}");
        invoke_git_scoped(&repo, protocol, &source.origin, true,
            &["fetch", "--quiet", "--depth=1", "--no-tags", "--no-recurse-submodules",
                "--no-write-fetch-head", "--refmap=", "origin", &refspec],
            "fetch the one selected Git ref",budget.as_deref_mut(),transport_home.as_ref())?;
        let (raw, historical) = source.acquire_selected_ref(&repo, protocol, &refspec, reachable,budget.as_deref_mut(),transport_home.as_ref())?;
        if let Some(budget)=budget.as_deref_mut(){
            let owner=transport_home.as_ref().ok_or("E_GIT_CLOSURE_PATH: missing transport home")?;
            let mut command=owner.command();command.arg("-C").arg(&repo);
            configure_closure_transport_git(&mut command,&repo,"",owner)?;
            command.args(["--git-dir=.git","--work-tree=."]);
            budget.checkout_extent(&repo,&source.commit,command)?;
        }
        invoke_git_scoped(&repo, protocol, &source.origin, true,
            &["checkout", "--quiet", "--no-recurse-submodules", "--detach", &source.commit],
            "materialize the exact detached commit",budget.as_deref_mut(),transport_home.as_ref())?;
        let stamp = format!("{}:{}", source.slot, source.commit);
        for (key, value) in [
            ("wang.selector-tip", stamp.as_str()),
            ("wang.install-full-ref", full.as_str()),
            ("wang.install-raw-ref", raw.as_str()),
        ] {
            invoke_git_scoped(&repo, protocol, &source.origin, true, &["config", "--local", "--add", key, value],
                "record the exact Git source identity",budget.as_deref_mut(),transport_home.as_ref())?;
        }
        if historical {
            invoke_git_scoped(&repo, protocol, &source.origin, true,
                &["config", "--local", "--add", "wang.install-history-mode", HISTORICAL_MODE],
                "record bounded historical branch proof",budget.as_deref_mut(),transport_home.as_ref())?;
        }
        if let Some(home)=transport_home{home.finish()?;}
        let repo = source.verify_checkout(&repo, name, Some(&raw))?;
        if let Some(budget)=budget.as_deref_mut(){budget.finish_source(&repo)?;}
        Ok(Self { source, repo, pkg, stage: Some((stage, raw)) })
    }

    pub(super) fn publish(&self, name: &str) -> Result<(PathBuf, bool), String> {
        let Some((stage, acquired_raw)) = self.stage.as_ref() else {
            return self.source.verify_checkout(&self.repo, name, None).map(|repo| (repo, false));
        };
        let acquired_raw = Some(acquired_raw.as_str());
        self.source.verify_checkout(&self.repo, name, acquired_raw)?;
        let namespace = shared_child(&self.pkg, SNAPSHOTS)?;
        let target = ordinary_child(&namespace, &self.source.generation())?;
        match stage.publish_generation(&target)? {
            true => self.source.verify_checkout(&target.join(CHECKOUT), name, acquired_raw)
                .map(|repo| (repo, false)),
            false => {
                // A competitor can only win with a complete no-replace
                // publication. Its worktree is separately graph-verified.
                self.source.lookup_under(&self.pkg, name, acquired_raw)?
                    .map(|repo| (repo, true))
                    .ok_or_else(|| "E_GIT_INSTALL_PATH: cannot publish the owned Git snapshot".into())
            }
        }
    }
}

#[cfg(windows)]
fn require_git_cwd(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let width = |value: &Path| value.as_os_str().encode_wide().count();
    let admin = path.join(".git");
    // Conservatively count the verbatim prefix. Git's startup has fixed-size
    // cwd/config buffers and an early directory limit, independently of the
    // long-path option used by later repository file operations.
    if width(path) >= 260 || width(&admin) >= 248 || width(&admin.join("config.lock")) >= 260 {
        return Err("E_GIT_INSTALL_PATH: checkout path is too long for Git for Windows; use a shorter WANG_HOME".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn require_git_cwd(_path: &Path) -> Result<(), String> { Ok(()) }

// The supervised lane deliberately uses installed standard Git and default
// system trust. A clean owned HOME prevents
// netrc lookup in the user's home; an empty environment removes NETRC,
// proxy, auth, dynamic-loader and certificate override variables. This
// does not isolate the OS network, trust store, or executable filesystem.
#[cfg(all(target_os="macos",target_arch="aarch64"))]
fn standard_mac_developer_root(root:&Path)->bool{
    if root==Path::new("/Library/Developer/CommandLineTools"){return true;}
    let Some(bundle)=root.parent().and_then(Path::parent)else{return false;};
    root.ends_with("Contents/Developer")&&bundle.parent()==Some(Path::new("/Applications"))&&
        bundle.file_name().and_then(|name|name.to_str()).is_some_and(|name|name.starts_with("Xcode")&&name.ends_with(".app"))
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
fn installed_mac_git()->Result<PathBuf,String>{
    use std::os::unix::fs::PermissionsExt;
    let unavailable=||"E_GIT_CLOSURE_SCOPE: macOS closure requires an installed standard Git in absolute PATH".to_owned();
    let executable=|path:&Path|->Option<PathBuf>{
        if !path.is_absolute(){return None;}
        let canonical=path.canonicalize().ok()?;
        let meta=fs::metadata(&canonical).ok()?;
        (meta.is_file()&&meta.permissions().mode()&0o111!=0).then_some(canonical)
    };
    // Old offline identity readers still use PATH. Require that their first
    // Git resolves to the same standard installation (or Apple's installed
    // developer-tools shim) before any cold acquisition.
    let path=std::env::var_os("PATH").ok_or_else(unavailable)?;
    let mut selected=None;
    for dir in std::env::split_paths(&path){
        if !dir.is_absolute(){return Err(unavailable());}
        if let Some(git)=executable(&dir.join("git")){selected=Some(git);break;}
    }
    let selected=selected.ok_or_else(unavailable)?;
    if executable(Path::new("/opt/homebrew/bin/git")).as_ref()==Some(&selected)&&selected.starts_with("/opt/homebrew"){
        return Ok(selected);
    }
    for path in ["/Library/Developer/CommandLineTools","/Applications/Xcode.app/Contents/Developer"]{
        if let Ok(developer)=Path::new(path).canonicalize(){
            if standard_mac_developer_root(&developer)&&selected.starts_with(&developer)&&
               executable(&developer.join("usr/bin/git")).as_ref()==Some(&selected){return Ok(selected);}
        }
    }
    // Never run the /usr/bin/git installation prompt stub to discover Git.
    // xcode-select only prints the active developer directory; an absent or
    // invalid installation is an explicit refusal. The direct Git executable
    // is used for transport; no Xcode build or compiler is invoked.
    let mut select=Command::new("/usr/bin/xcode-select");
    select.env_clear().env("PATH","/usr/bin:/bin").env("LANG","C").env("LC_ALL","C");
    // The system shim's active developer root must agree with the direct
    // transport executable; do not inherit a caller's developer override.
    if std::env::var_os("DEVELOPER_DIR").is_some(){
        return Err("E_GIT_CLOSURE_SCOPE: macOS Git shim requires no DEVELOPER_DIR override".into());
    }
    let result=select.arg("-p").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .output().map_err(|_|unavailable())?;
    if !result.status.success()||result.stdout.len()>4096{return Err(unavailable());}
    let developer=std::str::from_utf8(&result.stdout).map_err(|_|unavailable())?.trim_end_matches(['\r','\n']);
    if developer.is_empty()||developer.chars().any(char::is_control){return Err(unavailable());}
    let developer=Path::new(developer).canonicalize().map_err(|_|unavailable())?;
    if !standard_mac_developer_root(&developer){return Err(unavailable());}
    let direct=executable(&developer.join("usr/bin/git")).filter(|git|git.starts_with(&developer)).ok_or_else(unavailable)?;
    if selected==direct||executable(Path::new("/usr/bin/git")).as_ref()==Some(&selected){return Ok(direct);}
    Err(unavailable())
}
fn closure_git_program()->Result<PathBuf,String>{
    #[cfg(target_os="linux")]
    {return Ok(PathBuf::from("git"));}
    #[cfg(all(target_os="macos",target_arch="aarch64"))]
    {return installed_mac_git();}
    #[cfg(not(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
    {Err("E_GIT_CLOSURE_SCOPE: supervised cold acquisition requires Linux or macOS ARM64".into())}
}
pub(super) fn require_closure_platform()->Result<(),String>{closure_git_program().map(|_|())}

fn closure_transport_home(repo:&Path)->Result<PathBuf,String>{
    let parent=repo.parent().ok_or("E_GIT_CLOSURE_PATH: missing owned stage parent")?;
    if parent.canonicalize().ok().as_deref()!=Some(parent){return Err("E_GIT_CLOSURE_PATH: invalid owned stage parent".into());}
    Ok(parent.join("closure-transport-home"))
}
struct ClosureTransportHome{
    path:PathBuf,
    program:PathBuf,
    #[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
    held:fs::File,
    active:bool,
}
impl ClosureTransportHome{
    #[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
    fn create(repo:&Path)->Result<Self,String>{
        use std::os::unix::fs::{DirBuilderExt,OpenOptionsExt};
        let program=closure_git_program()?;
        let path=closure_transport_home(repo)?;
        fs::DirBuilder::new().mode(0o700).create(&path)
            .map_err(|_|"E_GIT_CLOSURE_PATH: cannot create owned transport home")?;
        let held=fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_DIRECTORY)
            .open(&path).map_err(|_|"E_GIT_CLOSURE_PATH: cannot hold transport home; stage retained")?;
        let home=Self{path,program,held,active:true};home.checked(repo)?;Ok(home)
    }
    #[cfg(not(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
    fn create(_repo:&Path)->Result<Self,String>{
        Err("E_GIT_CLOSURE_SCOPE: supervised cold acquisition requires Linux or macOS ARM64".into())
    }
    #[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
    fn checked_path(&self)->Result<&Path,String>{
        use std::os::unix::fs::MetadataExt;
        let invalid=||"E_GIT_CLOSURE_PATH: transport home not owned, ordinary and empty".to_owned();
        let observed=fs::symlink_metadata(&self.path).map_err(|_|invalid())?;
        let held=self.held.metadata().map_err(|_|invalid())?;
        if !self.active||!observed.is_dir()||!held.is_dir()||observed.dev()!=held.dev()||observed.ino()!=held.ino()||
           self.path.canonicalize().ok().as_deref()!=Some(self.path.as_path())||
           !fs::read_dir(&self.path).is_ok_and(|mut entries|entries.next().is_none()){
            return Err(invalid());
        }
        Ok(&self.path)
    }
    #[cfg(not(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
    fn checked_path(&self)->Result<&Path,String>{Err("E_GIT_CLOSURE_SCOPE: supervised cold acquisition requires Linux or macOS ARM64".into())}
    fn checked(&self,repo:&Path)->Result<&Path,String>{
        if self.path!=closure_transport_home(repo)?{return Err("E_GIT_CLOSURE_PATH: wrong transport home".into());}
        self.checked_path()
    }
    fn command(&self)->Command{Command::new(&self.program)}
    fn finish(mut self)->Result<(),String>{
        let result=self.checked_path().and_then(|path|fs::remove_dir(path)
            .map_err(|_|"E_GIT_CLOSURE_PATH: cannot remove owned transport home".to_owned()));
        // No repeated removal on an ambiguous failure.
        self.active=false;
        result
    }
}
impl Drop for ClosureTransportHome{
    fn drop(&mut self){
        if self.active{
            if self.checked_path().and_then(|path|fs::remove_dir(path)
                .map_err(|_|"E_GIT_CLOSURE_PATH: cannot remove owned transport home".to_owned())).is_err(){
                eprintln!("[wang] retained Git closure scratch because transport home could not safely be removed");
            }
        }
    }
}
fn configure_closure_transport_git(command:&mut Command,repo:&Path,protocol:&str,owner:&ClosureTransportHome)->Result<(),String>{
    let home=owner.checked(repo)?;
    if command.get_program()!=owner.program.as_os_str(){return Err("E_GIT_CLOSURE_SCOPE: wrong supervised Git identity".into());}
    #[cfg(all(target_os="macos",target_arch="aarch64"))]
    let safe_path=std::env::join_paths([owner.program.parent().ok_or("E_GIT_CLOSURE_SCOPE: invalid Git executable parent")?,
        Path::new("/usr/bin"),Path::new("/bin")]).map_err(|_|"E_GIT_CLOSURE_SCOPE: invalid Git executable path")?;
    #[cfg(not(all(target_os="macos",target_arch="aarch64")))]
    let safe_path=std::ffi::OsString::from("/usr/bin:/bin");
    command.env_clear().env("PATH",safe_path).env("LANG","C").env("LC_ALL","C")
        .env("HOME",&home).env("XDG_CONFIG_HOME",&home);
    // The explicit closure lane never calls the legacy helper that
    // can create an empty user-global Git config control file.
    command.env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
        .env("GIT_NO_REPLACE_OBJECTS","1").env("GIT_TRACE2","0").env("GIT_TRACE2_EVENT","0")
        .env("GIT_TRACE2_PERF","0").env("GIT_TRACE_REDACT","1")
        .env("GIT_ALLOW_PROTOCOL",protocol).env("GIT_TERMINAL_PROMPT","0").env("GIT_NO_LAZY_FETCH","1")
        .args(["-c","credential.helper=","-c","core.hooksPath=","-c","core.fsmonitor=false",
            "-c","http.followRedirects=false","-c","http.lowSpeedLimit=1","-c","http.lowSpeedTime=15",
            "-c","http.proxy=","-c","http.extraHeader=","-c","http.sslVerify=true"]);
    Ok(())
}

#[cfg(all(test,any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
#[test]
fn closure_transport_home_and_command_environment_are_isolated(){
    use std::sync::atomic::{AtomicUsize,Ordering};
    static NEXT:AtomicUsize=AtomicUsize::new(0);
    struct Scratch(PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let root=std::env::temp_dir().join(format!("wang-closure-transport-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
    fs::create_dir(&root).unwrap();
    let scratch=Scratch(root.canonicalize().unwrap());
    let repo=scratch.0.join("repo");fs::create_dir(&repo).unwrap();
    #[cfg(all(target_os="macos",target_arch="aarch64"))]
    {
        assert!(standard_mac_developer_root(Path::new("/Library/Developer/CommandLineTools")));
        assert!(standard_mac_developer_root(Path::new("/Applications/Xcode_26.1.app/Contents/Developer")));
        assert!(!standard_mac_developer_root(Path::new("/tmp/Xcode.app/Contents/Developer")));
        assert!(!standard_mac_developer_root(Path::new("/Applications/Other.app/Contents/Developer")));
    }
    let owner=ClosureTransportHome::create(&repo).unwrap();
    let home=owner.checked(&repo).unwrap().to_owned();
    let mut cmd=owner.command();
    cmd.env("NETRC","untrusted").env("HTTPS_PROXY","untrusted").env("GIT_ASKPASS","untrusted")
        .env("SSL_CERT_FILE","untrusted").env("LD_PRELOAD","untrusted");
    configure_closure_transport_git(&mut cmd,&repo,"https",&owner).unwrap();
    let explicit:std::collections::BTreeMap<_,_>=cmd.get_envs().collect();
    assert_eq!(explicit.get(std::ffi::OsStr::new("HOME")),Some(&Some(home.as_os_str())));
    assert_eq!(explicit.get(std::ffi::OsStr::new("GIT_CONFIG_GLOBAL")),Some(&Some(std::ffi::OsStr::new("/dev/null"))));
    for key in ["NETRC","HTTPS_PROXY","GIT_ASKPASS","SSL_CERT_FILE","LD_PRELOAD"]{
        assert!(explicit.get(std::ffi::OsStr::new(key)).and_then(|v|*v).is_none());
    }
    assert!(ClosureTransportHome::create(&repo).is_err());
    assert!(configure_closure_transport_git(&mut Command::new("not-git"),&repo,"https",&owner).is_err());
    fs::write(home.join(".netrc"),b"synthetic").unwrap();
    assert!(configure_closure_transport_git(&mut owner.command(),&repo,"https",&owner).is_err());
    assert!(owner.checked(&repo).is_err());
    fs::remove_file(home.join(".netrc")).unwrap();owner.finish().unwrap();
    assert!(!home.exists());
    // Early-return unwinding removes precisely the owned empty sibling
    // before OwnedStage cleanup can run.
    {let _owner=ClosureTransportHome::create(&repo).unwrap();assert!(home.exists());}
    assert!(!home.exists());
}

fn invoke_git_scoped(
    repo:&Path,protocol:&str,origin:&str,bind:bool,args:&[&str],step:&str,budget:Option<&mut ClosureBudget>,home:Option<&ClosureTransportHome>,
)->Result<(),String>{
    let Some(budget)=budget else{return invoke_git(repo,protocol,origin,bind,args,step)};
    let owner=home.ok_or("E_GIT_CLOSURE_PATH: missing transport home")?;
    let mut command=owner.command();command.arg("-C").arg(repo);
    // New closure mode permits only public credential-free exact origins;
    // never inherit even a separately configured HTTPS auth file from the
    // legacy explicit direct installer.
    configure_closure_transport_git(&mut command,repo,protocol,owner)?;
    if args.first().copied()==Some("fetch"){
        command.args(["-c","fetch.unpackLimit=1","-c","transfer.unpackLimit=1"]);
    }
    if bind{command.args(["--git-dir=.git","--work-tree=."]);}
    command.args(args);
    budget.run(repo,command,None,None)
}

fn invoke_git(
    repo: &Path, protocol: &str, origin: &str, bind: bool, args: &[&str], step: &str,
) -> Result<(), String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(repo);
    configure_transport_git(&mut command, protocol, (args.first().copied() == Some("fetch")).then_some(origin))?;
    if bind {
        command.args(["--git-dir=.git", "--work-tree=."]);
    }
    let result = command.args(args).output()
        .map_err(|_| format!("E_GIT_INSTALL_ACQUIRE: cannot run Git to {step}"))?;
    if result.status.success() {
        Ok(())
    } else {
        // External diagnostics may contain paths or credentials.
        Err(format!("E_GIT_INSTALL_ACQUIRE: Git could not {step}"))
    }
}
