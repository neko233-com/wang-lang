//! Local CLI project edits. Ordinary directory custody and identity-checked
//! cleanup for cooperating callers; not a hostile concurrent filesystem sandbox.
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

fn error(message: &str, path: &Path) -> io::Error {
    io::Error::other(format!("{message}: {}", path.display()))
}
fn is_redirect(m: &Metadata) -> bool {
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        m.file_type().is_symlink() || m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))] { m.file_type().is_symlink() }
}
fn metadata(path: &Path) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) if is_redirect(&m) => Err(error("E_PROJECT_REDIRECT", path)),
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity(u64, u64);
fn identity(file: &File) -> io::Result<Identity> {
    let m = file.metadata()?;
    if is_redirect(&m) { return Err(io::Error::other("redirected handle")); }
    #[cfg(unix)] {
        use std::os::unix::fs::MetadataExt;
        Ok(Identity(m.dev(), m.ino()))
    }
    #[cfg(windows)] {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: both handles and fixed output storage remain live.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        if id == 0 { return Err(io::Error::other("unidentified file")); }
        Ok(Identity(u64::from(info.dwVolumeSerialNumber), id))
    }
    #[cfg(not(any(unix, windows)))] { Err(io::Error::other("local identity unsupported")) }
}
fn hold(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT};
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    }
    if metadata(path)?.is_none() { return Err(error("missing path", path)); }
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if is_redirect(&file.metadata()?) { return Err(error("E_PROJECT_REDIRECT", path)); }
    Ok(file)
}
fn ordinary_ancestor(path: &Path) -> io::Result<()> {
    for prefix in path.ancestors() {
        if prefix.as_os_str().is_empty() { continue; }
        // macOS system root aliases are known platform paths, not project redirects.
        #[cfg(target_os = "macos")]
        if prefix == Path::new("/tmp") || prefix == Path::new("/var") { continue; }
        if let Some(m) = metadata(prefix)? {
            if !m.is_dir() { return Err(error("not an ordinary directory", prefix)); }
        }
    }
    Ok(())
}
fn checked_root(path: &Path) -> io::Result<PathBuf> {
    let p = std::path::absolute(path)?;
    // Reject lexical traversal rather than interpreting it across redirects.
    if p.components().any(|c| c == Component::ParentDir) {
        return Err(error("E_PROJECT_REDIRECT: parent traversal", &p));
    }
    ordinary_ancestor(&p)?;
    let mut absent = Vec::new();
    let mut base = p.as_path();
    loop {
        #[cfg(target_os = "macos")]
        if base == Path::new("/tmp") || base == Path::new("/var") { break; }
        if metadata(base)?.is_some() { break; }
        absent.push(base.file_name().ok_or_else(|| error("no existing ancestor", &p))?);
        base = base.parent().ok_or_else(|| error("no existing ancestor", &p))?;
    }
    let mut root = base.canonicalize()?;
    for name in absent.into_iter().rev() { root.push(name); }
    ordinary_ancestor(&root)?;
    Ok(root)
}
struct Owned { path: PathBuf, id: Identity, dir: bool }
struct Transaction { owned: Vec<Owned>, committed: bool }
impl Drop for Transaction {
    fn drop(&mut self) {
        if self.committed { return; }
        for owned in self.owned.iter().rev() {
            let Some(parent) = owned.path.parent() else { continue };
            if ordinary_ancestor(parent).is_err() { continue; }
            if hold(&owned.path).and_then(|f| identity(&f)).ok() != Some(owned.id) { continue; }
            // Never remove a nonempty directory or recurse into any directory.
            if owned.dir { let _ = fs::remove_dir(&owned.path); }
            else { let _ = fs::remove_file(&owned.path); }
        }
    }
}
impl Transaction {
    fn new() -> Self { Self { owned: Vec::new(), committed: false } }
    fn remember(&mut self, path: &Path, file: &File, dir: bool) -> io::Result<()> {
        self.owned.push(Owned { path: path.to_owned(), id: identity(file)?, dir });
        Ok(())
    }
    fn directory(&mut self, path: &Path) -> io::Result<()> {
        let mut absent = Vec::new();
        let mut current = path;
        loop {
            match metadata(current)? {
                Some(m) if m.is_dir() => break,
                Some(_) => return Err(error("not a directory", current)),
                None => absent.push(current),
            }
            current = current.parent().ok_or_else(|| error("missing directory root", path))?;
        }
        for dir in absent.into_iter().rev() {
            ordinary_ancestor(dir.parent().ok_or_else(|| error("missing parent", dir))?)?;
            fs::create_dir(dir)?;
            let file = hold(dir)?;
            self.remember(dir, &file, true)?;
        }
        Ok(())
    }
    fn file(&mut self, path: &Path) -> io::Result<File> {
        let parent = path.parent().ok_or_else(|| error("missing parent", path))?;
        self.directory(parent)?;
        ordinary_ancestor(parent)?;
        let file = File::options().write(true).create_new(true).open(path)?;
        self.remember(path, &file, false)?;
        Ok(file)
    }
}
pub fn scaffold(path: &Path, files: &[(&str, &str)], allow_existing: bool) -> Result<(), String> {
    scaffold_inner(path, files, allow_existing, |_| Ok(())).map_err(|e| e.to_string())
}
fn scaffold_inner(path: &Path, files: &[(&str, &str)], allow_existing: bool,
                  mut before_write: impl FnMut(usize) -> io::Result<()>) -> io::Result<()> {
    let root = checked_root(path)?;
    if !allow_existing && metadata(&root)?.is_some() && fs::read_dir(&root)?.next().transpose()?.is_some() {
        return Err(error("E_PROJECT_CONFLICT: destination is not empty", &root));
    }
    // Check all slots, including historically generated lowercase spellings,
    // before even creating the root. Generated names are fixed in the CLI.
    for (rel, _) in files {
        let dest = root.join(rel);
        ordinary_ancestor(dest.parent().ok_or_else(|| error("missing parent", &dest))?)?;
        let old = root.join(rel.to_ascii_lowercase());
        for p in [&dest, &old] {
            if metadata(p)?.is_some() {
                return Err(error("E_PROJECT_CONFLICT: refusing to overwrite", p));
            }
        }
    }
    let mut txn = Transaction::new();
    for (i, (rel, data)) in files.iter().enumerate() {
        before_write(i)?;
        let mut file = txn.file(&root.join(rel))?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
    }
    txn.committed = true;
    Ok(())
}

