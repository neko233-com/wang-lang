//! Managed Wang version updater and rollback.
//!
//! Layout matches the one-click installers: `<prefix>/versions/vX.Y.Z/`
//! contains the executable (and optional `wang_host` library), and
//! `<prefix>/current` is a symlink/junction to one installed version.
//! Updates stage into the prefix, verify SHA256SUMS, and only then publish a
//! new version and switch `current`; rollback never touches the network.

use std::fs;
use std::io::{self,Read};
use std::path::{Path, PathBuf};

pub struct UpdateOptions {
    pub version: Option<String>,
    pub rollback: Option<String>,
    pub list: bool,
    pub prefix: Option<PathBuf>,
    pub source_dir: Option<PathBuf>,
}

const MAX_SUMS: u64 = 1024 * 1024;
const MAX_ARCHIVE: u64 = 128 * 1024 * 1024;

pub fn run(options: UpdateOptions) -> Result<(), String> {
    let prefix = resolve_prefix(options.prefix.as_deref())?;
    if options.list {
        return list_versions(&prefix);
    }
    if let Some(requested) = options.rollback {
        return switch_to_requested(&prefix, &requested);
    }
    let requested = options.version.as_deref().unwrap_or("latest");
    let target = host_target();
    let (version, asset_name, asset_bytes) = resolve_artifact(
        requested,
        target,
        options.source_dir.as_deref(),
    )?;
    install_release(&prefix, &version, &asset_name, &asset_bytes)?;
    println!("[wang] updated to v{}", version);
    let exe = prefix.join("current").join(if cfg!(windows) { "wang.exe" } else { "wang" });
    println!("[wang] current -> {}", exe.display());
    Ok(())
}

fn resolve_prefix(arg: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = arg {
        return normalize_prefix(path);
    }
    if let Some(value) = std::env::var_os("WANG_PREFIX") {
        if !value.is_empty() {
            return normalize_prefix(Path::new(&value));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(version_dir) = exe.parent() {
            if let Some(versions_dir) = version_dir.parent() {
                if versions_dir.file_name().is_some_and(|n| n == "versions") {
                    if let Some(root) = versions_dir.parent() {
                        return normalize_prefix(root);
                    }
                }
            }
        }
    }
    #[cfg(unix)]
    if cfg!(target_os = "macos") || cfg!(target_os = "linux") {
        if let Some(home) = std::env::var_os("HOME") {
            let candidate = PathBuf::from(home).join(".local/share/wang");
            if candidate.join("versions").is_dir() || candidate.join("current").exists() {
                return normalize_prefix(&candidate);
            }
        }
    }
    #[cfg(windows)]
    {
        let candidate = PathBuf::from(r"C:\Languages\wang");
        if candidate.join("versions").is_dir() || candidate.join("current").exists() {
            return normalize_prefix(&candidate);
        }
    }
    Err("cannot locate managed Wang installation; pass --prefix or set WANG_PREFIX".into())
}

fn normalize_prefix(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("empty installation prefix".into());
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| format!("cannot read current directory: {e}"))?
            .join(path)
    };
    if absolute.exists() {
        plain_directory(&absolute)?;
        absolute
            .canonicalize()
            .map_err(|e| format!("cannot resolve prefix {}: {e}", absolute.display()))
    } else {
        Ok(absolute)
    }
}

fn normalize_version(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let version = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    if version.is_empty() || version.len() > 78 {
        return Err(format!("invalid Wang version `{raw}`"));
    }
    if !version.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    {
        return Err(format!("invalid Wang version `{raw}`"));
    }
    Ok(version.to_owned())
}

fn installed_versions(prefix: &Path) -> Result<Vec<String>, String> {
    let versions = prefix.join("versions");
    if !versions.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&versions).map_err(|e| format!("cannot read {}: {e}", versions.display()))? {
        let entry = entry.map_err(|e| format!("cannot read versions directory: {e}"))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(raw) = name.strip_prefix('v') else { continue };
        if normalize_version(raw).is_err() || owned_version(&versions,&entry.path()).is_err() {
            continue;
        }
        out.push(raw.to_owned());
    }
    out.sort_by(|a, b| version_cmp(a, b));
    Ok(out)
}

fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<String> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let y = pb.get(i).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    a.cmp(b)
}

fn current_version(prefix: &Path) -> Option<String> {
    let resolved=owned_current(prefix).ok()??;
    let name=resolved.file_name()?.to_str()?;
    normalize_version(name.strip_prefix('v')?).ok()
}

fn list_versions(prefix: &Path) -> Result<(), String> {
    let versions = installed_versions(prefix)?;
    if versions.is_empty() {
        println!("no installed Wang versions under {}", prefix.join("versions").display());
        return Ok(());
    }
    let current = current_version(prefix);
    for version in versions {
        let mark = if current.as_deref() == Some(version.as_str()) { "*" } else { " " };
        println!("{mark} v{version}");
    }
    Ok(())
}

fn switch_to_requested(prefix: &Path, requested: &str) -> Result<(), String> {
    let installed = installed_versions(prefix)?;
    let target = if requested == "previous" {
        let current = current_version(prefix);
        let mut candidates: Vec<String> = installed
            .iter()
            .filter(|v| Some(v.as_str()) != current.as_deref())
            .cloned()
            .collect();
        candidates.sort_by(|a, b| version_cmp(a, b));
        candidates.pop().ok_or_else(|| {
            if installed.is_empty() {
                "no installed versions to roll back to".to_owned()
            } else {
                "no other installed version to roll back to".to_owned()
            }
        })?
    } else {
        let version = normalize_version(requested)?;
        if !installed.iter().any(|v| v == &version) {
            return Err(format!(
                "version v{version} is not installed under {}; installed: {}",
                prefix.join("versions").display(),
                if installed.is_empty() { "(none)".to_owned() } else { installed.join(", ") }
            ));
        }
        version
    };
    let _lock = install_lock(prefix)?;
    activate_version(prefix, &target)?;
    println!("[wang] current -> v{target}");
    Ok(())
}

