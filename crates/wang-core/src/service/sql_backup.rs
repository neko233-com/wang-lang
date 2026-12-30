//! Trusted cooperating service backup. The SQLite VFS takes pathnames; this
//! profile refuses redirected paths, WAL/hot journal source, and non-owner
//! destination parents. It is not a hostile same-UID pathname sandbox.
use super::Result;
use std::path::Path;

#[cfg(not(unix))]
pub(super) fn existing_database(_source: &Path, _destination: &Path) -> Result<()> {
    Err("safe SQLite backup is unavailable on this target".into())
}

#[cfg(unix)]
mod unix {
    use super::Result;
    use rusqlite::{
        backup::{Backup, StepResult},
        Connection, OpenFlags,
    };
    use std::{
        ffi::{CStr, CString},
        fs::{File, Metadata},
        io::{self, Read},
        os::unix::{
            ffi::OsStrExt,
            fs::MetadataExt,
            io::{AsRawFd, FromRawFd},
        },
        path::{Component, Path, PathBuf},
        time::{Duration, Instant},
    };

    type Identity = (u64, u64);
    const DIRECTORY: libc::c_int =
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    const READ: libc::c_int =
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
    fn identity(m: &Metadata) -> Identity {
        (m.dev(), m.ino())
    }
    fn name(value: &std::ffi::OsStr) -> Result<CString> {
        let raw = value.as_bytes();
        if raw.is_empty() || raw.len() > 255 {
            return Err("invalid backup path component".into());
        }
        Ok(CString::new(raw)?)
    }
    fn open_at(
        parent: libc::c_int,
        name: &CStr,
        flags: libc::c_int,
        mode: libc::mode_t,
    ) -> io::Result<File> {
        // SAFETY: live descriptor or AT_FDCWD, terminated exact component,
        // successful result is a newly owned descriptor.
        let fd = unsafe { libc::openat(parent, name.as_ptr(), flags, mode as libc::c_uint) };
        if fd < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(unsafe { File::from_raw_fd(fd) })
        }
    }
    fn entry(parent: &File, leaf: &CStr) -> io::Result<Option<(Identity, libc::mode_t)>> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: a live directory FD, exact component and writable stat.
        if unsafe {
            libc::fstatat(
                parent.as_raw_fd(),
                leaf.as_ptr(),
                stat.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        } != 0
        {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::NotFound {
                return Ok(None);
            }
            return Err(e);
        }
        let st = unsafe { stat.assume_init() };
        Ok(Some((
            (st.st_dev as u64, st.st_ino as u64),
            st.st_mode as libc::mode_t,
        )))
    }
    fn absolute(path: &Path) -> Result<PathBuf> {
        if path.as_os_str().is_empty() || path.as_os_str().as_bytes().len() > 4095 {
            return Err("invalid backup path".into());
        }
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()?.join(path)
        };
        if !path
            .components()
            .all(|c| matches!(c, Component::RootDir | Component::Normal(_)))
        {
            return Err("backup path must be physical".into());
        }
        Ok(path)
    }
    fn directory(path: &Path) -> Result<File> {
        let mut dir = open_at(libc::AT_FDCWD, c"/", DIRECTORY, 0)?;
        for part in path.components() {
            match part {
                Component::RootDir => {}
                Component::Normal(part) => {
                    dir = open_at(dir.as_raw_fd(), &name(part)?, DIRECTORY, 0)?
                }
                _ => return Err("backup parent must be physical".into()),
            }
        }
        Ok(dir)
    }
    struct Location {
        path: PathBuf,
        parent_path: PathBuf,
        parent: File,
        parent_id: Identity,
        leaf: CString,
    }
    impl Location {
        fn new(path: &Path) -> Result<Self> {
            let path = absolute(path)?;
            let leaf = name(path.file_name().ok_or("backup leaf")?)?;
            let parent_path = path.parent().ok_or("backup parent")?.to_path_buf();
            let parent = directory(&parent_path)?;
            let meta = parent.metadata()?;
            Ok(Self {
                path,
                parent_path,
                parent,
                parent_id: identity(&meta),
                leaf,
            })
        }
        fn verify(&self) -> Result<()> {
            if identity(&self.parent.metadata()?) != self.parent_id
                || identity(&directory(&self.parent_path)?.metadata()?) != self.parent_id
            {
                return Err("backup parent changed".into());
            }
            Ok(())
        }
        fn absent(&self) -> Result<()> {
            if entry(&self.parent, &self.leaf)?.is_some() {
                return Err("backup destination exists".into());
            }
            Ok(())
        }
    }
    fn no_sidecars(loc: &Location) -> Result<()> {
        for suffix in ["-journal", "-wal", "-shm"] {
            let mut raw = loc.leaf.as_bytes().to_vec();
            raw.extend(suffix.as_bytes());
            if entry(&loc.parent, &CString::new(raw)?)?.is_some() {
                return Err("backup source has active journal or WAL sidecars".into());
            }
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    fn no_acl(file: &File) -> Result<()> {
        extern "C" {
            fn acl_get_fd_np(fd: libc::c_int, kind: libc::c_int) -> *mut libc::c_void;
            fn acl_free(acl: *mut libc::c_void) -> libc::c_int;
        }
        let acl = unsafe { acl_get_fd_np(file.as_raw_fd(), 0x100) };
        if !acl.is_null() {
            unsafe { acl_free(acl) };
            return Err("backup private directory has ACL".into());
        }
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::ENOENT) {
            return Err(e.into());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    fn no_acl(_file: &File) -> Result<()> {
        Ok(())
    }
    fn ordinary_file(loc: &Location, file: &File) -> Result<Identity> {
        let meta = file.metadata()?;
        let id = identity(&meta);
        if !meta.is_file() || entry(&loc.parent, &loc.leaf)?.map(|e| e.0) != Some(id) {
            return Err("backup file identity changed".into());
        }
        Ok(id)
    }
    struct Stage<'a> {
        owner: &'a Location,
        leaf: CString,
        path: PathBuf,
        dir: File,
        dir_id: Identity,
        payload: Option<(File, Identity)>,
    }
    impl<'a> Stage<'a> {
        fn create(owner: &'a Location) -> Result<Self> {
            owner.verify()?;
            owner.absent()?;
            let m = owner.parent.metadata()?;
            if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o022 != 0 {
                return Err("backup destination parent must be owner-controlled".into());
            }
            no_acl(&owner.parent)?;
            let leaf = CString::new(format!(
                ".wang-sqlite-{}",
                hex::encode(super::super::super::random(16))
            ))?;
            if unsafe { libc::mkdirat(owner.parent.as_raw_fd(), leaf.as_ptr(), 0o700) } != 0 {
                return Err(io::Error::last_os_error().into());
            }
            let dir = open_at(owner.parent.as_raw_fd(), &leaf, DIRECTORY, 0)?;
            let meta = dir.metadata()?;
            let dir_id = identity(&meta);
            let path = owner
                .parent_path
                .join(std::ffi::OsStr::from_bytes(leaf.as_bytes()))
                .join("payload.db");
            let mut stage = Self {
                owner,
                leaf,
                path,
                dir,
                dir_id,
                payload: None,
            };
            if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o777 != 0o700 {
                return Err("backup stage not private".into());
            }
            no_acl(&stage.dir)?;
            let file = open_at(
                stage.dir.as_raw_fd(),
                c"payload.db",
                libc::O_CREAT | libc::O_EXCL | libc::O_RDWR | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )?;
            let id = identity(&file.metadata()?);
            stage.payload = Some((file, id));
            no_acl(&stage.payload.as_ref().unwrap().0)?;
            stage.verify()?;
            Ok(stage)
        }
        fn verify(&self) -> Result<()> {
            self.owner.verify()?;
            if entry(&self.owner.parent, &self.leaf)?.map(|e| e.0) != Some(self.dir_id)
                || identity(&self.dir.metadata()?) != self.dir_id
            {
                return Err("backup stage directory changed".into());
            }
            let (file, id) = self.payload.as_ref().ok_or("backup stage payload")?;
            if entry(&self.dir, c"payload.db")?.map(|e| e.0) != Some(*id)
                || identity(&file.metadata()?) != *id
            {
                return Err("backup stage payload changed".into());
            }
            Ok(())
        }
        fn publish(&self) -> Result<()> {
            self.verify()?;
            self.owner.absent()?;
            let (file, id) = self.payload.as_ref().ok_or("backup payload")?;
            // The closed SQLite target must not depend on an unpublished sidecar.
            for sidecar in [c"payload.db-journal", c"payload.db-wal", c"payload.db-shm"] {
                if entry(&self.dir, sidecar)?.is_some() {
                    return Err("backup target retains SQLite sidecar".into());
                }
            }
            file.sync_all()?;
            self.verify()?;
            // SAFETY: both live directory descriptors and exact leaf names.
            // linkat never replaces an occupied destination, including a
            // concurrent winner. The stage link remains under our custody.
            if unsafe {
                libc::linkat(
                    self.dir.as_raw_fd(),
                    c"payload.db".as_ptr(),
                    self.owner.parent.as_raw_fd(),
                    self.owner.leaf.as_ptr(),
                    0,
                )
            } != 0
            {
                return Err(io::Error::last_os_error().into());
            }
            self.owner.verify()?;
            if entry(&self.owner.parent, &self.owner.leaf)?.map(|e| e.0) != Some(*id) {
                return Err("backup publication identity unknown".into());
            }
            Ok(())
        }
    }
    impl Drop for Stage<'_> {
        fn drop(&mut self) {
            // Only remove proven own exact stage payload, then the proven empty
            // directory. Never recurse into unknown entries or remove destination.
            if let Some((file, id)) = &self.payload {
                if file.metadata().ok().map(|m| identity(&m)) == Some(*id)
                    && entry(&self.dir, c"payload.db").ok().flatten().map(|e| e.0) == Some(*id)
                {
                    let _ =
                        unsafe { libc::unlinkat(self.dir.as_raw_fd(), c"payload.db".as_ptr(), 0) };
                }
            }
            if entry(&self.owner.parent, &self.leaf)
                .ok()
                .flatten()
                .map(|e| e.0)
                == Some(self.dir_id)
            {
                let _ = unsafe {
                    libc::unlinkat(
                        self.owner.parent.as_raw_fd(),
                        self.leaf.as_ptr(),
                        libc::AT_REMOVEDIR,
                    )
                };
            }
        }
    }
    pub(super) fn backup(source: &Path, destination: &Path) -> Result<()> {
        let source = Location::new(source)?;
        let destination = Location::new(destination)?;
        destination.absent()?;
        source.verify()?;
        no_sidecars(&source)?;
        let mut held = open_at(source.parent.as_raw_fd(), &source.leaf, READ, 0)?;
        ordinary_file(&source, &held)?;
        let mut header = [0u8; 100];
        held.read_exact(&mut header)?;
        if &header[..16] != b"SQLite format 3\0" || header[18] != 1 || header[19] != 1 {
            return Err("backup requires an existing rollback-journal SQLite database".into());
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NOFOLLOW
            | OpenFlags::SQLITE_OPEN_PRIVATE_CACHE;
        let src = Connection::open_with_flags(&source.path, flags)?;
        src.busy_timeout(Duration::ZERO)?;
        source.verify()?;
        ordinary_file(&source, &held)?;
        no_sidecars(&source)?;
        let stage = Stage::create(&destination)?;
        let mut dst = Connection::open_with_flags(
            &stage.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_PRIVATE_CACHE,
        )?;
        dst.busy_timeout(Duration::ZERO)?;
        stage.verify()?;
        {
            let backup = Backup::new(&src, &mut dst)?;
            let until = Instant::now() + Duration::from_secs(60);
            loop {
                if Instant::now() >= until {
                    return Err("SQLite backup deadline".into());
                }
                match backup.step(256)? {
                    StepResult::Done => break,
                    StepResult::More => {}
                    StepResult::Busy | StepResult::Locked => {
                        return Err("SQLite backup source busy".into())
                    }
                    _ => return Err("SQLite backup incomplete".into()),
                }
            }
        }
        dst.close().map_err(|(_, e)| e)?;
        src.close().map_err(|(_, e)| e)?;
        source.verify()?;
        ordinary_file(&source, &held)?;
        no_sidecars(&source)?;
        stage.publish()
    }
}

#[cfg(unix)]
pub(super) fn existing_database(source: &Path, destination: &Path) -> Result<()> {
    unix::backup(source, destination)
}

#[cfg(all(test, unix))]
mod tests {
    use super::existing_database;
    use rusqlite::{Connection, OpenFlags};
    use std::{
        fs,
        os::unix::fs::DirBuilderExt,
        path::{Path, PathBuf},
    };
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let root = std::env::temp_dir().canonicalize().unwrap();
            let dir = root.join(format!(
                "wang-sql-backup-test-{}",
                hex::encode(super::super::super::random(16))
            ));
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn raw_backup(source: &Path, destination: &Path) -> bool {
        super::super::io(
            "backup",
            &serde_json::json!({"key":source,"value":destination}),
        )
        .is_ok_and(|value| value == serde_json::json!(true))
    }
    fn database(path: &Path, value: i64) {
        let db = Connection::open(path).unwrap();
        db.execute_batch("CREATE TABLE evidence(value INTEGER NOT NULL);")
            .unwrap();
        db.execute("INSERT INTO evidence VALUES(?)", [value])
            .unwrap();
        db.close().unwrap();
    }
    fn value(path: &Path) -> i64 {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        db.query_row("SELECT value FROM evidence", [], |r| r.get(0))
            .unwrap()
    }
    #[test]
    fn backup_requires_existing_source_and_never_replaces_destination() {
        let scope = Scratch::new();
        let src = scope.0.join("source.db");
        let occupied = scope.0.join("occupied.db");
        let fresh = scope.0.join("fresh.db");
        let missing = scope.0.join("missing.db");
        let absent = scope.0.join("absent.db");
        database(&src, 17);
        database(&occupied, 99);
        let source_bytes = fs::read(&src).unwrap();
        let occupied_bytes = fs::read(&occupied).unwrap();
        assert!(!raw_backup(&missing, &absent));
        assert!(!missing.exists() && !absent.exists());
        assert!(!raw_backup(&src, &occupied));
        assert_eq!(fs::read(&occupied).unwrap(), occupied_bytes);
        assert_eq!(value(&occupied), 99);
        assert!(raw_backup(&src, &fresh));
        assert_eq!(value(&fresh), 17);
        assert_eq!(fs::read(&src).unwrap(), source_bytes);
        let raced = scope.0.join("raced.db");
        let (left, right) = std::thread::scope(|threads| {
            let left = threads.spawn(|| existing_database(&src, &raced).is_ok());
            let right = threads.spawn(|| existing_database(&src, &raced).is_ok());
            (left.join().unwrap(), right.join().unwrap())
        });
        assert_ne!(left, right);
        assert_eq!(value(&raced), 17);
        assert_eq!(fs::read(&src).unwrap(), source_bytes);
        assert_eq!(
            fs::read_dir(&scope.0).unwrap().count(),
            4,
            "only the four expected databases"
        );
    }
    #[test]
    fn backup_refuses_wal_without_publication() {
        let scope = Scratch::new();
        let source = scope.0.join("wal.db");
        let output = scope.0.join("backup.db");
        let db = Connection::open(&source).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.execute_batch("CREATE TABLE evidence(value INTEGER); INSERT INTO evidence VALUES(7);")
            .unwrap();
        assert!(existing_database(&source, &output).is_err());
        assert!(!output.exists());
        assert_eq!(
            db.query_row("SELECT value FROM evidence", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            7
        );
    }
}
