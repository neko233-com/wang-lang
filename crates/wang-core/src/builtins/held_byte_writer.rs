// Separate Linux anonymous, single-owner writer namespace. No named stage,
// fallback copy/rename/delete, implicit mkdir, or retry after link attempt.
use std::{collections::HashMap, path::Path};
use super::SysErr;
const CAP: usize = 32;
const FIRST: i64 = 1_i64 << 61;
const LIMIT: i64 = 1_i64 << 62;
const WINDOW: usize = 1_048_576;
fn error(kind: &'static str) -> SysErr {
    SysErr { kind, message: String::new(), path: String::new() }
}
pub(super) struct PublishReceipt {
    pub committed: bool,
    pub visibility_known: bool,
    pub path_stable: bool,
    pub durable: bool,
    pub accepted_bytes: i64,
    pub warning: &'static str,
}
#[cfg(all(target_os="linux", target_arch="x86_64"))]
mod linux {
    use super::*;
    use std::{ffi::{CStr,CString},fs::File,io::Write,os::unix::{ffi::OsStrExt,fs::MetadataExt,io::{AsRawFd,FromRawFd}},path::Component};
    const FLAGS:i32=libc::O_RDONLY|libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC;
    fn ioe(e:std::io::Error)->SysErr {
        match e.raw_os_error() {
            Some(libc::ENOENT)=>error("NotFound"), Some(libc::EACCES|libc::EPERM)=>error("PermissionDenied"),
            Some(libc::EEXIST)=>error("AlreadyExists"), Some(libc::ELOOP)=>error("SandboxViolation"),
            Some(libc::EINVAL|libc::ENOTDIR|libc::ENAMETOOLONG)=>error("InvalidPath"),
            Some(libc::EOPNOTSUPP|libc::ENOSYS)=>error("Unsupported"), _=>error("IoError"),
        }
    }
    fn last()->SysErr{ioe(std::io::Error::last_os_error())}
    fn dir_at(parent:i32, name:&CStr)->Result<File,SysErr>{
        let fd=unsafe{libc::openat(parent,name.as_ptr(),FLAGS)};
        if fd<0{
            let initial=std::io::Error::last_os_error();
            let mut st=std::mem::MaybeUninit::<libc::stat>::uninit();
            if unsafe{libc::fstatat(parent,name.as_ptr(),st.as_mut_ptr(),libc::AT_SYMLINK_NOFOLLOW)}==0 && unsafe{st.assume_init()}.st_mode&libc::S_IFMT==libc::S_IFLNK{return Err(error("SandboxViolation"));}
            return Err(ioe(initial));
        }
        Ok(unsafe{File::from_raw_fd(fd)})
    }
    pub(super) fn root_open(root:&Path)->Result<File,SysErr>{
        if !root.is_absolute()||root.as_os_str().as_bytes().len()>4095{return Err(error("InvalidPath"));}
        let mut fd=dir_at(libc::AT_FDCWD,c"/")?;
        for c in root.components(){match c{
            Component::RootDir=>{}, Component::Normal(n)=>{let name=CString::new(n.as_bytes()).map_err(|_|error("InvalidPath"))?;fd=dir_at(fd.as_raw_fd(),&name)?;},
            _=>return Err(error("InvalidPath"))
        }}
        Ok(fd)
    }
    fn components(input:&str)->Result<Vec<CString>,SysErr>{
        if input.is_empty()||input.len()>4095||input.bytes().any(|b|b<32||b==127||b==b'\\'){return Err(error("InvalidPath"));}
        let mut result=Vec::new();
        for part in input.split('/') {
            if part.is_empty()||part=="."||part==".."||part.len()>255||result.len()>=17{return Err(error("InvalidPath"));}
            result.push(CString::new(part).map_err(|_|error("InvalidPath"))?);
        }
        Ok(result)
    }
    fn no_acl(fd:&File,name:&CStr)->Result<(),SysErr>{
        let n=unsafe{libc::fgetxattr(fd.as_raw_fd(),name.as_ptr(),std::ptr::null_mut(),0)};
        if n>=0{return Err(error("PermissionDenied"));}
        let e=std::io::Error::last_os_error();
        if e.raw_os_error()==Some(libc::ENODATA){Ok(())}else{Err(ioe(e))}
    }
    fn private_dir(fd:&File, final_dir:bool)->Result<(),SysErr>{
        let meta=fd.metadata().map_err(ioe)?;
        let mode=meta.mode();
        if !meta.is_dir()||meta.uid()!=unsafe{libc::geteuid()}||mode&0o700!=0o700||mode&0o7022!=0||final_dir&&mode&0o077!=0{
            return Err(error("PermissionDenied"));
        }
        no_acl(fd,c"system.posix_acl_access")?;no_acl(fd,c"system.posix_acl_default")
    }
    pub(super) fn identity(fd:&File)->Result<(u64,u64),SysErr>{
        let m=fd.metadata().map_err(ioe)?;Ok((m.dev(),m.ino()))
    }
    fn filesystem_kind(fd:&File)->Result<u64,SysErr>{
        let mut st=std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe{libc::fstatfs(fd.as_raw_fd(),st.as_mut_ptr())}!=0{return Err(last());}
        let kind=unsafe{st.assume_init()}.f_type as u64; Ok(kind)
    }
    fn supported_fs(fd:&File)->Result<(),SysErr>{
        let kind=filesystem_kind(fd)?;
        // Explicit known local filesystem types. No NFS/remote/overlay fallback.
        if !matches!(kind,0x01021994|0xef53|0x58465342|0x9123683e){return Err(error("Unsupported"));}
        Ok(())
    }
    fn walk(root:&Path, parts:&[CString])->Result<Vec<File>,SysErr>{
        let mut held=vec![root_open(root)?];
        for part in parts.iter().take(parts.len()-1){
            private_dir(held.last().unwrap(),false)?;
            let child=dir_at(held.last().unwrap().as_raw_fd(),part)?;if identity(&child)?.0!=identity(held.last().unwrap())?.0{return Err(error("SandboxViolation"));}held.push(child);
        }
        private_dir(held.last().unwrap(),true)?;
        supported_fs(held.last().unwrap())?;
        Ok(held)
    }
    fn absent(parent:&File,leaf:&CStr)->Result<(),SysErr>{
        let mut st=std::mem::MaybeUninit::<libc::stat>::uninit();
        if unsafe{libc::fstatat(parent.as_raw_fd(),leaf.as_ptr(),st.as_mut_ptr(),libc::AT_SYMLINK_NOFOLLOW)}==0{return Err(error("AlreadyExists"));}
        let e=std::io::Error::last_os_error();if e.raw_os_error()==Some(libc::ENOENT){Ok(())}else{Err(ioe(e))}
    }
    pub(super) struct Writer {
        parts: Vec<CString>, held:Vec<File>, file:File,
        total:i64, offset:i64,
    }
    impl Writer {
        pub(super) fn open(root:&Path,anchor:&File,input:&str,total:i64)->Result<Self,SysErr>{
            if total<0{return Err(error("InvalidRange"));}
            let parts=components(input)?;
            let held=walk(root,&parts)?;if identity(&held[0])?!=identity(anchor)?{return Err(error("SandboxViolation"));}
            let parent=held.last().unwrap();
            absent(parent,parts.last().unwrap())?;
            let fd=unsafe{libc::openat(parent.as_raw_fd(),c".".as_ptr(),libc::O_TMPFILE|libc::O_RDWR|libc::O_CLOEXEC,0o600)};
            if fd<0{
                let e=std::io::Error::last_os_error();
                return Err(if matches!(e.raw_os_error(),Some(libc::EINVAL|libc::EISDIR|libc::EOPNOTSUPP|libc::ENOSYS)){error("Unsupported")}else{ioe(e)});
            }
            let file=unsafe{File::from_raw_fd(fd)};
            if unsafe{libc::fchmod(fd,0o600)}!=0{return Err(last());}
            let writer=Self{parts,held,file,total,offset:0};
            writer.file_ok(0)?;writer.revalidate(root)?;
            Ok(writer)
        }
        fn parent(&self)->&File{self.held.last().unwrap()}
        fn leaf(&self)->&CStr{self.parts.last().unwrap()}
        fn file_ok(&self,expected:i64)->Result<(),SysErr>{
            let m=self.file.metadata().map_err(ioe)?;
            if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o7777!=0o600||m.nlink()!=0||m.len()!=expected as u64{return Err(error("FileChanged"));}
            no_acl(&self.file,c"system.posix_acl_access")
        }
        fn revalidate(&self,root:&Path)->Result<(),SysErr>{
            let current=walk(root,&self.parts)?;
            if current.len()!=self.held.len(){return Err(error("SandboxViolation"));}
            for (idx,(old,new)) in self.held.iter().zip(current.iter()).enumerate(){
                private_dir(old,idx+1==self.held.len())?;
                if identity(old)?!=identity(new)?{return Err(error("SandboxViolation"));}
            }
            Ok(())
        }
        pub(super) fn append(&mut self,root:&Path,offset:i64,data:&[u8])->Result<i64,SysErr>{
            if offset!=self.offset||data.is_empty()||data.len()>WINDOW{return Err(error("InvalidRange"));}
            let end=offset.checked_add(data.len() as i64).filter(|n|*n<=self.total).ok_or_else(||error("InvalidRange"))?;
            self.revalidate(root)?;self.file_ok(offset)?;
            self.file.write_all(data).map_err(ioe)?;self.file_ok(end)?;
            self.offset=end;Ok(end)
        }
        pub(super) fn commit(self,root:&Path)->Result<PublishReceipt,SysErr>{
            if self.offset!=self.total{return Err(error("InvalidRange"));}
            self.file_ok(self.total)?;
            self.file.sync_all().map_err(ioe)?;
            self.revalidate(root)?;self.file_ok(self.total)?;
            absent(self.parent(),self.leaf())?;
            // Exactly one descriptor-bound link. No procfs/path fallback, no
            // retry even on unexpected syscall error.
            let rc=unsafe{libc::linkat(self.file.as_raw_fd(),c"".as_ptr(),self.parent().as_raw_fd(),self.leaf().as_ptr(),libc::AT_EMPTY_PATH)};
            if rc!=0{
                let e=std::io::Error::last_os_error();
                if matches!(e.raw_os_error(),Some(libc::EEXIST|libc::EACCES|libc::EPERM|libc::EOPNOTSUPP|libc::EINVAL|libc::ENOSYS|libc::ENOENT)){
                    return Err(if matches!(e.raw_os_error(),Some(libc::EINVAL|libc::EOPNOTSUPP|libc::ENOSYS)){error("Unsupported")}else{ioe(e)});
                }
                return Ok(PublishReceipt{committed:false,visibility_known:false,path_stable:false,durable:false,accepted_bytes:0,warning:"PublicationUnknown"});
            }
            // The inode is now visible in the held directory. A same-owner
            // rename concurrent with the link cannot be prevented on Linux.
            // Never remove/retry after visibility. Post-check only.
            let durable=self.parent().sync_all().is_ok()&&filesystem_kind(self.parent()).ok().is_some_and(|kind|kind!=0x01021994);
            let path_stable=(||->Result<bool,SysErr>{
                self.revalidate(root)?;
                let m=self.file.metadata().map_err(ioe)?;
                let mut st=std::mem::MaybeUninit::<libc::stat>::uninit();
                if unsafe{libc::fstatat(self.parent().as_raw_fd(),self.leaf().as_ptr(),st.as_mut_ptr(),libc::AT_SYMLINK_NOFOLLOW)}!=0{return Ok(false);}
                let st=unsafe{st.assume_init()};
                Ok(m.dev()==st.st_dev as u64&&m.ino()==st.st_ino as u64&&m.len()==self.total as u64)
            })().unwrap_or(false);
            let warning=match (path_stable,durable){(true,true)=>"",(false,true)=>"PathUnconfirmed",(true,false)=>"DurabilityUnconfirmed",(false,false)=>"PathAndDurabilityUnconfirmed"};
            Ok(PublishReceipt{committed:true,visibility_known:true,path_stable,durable,accepted_bytes:self.total,warning})
        }
    }
}
#[cfg(all(target_os="linux", target_arch="x86_64"))]
use linux::Writer;
#[cfg(all(target_os="macos",target_arch="aarch64"))]
use super::mac_cooperating_writer::{self as mac,Writer};
#[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
struct Writer;
pub(super) struct HeldByteWriters{files:HashMap<i64,Writer>,next:Option<i64>,
    #[cfg(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
    root_anchor:Result<std::fs::File,SysErr>,
}
impl HeldByteWriters{
    pub(super) fn new(root:&Path)->Self{
        #[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))] let _=root;
        Self{files:HashMap::new(),next:Some(FIRST),#[cfg(all(target_os="linux", target_arch="x86_64"))]root_anchor:linux::root_open(root),#[cfg(all(target_os="macos",target_arch="aarch64"))]root_anchor:mac::root_open(root)}
    }
    pub(super) fn set_root(&mut self,root:&Path){
        self.files.clear();
        #[cfg(all(target_os="linux", target_arch="x86_64"))] {self.root_anchor=linux::root_open(root);}
        #[cfg(all(target_os="macos",target_arch="aarch64"))] {self.root_anchor=mac::root_open(root);}
        #[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))] let _=root;
    }
    pub(super) fn open(&mut self,root:&Path,input:&str,total:i64)->Result<i64,SysErr>{
        #[cfg(all(target_os="linux", target_arch="x86_64"))]
        {
            if self.files.len()>=CAP{return Err(error("CapacityExceeded"));}
            let id=self.next.filter(|n|*n<LIMIT).ok_or_else(||error("CapacityExceeded"))?;
            let anchor=self.root_anchor.as_ref().map_err(|e|error(e.kind))?;let writer=Writer::open(root,anchor,input,total)?;
            self.next=id.checked_add(1);self.files.insert(id,writer);Ok(id)
        }
        #[cfg(not(all(target_os="linux", target_arch="x86_64")))]
        {let _=(root,input,total);Err(error("Unsupported"))}
    }
    pub(super) fn open_cooperating(&mut self,root:&Path,input:&str,total:i64)->Result<i64,SysErr>{
        #[cfg(all(target_os="macos",target_arch="aarch64"))]{
            if self.files.len()>=CAP{return Err(error("CapacityExceeded"));}
            let id=self.next.filter(|n|*n<LIMIT).ok_or_else(||error("CapacityExceeded"))?;
            let anchor=self.root_anchor.as_ref().map_err(|e|error(e.kind))?;let writer=Writer::open(root,anchor,input,total)?;
            self.next=id.checked_add(1);self.files.insert(id,writer);Ok(id)
        }
        #[cfg(not(all(target_os="macos",target_arch="aarch64")))]{let _=(root,input,total);Err(error("Unsupported"))}
    }
    pub(super) fn append(&mut self,root:&Path,id:i64,offset:i64,data:&[u8])->Result<i64,SysErr>{
        #[cfg(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
        {
            let mut writer=self.files.remove(&id).ok_or_else(||error("InvalidHandle"))?;
            let next=writer.append(root,offset,data)?;
            self.files.insert(id,writer);Ok(next)
        }
        #[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
        {let _=(root,id,offset,data);Err(error("Unsupported"))}
    }
    pub(super) fn commit(&mut self,root:&Path,id:i64)->Result<PublishReceipt,SysErr>{
        #[cfg(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
        {self.files.remove(&id).ok_or_else(||error("InvalidHandle"))?.commit(root)}
        #[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
        {let _=(root,id);Err(error("Unsupported"))}
    }
    pub(super) fn abort(&mut self,id:i64)->Result<bool,SysErr>{
        #[cfg(all(target_os="macos",target_arch="aarch64"))]
        {self.files.remove(&id).ok_or_else(||error("InvalidHandle"))?.abort()}
        #[cfg(all(target_os="linux", target_arch="x86_64"))]
        {self.files.remove(&id).map(|_|true).ok_or_else(||error("InvalidHandle"))}
        #[cfg(not(any(all(target_os="linux", target_arch="x86_64"),all(target_os="macos",target_arch="aarch64"))))]
        {let _=id;Err(error("Unsupported"))}
    }
    pub(super) fn clear(&mut self){self.files.clear();}
}