fn plain_directory(path:&Path)->Result<(),String>{
    let meta=fs::symlink_metadata(path).map_err(|e|format!("cannot inspect {}: {e}",path.display()))?;
    if !meta.is_dir()||redirected(&meta){return Err(format!("refusing redirected/non-directory {}",path.display()));}
    Ok(())
}
fn plain_file(path:&Path)->Result<(),String>{
    let meta=fs::symlink_metadata(path).map_err(|e|format!("cannot inspect {}: {e}",path.display()))?;
    if !meta.is_file()||redirected(&meta){return Err(format!("refusing redirected/non-regular file {}",path.display()));}
    Ok(())
}
#[cfg(windows)]
fn redirected(meta:&fs::Metadata)->bool{
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 !=0
}
#[cfg(not(windows))]
fn redirected(meta:&fs::Metadata)->bool{meta.file_type().is_symlink()}
fn entry_exists(path:&Path)->Result<bool,String>{
    match fs::symlink_metadata(path){Ok(_)=>Ok(true),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e.to_string())}
}
fn ensure_plain_directory(path:&Path)->Result<(),String>{
    if !entry_exists(path)?{
        let parent=path.parent().ok_or("missing parent directory")?;
        if !entry_exists(parent)?{ensure_plain_directory(parent)?;}else{plain_directory(parent)?;}
        fs::create_dir(path).map_err(|e|format!("cannot create {}: {e}",path.display()))?;
    }
    plain_directory(path)
}
#[cfg(unix)]
struct InstallLock(PathBuf);
#[cfg(unix)]
impl Drop for InstallLock{fn drop(&mut self){let _=fs::remove_dir(&self.0);}}
#[cfg(unix)]
fn install_lock(prefix:&Path)->Result<InstallLock,String>{
    ensure_plain_directory(prefix)?;
    let path=prefix.join(".wang-install.lock");
    fs::create_dir(&path).map_err(|e|format!("installation lock {} unavailable: {e}",path.display()))?;
    Ok(InstallLock(path))
}
#[cfg(windows)]
fn install_lock(prefix:&Path)->Result<fs::File,String>{
    use std::os::windows::fs::OpenOptionsExt;
    ensure_plain_directory(prefix)?;
    let path=prefix.join(".wang-activation.lock");
    if entry_exists(&path)?{plain_file(&path)?;}
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    let file=fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)
        .map_err(|e|format!("installation lock {} unavailable: {e}",path.display()))?;
    let meta=file.metadata().map_err(|e|e.to_string())?;
    if !meta.is_file()||redirected(&meta){return Err("refusing redirected installation lock".into());}
    Ok(file)
}