fn bytes(path: &Path) -> io::Result<(File, Vec<u8>)> {
    let m = metadata(path)?.ok_or_else(|| error("missing manifest", path))?;
    if !m.is_file() { return Err(error("not an ordinary manifest", path)); }
    let mut file = hold(path)?;
    if !file.metadata()?.is_file() { return Err(error("not an ordinary manifest", path)); }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((file, bytes))
}
/// Cooperating writer lock and snapshot recheck. No claim of protection
/// against a hostile concurrent workspace owner changing arbitrary paths.
pub fn edit_manifest(path: &Path, edit: impl FnOnce(&str) -> Result<Option<String>, String>) -> Result<bool, String> {
    let run = || -> Result<bool, String> {
        let root = checked_root(path).map_err(|e| e.to_string())?;
        let scope = wang_core::project::LocalWorkspaceRoot::open(&root)?;
        let home = wang_core::manifest::wang_home();
        let home = checked_root(&home).map_err(|_| "E_PROJECT_SCOPE: cannot identify configured Wang home".to_owned())?;
        if root.starts_with(&home) || home.starts_with(&root) {
            return Err("E_PROJECT_SCOPE: shared Wang home is not a consumer project".into());
        }
        let manifest = scope.admit_direct_child(Path::new("wang.toml"))?;
        let lock = scope.admit_direct_child(Path::new(".wang-add.lock"))?;
        let stage = scope.admit_direct_child(Path::new(".wang-add.stage"))?;
        let mut txn = Transaction::new();
        let _writer = txn.file(&lock).map_err(|e| format!("E_PROJECT_WRITE_BUSY: {e}"))?;
        let (original, data) = bytes(&manifest).map_err(|e| e.to_string())?;
        let text = std::str::from_utf8(&data).map_err(|_| "invalid UTF-8 manifest".to_owned())?;
        let Some(replacement) = edit(text)? else { return Ok(false) };
        let mut file = txn.file(&stage).map_err(|e| e.to_string())?;
        file.write_all(replacement.as_bytes()).map_err(|e| e.to_string())?;
        file.set_permissions(original.metadata().map_err(|e| e.to_string())?.permissions()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        let (current, now) = bytes(&manifest).map_err(|e| e.to_string())?;
        if identity(&current).map_err(|e| e.to_string())? != identity(&original).map_err(|e| e.to_string())? || now != data {
            return Err("E_PROJECT_CONFLICT: manifest changed while preparing edit".into());
        }
        ordinary_ancestor(&root).map_err(|e| e.to_string())?;
        drop(current); drop(original); drop(file);
        fs::rename(&stage, &manifest).map_err(|e| format!("cannot publish manifest: {e}"))?;
        Ok(true)
    };
    run()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaffold_failure_cleans_only_own_paths() {
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!("wang-scaffold-rollback-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("keep"), b"keep").unwrap();
        let result = scaffold_inner(&root, &[("src/Main.wang", "ours"), ("wang.toml", "manifest")], true, |i| {
            if i == 1 { Err(io::Error::other("injected second-write failure")) } else { Ok(()) }
        });
        assert!(result.is_err());
        assert!(!root.join("src").exists() && !root.join("wang.toml").exists());
        assert_eq!(fs::read(root.join("keep")).unwrap(), b"keep");
        fs::remove_file(root.join("keep")).unwrap();
        fs::remove_dir(&root).unwrap();
    }
}
