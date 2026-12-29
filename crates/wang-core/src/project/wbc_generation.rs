//! Private bounded generation publication for the local WBC build session.
//! All new directory/file writes and the no-replace commit are relative to
//! held ordinary directory descriptors. No path-based rename fallback.
//! The caller's explicit local package is a trusted source boundary.
use crate::project::LocalWorkspaceRoot;
use sha2::{Digest, Sha256};
use std::{
    ffi::{CStr, CString},
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

const MAX_ARCHIVE: usize = 32 * 1024 * 1024;
const MAX_PACK: usize = 2 * 1024 * 1024;
const MAX_TOTAL: usize = 64 * 1024 * 1024;
const MAX_GENERATIONS: u8 = 8;
const MAX_READSET_FILE: u64 = 16 * 1024 * 1024;
const ARCHIVE: &CStr = c"program.wanglib";
const PACK: &CStr = c"program.pack.json";
const NAMES: [&CStr; 2] = [ARCHIVE, PACK];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Identity(u64, u64);
fn id(m: &fs::Metadata) -> Identity {
    Identity(m.dev(), m.ino())
}

fn refused() -> io::Error {
    io::Error::other("local WBC generation publication refused")
}
fn cv(result: libc::c_int) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn stat_at(parent: &File, name: &CStr) -> io::Result<Option<libc::stat>> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: ordinary held directory, NUL-terminated child, valid output.
    let code = unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if code == 0 {
        Ok(Some(unsafe { stat.assume_init() }))
    } else {
        let e = io::Error::last_os_error();
        if e.kind() == io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(e)
        }
    }
}
fn id_at(parent: &File, name: &CStr, dir: bool) -> io::Result<Option<Identity>> {
    stat_at(parent, name)?
        .map(|m| {
            let wanted = if dir { libc::S_IFDIR } else { libc::S_IFREG };
            if m.st_mode & libc::S_IFMT != wanted {
                return Err(refused());
            }
            Ok(Identity(m.st_dev as u64, m.st_ino as u64))
        })
        .transpose()
}
fn open_dir_at(parent: &File, name: &CStr) -> io::Result<File> {
    // SAFETY: path is a validated literal relative child, no symlink following.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata()?;
    if !meta.is_dir() || id_at(parent, name, true)? != Some(id(&meta)) {
        return Err(refused());
    }
    Ok(file)
}
fn create_dir_at(parent: &File, name: &CStr) -> io::Result<File> {
    // SAFETY: same held descriptor and validated child only. Exclusive mkdir.
    cv(unsafe { libc::mkdirat(parent.as_raw_fd(), name.as_ptr(), 0o700) })?;
    open_dir_at(parent, name)
}
fn remove_directory(parent: &File, name: &CStr, identity: Identity) -> io::Result<()> {
    if id_at(parent, name, true)? != Some(identity) {
        return Err(refused());
    }
    cv(unsafe { libc::unlinkat(parent.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR) })
}
fn create_file_at(parent: &File, name: &CStr) -> io::Result<File> {
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_CREAT | libc::O_EXCL | libc::O_RDWR | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600 as libc::c_uint,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn rename_exclusive(parent: &File, from: &CStr, to: &CStr) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn renameatx_np(
                oldfd: libc::c_int,
                old: *const libc::c_char,
                newfd: libc::c_int,
                new: *const libc::c_char,
                flags: libc::c_uint,
            ) -> libc::c_int;
        }
        const RENAME_EXCL: libc::c_uint = 4;
        // SAFETY: both child names are C strings; same held parent FD; no replacement.
        cv(unsafe {
            renameatx_np(
                parent.as_raw_fd(),
                from.as_ptr(),
                parent.as_raw_fd(),
                to.as_ptr(),
                RENAME_EXCL,
            )
        })
    }
    #[cfg(target_os = "linux")]
    {
        const RENAME_NOREPLACE: libc::c_uint = 1;
        // SAFETY: kernel renameat2, same held parent; no overwrite fallback.
        let result = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                parent.as_raw_fd() as libc::c_long,
                from.as_ptr(),
                parent.as_raw_fd() as libc::c_long,
                to.as_ptr(),
                RENAME_NOREPLACE as libc::c_long,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

fn exact_children(dir: &File) -> io::Result<()> {
    let fd = unsafe { libc::fcntl(dir.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let stream = unsafe { libc::fdopendir(fd) };
    if stream.is_null() {
        let e = io::Error::last_os_error();
        unsafe {
            libc::close(fd);
        }
        return Err(e);
    }
    struct ReadDir(*mut libc::DIR);
    impl Drop for ReadDir {
        fn drop(&mut self) {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
    let guard = ReadDir(stream);
    unsafe {
        libc::rewinddir(guard.0);
    }
    let mut found = [false; 2];
    loop {
        // SAFETY: referenced errno belongs to this calling thread.
        #[cfg(target_os = "macos")]
        let errno = unsafe { libc::__error() };
        #[cfg(target_os = "linux")]
        let errno = unsafe { libc::__errno_location() };
        unsafe {
            *errno = 0;
        }
        let entry = unsafe { libc::readdir(guard.0) };
        if entry.is_null() {
            if unsafe { *errno } != 0 {
                return Err(io::Error::last_os_error());
            }
            break;
        }
        // SAFETY: readdir returns one live NUL-terminated d_name until next call.
        let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
        if name == c"." || name == c".." {
            continue;
        }
        let Some(index) = NAMES.iter().position(|n| *n == name) else {
            return Err(refused());
        };
        if found[index] {
            return Err(refused());
        }
        found[index] = true;
    }
    if found == [true, true] {
        Ok(())
    } else {
        Err(refused())
    }
}

struct Artifact {
    file: File,
    id: Identity,
    digest: [u8; 32],
    bytes: usize,
}
impl Artifact {
    fn verify(&mut self, dir: &File, name: &CStr) -> io::Result<()> {
        let meta = self.file.metadata()?;
        if !meta.is_file()
            || meta.mode() & 0o222 != 0
            || id(&meta) != self.id
            || meta.len() != self.bytes as u64
            || id_at(dir, name, false)? != Some(self.id)
        {
            return Err(refused());
        }
        self.file.seek(SeekFrom::Start(0))?;
        let mut read = (&self.file).take(self.bytes as u64 + 1);
        let mut hash = Sha256::new();
        let count = io::copy(&mut read, &mut hash)?;
        if count != self.bytes as u64
            || <[u8; 32]>::from(hash.finalize()) != self.digest
            || id_at(dir, name, false)? != Some(self.id)
        {
            return Err(refused());
        }
        Ok(())
    }
}

struct Stage<'a> {
    parent: &'a File,
    name: CString,
    dir: File,
    identity: Identity,
    owned: [Option<Identity>; 2],
    published: bool,
}
impl<'a> Stage<'a> {
    fn new(parent: &'a File) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..16 {
            let name = CString::new(format!(
                ".wang-wbc-stage-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ))
            .map_err(|_| refused())?;
            match create_dir_at(parent, &name) {
                Ok(dir) => {
                    let identity = id(&dir.metadata()?);
                    return Ok(Self {
                        parent,
                        name,
                        dir,
                        identity,
                        owned: [None, None],
                        published: false,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(refused())
    }
    fn write(&mut self, index: usize, bytes: &[u8]) -> io::Result<Artifact> {
        let name = NAMES[index];
        let mut file = create_file_at(&self.dir, name)?;
        let meta = file.metadata()?;
        if !meta.is_file() || id_at(&self.dir, name, false)? != Some(id(&meta)) {
            return Err(refused());
        }
        let identity = id(&meta);
        self.owned[index] = Some(identity);
        file.write_all(bytes)?;
        file.sync_all()?;
        file.set_permissions(Permissions::from_mode(0o400))?;
        let digest = Sha256::digest(bytes).into();
        let mut artifact = Artifact {
            file,
            id: identity,
            digest,
            bytes: bytes.len(),
        };
        artifact.verify(&self.dir, name)?;
        Ok(artifact)
    }
    fn commit(
        &mut self,
        target: &CStr,
        archive: &mut Artifact,
        pack: &mut Artifact,
        confirm: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        if id_at(self.parent, &self.name, true)? != Some(self.identity) {
            return Err(refused());
        }
        // Freeze accidental writes to the complete pair before the single rename.
        self.dir.set_permissions(Permissions::from_mode(0o500))?;
        exact_children(&self.dir)?;
        archive.verify(&self.dir, ARCHIVE)?;
        pack.verify(&self.dir, PACK)?;
        confirm()?;
        if id_at(self.parent, &self.name, true)? != Some(self.identity) {
            return Err(refused());
        }
        rename_exclusive(self.parent, &self.name, target)?;
        // Never remove a committed generation, even if later verification fails.
        self.published = true;
        if id_at(self.parent, target, true)? != Some(self.identity) {
            return Err(refused());
        }
        Ok(())
    }
}
impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if self.published {
            return;
        }
        let clean = (|| -> io::Result<()> {
            if id_at(self.parent, &self.name, true)? != Some(self.identity) {
                return Err(refused());
            }
            self.dir.set_permissions(Permissions::from_mode(0o700))?;
            for (name, observed) in NAMES.iter().zip(self.owned) {
                if let Some(identity) = observed {
                    if id_at(&self.dir, name, false)? != Some(identity) {
                        return Err(refused());
                    }
                    cv(unsafe { libc::unlinkat(self.dir.as_raw_fd(), name.as_ptr(), 0) })?;
                }
            }
            remove_directory(self.parent, &self.name, self.identity)
        })();
        if clean.is_err() {
            eprintln!("[wang] WBC publication scratch retained: owned identity or empty-directory cleanup could not be proven");
        }
    }
}

fn publication_bytes(archive: usize, pack: usize, total: usize) -> Option<usize> {
    if archive == 0 || archive > MAX_ARCHIVE || pack == 0 || pack > MAX_PACK {
        return None;
    }
    total
        .checked_add(archive)?
        .checked_add(pack)
        .filter(|size| *size <= MAX_TOTAL)
}

/// Internal CLI publication receipt, not an execution or hot-update authority.
#[doc(hidden)]
pub struct WbcGenerationReceipt {
    pub generation: String,
    pub image_sha256: [u8; 32],
    pub pack_sha256: [u8; 32],
    pub image_bytes: usize,
    pub pack_bytes: usize,
}

/// One bounded session, one newly created output root and immutable generations.
/// No existing user output is read, replaced or recursively deleted.
#[doc(hidden)]
pub struct WbcGenerationPublisher {
    root: File,
    root_path: PathBuf,
    root_id: Identity,
    leaf: CString,
    output: Option<File>,
    output_id: Option<Identity>,
    next: u8,
    total: usize,
    blocked: bool,
}
impl WbcGenerationPublisher {
    pub fn new(root: &LocalWorkspaceRoot, leaf: &Path) -> io::Result<Self> {
        let name = leaf
            .to_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 64
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            })
            .ok_or_else(refused)?;
        root.admit_direct_child(leaf).map_err(|_| refused())?;
        let leaf = CString::new(name).map_err(|_| refused())?;
        let path = root.path().to_owned();
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)?;
        let meta = file.metadata()?;
        let root_id = id(&meta);
        if !meta.is_dir() || stat_at(&file, &leaf)?.is_some() {
            return Err(refused());
        }
        let this = Self {
            root: file,
            root_path: path,
            root_id,
            leaf,
            output: None,
            output_id: None,
            next: 1,
            total: 0,
            blocked: false,
        };
        this.check_root()?;
        Ok(this)
    }
    fn check_root(&self) -> io::Result<()> {
        let m = fs::symlink_metadata(&self.root_path)?;
        if !m.file_type().is_dir()
            || id(&m) != self.root_id
            || self.root_path.canonicalize()? != self.root_path
        {
            return Err(refused());
        }
        Ok(())
    }
    fn check_output(&self) -> io::Result<()> {
        self.check_root()?;
        if let Some(identity) = self.output_id {
            if id_at(&self.root, &self.leaf, true)? != Some(identity) {
                return Err(refused());
            }
        } else if stat_at(&self.root, &self.leaf)?.is_some() {
            return Err(refused());
        }
        Ok(())
    }
    fn ensure_output(&mut self) -> io::Result<()> {
        self.check_output()?;
        if self.output.is_none() {
            let output = create_dir_at(&self.root, &self.leaf)?;
            let identity = id(&output.metadata()?);
            self.output = Some(output);
            self.output_id = Some(identity);
            self.check_output()?;
        }
        Ok(())
    }
    /// Read one exact admitted local input relative to the same held package
    /// root, never through a replaced path or source symlink. The only
    /// successful absence is the final leaf; callers compare consumed absence.
    pub(crate) fn read_consumed(&self, path: &Path) -> io::Result<Option<[u8; 32]>> {
        self.check_root()?;
        let relative = path.strip_prefix(&self.root_path).map_err(|_| refused())?;
        let mut names = Vec::new();
        for component in relative.components() {
            let std::path::Component::Normal(name) = component else {
                return Err(refused());
            };
            names.push(CString::new(name.as_bytes()).map_err(|_| refused())?);
        }
        let (leaf, parents) = names.split_last().ok_or_else(refused)?;
        let mut chain = vec![self.root.try_clone()?];
        for parent in parents {
            let child = open_dir_at(chain.last().ok_or_else(refused)?, parent)?;
            chain.push(child);
        }
        let verify_chain = || -> io::Result<()> {
            for (index, parent) in parents.iter().enumerate() {
                let child_id = id(&chain[index + 1].metadata()?);
                if id_at(&chain[index], parent, true)? != Some(child_id) {
                    return Err(refused());
                }
            }
            self.check_root()
        };
        let directory = chain.last().ok_or_else(refused)?;
        let Some(expected) = id_at(directory, leaf, false)? else {
            verify_chain()?;
            return Ok(None);
        };
        let fd = unsafe {
            libc::openat(
                directory.as_raw_fd(),
                leaf.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file.metadata()?;
        let identity = id(&meta);
        if !meta.is_file()
            || identity != expected
            || meta.len() > MAX_READSET_FILE
            || id_at(directory, leaf, false)? != Some(identity)
        {
            return Err(refused());
        }
        let mut input = (&file).take(MAX_READSET_FILE + 1);
        let mut hash = Sha256::new();
        let count = io::copy(&mut input, &mut hash)?;
        let after = file.metadata()?;
        if count != meta.len()
            || id(&after) != identity
            || after.len() != meta.len()
            || after.mtime() != meta.mtime()
            || after.mtime_nsec() != meta.mtime_nsec()
            || after.ctime() != meta.ctime()
            || after.ctime_nsec() != meta.ctime_nsec()
            || id_at(directory, leaf, false)? != Some(identity)
        {
            return Err(refused());
        }
        verify_chain()?;
        Ok(Some(hash.finalize().into()))
    }
    pub fn publish_checked(
        &mut self,
        archive: &[u8],
        pack: &[u8],
        readset: &crate::driver::LocalWbcReadset,
    ) -> io::Result<WbcGenerationReceipt> {
        self.publish_impl(archive, pack, Some(readset))
    }
    #[cfg(test)]
    fn publish(&mut self, archive: &[u8], pack: &[u8]) -> io::Result<WbcGenerationReceipt> {
        self.publish_impl(archive, pack, None)
    }
    fn publish_impl(
        &mut self,
        archive: &[u8],
        pack: &[u8],
        readset: Option<&crate::driver::LocalWbcReadset>,
    ) -> io::Result<WbcGenerationReceipt> {
        let total = publication_bytes(archive.len(), pack.len(), self.total).ok_or_else(refused)?;
        if self.blocked || self.next > MAX_GENERATIONS {
            return Err(refused());
        }
        let result = self.publish_inner(archive, pack, readset);
        match result {
            Ok(receipt) => {
                self.total = total;
                self.next += 1;
                Ok(receipt)
            }
            // An independently changed source snapshot is recoverable, not
            // permission to publish it or permanently block later valid input.
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Err(error),
            Err(error) => {
                self.blocked = true;
                Err(error)
            }
        }
    }
    fn publish_inner(
        &mut self,
        archive: &[u8],
        pack: &[u8],
        readset: Option<&crate::driver::LocalWbcReadset>,
    ) -> io::Result<WbcGenerationReceipt> {
        self.ensure_output()?;
        let output = self.output.as_ref().ok_or_else(refused)?;
        let generation = format!("generation-{:04}", self.next);
        let name = CString::new(generation.as_str()).map_err(|_| refused())?;
        let mut stage = Stage::new(output)?;
        let mut image = stage.write(0, archive)?;
        let mut manifest = stage.write(1, pack)?;
        self.check_output()?;
        stage.commit(&name, &mut image, &mut manifest, || {
            self.check_output()?;
            if let Some(readset) = readset {
                readset.verify_current(self).map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::Interrupted,
                        "checked artifact readset changed",
                    )
                })?;
            }
            Ok(())
        })?;
        self.check_output()?;
        Ok(WbcGenerationReceipt {
            generation,
            image_sha256: image.digest,
            pack_sha256: manifest.digest,
            image_bytes: image.bytes,
            pack_bytes: manifest.bytes,
        })
    }
}
impl Drop for WbcGenerationPublisher {
    fn drop(&mut self) {
        if self.next == 1 {
            if let Some(identity) = self.output_id {
                let _ = remove_directory(&self.root, &self.leaf, identity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            for _ in 0..16 {
                let p = std::env::temp_dir().join(format!(
                    "wang-wbc-generation-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&p) {
                    Ok(()) => return Self(p),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(e) => panic!("{e}"),
                }
            }
            panic!("no scratch");
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            // Test fixture exclusively owns this root. Restore readonly test
            // directory mode only on the two exact known generations/slots.
            for leaf in ["out", "moved"] {
                let d = self.0.join(leaf).join("generation-0001");
                if fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_dir()) {
                    let _ = fs::set_permissions(d, Permissions::from_mode(0o700));
                }
            }
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn exclusive_atomic_pair_collision_and_owned_cleanup() {
        let t = Temp::new();
        let root = LocalWorkspaceRoot::open(&t.0).unwrap();
        let mut p = WbcGenerationPublisher::new(&root, Path::new("out")).unwrap();
        let base = root.path().join("out");
        assert!(!base.exists());
        let one = p.publish(b"image", b"pack").unwrap();
        assert_eq!(one.generation, "generation-0001");
        let first = base.join(&one.generation);
        assert_eq!(fs::read(first.join("program.wanglib")).unwrap(), b"image");
        assert_eq!(fs::read(first.join("program.pack.json")).unwrap(), b"pack");
        assert_eq!(one.image_sha256, <[u8; 32]>::from(Sha256::digest(b"image")));
        let conflict = base.join("generation-0002");
        fs::create_dir(&conflict).unwrap();
        fs::write(conflict.join("keep"), b"prior").unwrap();
        assert!(p.publish(b"new", b"new pack").is_err());
        assert_eq!(fs::read(conflict.join("keep")).unwrap(), b"prior");
        assert_eq!(fs::read(first.join("program.wanglib")).unwrap(), b"image");
        assert_eq!(fs::read_dir(&base).unwrap().count(), 2);
    }
    #[test]
    fn held_output_redirect_and_bounds_refuse() {
        assert!(publication_bytes(MAX_ARCHIVE + 1, 1, 0).is_none());
        assert!(publication_bytes(1, MAX_PACK + 1, 0).is_none());
        assert!(publication_bytes(1, 1, MAX_TOTAL - 1).is_none());
        let t = Temp::new();
        let root = LocalWorkspaceRoot::open(&t.0).unwrap();
        let mut p = WbcGenerationPublisher::new(&root, Path::new("out")).unwrap();
        p.publish(b"image", b"pack").unwrap();
        fs::rename(root.path().join("out"), root.path().join("moved")).unwrap();
        fs::create_dir(root.path().join("outside")).unwrap();
        std::os::unix::fs::symlink(root.path().join("outside"), root.path().join("out")).unwrap();
        assert!(p.publish(b"new", b"pack").is_err());
        assert_eq!(
            fs::read_dir(root.path().join("outside")).unwrap().count(),
            0
        );
        assert_eq!(
            fs::read(root.path().join("moved/generation-0001/program.wanglib")).unwrap(),
            b"image"
        );
    }
    #[test]
    fn graph_schema_origin_is_the_consumed_manifest_not_live_path() {
        use crate::hybrid::build::build_lib2_checked_local;
        use crate::wanglib::ArchiveTarget;
        let t = Temp::new();
        let root = LocalWorkspaceRoot::open(&t.0).unwrap();
        let manifest = root.path().join("wang.toml");
        let config = |namespace: &str| {
            format!("[package]\nname='held-origin'\nentry='Lib.wang'\nstable_id='{namespace}'\n")
        };
        fs::write(&manifest, config("game.old")).unwrap();
        fs::write(
            root.path().join("Leaf.wang"),
            r#"@WangSchema(id="leaf",version=1)
pub class Leaf{@WangField(id=1) hp:int;}"#,
        )
        .unwrap();
        fs::write(
            root.path().join("Lib.wang"),
            r#"import "Leaf.wang" as Leaf;
@WangSchema(id="state",version=1)
class State{@WangField(id=1) child:Leaf.Leaf;@WangField(id=2) items:List<Leaf.Leaf>;}
hot var state:State=new State{child:new Leaf.Leaf{hp:3},items:List.New()};
hot var items:List<Leaf.Leaf> = List.New();
@WangRecord(id="actor",version=1) class SaveActor{@WangField(id=1) hp:int;}
@WangRecord(id="save",version=1) class Save{@WangField(id=1) actor:SaveActor;}
var saved:Save=new Save{actor:new SaveActor{hp:5}};
pub fn Probe()->int{return state.child.hp;}"#,
        )
        .unwrap();

        let mut publisher = WbcGenerationPublisher::new(&root, Path::new("out")).unwrap();
        let mut checker = crate::driver::SourceWatchSession::local_only_with_body_replay();
        let old = checker
            .build_explicit_local_wbc_package(&root, None)
            .unwrap();
        let observed = checker.checked_local_wbc_snapshot(&root, &old).unwrap();
        let (old_image, old_bytes, _) =
            build_lib2_checked_local(&old, &observed, ArchiveTarget::Server).unwrap();
        assert_eq!(old_image.schema_identities.len(), 4);
        assert!(old_image
            .schema_identities
            .iter()
            .all(|s| s.package_namespace == "game.old"));
        assert_eq!(
            old_image.schema_type_map.as_ref().unwrap().namespace,
            "game.old"
        );
        assert!(!old_image.hot_graph_globals.is_empty());
        fs::write(&manifest, config("game.new")).unwrap();
        let (old_again, after_edit, _) =
            build_lib2_checked_local(&old, &observed, ArchiveTarget::Server).unwrap();
        assert!(old_again
            .schema_identities
            .iter()
            .all(|s| s.package_namespace == "game.old"));
        assert_eq!(
            old_again.schema_type_map.as_ref().unwrap().namespace,
            "game.old"
        );
        assert_eq!(old_bytes, after_edit);
        assert!(observed.verify_current(&publisher).is_err());
        assert!(publisher
            .publish_checked(&old_bytes, b"pack", &observed)
            .is_err());
        assert_eq!(fs::read_dir(root.path().join("out")).unwrap().count(), 0);
        let current = checker
            .build_explicit_local_wbc_package(&root, None)
            .unwrap();
        let fresh = checker.checked_local_wbc_snapshot(&root, &current).unwrap();
        assert_ne!(fresh.digest(), observed.digest());
        assert!(build_lib2_checked_local(&current, &observed, ArchiveTarget::Server).is_err());
        assert!(build_lib2_checked_local(&old, &fresh, ArchiveTarget::Server).is_err());
        let (new_image, new_bytes, _) =
            build_lib2_checked_local(&current, &fresh, ArchiveTarget::Server).unwrap();
        assert!(new_image
            .schema_identities
            .iter()
            .all(|s| s.package_namespace == "game.new"));
        assert_eq!(
            new_image.schema_type_map.as_ref().unwrap().namespace,
            "game.new"
        );
        assert_ne!(
            old_image.schema_identities[0].schema_id,
            new_image.schema_identities[0].schema_id
        );
        fresh.verify_current(&publisher).unwrap();
        publisher
            .publish_checked(&new_bytes, b"pack", &fresh)
            .unwrap();
    }
    #[test]
    fn held_readset_rejects_same_length_source_change_before_publish() {
        let t = Temp::new();
        let root = LocalWorkspaceRoot::open(&t.0).unwrap();
        let source = root.path().join("Lib.wang");
        fs::write(
            root.path().join("wang.toml"),
            "[package]\nname='held-input'\nentry='Lib.wang'\n",
        )
        .unwrap();
        fs::write(&source, "pub fn Probe()->int { return 1; }").unwrap();
        let mut publisher = WbcGenerationPublisher::new(&root, Path::new("out")).unwrap();
        let mut checker = crate::driver::SourceWatchSession::local_only_with_body_replay();
        let checked = checker
            .build_explicit_local_wbc_package(&root, None)
            .unwrap();
        let old = checker.checked_local_wbc_snapshot(&root, &checked).unwrap();
        old.verify_current(&publisher).unwrap();
        fs::write(root.path().join("wang.lock"), "version = 2\n").unwrap();
        assert!(old.verify_current(&publisher).is_err());
        fs::remove_file(root.path().join("wang.lock")).unwrap();
        old.verify_current(&publisher).unwrap();
        fs::write(&source, "pub fn Probe()->int { return 2; }").unwrap();
        assert!(old.verify_current(&publisher).is_err());
        assert!(!root.path().join("out").exists());
        let denied = publisher
            .publish_checked(b"image", b"pack", &old)
            .err()
            .unwrap();
        assert_eq!(denied.kind(), io::ErrorKind::Interrupted);
        assert_eq!(fs::read_dir(root.path().join("out")).unwrap().count(), 0);
        let current = checker
            .build_explicit_local_wbc_package(&root, None)
            .unwrap();
        let new = checker.checked_local_wbc_snapshot(&root, &current).unwrap();
        assert_ne!(old.digest(), new.digest());
        new.verify_current(&publisher).unwrap();
        assert_eq!(
            publisher
                .publish_checked(b"image", b"pack", &new)
                .unwrap()
                .generation,
            "generation-0001"
        );
        let outside = root.path().join("redirected.wang");
        fs::rename(&source, &outside).unwrap();
        std::os::unix::fs::symlink(&outside, &source).unwrap();
        assert!(new.verify_current(&publisher).is_err());
    }
}