// Exclusive creation, not guessed-name cleanup. Drop only the directory this
// process created. Cooperating installers share the same prefix lock.
struct OwnedStage{path:PathBuf,active:bool}
impl OwnedStage{
    fn new(parent:&Path,role:&str)->Result<Self,String>{
        use std::sync::atomic::{AtomicU64,Ordering};
        static NEXT:AtomicU64=AtomicU64::new(0);
        for _ in 0..64{
            let path=parent.join(format!(".wang-{role}-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&path){
                Ok(())=>return Ok(Self{path,active:true}),
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
                Err(e)=>return Err(format!("cannot create owned stage {}: {e}",path.display())),
            }
        }
        Err("cannot allocate exclusive Wang staging directory".into())
    }
}
impl Drop for OwnedStage{fn drop(&mut self){if self.active{let _=fs::remove_dir_all(&self.path);}}}

fn owned_version(versions:&Path,target:&Path)->Result<(),String>{
    plain_directory(versions)?;
    if target.parent()!=Some(versions) || target.file_name().and_then(|name|name.to_str()).and_then(|name|name.strip_prefix('v')).is_none_or(|name|normalize_version(name).as_deref()!=Ok(name)){
        return Err("refusing version outside exact managed versions directory".into());
    }
    plain_directory(target)?;
    plain_file(&target.join(if cfg!(windows){"wang.exe"}else{"wang"}))
}
#[cfg(windows)]
fn junction_tag(path:&Path)->Result<(),String>{
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FileAttributeTagInfo,GetFileInformationByHandleEx,FILE_ATTRIBUTE_TAG_INFO,FILE_ATTRIBUTE_DIRECTORY,FILE_ATTRIBUTE_REPARSE_POINT,FILE_READ_ATTRIBUTES,FILE_FLAG_BACKUP_SEMANTICS,FILE_FLAG_OPEN_REPARSE_POINT,FILE_SHARE_READ,FILE_SHARE_WRITE,FILE_SHARE_DELETE};
    let file=fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).share_mode(FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT).open(path).map_err(|e|e.to_string())?;
    let mut info=FILE_ATTRIBUTE_TAG_INFO::default();
    // Microsoft IO_REPARSE_TAG_MOUNT_POINT; accept junctions only.
    const MOUNT_POINT:u32=0xa0000003;
    if unsafe{GetFileInformationByHandleEx(file.as_raw_handle(),FileAttributeTagInfo,(&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),std::mem::size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32)}==0{
        return Err(io::Error::last_os_error().to_string());
    }
    if info.ReparseTag!=MOUNT_POINT||info.FileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)!=(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT){
        return Err("refusing non-junction current link".into());
    }
    Ok(())
}
#[cfg(windows)]
fn windows_local_key(path:&Path)->Result<Vec<u16>,String>{
    use std::os::windows::ffi::OsStrExt;
    let mut wide=path.as_os_str().encode_wide().collect::<Vec<_>>();
    if wide.starts_with(&[92,92,63,92])||wide.starts_with(&[92,63,63,92]){wide.drain(..4);}
    if wide.len()<3||!matches!(wide[0],65..=90|97..=122)||wide[1]!=58||wide[2]!=92{
        return Err("refusing nonlocal junction target".into());
    }
    if (97..=122).contains(&wide[0]){wide[0]-=32;}
    Ok(wide)
}
#[cfg(windows)]
fn system_tool(name:&str)->Result<PathBuf,String>{
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer=[0u16;260];
    let n=unsafe{GetSystemDirectoryW(buffer.as_mut_ptr(),buffer.len() as u32)}as usize;
    if n==0||n>=buffer.len(){return Err("cannot locate fixed Windows system directory".into());}
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..n])).join(name))
}
fn owned_current(prefix:&Path)->Result<Option<PathBuf>,String>{
    let current=prefix.join("current");
    if !entry_exists(&current)?{return Ok(None);}
    let meta=fs::symlink_metadata(&current).map_err(|e|e.to_string())?;
    if !redirected(&meta){return Err(format!("refusing to replace non-symlink {}",current.display()));}
    let raw=fs::read_link(&current).map_err(|e|format!("cannot read current link: {e}"))?;
    // Windows junction paths may carry the canonical extended-path prefix.
    // Canonicalize the actual destination, then require exact managed direct
    // directory identity; reject relative/outside redirects on Unix.
    #[cfg(unix)]
    {if !raw.is_absolute(){return Err("refusing foreign current link".into());}owned_version(&prefix.join("versions"),&raw)?;Ok(Some(raw))}
    #[cfg(windows)]
    {
        junction_tag(&current)?;
        let versions_dir=prefix.join("versions");plain_directory(&versions_dir)?;
        let actual=fs::canonicalize(&current).map_err(|e|format!("cannot resolve current link: {e}"))?;
        let versions=fs::canonicalize(versions_dir).map_err(|e|e.to_string())?;
        owned_version(&versions,&actual)?;
        if windows_local_key(&raw)?!=windows_local_key(&actual)?{return Err("refusing redirected junction target".into());}
        Ok(Some(actual))
    }
}
fn activate_version(prefix:&Path,version:&str)->Result<(),String>{
    let versions=prefix.join("versions");
    let target=versions.join(format!("v{version}"));
    owned_version(&versions,&target)?;
    verify_installed_receipt(&target,version)?;
    let current=prefix.join("current");
    let prior=owned_current(prefix)?;
    let stage=OwnedStage::new(prefix,"current")?;
    let next=stage.path.join("next");
    #[cfg(unix)]
    {
        let _=prior;
        std::os::unix::fs::symlink(&target,&next).map_err(|e|format!("cannot create staging link: {e}"))?;
        fs::rename(&next,&current).map_err(|e|format!("cannot activate v{version}: {e}"))
    }
    #[cfg(windows)]
    {
        run_cmd(&["/C","mklink","/J"],&next,&target)?;
        let backup=stage.path.join("prior");
        if prior.is_some(){
            if let Err(e)=fs::rename(&current,&backup){
                let _=remove_junction(&next);
                return Err(format!("cannot stage previous current link: {e}"));
            }
        }
        if let Err(e)=fs::rename(&next,&current){
            if prior.is_some(){
                if let Err(restore)=fs::rename(&backup,&current){
                    // Preserve the only known rollback link for explicit repair.
                    std::mem::forget(stage);
                    return Err(format!("activation failed: {e}; rollback failed: {restore}; prior link at {}",backup.display()));
                }
            }
            let _=remove_junction(&next);
            return Err(format!("cannot activate v{version}: {e}"));
        }
        if prior.is_some(){if let Err(e)=remove_junction(&backup){std::mem::forget(stage);eprintln!("activated v{version}; prior link cleanup failed: {e}");}}
        Ok(())
    }
}

#[cfg(windows)]
fn run_cmd(prefix_args: &[&str], destination: &Path, target: &Path) -> Result<(), String> {
    for path in [destination,target]{
        if path.to_string_lossy().chars().any(|c|matches!(c,'%'|'&'|'|'|'<'|'>'|'^'|'!'|'"'|'\r'|'\n')){
            return Err("unsafe character in junction path".into());
        }
    }
    let status = std::process::Command::new(system_tool("cmd.exe")?)
        .args(["/D","/V:OFF"]).args(prefix_args)
        .arg(destination)
        .arg(target)
        .status()
        .map_err(|e| format!("cannot run cmd: {e}"))?;
    if !status.success() {
        return Err(format!("mklink failed for {}", destination.display()));
    }
    Ok(())
}

#[cfg(windows)]
fn remove_junction(path:&Path)->Result<(),String>{
    if !entry_exists(path)?{return Ok(());}
    junction_tag(path)?;
    fs::remove_dir(path).map_err(|e|format!("cannot remove owned junction {}: {e}",path.display()))
}

