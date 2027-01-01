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
use stage::OwnedStage;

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

    fn acquire_selected_ref(&self, repo: &Path, protocol: &str, refspec: &str, reachable: bool) -> Result<(String, bool), String> {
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
            invoke_git(repo, protocol, &self.origin, true,
                &["fetch", "--quiet", depth, "--no-tags", "--no-recurse-submodules",
                  "--no-write-fetch-head", "--refmap=", "origin", refspec],
                "deepen the selected Git branch within the history limit")?;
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
        if let Some(repo) = source.lookup_under(&pkg, name, None)? {
            return Ok(Self { source, repo, pkg, stage: None });
        }
        // Refuse an unusable destination before contacting the source.
        require_git_cwd(&pkg.path().join(SNAPSHOTS).join(source.generation()).join(CHECKOUT))?;
        let protocol = source.acquisition_protocol()?;
        let mut stage = OwnedStage::open(&pkg)?;
        let generation = stage.reserve_generation()?;
        let repo = stage.reserve_repo(&generation, CHECKOUT)?;
        require_git_cwd(&repo)?;
        let format = if source.commit.len() == 40 { "--object-format=sha1" } else { "--object-format=sha256" };
        invoke_git(&repo, protocol, &source.origin, false, &["init", "--quiet", "--template=", format],
            "initialize the owned repository")?;
        invoke_git(&repo, protocol, &source.origin, true, &["config", "--local", "--add", "remote.origin.url", &source.origin],
            "bind the origin")?;
        let full = source.full_ref();
        invoke_git(&repo, protocol, &source.origin, false, &["check-ref-format", &full], "validate the named Git ref")?;
        let refspec = format!("{full}:{PRIVATE_REF}");
        invoke_git(&repo, protocol, &source.origin, true,
            &["fetch", "--quiet", "--depth=1", "--no-tags", "--no-recurse-submodules",
                "--no-write-fetch-head", "--refmap=", "origin", &refspec],
            "fetch the one selected Git ref")?;
        let (raw, historical) = source.acquire_selected_ref(&repo, protocol, &refspec, reachable)?;
        invoke_git(&repo, protocol, &source.origin, true,
            &["checkout", "--quiet", "--no-recurse-submodules", "--detach", &source.commit],
            "materialize the exact detached commit")?;
        let stamp = format!("{}:{}", source.slot, source.commit);
        for (key, value) in [
            ("wang.selector-tip", stamp.as_str()),
            ("wang.install-full-ref", full.as_str()),
            ("wang.install-raw-ref", raw.as_str()),
        ] {
            invoke_git(&repo, protocol, &source.origin, true, &["config", "--local", "--add", key, value],
                "record the exact Git source identity")?;
        }
        if historical {
            invoke_git(&repo, protocol, &source.origin, true,
                &["config", "--local", "--add", "wang.install-history-mode", HISTORICAL_MODE],
                "record bounded historical branch proof")?;
        }
        let repo = source.verify_checkout(&repo, name, Some(&raw))?;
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
