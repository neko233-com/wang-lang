//! Owned directory custody for explicit first install. Publication moves
//! a complete same-volume generation, never a single child into a visible
//! empty target. The ordinary installed reader remains cross-platform.
use super::{ordinary_child, require_stage_platform};
use crate::project::LocalWorkspaceRoot;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use platform::{HeldDirectory, Identity};

const GENERATION: &str = "generation";
static NEXT_STAGE: AtomicUsize = AtomicUsize::new(0);

pub(super) struct OwnedStage {
    path: PathBuf,
    held: HeldDirectory,
    generation: Option<Identity>,
    repo: Option<(String, Identity)>,
}

impl OwnedStage {
    pub(super) fn open(pkg: &LocalWorkspaceRoot) -> Result<Self, String> {
        require_stage_platform()?;
        for _ in 0..16 {
            let leaf = format!(".wang-git-install-{}-{}", std::process::id(), NEXT_STAGE.fetch_add(1, Ordering::Relaxed));
            let path = ordinary_child(pkg, &leaf)?;
            match fs::create_dir(&path) {
                Ok(()) => {
                    // Keep the exact ordinary directory physically open from
                    // acquisition until cleanup. A pathname is not authority.
                    let held = HeldDirectory::open(&path).map_err(|_| {
                        "E_GIT_INSTALL_PATH: could not take physical custody of new stage; stage retained"
                    })?;
                    return Ok(Self { path, held, generation: None, repo: None });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err("E_GIT_INSTALL_PATH: cannot create an owned Git stage".into()),
            }
        }
        Err("E_GIT_INSTALL_PATH: cannot reserve an owned Git stage".into())
    }

    pub(super) fn reserve_generation(&mut self) -> Result<PathBuf, String> {
        self.held.check(&self.path).map_err(|_| "E_GIT_INSTALL_PATH: Git stage identity changed")?;
        let boundary = LocalWorkspaceRoot::open(&self.path)?;
        let generation = ordinary_child(&boundary, GENERATION)?;
        fs::create_dir(&generation).map_err(|_| "E_GIT_INSTALL_PATH: cannot create new staged generation")?;
        self.generation = Some(platform::identity_at(&generation)
            .map_err(|_| "E_GIT_INSTALL_PATH: cannot identify new staged generation")?);
        Ok(generation)
    }

    pub(super) fn reserve_repo(&mut self, generation: &Path, slot: &str) -> Result<PathBuf, String> {
        let identity = self.generation.ok_or("E_GIT_INSTALL_PATH: no staged generation")?;
        if generation != self.path.join(GENERATION).as_path() || platform::identity_at(generation).ok() != Some(identity) {
            return Err("E_GIT_INSTALL_PATH: staged generation identity changed".into());
        }
        let boundary = LocalWorkspaceRoot::open(generation)?;
        let repo = ordinary_child(&boundary, slot)?;
        fs::create_dir(&repo).map_err(|_| "E_GIT_INSTALL_PATH: cannot create an owned Git checkout")?;
        let repo_id = platform::identity_at(&repo)
            .map_err(|_| "E_GIT_INSTALL_PATH: cannot identify the new staged checkout")?;
        self.repo = Some((slot.to_owned(), repo_id));
        Ok(repo)
    }

    pub(super) fn publish_generation(&self, target: &Path) -> Result<bool, String> {
        self.held.check(&self.path).map_err(|_| "E_GIT_INSTALL_PATH: Git stage identity changed")?;
        let identity = self.generation.ok_or("E_GIT_INSTALL_PATH: no staged generation")?;
        let (slot, repo_id) = self.repo.as_ref().ok_or("E_GIT_INSTALL_PATH: no staged checkout")?;
        let source = self.path.join(GENERATION);
        let target_parent = target.parent().ok_or("E_GIT_INSTALL_PATH: invalid snapshot destination")?;
        if !source.is_absolute() || !target.is_absolute() || target.starts_with(&self.path)
            || target_parent.canonicalize().ok().as_deref() != Some(target_parent)
        {
            return Err("E_GIT_INSTALL_PATH: snapshot move paths are not exact".into());
        }
        if platform::identity_at(&source).ok() != Some(identity)
            || platform::identity_at(&source.join(slot)).ok() != Some(*repo_id)
        {
            return Err("E_GIT_INSTALL_PATH: staged snapshot identity changed".into());
        }
        if !platform::rename_no_replace(&source, target) {
            return Ok(false);
        }
        if platform::identity_at(target).ok() != Some(identity)
            || platform::identity_at(&target.join(slot)).ok() != Some(*repo_id)
        {
            return Err("E_GIT_INSTALL_PATH: published snapshot identity changed".into());
        }
        Ok(true)
    }

    fn clean(&self) -> io::Result<()> {
        self.held.check(&self.path)?;
        let generation = self.path.join(GENERATION);
        if let Some(identity) = self.generation {
            match HeldDirectory::open(&generation) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    // Move of the whole generation completed; it is no longer scratch.
                }
                Err(error) => return Err(error),
                Ok(held_generation) => {
                    if held_generation.identity() != identity {
                        return Err(io::Error::other("staged generation identity changed"));
                    }
                    self.clean_repo(&generation)?;
                    held_generation.mark_remove()?;
                }
            }
        }
        self.held.mark_remove()
    }

    fn clean_repo(&self, generation: &Path) -> io::Result<()> {
        let Some((slot, repo_id)) = self.repo.as_ref() else { return Ok(()) };
        let repo = generation.join(slot);
        let held = HeldDirectory::open(&repo)?;
        if held.identity() != *repo_id {
            return Err(io::Error::other("staged checkout identity changed"));
        }
        // The reserved stage, generation and checkout directory handles
        // now deny pathname replacement. Only our checkout's own children
        // are removed; an unexpected sibling is never removed on cleanup.
        for entry in fs::read_dir(&repo)? {
            let entry = entry?;
            let path = entry.path();
            if path.parent() != Some(repo.as_path()) {
                return Err(io::Error::other("staged checkout child escaped"));
            }
            if platform::ordinary_directory(&path)? {
                if !path.is_absolute() || !path.starts_with(&repo) || path.canonicalize()? != path {
                    return Err(io::Error::other("staged checkout directory is not exact"));
                }
                // The standard library's recursive removal does not follow
                // symlinks. The absolute root here is within held scratch.
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
        held.mark_remove()
    }
}

impl Drop for OwnedStage {
    fn drop(&mut self) {
        if self.clean().is_err() {
            eprintln!("[wang] retained Git install scratch because its owned handles could not safely remove it");
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::{fs::{self, File, OpenOptions}, io, path::Path};
    use std::os::windows::{
        ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FileDispositionInfo, GetFileInformationByHandle, GetFileType, MoveFileExW, SetFileInformationByHandle,
        BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
    };

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) struct Identity(u32, u64);

    pub(super) struct HeldDirectory {
        file: File,
        identity: Identity,
    }

    fn identify(file: &File) -> io::Result<Identity> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the file stays open through these calls, and the output
        // structure has the exact FFI type required by Win32.
        if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
            || unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return Err(io::Error::other("expected an ordinary stage directory"));
        }
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        if index == 0 {
            return Err(io::Error::other("missing stage directory identity"));
        }
        Ok(Identity(info.dwVolumeSerialNumber, index))
    }

    fn open_path(path: &Path, held: bool) -> io::Result<File> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | if held { 0 } else { FILE_SHARE_DELETE };
        let access = FILE_READ_ATTRIBUTES | if held { DELETE } else { 0 };
        OpenOptions::new().access_mode(access).share_mode(share)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(path)
    }

    pub(super) fn identity_at(path: &Path) -> io::Result<Identity> {
        identify(&open_path(path, false)?)
    }

    impl HeldDirectory {
        pub(super) fn open(path: &Path) -> io::Result<Self> {
            let file = open_path(path, true)?;
            let identity = identify(&file)?;
            Ok(Self { file, identity })
        }

        pub(super) fn identity(&self) -> Identity { self.identity }

        pub(super) fn check(&self, path: &Path) -> io::Result<()> {
            if identity_at(path)? != self.identity {
                return Err(io::Error::other("stage pathname no longer identifies its held directory"));
            }
            Ok(())
        }

        pub(super) fn mark_remove(&self) -> io::Result<()> {
            let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
            // SAFETY: mark this exact owned handle with DELETE access; don't
            // close it and attempt a name-based deletion. A nonempty directory
            // is refused by Windows.
            if unsafe { SetFileInformationByHandle(self.file.as_raw_handle(), FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(), std::mem::size_of_val(&info) as u32) } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    pub(super) fn ordinary_directory(path: &Path) -> io::Result<bool> {
        let attributes = fs::symlink_metadata(path)?.file_attributes();
        if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("unverified reparse entry in owned checkout"));
        }
        Ok(attributes & FILE_ATTRIBUTE_DIRECTORY != 0)
    }

    pub(super) fn rename_no_replace(source: &Path, target: &Path) -> bool {
        let wide = |path: &Path| path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
        let from = wide(source);
        let to = wide(target);
        // SAFETY: both UTF-16 buffers remain alive. Zero flags explicitly
        // forbid replacing a target, copying volumes or delayed moves.
        unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) != 0 }
    }
}