fn host_target() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-musl"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-musl"
    } else {
        "unsupported"
    }
}

fn asset_suffix() -> &'static str {
    if cfg!(windows) { "msi" } else { "tar.gz" }
}

fn resolve_artifact(
    requested: &str,
    target: &str,
    source_dir: Option<&Path>,
) -> Result<(String, String, Vec<u8>), String> {
    if target == "unsupported" {
        return Err("unsupported host platform for managed updates".into());
    }
    if let Some(root) = source_dir {
        let root = if root.is_absolute() {
            root.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|e| format!("cannot read current directory: {e}"))?
                .join(root)
        };
        plain_directory(&root)?;
        let version = if requested == "latest" {
            let raw=String::from_utf8(read_local_bounded(&root.join("latest"),128)?)
                .map_err(|_|"latest version is not UTF-8")?;
            normalize_version(&raw)?
        } else {
            normalize_version(requested)?
        };
        let release_dir = root.join(format!("v{version}"));
        let asset_name = format!("wang-{version}-{target}.{}", asset_suffix());
        plain_directory(&release_dir)?;
        let asset=read_local_bounded(&release_dir.join(&asset_name),MAX_ARCHIVE)?;
        let sums=String::from_utf8(read_local_bounded(&release_dir.join("SHA256SUMS"),MAX_SUMS)?)
            .map_err(|_|"SHA256SUMS is not UTF-8")?;
        verify_checksum(&asset_name, &asset, &sums)?;
        return Ok((version, asset_name, asset));
    }
    let api = std::env::var("WANG_RELEASE_API").unwrap_or_else(|_| RELEASE_API.to_owned());
    let url = if requested == "latest" {
        format!("{api}/latest")
    } else {
        let version = normalize_version(requested)?;
        format!("{api}/tags/v{version}")
    };
    let body = if api == RELEASE_API {
        // Metadata requests may carry credentials. Never follow a redirect.
        let github = ureq::AgentBuilder::new().redirects(0).build();
        let mut request = github.get(&url);
        for (name, value) in http_headers(&url) {
            request = request.set(&name, &value);
        }
        match request.call() {
            Ok(response) if response.status() == 200 => {
                let bytes = read_limited(response, &url, 2 * 1024 * 1024)?;
                String::from_utf8(bytes).map_err(|_| "release metadata is not UTF-8".to_owned())?
            }
            Err(ureq::Error::Status(403 | 429, _)) => {
                // Public versioned assets stay available when an anonymous
                // API quota is exhausted. Never recover from invalid metadata.
                let version = if requested == "latest" {
                    let response = github.head("https://github.com/neko233-com/wang-lang/releases/latest")
                        .set("User-Agent", "wang-updater")
                        .call()
                        .map_err(|e| format!("cannot resolve latest Wang release: {e}"))?;
                    stable_redirect(response.status(), response.header("Location").unwrap_or(""))?
                } else {
                    stable_version(&normalize_version(requested)?)?
                };
                let name = format!("wang-{version}-{target}.{}", asset_suffix());
                let base = format!("{RELEASE_DOWNLOAD}/v{version}");
                return checked_download(&version, &name, &format!("{base}/SHA256SUMS"), &format!("{base}/{name}"));
            }
            Ok(response) => return Err(format!("unexpected metadata status {}", response.status())),
            Err(error) => return Err(format!("cannot read Wang release metadata: {error}")),
        }
    } else {
        http_get_text(&url, 2 * 1024 * 1024)?
    };
    let release: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("invalid release metadata: {e}"))?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or_else(|| "release metadata has no tag_name".to_owned())?;
    let version = normalize_version(tag)?;
    if requested != "latest" && normalize_version(requested)? != version {
        return Err(format!("requested {requested}, release metadata returned {tag}"));
    }
    if api == RELEASE_API && (tag != format!("v{version}")
        || release["draft"].as_bool() != Some(false)
        || (requested == "latest" && release["prerelease"].as_bool() != Some(false))) {
        return Err("expected a published Wang release with the requested tag".into());
    }
    let asset_name = format!("wang-{version}-{target}.{}", asset_suffix());
    let assets = release["assets"]
        .as_array()
        .ok_or_else(|| "release metadata has no assets".to_owned())?;
    let url_for = |name: &str| -> Result<String, String> {
        let mut matching = assets.iter().filter(|asset| asset["name"].as_str() == Some(name));
        let url = matching.next()
            .and_then(|asset| asset["browser_download_url"].as_str())
            .ok_or_else(|| format!("release v{version} has no asset {name}"))?;
        if matching.next().is_some() {
            return Err(format!("ambiguous release asset {name}"));
        }
        if api == RELEASE_API && url != format!("{RELEASE_DOWNLOAD}/v{version}/{name}") {
            return Err(format!("unexpected release asset URL for {name}"));
        }
        Ok(url.to_owned())
    };
    let sums_url = url_for("SHA256SUMS")?;
    let asset_url = url_for(&asset_name)?;
    checked_download(&version, &asset_name, &sums_url, &asset_url)
}

fn checked_download(
    version: &str,
    name: &str,
    sums_url: &str,
    asset_url: &str,
) -> Result<(String, String, Vec<u8>), String> {
    let sums = http_get_text(sums_url, MAX_SUMS)?;
    let asset = http_get_bytes(asset_url, MAX_ARCHIVE)?;
    verify_checksum(name, &asset, &sums)?;
    Ok((version.to_owned(), name.to_owned(), asset))
}

