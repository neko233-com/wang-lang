//! Managed Wang version updater and rollback.
//!
//! Layout matches the one-click installers: `<prefix>/versions/vX.Y.Z/`
//! contains the executable (and optional `wang_host` library), and
//! `<prefix>/current` is a symlink/junction to one installed version.
//! Updates stage into the prefix, verify SHA256SUMS, and only then publish a
//! new version and switch `current`; rollback never touches the network.

use std::fs;
use std::io::Read;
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
    if requested != "latest" {
        let version = normalize_version(requested)?;
        if installed_versions(&prefix)?.iter().any(|v| v == &version) {
            activate_version(&prefix, &version)?;
            println!("[wang] current -> v{version}");
            return Ok(());
        }
    }
    let target = host_target();
    let (version, asset_name, asset_bytes) = resolve_artifact(
        requested,
        target,
        options.source_dir.as_deref(),
    )?;
    install_release(&prefix, &version, &asset_name, &asset_bytes, &asset_name)?;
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
        if normalize_version(raw).is_err() || !entry.path().is_dir() {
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
    let current = prefix.join("current");
    let resolved = fs::canonicalize(&current).ok()?;
    let name = resolved.file_name()?.to_str()?;
    let version = name.strip_prefix('v')?;
    normalize_version(version).ok()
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
    activate_version(prefix, &target)?;
    println!("[wang] current -> v{target}");
    Ok(())
}

