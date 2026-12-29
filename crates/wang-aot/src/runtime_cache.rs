//! Fresh per-invocation hosted C objects. A project-output receipt is not an
//! authority: never open, execute, update or delete any old .wang-aot object.
use crate::AotError;
use std::path::Path;

#[cfg(unix)]
mod posix {
    use super::*;
    use std::{
        ffi::{CStr, CString},
        fs::{self, File, Metadata, OpenOptions},
        io::{self, Write},
        os::fd::{AsRawFd, FromRawFd},
        os::unix::fs::{MetadataExt, OpenOptionsExt},
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };
    const MAX_OBJECT: u64 = 16 * 1024 * 1024;
    const SOURCE: &CStr = c"runtime.c";
    const ELF_OR_MACHO: &CStr = c"runtime.o";
    const COFF: &CStr = c"runtime.obj";
    const BATCH: &CStr = c"runtime.build.bat";
    fn refusal() -> io::Error {
        io::Error::other("fresh hosted runtime stage custody refused")
    }
    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "known private sticky hosted runtime stage unavailable",
        )
    }
    fn cv(code: libc::c_int) -> io::Result<()> {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    fn id(meta: &Metadata) -> (u64, u64) {
        (meta.dev(), meta.ino())
    }
    fn stat_at(parent: &File, name: &CStr) -> io::Result<libc::stat> {
        let mut out = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: held directory, NUL-terminated constant or owned literal leaf.
        cv(unsafe {
            libc::fstatat(
                parent.as_raw_fd(),
                name.as_ptr(),
                out.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        })?;
        Ok(unsafe { out.assume_init() })
    }
    fn same_at(parent: &File, name: &CStr, opened: &File, kind: libc::mode_t) -> io::Result<bool> {
        let current = stat_at(parent, name)?;
        Ok(current.st_mode & libc::S_IFMT == kind
            && (current.st_dev as u64, current.st_ino as u64) == id(&opened.metadata()?))
    }
    fn open_at(
        parent: &File,
        name: &CStr,
        flags: libc::c_int,
        mode: libc::mode_t,
    ) -> io::Result<File> {
        // SAFETY: same held ordinary fd/leaf; the returned fd is uniquely owned.
        let fd = unsafe {
            libc::openat(
                parent.as_raw_fd(),
                name.as_ptr(),
                flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                mode as libc::c_uint,
            )
        };
        if fd < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(unsafe { File::from_raw_fd(fd) })
        }
    }
    struct Stage {
        parent_path: PathBuf,
        parent: File,
        leaf: CString,
        directory: File,
        path: PathBuf,
    }
    impl Stage {
        fn reserve() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            #[cfg(target_os = "macos")]
            let root = Path::new("/private/tmp");
            #[cfg(not(target_os = "macos"))]
            let root = Path::new("/tmp");
            let parent = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(root)?;
            let pm = parent.metadata()?;
            if !pm.is_dir()
                || pm.mode() & 0o1000 == 0
                || pm.uid() != 0
                || !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && id(&m) == id(&pm))
            {
                return Err(unsupported());
            }
            for _ in 0..32 {
                let name = format!(
                    "wang-hosted-runtime-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                );
                let leaf = CString::new(name.as_str()).map_err(|_| refusal())?;
                // SAFETY: exclusive child creation in held sticky directory, owner-only.
                match cv(unsafe { libc::mkdirat(parent.as_raw_fd(), leaf.as_ptr(), 0o700) }) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
                // If custody cannot be proved after creation, preserve uncertain
                // filesystem state rather than delete a path we no longer own.
                let directory = open_at(&parent, &leaf, libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
                let stage = Self {
                    parent_path: root.to_owned(),
                    parent,
                    leaf,
                    directory,
                    path: root.join(name),
                };
                stage.require_current()?;
                return Ok(stage);
            }
            Err(unsupported())
        }
        fn require_current(&self) -> io::Result<()> {
            let pm = self.parent.metadata()?;
            let dm = self.directory.metadata()?;
            // SAFETY: geteuid has no parameters or side effects.
            let uid = unsafe { libc::geteuid() };
            if !pm.is_dir()
                || pm.uid() != 0
                || pm.mode() & 0o1000 == 0
                || !dm.is_dir()
                || dm.uid() != uid
                || dm.mode() & 0o7777 != 0o700
                || !fs::symlink_metadata(&self.parent_path)
                    .is_ok_and(|m| m.is_dir() && id(&m) == id(&pm))
                || !same_at(&self.parent, &self.leaf, &self.directory, libc::S_IFDIR)?
                || !fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_dir() && id(&m) == id(&dm))
            {
                return Err(refusal());
            }
            Ok(())
        }
        fn write_source(&self, source: &str) -> io::Result<()> {
            self.require_current()?;
            let mut file = open_at(
                &self.directory,
                SOURCE,
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
                0o600,
            )?;
            file.write_all(source.as_bytes())?;
            if !same_at(&self.directory, SOURCE, &file, libc::S_IFREG)? {
                return Err(refusal());
            }
            self.require_current()
        }
    }
    impl Drop for Stage {
        fn drop(&mut self) {
            if self.require_current().is_err() {
                return;
            }
            for name in [SOURCE, ELF_OR_MACHO, COFF, BATCH] {
                // SAFETY: exact known children of held owned private stage;
                // unlinkat never follows a symlink target.
                let _ = unsafe { libc::unlinkat(self.directory.as_raw_fd(), name.as_ptr(), 0) };
            }
            if self.require_current().is_ok() {
                // SAFETY: remove only this now-empty known stage; no recursion.
                let _ = unsafe {
                    libc::unlinkat(
                        self.parent.as_raw_fd(),
                        self.leaf.as_ptr(),
                        libc::AT_REMOVEDIR,
                    )
                };
            }
        }
    }
    pub(crate) struct FreshObject {
        stage: Stage,
        object: File,
        path: PathBuf,
        name: &'static CStr,
        stamp: (u64, u64, u64, i64, i64, i64, i64),
    }
    fn stamp(meta: &Metadata) -> (u64, u64, u64, i64, i64, i64, i64) {
        (
            meta.dev(),
            meta.ino(),
            meta.len(),
            meta.mtime(),
            meta.mtime_nsec(),
            meta.ctime(),
            meta.ctime_nsec(),
        )
    }
    impl FreshObject {
        pub(crate) fn path(&self) -> Result<&Path, AotError> {
            let valid = || -> io::Result<bool> {
                self.stage.require_current()?;
                let metadata = self.object.metadata()?;
                Ok(metadata.is_file()
                    && metadata.nlink() == 1
                    && metadata.uid() == unsafe { libc::geteuid() }
                    && metadata.mode() & 0o022 == 0
                    && stamp(&metadata) == self.stamp
                    && same_at(
                        &self.stage.directory,
                        self.name,
                        &self.object,
                        libc::S_IFREG,
                    )?
                    && fs::symlink_metadata(&self.path)
                        .is_ok_and(|m| m.is_file() && stamp(&m) == self.stamp))
            };
            if !valid().unwrap_or(false) {
                return Err(AotError::config(
                    "fresh hosted runtime object custody changed",
                ));
            }
            Ok(&self.path)
        }
    }
    pub(crate) fn materialize(
        coff: bool,
        source: &str,
        compile: impl FnOnce(&Path, &Path) -> Result<(), AotError>,
    ) -> Result<FreshObject, AotError> {
        let fail = |error: io::Error| {
            AotError::config(format!(
                "cannot prepare fresh hosted runtime object: {error}"
            ))
        };
        let stage = Stage::reserve().map_err(fail)?;
        stage.write_source(source).map_err(fail)?;
        let name = if coff { COFF } else { ELF_OR_MACHO };
        let path = stage
            .path
            .join(if coff { "runtime.obj" } else { "runtime.o" });
        compile(&stage.path.join("runtime.c"), &path)?;
        stage.require_current().map_err(fail)?;
        let object =
            open_at(&stage.directory, name, libc::O_RDONLY | libc::O_NONBLOCK, 0).map_err(fail)?;
        let metadata = object.metadata().map_err(fail)?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o022 != 0
            || metadata.len() == 0
            || metadata.len() > MAX_OBJECT
        {
            return Err(AotError::config(
                "fresh hosted runtime output is not a bounded regular object",
            ));
        }
        let result = FreshObject {
            stage,
            object,
            path,
            name,
            stamp: stamp(&metadata),
        };
        result.path()?;
        Ok(result)
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use std::cell::{Cell, RefCell};
        #[test]
        fn two_invocations_compile_fresh_and_leave_legacy_pair_untouched() {
            let legacy = Stage::reserve().unwrap();
            let object = legacy.path.join("runtime.o");
            let receipt = legacy.path.join("runtime.o.sha256");
            fs::write(&object, b"inert old output").unwrap();
            fs::write(&receipt, b"old receipt").unwrap();
            let hits = Cell::new(0);
            let compile = |input: &Path, output: &Path| {
                assert_eq!(fs::read(input).unwrap(), b"fresh C source");
                hits.set(hits.get() + 1);
                fs::write(output, b"fresh mock output").unwrap();
                Ok(())
            };
            let a = materialize(false, "fresh C source", compile).unwrap();
            let b = materialize(false, "fresh C source", compile).unwrap();
            assert_eq!(hits.get(), 2);
            let a_path = a.path().unwrap().to_owned();
            let b_path = b.path().unwrap().to_owned();
            assert_ne!(a_path, b_path);
            assert_eq!(fs::read(&object).unwrap(), b"inert old output");
            assert_eq!(fs::read(&receipt).unwrap(), b"old receipt");
            let other = a_path.with_file_name("unknown");
            fs::write(&other, b"unowned").unwrap();
            drop(a);
            assert!(!a_path.exists());
            assert_eq!(fs::read(&other).unwrap(), b"unowned");
            fs::remove_file(other).unwrap();
            fs::remove_dir(a_path.parent().unwrap()).unwrap();
            drop(b);
            assert!(!b_path.parent().unwrap().exists());
            fs::remove_file(receipt).unwrap();
        }
        #[test]
        fn failure_and_redirect_refuse_and_clean_own_stage() {
            let stage = RefCell::new(PathBuf::new());
            let failed = materialize(false, "C", |_, out| {
                *stage.borrow_mut() = out.parent().unwrap().to_owned();
                fs::write(out, b"partial").unwrap();
                Err(AotError::config("mock failure"))
            });
            assert!(failed.is_err());
            assert!(!stage.borrow().exists());
            let old = Stage::reserve().unwrap();
            let old_file = old.path.join("runtime.o");
            fs::write(&old_file, b"prior").unwrap();
            assert!(materialize(false, "C", |_, out| {
                std::os::unix::fs::symlink(&old_file, out).unwrap();
                Ok(())
            })
            .is_err());
            assert_eq!(fs::read(&old_file).unwrap(), b"prior");
        }
        #[test]
        fn changed_object_or_directory_refuses_link_path() {
            let object = materialize(false, "C", |_, out| {
                fs::write(out, b"mock").unwrap();
                Ok(())
            })
            .unwrap();
            let path = object.path().unwrap().to_owned();
            fs::write(&path, b"changed").unwrap();
            assert!(object.path().is_err());
        }
    }
}
#[cfg(unix)]
pub(super) use posix::{materialize, FreshObject};

// No verified private DACL yet for hosted Windows diagnostic/cross tooling.
// Ordinary freestanding Win64 self-link never uses this lane.
#[cfg(not(unix))]
pub(crate) struct FreshObject {
    _private: (),
}
#[cfg(not(unix))]
impl FreshObject {
    pub(crate) fn path(&self) -> Result<&Path, AotError> {
        Err(AotError::unsupported(
            "hosted C runtime requires verified private stage",
        ))
    }
}
#[cfg(not(unix))]
pub(crate) fn materialize(
    _coff: bool,
    _source: &str,
    _compile: impl FnOnce(&Path, &Path) -> Result<(), AotError>,
) -> Result<FreshObject, AotError> {
    Err(AotError::unsupported(
        "hosted C runtime requires verified private stage",
    ))
}