fn stable_version(value: &str) -> Result<String, String> {
    if value.len() <= 78 && value.split('.').count() == 3 && value.split('.').all(|part| {
        !part.is_empty() && (part.len() == 1 || !part.starts_with('0'))
            && part.bytes().all(|b| b.is_ascii_digit())
    }) {
        return Ok(value.to_owned());
    }
    Err("expected a stable Wang release version X.Y.Z".into())
}

fn stable_redirect(status: u16, location: &str) -> Result<String, String> {
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        if let Some(version) = location.strip_prefix("https://github.com/neko233-com/wang-lang/releases/tag/v") {
            return stable_version(version);
        }
    }
    Err("expected a redirect to an official Wang release tag".into())
}

const RELEASE_API: &str = "https://api.github.com/repos/neko233-com/wang-lang/releases";
const RELEASE_DOWNLOAD: &str = "https://github.com/neko233-com/wang-lang/releases/download";

fn official_metadata(url: &str) -> bool {
    let Some(suffix) = url.strip_prefix(RELEASE_API) else { return false };
    suffix == "/latest" || suffix.strip_prefix("/tags/v").is_some_and(|version| {
        normalize_version(version).is_ok_and(|v| v == version)
    })
}

fn http_headers(url: &str) -> Vec<(String, String)> {
    let mut headers = vec![
        ("User-Agent".to_owned(), "wang-updater".to_owned()),
        ("Accept".to_owned(), "application/vnd.github+json".to_owned()),
    ];
    // Only the direct official metadata request may use API authentication.
    // Public assets, custom endpoints and every proxy must remain anonymous.
    if official_metadata(url) {
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            if !token.trim().is_empty() {
                headers.push(("Authorization".to_owned(), format!("Bearer {}", token.trim())));
            }
        }
    }
    headers
}

fn mirror_urls(url: &str) -> Vec<String> {
    match std::env::var("WANG_MIRROR").ok().as_deref() {
        Some("github") => vec![url.to_owned()],
        Some("ghfast") => vec![format!("https://ghfast.top/{url}")],
        Some("ghproxy") => vec![format!("https://gh-proxy.com/{url}")],
        _ => vec![
            url.to_owned(),
            format!("https://ghfast.top/{url}"),
            format!("https://gh-proxy.com/{url}"),
        ],
    }
}

fn http_get_text(url: &str, limit: u64) -> Result<String, String> {
    let bytes = http_get_bytes(url, limit)?;
    String::from_utf8(bytes).map_err(|_| format!("response from {url} is not UTF-8"))
}

fn read_bounded(mut reader:impl Read,limit:u64)->Result<Vec<u8>,String>{
    let limit=usize::try_from(limit).map_err(|_|"release size limit exceeds address space")?;
    let mut bytes=Vec::new();
    let mut buffer=[0u8;32768];
    loop{
        let remaining=limit.checked_sub(bytes.len()).ok_or("release size limit exceeded")?;
        // Ask for at most the remaining bytes plus one sentinel, no growing
        // destination until the read is checked against the logical cap.
        let request=remaining.saturating_add(1).min(buffer.len());
        let n=match reader.read(&mut buffer[..request]){Ok(n)=>n,Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,Err(e)=>return Err(e.to_string())};
        if n==0{return Ok(bytes);}
        if n>remaining{return Err(format!("release input exceeds {limit} bytes"));}
        let needed=bytes.len().checked_add(n).ok_or("release byte size overflow")?;
        if needed>bytes.capacity(){
            let reserve=bytes.capacity().saturating_mul(2).max(needed).min(limit);
            bytes.try_reserve_exact(reserve-bytes.len()).map_err(|_|"cannot reserve bounded release input")?;
        }
        bytes.extend_from_slice(&buffer[..n]);
    }
}
fn read_limited(response:ureq::Response,url:&str,limit:u64)->Result<Vec<u8>,String>{
    read_bounded(response.into_reader(),limit).map_err(|e|format!("cannot read {url}: {e}"))
}

fn http_get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut last_error = String::new();
    // Fetch the inventory and checksums directly. A download mirror may
    // transport a public binary but cannot supply the digest that approves it.
    let candidates = if url.starts_with(RELEASE_DOWNLOAD) && !url.ends_with("/SHA256SUMS") {
        mirror_urls(url)
    } else {
        vec![url.to_owned()]
    };
    for candidate in candidates {
        let mut request = ureq::get(&candidate);
        for (name, value) in http_headers(&candidate) {
            request = request.set(&name, &value);
        }
        match request.call() {
            Ok(response) if response.status() == 200 => return read_limited(response, &candidate, limit),
            Ok(response) => last_error = format!("{candidate}: HTTP {}", response.status()),
            Err(error) => last_error = format!("{candidate}: {error}"),
        }
    }
    Err(format!("download failed: {last_error}"))
}