fn activate_version(prefix: &Path, version: &str) -> Result<(), String> {
    let target = prefix.join("versions").join(format!("v{version}"));
    let exe_name = if cfg!(windows) { "wang.exe" } else { "wang" };
    if !target.join(exe_name).is_file() {
        return Err(format!("version v{version} is missing {} under {}", exe_name, target.display()));
    }
    let current = prefix.join("current");
    if current.exists() || fs::symlink_metadata(&current).is_ok() {
        ensure_replaceable_link(&current)?;
    }
    #[cfg(unix)]
    {
        let stage = prefix.join(format!(".wang-current-next-{}", std::process::id()));
        let _ = fs::remove_file(&stage);
        std::os::unix::fs::symlink(&target, &stage)
            .map_err(|e| format!("cannot create staging link {}: {e}", stage.display()))?;
        if let Err(error) = fs::rename(&stage, &current) {
            let _ = fs::remove_file(&stage);
            return Err(format!("cannot activate v{version}: {error}"));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let stage = prefix.join(format!(".wang-current-next-{}", std::process::id()));
        let _ = remove_junction(&stage);
        run_cmd(&["/C", "mklink", "/J"], &stage, &target)?;
        let backup = prefix.join(format!(".wang-current-prior-{}", std::process::id()));
        let _ = remove_junction(&backup);
        let had_current = current.exists() || fs::symlink_metadata(&current).is_ok();
        if had_current {
            if let Err(error) = fs::rename(&current, &backup) {
                let _ = remove_junction(&stage);
                return Err(format!("cannot stage previous current link: {error}"));
            }
        }
        if let Err(error) = fs::rename(&stage, &current) {
            if had_current {
                let _ = fs::rename(&backup, &current);
            }
            let _ = remove_junction(&stage);
            return Err(format!("cannot activate v{version}: {error}"));
        }
        if had_current {
            let _ = remove_junction(&backup);
        }
        Ok(())
    }
}

#[cfg(unix)]
fn ensure_replaceable_link(current: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(current)
        .map_err(|e| format!("cannot inspect {}: {e}", current.display()))?;
    if !meta.file_type().is_symlink() {
        return Err(format!(
            "refusing to replace non-symlink {}", current.display()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn ensure_replaceable_link(current: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    let meta = fs::symlink_metadata(current)
        .map_err(|e| format!("cannot inspect {}: {e}", current.display()))?;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        return Err(format!("refusing to replace non-link {}", current.display()));
    }
    Ok(())
}

#[cfg(windows)]
fn run_cmd(prefix_args: &[&str], destination: &Path, target: &Path) -> Result<(), String> {
    let status = std::process::Command::new("cmd")
        .args(prefix_args)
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
fn remove_junction(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path).is_err() {
        return Ok(());
    }
    let status = std::process::Command::new("cmd")
        .args(["/C", "rmdir"])
        .arg(path)
        .status()
        .map_err(|e| format!("cannot run cmd: {e}"))?;
    if !status.success() {
        return Err(format!("cannot remove link {}", path.display()));
    }
    Ok(())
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
        let version = if requested == "latest" {
            let raw = fs::read_to_string(root.join("latest"))
                .map_err(|e| format!("cannot read latest version from {}: {e}", root.display()))?;
            normalize_version(&raw)?
        } else {
            normalize_version(requested)?
        };
        let release_dir = root.join(format!("v{version}"));
        let asset_name = format!("wang-{version}-{target}.{}", asset_suffix());
        let asset = fs::read(release_dir.join(&asset_name))
            .map_err(|e| format!("cannot read release asset {}: {e}", asset_name))?;
        let sums = fs::read_to_string(release_dir.join("SHA256SUMS"))
            .map_err(|e| format!("cannot read SHA256SUMS for v{version}: {e}"))?;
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
                    let response = github.head("https://github.com/neko233-com/wang-mig/releases/latest")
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
        if let Some(version) = location.strip_prefix("https://github.com/neko233-com/wang-mig/releases/tag/v") {
            return stable_version(version);
        }
    }
    Err("expected a redirect to an official Wang release tag".into())
}

const RELEASE_API: &str = "https://api.github.com/repos/neko233-com/wang-mig/releases";
const RELEASE_DOWNLOAD: &str = "https://github.com/neko233-com/wang-mig/releases/download";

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

fn read_limited(response: ureq::Response, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    response.into_reader().take(limit + 1).read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read {url}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("download from {url} exceeds {limit} bytes"));
    }
    Ok(bytes)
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

fn install_release(
    prefix: &Path,
    version: &str,
    asset_name: &str,
    bytes: &[u8],
    _original_name: &str,
) -> Result<(), String> {
    let versions = prefix.join("versions");
    fs::create_dir_all(&versions).map_err(|e| format!("cannot create {}: {e}", versions.display()))?;
    let final_dir = versions.join(format!("v{version}"));
    let exe_name = if cfg!(windows) { "wang.exe" } else { "wang" };
    if final_dir.join(exe_name).is_file() {
        activate_version(prefix, version)?;
        return Ok(());
    }
    let stage = versions.join(format!(".wang-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| format!("cannot create staging dir: {e}"))?;
    let result = (|| -> Result<(), String> {
        if asset_name.ends_with(".tar.gz") {
            extract_tar_gz(bytes, &stage)?;
        } else if cfg!(windows) && asset_name.ends_with(".msi") {
            extract_msi(bytes, &stage)?;
        } else {
            return Err(format!("unsupported release asset {asset_name}"));
        }
        let source_exe = find_file(&stage, exe_name)?
            .ok_or_else(|| format!("archive {asset_name} has no {exe_name}"))?;
        let final_stage = versions.join(format!(".wang-publish-{}", std::process::id()));
        let _ = fs::remove_dir_all(&final_stage);
        fs::create_dir_all(&final_stage).map_err(|e| format!("cannot create publish dir: {e}"))?;
        fs::copy(&source_exe, final_stage.join(exe_name))
            .map_err(|e| format!("cannot copy {exe_name}: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = final_stage.join(exe_name);
            let mut permissions = fs::metadata(&path).map_err(|e| e.to_string())?.permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&path, permissions).map_err(|e| e.to_string())?;
        }
        let host_names: &[&str] = if cfg!(windows) {
            &["wang_host.dll"]
        } else if cfg!(target_os = "macos") {
            &["libwang_host.dylib"]
        } else {
            &["libwang_host.so"]
        };
        for host in host_names {
            if let Some(found) = find_file(&stage, host)? {
                fs::copy(&found, final_stage.join(host))
                    .map_err(|e| format!("cannot copy {host}: {e}"))?;
            }
        }
        if final_dir.exists() {
            // A partial/unknown directory is never removed automatically.
            let _ = fs::remove_dir_all(&final_stage);
            return Err(format!(
                "version directory {} already exists without {exe_name}; refusing to overwrite",
                final_dir.display()
            ));
        }
        fs::rename(&final_stage, &final_dir).map_err(|e| {
            let _ = fs::remove_dir_all(&final_stage);
            format!("cannot publish {}: {e}", final_dir.display())
        })?;
        activate_version(prefix, version)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&stage);
    result
}

fn find_file(root: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut stack = vec![root.to_path_buf()];
    let mut found: Option<PathBuf> = None;
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
            let path = entry.path();
            let file_name = entry.file_name();
            if file_name == name && path.is_file() {
                if found.is_some() {
                    return Err(format!("archive contains multiple {name} files"));
                }
                found = Some(path);
            } else if path.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(found)
}

fn extract_tar_gz(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut decoder = flate2::read::GzDecoder::new(bytes);
    let mut archive = Vec::new();
    decoder
        .read_to_end(&mut archive)
        .map_err(|e| format!("invalid gzip archive: {e}"))?;
    if archive.len() > (MAX_ARCHIVE as usize) * 2 {
        return Err("decompressed archive is too large".into());
    }
    let mut offset = 0usize;
    let mut long_name: Option<String> = None;
    while offset + 512 <= archive.len() {
        let header = &archive[offset..offset + 512];
        if header.iter().all(|b| *b == 0) {
            break;
        }
        let raw_name = cstr(&header[0..100]);
        let prefix = cstr(&header[345..500]);
        let mut name = if prefix.is_empty() { raw_name } else { format!("{prefix}/{raw_name}") };
        let size = parse_octal(&header[124..136])
            .ok_or_else(|| "invalid tar entry size".to_owned())?;
        let typeflag = header[156];
        let data_start = offset + 512;
        let padded = ((size as usize + 511) / 512) * 512;
        let data_end = data_start
            .checked_add(padded)
            .ok_or_else(|| "tar entry size overflow".to_owned())?;
        if data_end > archive.len() {
            return Err("truncated tar archive".into());
        }
        if typeflag == b'L' {
            let content = &archive[data_start..data_start + size as usize];
            long_name = Some(String::from_utf8_lossy(content).trim_end_matches('\0').to_owned());
            offset = data_end;
            continue;
        }
        if typeflag == b'x' || typeflag == b'g' {
            // PAX extended headers: honor `path=` when present.
            let content = String::from_utf8_lossy(&archive[data_start..data_start + size as usize]);
            for record in content.split('\n') {
                if let Some(rest) = record.split_once(" path=").map(|(_, v)| v) {
                    long_name = Some(rest.to_owned());
                }
            }
            offset = data_end;
            continue;
        }
        if let Some(value) = long_name.take() {
            name = value;
        }
        let relative = sanitize_tar_path(&name)?;
        let target = dest.join(&relative);
        match typeflag {
            b'5' => {
                fs::create_dir_all(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
            }
            b'0' | 0 => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
                }
                fs::write(&target, &archive[data_start..data_start + size as usize])
                    .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
            }
            _ => {
                // Ignore metadata/symlink entries; release archives carry regular files only.
            }
        }
        offset = data_end;
    }
    Ok(())
}

fn cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn parse_octal(bytes: &[u8]) -> Option<u64> {
    let text = cstr(bytes);
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(text, 8).ok()
}

fn sanitize_tar_path(name: &str) -> Result<PathBuf, String> {
    let normalized = name.trim_start_matches("./");
    if normalized.is_empty() || normalized.starts_with('/') || normalized.contains('\\') {
        return Err(format!("unsafe tar path `{name}`"));
    }
    let mut path = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!("unsafe tar path `{name}`"));
        }
        path.push(part);
    }
    if path.as_os_str().is_empty() {
        return Err(format!("empty tar path `{name}`"));
    }
    Ok(path)
}

#[cfg(windows)]
fn extract_msi(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let msi = dest.join("release.msi");
    fs::write(&msi, bytes).map_err(|e| format!("cannot write staging MSI: {e}"))?;
    let extract = dest.join("msi-extract");
    fs::create_dir_all(&extract).map_err(|e| format!("cannot create MSI extract dir: {e}"))?;
    let status = std::process::Command::new("msiexec.exe")
        .args(["/a"])
        .arg(&msi)
        .args(["/qn"])
        .arg(format!("TARGETDIR={}", extract.display()))
        .status()
        .map_err(|e| format!("cannot run msiexec: {e}"))?;
    if !status.success() {
        return Err(format!("msiexec /a failed with status {status}"));
    }
    // Copy the extracted payload next to msi-extract so find_file sees it.
    let languages = extract.join("Languages").join("wang");
    if languages.is_dir() {
        for entry in fs::read_dir(&languages).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.path().is_file() {
                fs::copy(entry.path(), dest.join(entry.file_name())).map_err(|e| e.to_string())?;
            }
        }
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
        let base = "https://github.com/neko233-com/wang-mig/releases/tag/v";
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
