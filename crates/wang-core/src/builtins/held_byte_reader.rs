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
// Private material is deliberately narrower than ordinary raw readers.
// No path-based stat/reopen, payload scratch copy or growable allocation.
#[cfg(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
mod private {
    use super::*;
    use std::{io::{Read, Seek, SeekFrom}, os::unix::{fs::MetadataExt, io::AsRawFd}};
    #[cfg(target_os="macos")]
    unsafe extern "C" {
        fn acl_get_fd_np(fd: libc::c_int, kind: libc::c_int) -> *mut libc::c_void;
        fn acl_free(acl: *mut libc::c_void) -> libc::c_int;
    }
    fn acl_error(code:i32)->SysErr {
        if code==libc::EACCES||code==libc::EPERM {error("PermissionDenied")}
        else if code==libc::ENOTSUP||code==libc::EOPNOTSUPP {error("Unsupported")}
        else {error("IoError")}
    }
    fn no_extended_acl(file:&File)->Result<(),SysErr> {
        #[cfg(target_os="linux")]
        {
            let n=unsafe{libc::fgetxattr(file.as_raw_fd(),b"system.posix_acl_access\0".as_ptr().cast(),std::ptr::null_mut(),0)};
            if n>=0{return Err(error("PermissionDenied"));}
            let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO);
            if code==libc::ENODATA {Ok(())}else{Err(acl_error(code))}
        }
        #[cfg(target_os="macos")]
        {
            // Apple extended ACL type per <sys/acl.h>. Absent ACL is ENOENT;
            // conservatively reject any present ACL object, not infer access
            // solely from the POSIX mode bits.
            let acl=unsafe{acl_get_fd_np(file.as_raw_fd(),0x00000100)};
            if !acl.is_null(){unsafe{acl_free(acl)};return Err(error("PermissionDenied"));}
            let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO);
            if code==libc::ENOENT {Ok(())}else{Err(acl_error(code))}
        }
    }
    pub(super) fn metadata(file:&File)->Result<u64,SysErr>{
        let meta=file.metadata().map_err(|e| map_io_err(&e,""))?;
        if !meta.is_file(){return Err(error("InvalidHandle"));}
        let mode=meta.mode();
        if meta.uid()!=unsafe{libc::geteuid()}||mode&0o400==0||mode&0o077!=0||mode&0o7000!=0{
            return Err(error("PermissionDenied"));
        }
        no_extended_acl(file)?;
        Ok(meta.len())
    }
    fn wipe(bytes:&mut [u8]){
        for byte in bytes {unsafe{std::ptr::write_volatile(byte,0)};}
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
    pub(super) fn read(file:&mut File,maximum:i64)->Result<Vec<u8>,SysErr>{
        let size=metadata(file)?;
        if size==0{return Err(error("InvalidRange"));}
        if size>maximum as u64{return Err(error("LimitExceeded"));}
        let expected=size as usize;
        let mut data=Vec::new();
        data.try_reserve_exact(expected+1).map_err(|_|error("IoError"))?;
        data.resize(expected+1,0);
        let checked=(||->Result<(),SysErr>{
            file.seek(SeekFrom::Start(0)).map_err(|e|map_io_err(&e,""))?;
            let mut used=0;
            while used<data.len(){
                match file.read(&mut data[used..]){
                    Ok(0)=>break,
                    Ok(n)=>used+=n,
                    Err(e) if e.kind()==std::io::ErrorKind::Interrupted=>continue,
                    Err(e)=>return Err(map_io_err(&e,"")),
                }
            }
            let after=metadata(file)?;
            if used!=expected||after!=size{return Err(error("FileChanged"));}
            Ok(())
        })();
        if let Err(e)=checked{wipe(&mut data);return Err(e);}
        // The extra sentinel was initialized to zero and never returned.
        data.truncate(expected);Ok(data)
    }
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
    pub(super) fn validate_private(&self,id:i64)->Result<bool,SysErr>{
        #[cfg(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
        {let file=self.files.get(&id).ok_or_else(||error("InvalidHandle"))?;private::metadata(file).map(|_|true)}
        #[cfg(not(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
        {let _=id;Err(error("Unsupported"))}
    }
    pub(super) fn read_private(&mut self,id:i64,maximum:i64)->Result<Vec<u8>,SysErr>{
        #[cfg(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
        {
            if !(1..=16384).contains(&maximum){return Err(error("InvalidRange"));}
            let file=self.files.get_mut(&id).ok_or_else(||error("InvalidHandle"))?;
            private::read(file,maximum)
        }
        #[cfg(not(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
        {let _=(id,maximum);Err(error("Unsupported"))}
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