fn verify_checksum(asset_name: &str, bytes: &[u8], sums: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let mut expected = None;
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(raw)) = (parts.next(), parts.next()) else { continue };
        let name = raw.strip_prefix('*').unwrap_or(raw);
        if name != asset_name { continue; }
        if parts.next().is_some() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("invalid SHA256SUMS entry for {asset_name}"));
        }
        let digest = hash.to_ascii_lowercase();
        if expected.as_ref().is_some_and(|first| first != &digest) {
            return Err(format!("conflicting SHA256SUMS entries for {asset_name}"));
        }
        expected = Some(digest);
    }
    let expected = expected.ok_or_else(|| format!("SHA256SUMS has no entry for {asset_name}"))?;
    let actual = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if expected != actual {
        return Err(format!(
            "SHA256 mismatch for {asset_name}: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

fn read_local_bounded(path:&Path,limit:u64)->Result<Vec<u8>,String>{
    plain_file(path)?;
    let file=fs::File::open(path).map_err(|e|format!("cannot read {}: {e}",path.display()))?;
    if file.metadata().map_err(|e|e.to_string())?.len()>limit{return Err(format!("{} exceeds size limit",path.display()));}
    read_bounded(file,limit).map_err(|e|format!("cannot read {}: {e}",path.display()))
}
fn file_sha256(path:&Path)->Result<String,String>{
    use sha2::{Digest,Sha256};
    plain_file(path)?;
    let mut file=fs::File::open(path).map_err(|e|e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len()>MAX_ARCHIVE*2{return Err("payload file exceeds size limit".into());}
    let mut hash=Sha256::new();let mut buffer=[0u8;32768];let mut remain=MAX_ARCHIVE*2;
    loop{
        let n=file.read(&mut buffer).map_err(|e|e.to_string())?;
        if n==0{break;}
        remain=remain.checked_sub(n as u64).ok_or("payload file exceeds size limit")?;
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}",hash.finalize()))
}
fn publish_new_directory(from:&Path,to:&Path)->io::Result<()>{
    #[cfg(any(target_os="linux",target_os="macos"))]
    {
        use std::{ffi::CString,os::unix::ffi::OsStrExt};
        let convert=|p:&Path|CString::new(p.as_os_str().as_bytes()).map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,"NUL path"));
        let a=convert(from)?;let b=convert(to)?;
        #[cfg(target_os="macos")]
        let status=unsafe{libc::renamex_np(a.as_ptr(),b.as_ptr(),libc::RENAME_EXCL)};
        #[cfg(target_os="linux")]
        let status=unsafe{libc::syscall(libc::SYS_renameat2,libc::AT_FDCWD as libc::c_long,a.as_ptr(),libc::AT_FDCWD as libc::c_long,b.as_ptr(),libc::RENAME_NOREPLACE as libc::c_long)};
        if status!=0{return Err(io::Error::last_os_error());}Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
        let convert=|p:&Path|->io::Result<Vec<u16>>{let mut w=p.as_os_str().encode_wide().collect::<Vec<_>>();if w.contains(&0){return Err(io::Error::new(io::ErrorKind::InvalidInput,"NUL path"));}w.push(0);Ok(w)};
        let a=convert(from)?;let b=convert(to)?;
        if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0)}==0{Err(io::Error::last_os_error())}else{Ok(())}
    }
    #[cfg(not(any(windows,target_os="macos",target_os="linux")))]
    {let _=(from,to);Err(io::Error::new(io::ErrorKind::Unsupported,"unsupported desktop publication"))}
}
fn expected_payload_names()->(&'static str,&'static str){
    (if cfg!(windows){"wang.exe"}else{"wang"},if cfg!(windows){"wang_host.dll"}else if cfg!(target_os="macos"){"libwang_host.dylib"}else{"libwang_host.so"})
}
fn verified_generation_inventory(path:&Path,exe:&str,host:&str,host_present:bool)->Result<(),String>{
    let mut count=0usize;
    for entry in fs::read_dir(path).map_err(|e|e.to_string())?{
        let entry=entry.map_err(|e|e.to_string())?;
        let name=entry.file_name();if name!=exe&&name!=".wang-release-receipt"&&!(host_present&&name==host){
            return Err(format!("unexpected immutable version entry {}",entry.path().display()));
        }
        plain_file(&entry.path())?;count+=1;
    }
    if count!=2+usize::from(host_present){return Err("incomplete immutable version directory".into());}Ok(())
}
fn verify_installed_receipt(path:&Path,version:&str)->Result<(),String>{
    let receipt_path=path.join(".wang-release-receipt");
    if !entry_exists(&receipt_path)?{
        // Explicit local rollback can select a receipt-less old version. No
        // same-release verification is implied; install_release never accepts it.
        return Ok(());
    }
    let receipt=read_local_bounded(&receipt_path,4096)?;
    let text=std::str::from_utf8(&receipt).map_err(|_|"invalid installed receipt UTF-8")?;
    let rows=text.lines().collect::<Vec<_>>();
    let archive_sha=rows.get(3).and_then(|s|s.strip_prefix("archive-sha256=")).filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))).ok_or("invalid installed archive digest")?;
    let (exe,host)=expected_payload_names();
    let exe_sha=file_sha256(&path.join(exe))?;
    let host_present=entry_exists(&path.join(host))?;
    let host_sha=if host_present{file_sha256(&path.join(host))?}else{"absent".into()};
    verified_generation_inventory(path,exe,host,host_present)?;
    let expected=format!("wang-release/1\ntag=v{version}\ntarget={}\narchive-sha256={archive_sha}\n{exe}={exe_sha}\n{host}={host_sha}\n",host_target());
    if receipt!=expected.as_bytes(){return Err("installed generation receipt/file hash mismatch".into());}Ok(())
}
fn install_release(prefix:&Path,version:&str,asset_name:&str,bytes:&[u8])->Result<(),String>{
    use sha2::{Digest,Sha256};
    let _lock=install_lock(prefix)?;
    let versions=prefix.join("versions");ensure_plain_directory(&versions)?;
    // A foreign current link cannot even create a new managed generation.
    owned_current(prefix)?;
    let final_dir=versions.join(format!("v{version}"));
    let (exe,host)=expected_payload_names();
    let mut stage=OwnedStage::new(&versions,"publish")?;
    if asset_name.ends_with(".tar.gz")&&!cfg!(windows){
        extract_tar_gz(bytes,&stage.path,host)?;
    }else if asset_name.ends_with(".msi")&&cfg!(windows){
        let extract=OwnedStage::new(&versions,"msi")?;
        extract_msi(bytes,&extract.path)?;
        for name in [exe,host]{
            let file=extract.path.join(name);plain_file(&file)?;
            fs::copy(&file,stage.path.join(name)).map_err(|e|e.to_string())?;
        }
    }else{return Err(format!("unsupported release asset {asset_name}"));}
    plain_file(&stage.path.join(exe))?;
    #[cfg(unix)]
    {use std::os::unix::fs::PermissionsExt;fs::set_permissions(stage.path.join(exe),fs::Permissions::from_mode(0o755)).map_err(|e|e.to_string())?;}
    let archive_sha=format!("{:x}",Sha256::digest(bytes));
    let exe_sha=file_sha256(&stage.path.join(exe))?;
    let host_present=entry_exists(&stage.path.join(host))?;
    let host_sha=if host_present{file_sha256(&stage.path.join(host))?}else{"absent".into()};
    let receipt=format!("wang-release/1\ntag=v{version}\ntarget={}\narchive-sha256={archive_sha}\n{exe}={exe_sha}\n{host}={host_sha}\n",host_target());
    fs::write(stage.path.join(".wang-release-receipt"),receipt.as_bytes()).map_err(|e|e.to_string())?;
    if entry_exists(&final_dir)?{
        owned_version(&versions,&final_dir)?;
        verified_generation_inventory(&final_dir,exe,host,host_present)?;
        if read_local_bounded(&final_dir.join(".wang-release-receipt"),4096)?!=receipt.as_bytes()||
            file_sha256(&final_dir.join(exe))?!=exe_sha||
            entry_exists(&final_dir.join(host))?!=host_present||
            (host_present&&file_sha256(&final_dir.join(host))?!=host_sha){
            return Err("existing version differs from the verified generation; refusing overwrite".into());
        }
    }else{
        publish_new_directory(&stage.path,&final_dir).map_err(|e|format!("cannot publish {}: {e}",final_dir.display()))?;
        stage.active=false;
    }
    activate_version(prefix,version)
}

