// Separate checked raw reader namespace; callers establish sandbox and read/
// traversal grants before open, and recheck read grant before size/read.
use std::{collections::HashMap, fs::File, path::Path};
use super::{limited_file_read, map_io_err, SysErr};
const CAP: usize = 64;
const FIRST: i64 = 1_i64 << 62;
pub(super) struct HeldByteReaders {
    files: HashMap<i64, File>,
    next: Option<i64>,
}
impl Default for HeldByteReaders {
    fn default() -> Self { Self { files: HashMap::new(), next: Some(FIRST) } }
}
fn error(kind: &'static str) -> SysErr {
    SysErr { kind, message: String::new(), path: String::new() }
}
impl HeldByteReaders {
    pub(super) fn open(&mut self, root: &Path, path: &Path, input: &str) -> Result<i64, SysErr> {
        if self.files.len() >= CAP { return Err(error("CapacityExceeded")); }
        let id = self.next.ok_or_else(|| error("CapacityExceeded"))?;
        if input.as_bytes().contains(&0) { return Err(error("InvalidPath")); }
        let file = limited_file_read::open(root, path, input)?;
        // Commit ID only after the checked held descriptor succeeded.
        self.next = id.checked_add(1);
        self.files.insert(id, file);
        Ok(id)
    }
    pub(super) fn size(&self, id: i64) -> Result<i64, SysErr> {
        let file = self.files.get(&id).ok_or_else(|| error("InvalidHandle"))?;
        let meta = file.metadata().map_err(|e| map_io_err(&e, ""))?;
        if !meta.is_file() { return Err(error("InvalidHandle")); }
        i64::try_from(meta.len()).map_err(|_| error("InvalidRange"))
    }
    pub(super) fn read(&mut self, id: i64, offset: i64, length: i64) -> Result<Vec<u8>, SysErr> {
        let range = limited_file_read::ByteRange::checked(offset, length, "")?;
        let file = self.files.get_mut(&id).ok_or_else(|| error("InvalidHandle"))?;
        // Outer SysState mutex serializes seek/read/close. No pathname reopen.
        limited_file_read::read_range(file, range, "")
    }
    pub(super) fn clear(&mut self) { self.files.clear(); }
    pub(super) fn close(&mut self, id: i64) -> Result<bool, SysErr> {
        self.files.remove(&id).map(|_| true).ok_or_else(|| error("InvalidHandle"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static SERIAL: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!("wang-held-reader-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
        }
    }
    impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    #[test]
    fn same_descriptor_survives_rename_and_new_path_is_independent() {
        let root = Scratch::new(); let path = root.0.join("asset"); let moved = root.0.join("old");
        fs::write(&path, [0,255,1,2,3]).unwrap();
        let mut readers = HeldByteReaders::default();
        let id = readers.open(&root.0, &path, "asset").ok().unwrap();
        assert_eq!(readers.size(id).ok(), Some(5));
        assert_eq!(readers.read(id, 0, 2).ok(), Some(vec![0,255]));
        fs::rename(&path, &moved).unwrap(); fs::write(&path, [9,8]).unwrap();
        let newer = readers.open(&root.0, &path, "asset").ok().unwrap();
        assert_ne!(id, newer);
        assert_eq!(readers.read(id, 2, 10).ok(), Some(vec![1,2,3]));
        assert_eq!(readers.read(newer, 0, 10).ok(), Some(vec![9,8]));
        // Same inode external mutation is explicitly not a snapshot.
        fs::write(&moved, [4]).unwrap();
        assert_eq!(readers.size(id).ok(), Some(1));
        assert_eq!(readers.read(id, 0, 10).ok(), Some(vec![4]));
        assert_eq!(readers.close(id).ok(), Some(true));
        assert!(matches!(readers.read(id,0,1),Err(e) if e.kind=="InvalidHandle"));
        assert_eq!(readers.close(newer).ok(), Some(true));
    }
    #[test]
    fn clear_invalidates_root_handles_without_reusing_ids() {
        let root = Scratch::new(); let path = root.0.join("asset"); fs::write(&path, [1]).unwrap();
        let mut readers = HeldByteReaders::default();
        let id=readers.open(&root.0,&path,"asset").ok().unwrap();
        readers.clear();
        assert!(matches!(readers.size(id),Err(e) if e.kind=="InvalidHandle"));
        assert!(matches!(readers.close(id),Err(e) if e.kind=="InvalidHandle"));
        let next=readers.open(&root.0,&path,"asset").ok().unwrap();assert!(next>id);
    }
    #[test]
    fn capacity_monotonic_namespace_bounds_and_stale() {
        let root = Scratch::new(); let path = root.0.join("asset"); fs::write(&path, [1]).unwrap();
        let mut readers = HeldByteReaders::default();
        let ids: Vec<_> = (0..CAP).map(|_| readers.open(&root.0,&path,"asset").ok().unwrap()).collect();
        assert!(ids.iter().all(|&id| id >= FIRST));
        assert!(matches!(readers.open(&root.0,&path,"asset"),Err(e) if e.kind=="CapacityExceeded"));
        assert_eq!(readers.close(ids[0]).ok(),Some(true));
        let next=readers.open(&root.0,&path,"asset").ok().unwrap();
        assert!(next>ids[CAP-1]);
        assert!(matches!(readers.size(ids[0]),Err(e) if e.kind=="InvalidHandle"));
        assert!(matches!(readers.size(1),Err(e) if e.kind=="InvalidHandle"));
        assert!(matches!(readers.close(ids[0]),Err(e) if e.kind=="InvalidHandle"));
        assert!(matches!(readers.read(next,-1,1),Err(e) if e.kind=="InvalidRange"));
        assert!(matches!(readers.read(next,i64::MAX,1),Err(e) if e.kind=="InvalidRange"));
        assert!(matches!(readers.read(next,0,1_048_577),Err(e) if e.kind=="InvalidRange"));
        assert_eq!(readers.read(next,4_294_967_296,1).ok(),Some(vec![]));
        assert_eq!(readers.read(next,0,0).ok(),Some(vec![]));
    }
}
