//! Explicit, repository-scoped credentials for isolated Git HTTPS acquisition.
use std::process::Command;

pub(super) const FILE_ENV: &str = "WANG_GIT_HTTPS_AUTH_FILE";
const INVALID: &str = "E_GIT_AUTH_CONFIG: expected an owned private regular auth file with unique exact HTTPS repository scopes and Basic/Bearer values";
#[cfg(not(unix))]
const UNSUPPORTED: &str = "E_GIT_AUTH_CONFIG: credential file ownership is not yet verifiable on this platform";

/// Reject credential-bearing URLs without quoting any part of them.
pub(super) fn reject_https_credentials(origin: &str) -> Result<(), String> {
    if let Some(url) = origin.strip_prefix("https://") {
        let host = url.split('/').next().unwrap_or_default();
        if host.is_empty() || host.contains('@') || host.contains('%')
            || origin.bytes().any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace()
                || matches!(byte, b'?' | b'#' | b'\\'))
        {
            return Err("E_GIT_ORIGIN: HTTPS Git origin must be credential-free and cannot contain query, fragment or control characters".into());
        }
    }
    Ok(())
}

fn scoped_origin(origin: &str) -> bool {
    if origin.len() > 2048 || reject_https_credentials(origin).is_err() { return false; }
    let Some((host, path)) = origin.strip_prefix("https://").and_then(|value| value.split_once('/')) else { return false; };
    let host = if let Some((hostname, port)) = host.split_once(':') {
        if port.is_empty() || port.len() > 5 || !port.bytes().all(|byte| byte.is_ascii_digit())
            || !port.parse::<u16>().is_ok_and(|value| value != 0) { return false; }
        hostname
    } else { host };
    !host.is_empty() && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != ".."
            && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)))
}

fn header_value(value: &str) -> bool {
    if value.len() > 4096 { return false; }
    let Some((scheme, token)) = value.split_once(' ') else { return false; };
    !token.is_empty() && match scheme {
        "Basic" => token.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte)),
        "Bearer" => token.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/=".contains(&byte)),
        _ => false,
    }
}

/// File consists of alternating credential-free exact URL and authorization
/// value lines. Parse all entries before selecting one; never reveal them in errors.
fn select<'a>(text: &'a str, origin: &str) -> Result<Option<&'a str>, String> {
    let mut lines = text.lines();
    let mut scopes = std::collections::BTreeSet::new();
    let mut found = None;
    while let Some(scope) = lines.next() {
        let value = lines.next().ok_or(INVALID)?;
        if scopes.len() >= 64 || !scoped_origin(scope) || !header_value(value) || !scopes.insert(scope) {
            return Err(INVALID.into());
        }
        if scope == origin { found = Some(value); }
    }
    if scopes.is_empty() { return Err(INVALID.into()); }
    Ok(found)
}

#[cfg(unix)]
fn read_file(path: &std::path::Path) -> Result<String, String> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    const MAX_BYTES: u64 = 64 * 1024;
    // No final symlink following and don't block on a FIFO/device before
    // inspecting the opened object. Require effective-user ownership and 0600.
    if !path.is_absolute() || !std::fs::symlink_metadata(path).map_err(|_| INVALID)?.is_file() {
        return Err(INVALID.into());
    }
    let file = std::fs::OpenOptions::new().read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path).map_err(|_| INVALID)?;
    let meta = file.metadata().map_err(|_| INVALID)?;
    if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o7777 != 0o600 || meta.len() > MAX_BYTES
    { return Err(INVALID.into()); }
    let mut text = String::new();
    file.take(MAX_BYTES + 1).read_to_string(&mut text).map_err(|_| INVALID)?;
    if text.len() as u64 > MAX_BYTES { return Err(INVALID.into()); }
    Ok(text)
}

#[cfg(not(unix))]
fn read_file(_path: &std::path::Path) -> Result<String, String> {
    Err(UNSUPPORTED.into())
}

/// This only gives the matching network child its one URL-scoped header.
/// Never pass the secret in argv or persist it as repository configuration.
pub(super) fn configure(command: &mut Command, origin: &str) -> Result<(), String> {
    let Some(path) = std::env::var_os(FILE_ENV) else { return Ok(()); };
    if !origin.starts_with("https://") { return Ok(()); }
    let text = read_file(std::path::Path::new(&path))?;
    if let Some(value) = select(&text, origin)? {
        command.env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", format!("http.{origin}.extraHeader"))
            .env("GIT_CONFIG_VALUE_0", format!("Authorization: {value}"))
            .arg("-c").arg(format!("http.{origin}.followRedirects=false"))
            .arg("-c").arg(format!("http.{origin}.sslVerify=true"));
    }
    Ok(())
}