// Exact official flat USTAR payload; stream decompression into exclusive
// files. No long-name/PAX redirection, symlink, duplicate or unexpected entry.
// The release builder emits this format even on BSD tar.
fn extract_tar_gz(bytes:&[u8],dest:&Path,host:&str)->Result<(),String>{
    let mut decoder=flate2::bufread::GzDecoder::new(bytes);
    let mut total=0u64;let mut seen_bin=false;let mut seen_host=false;
    let mut header=[0u8;512];
    let cap=MAX_ARCHIVE*2;
    loop{
        decoder.read_exact(&mut header).map_err(|e|format!("invalid gzip/tar header: {e}"))?;
        total=total.checked_add(512).filter(|n|*n<=cap).ok_or("decompressed archive exceeds size limit")?;
        if header.iter().all(|b|*b==0){
            decoder.read_exact(&mut header).map_err(|_|"truncated tar end")?;
            total=total.checked_add(512).filter(|n|*n<=cap).ok_or("decompressed archive exceeds size limit")?;
            if !header.iter().all(|b|*b==0){return Err("invalid tar end".into());}
            loop{
                let n=decoder.read(&mut header).map_err(|e|format!("invalid gzip trailer: {e}"))?;
                if n==0{break;}
                total=total.checked_add(n as u64).filter(|n|*n<=cap).ok_or("decompressed archive exceeds size limit")?;
                if header[..n].iter().any(|b|*b!=0){return Err("unexpected trailing tar data".into());}
            }
            if !decoder.into_inner().is_empty(){return Err("unexpected trailing gzip data".into());}
            return if seen_bin{Ok(())}else{Err("archive has no wang".into())};
        }
        let stored=parse_octal(&header[148..156]).ok_or("invalid tar checksum")?;
        let actual:u64=header.iter().enumerate().map(|(i,b)|if (148..156).contains(&i){32}else{u64::from(*b)}).sum();
        if stored!=actual||&header[257..263]!=b"ustar\0"||!header[345..500].iter().all(|b|*b==0)||
            !matches!(header[156],0|b'0')||!header[157..257].iter().all(|b|*b==0){return Err("unexpected non-regular or non-USTAR release entry".into());}
        let name=cstr(&header[..100]);
        let seen=if name=="wang"{&mut seen_bin}else if name==host{&mut seen_host}else{return Err(format!("unexpected tar member {name}"));};
        if *seen{return Err(format!("duplicate tar member {name}"));}*seen=true;
        let size=parse_octal(&header[124..136]).filter(|n|*n>0).ok_or("invalid tar member size")?;
        let padded=size.checked_add(511).map(|n|n/512*512).ok_or("tar size overflow")?;
        total=total.checked_add(padded).filter(|n|*n<=cap).ok_or("decompressed archive exceeds size limit")?;
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(dest.join(&name)).map_err(|e|e.to_string())?;
        let copied=io::copy(&mut (&mut decoder).take(size),&mut file).map_err(|e|e.to_string())?;
        if copied!=size{return Err("truncated tar member".into());}
        let pad=(padded-size)as usize;decoder.read_exact(&mut header[..pad]).map_err(|_|"truncated tar padding")?;
        if header[..pad].iter().any(|b|*b!=0){return Err("invalid tar padding".into());}
    }
}
fn cstr(bytes:&[u8])->String{let end=bytes.iter().position(|b|*b==0).unwrap_or(bytes.len());String::from_utf8_lossy(&bytes[..end]).into_owned()}
fn parse_octal(bytes:&[u8])->Option<u64>{let text=cstr(bytes);let text=text.trim();if text.is_empty(){Some(0)}else{u64::from_str_radix(text,8).ok()}}