#[cfg(unix)]
mod platform {
    use std::{
        ffi::CString,
        fs::{self, File},
        io,
        os::{
            raw::{c_char, c_int},
            unix::{ffi::OsStrExt, fs::MetadataExt},
        },
        path::{Path, PathBuf},
    };

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) struct Identity(u64, u64);

    pub(super) struct HeldDirectory {
        _file: File,
        identity: Identity,
        path: PathBuf,
    }

    fn identity_checked(path: &Path) -> io::Result<Identity> {
        let lstat = fs::symlink_metadata(path)?;
        if !lstat.file_type().is_dir() {
            return Err(io::Error::other("expected an ordinary stage directory"));
        }
        let file = File::open(path)?;
        let opened = file.metadata()?;
        if !opened.is_dir() || opened.dev() != lstat.dev() || opened.ino() != lstat.ino() {
            return Err(io::Error::other("expected an ordinary stage directory"));
        }
        Ok(Identity(opened.dev(), opened.ino()))
    }

    impl HeldDirectory {
        pub(super) fn open(path: &Path) -> io::Result<Self> {
            let identity = identity_checked(path)?;
            let file = File::open(path)?;
            let opened = file.metadata()?;
            if !opened.is_dir() || Identity(opened.dev(), opened.ino()) != identity {
                return Err(io::Error::other("expected an ordinary stage directory"));
            }
            Ok(Self { _file: file, identity, path: path.to_path_buf() })
        }

        pub(super) fn identity(&self) -> Identity { self.identity }

        pub(super) fn check(&self, path: &Path) -> io::Result<()> {
            if identity_checked(path)? != self.identity {
                return Err(io::Error::other("stage pathname no longer identifies its held directory"));
            }
            Ok(())
        }

        pub(super) fn mark_remove(&self) -> io::Result<()> {
            if identity_checked(&self.path)? != self.identity {
                return Err(io::Error::other("stage pathname no longer identifies its held directory"));
            }
            fs::remove_dir(&self.path)
        }
    }

    pub(super) fn identity_at(path: &Path) -> io::Result<Identity> {
        identity_checked(path)
    }

    pub(super) fn ordinary_directory(path: &Path) -> io::Result<bool> {
        let meta = fs::symlink_metadata(path)?;
        if meta.file_type().is_symlink() {
            return Err(io::Error::other("unverified symlink entry in owned checkout"));
        }
        Ok(meta.file_type().is_dir())
    }

    pub(super) fn rename_no_replace(source: &Path, target: &Path) -> bool {
        let Some(from) = CString::new(source.as_os_str().as_bytes()).ok() else { return false };
        let Some(to) = CString::new(target.as_os_str().as_bytes()).ok() else { return false };
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            use std::os::raw::{c_long, c_uint};
            const AT_FDCWD: c_int = -100;
            const RENAME_NOREPLACE: c_uint = 1;
            #[cfg(target_arch = "x86_64")]
            const SYS_RENAMEAT2: c_long = 316;
            #[cfg(target_arch = "aarch64")]
            const SYS_RENAMEAT2: c_long = 276;
            #[cfg(target_arch = "x86")]
            const SYS_RENAMEAT2: c_long = 353;
            #[cfg(target_arch = "arm")]
            const SYS_RENAMEAT2: c_long = 382;
            #[cfg(any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "x86",
                target_arch = "arm"
            ))]
            {
                extern "C" {
                    fn syscall(number: c_long, ...) -> c_long;
                }
                // SAFETY: both C strings are NUL-terminated and live for the call.
                // Calling the syscall directly avoids relying on a libc
                // `renameat2` wrapper (musl exposes the kernel operation only
                // through `syscall`).
                unsafe {
                    syscall(
                        SYS_RENAMEAT2,
                        AT_FDCWD as c_long,
                        from.as_ptr(),
                        AT_FDCWD as c_long,
                        to.as_ptr(),
                        RENAME_NOREPLACE as c_long,
                    ) == 0
                }
            }
            #[cfg(not(any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "x86",
                target_arch = "arm"
            )))]
            {
                let _ = (from, to);
                false
            }
        }
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        {
            const RENAME_EXCL: u32 = 0x0000_0004;
            extern "C" {
                fn renamex_np(old: *const c_char, new: *const c_char, flags: u32) -> c_int;
            }
            // SAFETY: both C strings are NUL-terminated and live for the call.
            unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) == 0 }
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "android",
            target_os = "macos",
            target_os = "ios"
        )))]
        {
            let _ = (from, to);
            false
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod platform {
    use std::{io, path::Path};

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) struct Identity;

    pub(super) struct HeldDirectory;

    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "safe Git snapshot publication is unavailable")
    }

    impl HeldDirectory {
        pub(super) fn open(_path: &Path) -> io::Result<Self> { Err(unsupported()) }
        pub(super) fn identity(&self) -> Identity { Identity }
        pub(super) fn check(&self, _path: &Path) -> io::Result<()> { Err(unsupported()) }
        pub(super) fn mark_remove(&self) -> io::Result<()> { Err(unsupported()) }
    }

    pub(super) fn identity_at(_path: &Path) -> io::Result<Identity> { Err(unsupported()) }
    pub(super) fn ordinary_directory(_path: &Path) -> io::Result<bool> { Err(unsupported()) }
    pub(super) fn rename_no_replace(_source: &Path, _target: &Path) -> bool { false }
}

#[cfg(all(test, unix))]
mod tests {
    use super::platform;
    use super::NEXT_STAGE;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;

    fn scratch() -> PathBuf {
        let base = std::env::temp_dir();
        loop {
            let path = base.join(format!(
                "wang-stage-test-{}-{}",
                std::process::id(),
                NEXT_STAGE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create scratch: {error}"),
            }
        }
    }

    #[test]
    fn rename_no_replace_moves_new_target_and_keeps_existing_target() {
        let root = scratch();
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("marker"), b"new").unwrap();
        assert!(platform::rename_no_replace(&source, &target));
        assert!(!source.exists());
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"new");

        let second = root.join("second");
        fs::create_dir(&second).unwrap();
        fs::write(second.join("marker"), b"other").unwrap();
        assert!(!platform::rename_no_replace(&second, &target));
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"new");
        assert_eq!(fs::read(second.join("marker")).unwrap(), b"other");
        fs::remove_dir_all(root).unwrap();
    }
}