#[cfg(windows)]
fn extract_msi(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let msi = dest.join("release.msi");
    fs::write(&msi, bytes).map_err(|e| format!("cannot write staging MSI: {e}"))?;
    let extract = dest.join("msi-extract");
    fs::create_dir_all(&extract).map_err(|e| format!("cannot create MSI extract dir: {e}"))?;
    let status = std::process::Command::new(system_tool("msiexec.exe")?)
        .args(["/a"])
        .arg(&msi)
        .args(["/qn"])
        .arg(format!("TARGETDIR={}", extract.display()))
        .status()
        .map_err(|e| format!("cannot run msiexec: {e}"))?;
    if !status.success() {
        return Err(format!("msiexec /a failed with status {status}"));
    }
    let parent=extract.join("Languages");plain_directory(&parent)?;
    let payload=parent.join("wang");plain_directory(&payload)?;
    for name in ["wang.exe","wang_host.dll"]{
        let path=payload.join(name);plain_file(&path)?;
        fs::copy(&path,dest.join(name)).map_err(|e|e.to_string())?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn extract_msi(_bytes: &[u8], _dest: &Path) -> Result<(), String> {
    Err("MSI release assets are only supported on Windows".into())
}

#[cfg(test)]
mod release_tests {
    use super::*;

    #[cfg(any(target_os="macos",target_os="linux",target_os="windows"))]
    #[test]
    fn no_replace_directory_never_overwrites_even_an_empty_incumbent(){
        let scratch=OwnedStage::new(&std::env::temp_dir(),"no-replace-test").unwrap();
        let from=scratch.path.join("candidate");let to=scratch.path.join("incumbent");
        fs::create_dir(&from).unwrap();fs::create_dir(&to).unwrap();
        fs::write(from.join("marker"),b"candidate").unwrap();
        assert!(publish_new_directory(&from,&to).is_err());
        assert!(from.join("marker").is_file());assert_eq!(fs::read_dir(&to).unwrap().count(),0);
        fs::remove_dir(&to).unwrap();publish_new_directory(&from,&to).unwrap();
        assert_eq!(fs::read(to.join("marker")).unwrap(),b"candidate");
        assert!(!from.exists());
    }

    #[test]
    fn bounded_release_input_checks_before_growth(){
        assert_eq!(read_bounded(&b"abc"[..],3).unwrap(),b"abc");
        assert_eq!(read_bounded(&b""[..],0).unwrap(),b"");
        assert!(read_bounded(&b"abcd"[..],3).is_err());
        assert!(read_bounded(&b"x"[..],0).is_err());
        assert!(read_bounded(io::repeat(0).take(65),64).is_err());
    }

    #[test]
    fn authenticate_only_the_official_release_metadata() {
        assert!(official_metadata(&format!("{RELEASE_API}/latest")));
        assert!(official_metadata(&format!("{RELEASE_API}/tags/v1.0.10")));
        for url in [
            format!("https://ghfast.top/{RELEASE_API}/latest"),
            format!("{RELEASE_DOWNLOAD}/v1.0.10/SHA256SUMS"),
            format!("{RELEASE_API}.other/latest"),
            format!("{RELEASE_API}/tags/v1.0.10/elsewhere"),
            "https://example.org/releases/latest".to_owned(),
        ] {
            assert!(!official_metadata(&url), "{url}");
            assert!(http_headers(&url).iter().all(|(name, _)| name != "Authorization"));
        }
    }

    #[test]
    fn rate_limit_resolution_only_accepts_official_stable_tags() {
        let base = "https://github.com/neko233-com/wang-lang/releases/tag/v";
        assert_eq!(stable_redirect(302, &format!("{base}1.0.10")).unwrap(), "1.0.10");
        assert!(stable_redirect(200, &format!("{base}1.0.10")).is_err());
        assert!(stable_redirect(302, "https://example.org/releases/tag/v1.0.10").is_err());
        for bad in ["", "1.", "1..0", "1.0.01", "1.0.10-beta", "1.0.10/../2", "1.0.10?x", "1.0.10\n"] {
            assert!(stable_redirect(302, &format!("{base}{bad}")).is_err());
        }
    }

    #[test]
    fn require_consistent_exact_release_hashes() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let check = |s: &str| verify_checksum("wang.tar.gz", b"abc", s);
        let valid = format!("{hash}  wang.tar.gz\r\n");
        assert!(check(&valid).is_ok());
        assert!(check(&format!("{valid}{} *wang.tar.gz", hash.to_uppercase())).is_ok());
        assert!(check(&format!("{hash}  wang.tar.gz.old")).is_err());
        assert!(check(&format!("{valid}{}  wang.tar.gz", "0".repeat(64))).is_err());
        assert!(check(&format!("{valid}invalid  wang.tar.gz")).is_err());
        assert!(check(&format!("{hash}  wang.tar.gz extra")).is_err());
        assert!(check(&format!("{hash}  **wang.tar.gz")).is_err());
    }
}
