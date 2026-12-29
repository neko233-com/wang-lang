// Ordinary cooperating single-writer in a private owned directory only.
// Darwin no-replace rename is not descriptor-only and cannot defend against
// hostile same-UID path mutation. No protected anchor or durability claim.
use super::held_byte_writer::PublishReceipt;
use super::SysErr;
use std::{ffi::{CStr,CString},fs::File,io::Write,os::unix::{ffi::OsStrExt,fs::MetadataExt,io::{AsRawFd,FromRawFd}},path::{Component,Path}};
const TOTAL:i64=1<<40;
const WINDOW:usize=1<<20;
const FLAGS:i32=libc::O_RDONLY|libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC;
extern "C" {fn acl_get_fd_np(fd:libc::c_int,kind:libc::c_int)->*mut libc::c_void;fn acl_free(acl:*mut libc::c_void)->libc::c_int;}
fn err(kind:&'static str)->SysErr{SysErr{kind,message:String::new(),path:String::new()}}
fn ioe(e:std::io::Error)->SysErr{match e.raw_os_error(){Some(libc::ENOENT)=>err("NotFound"),Some(libc::EACCES|libc::EPERM)=>err("PermissionDenied"),Some(libc::EEXIST)=>err("AlreadyExists"),Some(libc::ELOOP|libc::EXDEV)=>err("SandboxViolation"),Some(libc::ENOTDIR|libc::EINVAL|libc::ENAMETOOLONG)=>err("InvalidPath"),Some(libc::ENOTSUP|libc::ENOSYS)=>err("Unsupported"),Some(libc::ESTALE)=>err("FileChanged"),_=>err("IoError")}}
fn last()->SysErr{ioe(std::io::Error::last_os_error())}
fn dir_at(parent:i32,name:&CStr)->Result<File,SysErr>{let fd=unsafe{libc::openat(parent,name.as_ptr(),FLAGS)};if fd<0{return Err(last())}Ok(unsafe{File::from_raw_fd(fd)})}
pub(super) fn root_open(root:&Path)->Result<File,SysErr>{
 if !root.is_absolute()||root.as_os_str().as_bytes().len()>4095{return Err(err("InvalidPath"))}
 let mut fd=dir_at(libc::AT_FDCWD,c"/")?;
 for c in root.components(){match c{Component::RootDir=>{},Component::Normal(n)=>{let s=CString::new(n.as_bytes()).map_err(|_|err("InvalidPath"))?;fd=dir_at(fd.as_raw_fd(),&s)?},_=>return Err(err("InvalidPath"))}}
 Ok(fd)
}
fn parts(input:&str)->Result<Vec<CString>,SysErr>{
 if input.is_empty()||input.len()>4095||input.bytes().any(|b|b<32||b==127||b==b'\\'){return Err(err("InvalidPath"))}
 let mut out=Vec::new();for p in input.split('/'){if p.is_empty()||p=="."||p==".."||p.len()>255||out.len()>=17{return Err(err("InvalidPath"))}out.push(CString::new(p).map_err(|_|err("InvalidPath"))?)}
 if out.last().is_some_and(|x|x.as_bytes().starts_with(b".wang-stage-")){return Err(err("InvalidPath"))}Ok(out)
}
fn no_acl(f:&File)->Result<(),SysErr>{let a=unsafe{acl_get_fd_np(f.as_raw_fd(),0x100)};if !a.is_null(){unsafe{acl_free(a)};return Err(err("PermissionDenied"))}let e=std::io::Error::last_os_error();if e.raw_os_error()==Some(libc::ENOENT){Ok(())}else{Err(ioe(e))}}
fn identity(f:&File)->Result<(u64,u64),SysErr>{let m=f.metadata().map_err(ioe)?;Ok((m.dev(),m.ino()))}
fn private_dir(f:&File,final_dir:bool)->Result<(),SysErr>{let m=f.metadata().map_err(ioe)?;if !m.is_dir()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o700!=0o700||m.mode()&0o7022!=0||final_dir&&m.mode()&0o077!=0{return Err(err("PermissionDenied"))}no_acl(f)}
fn local(f:&File)->Result<(),SysErr>{let mut s=std::mem::MaybeUninit::<libc::statfs>::uninit();if unsafe{libc::fstatfs(f.as_raw_fd(),s.as_mut_ptr())}!=0{return Err(last())}let s=unsafe{s.assume_init()};let kind=unsafe{CStr::from_ptr(s.f_fstypename.as_ptr())};if s.f_flags&(libc::MNT_LOCAL as u32)==0||!matches!(kind.to_bytes(),b"apfs"|b"hfs"){return Err(err("Unsupported"))}Ok(())}
fn walk(root:&Path,parts:&[CString])->Result<Vec<File>,SysErr>{let mut stack=vec![root_open(root)?];for p in parts.iter().take(parts.len()-1){let parent=stack.last().ok_or(err("InvalidPath"))?;private_dir(parent,false)?;let child=dir_at(parent.as_raw_fd(),p)?;if identity(parent)?.0!=identity(&child)?.0{return Err(err("SandboxViolation"))}stack.push(child)}let parent=stack.last().ok_or(err("InvalidPath"))?;private_dir(parent,true)?;local(parent)?;Ok(stack)}
fn leaf_stat(parent:&File,name:&CStr)->Result<libc::stat,SysErr>{let mut s=std::mem::MaybeUninit::<libc::stat>::uninit();if unsafe{libc::fstatat(parent.as_raw_fd(),name.as_ptr(),s.as_mut_ptr(),libc::AT_SYMLINK_NOFOLLOW)}!=0{return Err(last())}Ok(unsafe{s.assume_init()})}
fn absent(parent:&File,name:&CStr)->Result<(),SysErr>{match leaf_stat(parent,name){Ok(_)=>Err(err("AlreadyExists")),Err(e) if e.kind=="NotFound"=>Ok(()),Err(e)=>Err(e)}}
pub(super) struct Writer{parts:Vec<CString>,held:Vec<File>,file:File,stage:CString,id:(u64,u64),total:i64,offset:i64,cleanup:bool}
impl Writer{
 fn parent(&self)->&File{self.held.last().expect("nonempty held ancestry")}
 fn leaf(&self)->&CStr{self.parts.last().expect("nonempty path")}
 fn file_ok(&self,expected:i64)->Result<(),SysErr>{let m=self.file.metadata().map_err(ioe)?;if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o7777!=0o600||m.nlink()!=1||m.len()!=expected as u64||(m.dev(),m.ino())!=self.id{return Err(err("FileChanged"))}no_acl(&self.file)}
 fn exact(&self,name:&CStr)->Result<bool,SysErr>{let s=leaf_stat(self.parent(),name)?;Ok((s.st_dev as u64,s.st_ino as u64)==self.id)}
 fn revalidate(&self,root:&Path)->Result<(),SysErr>{let current=walk(root,&self.parts)?;if current.len()!=self.held.len(){return Err(err("SandboxViolation"))}for(i,(a,b))in self.held.iter().zip(current.iter()).enumerate(){private_dir(a,i+1==self.held.len())?;if identity(a)?!=identity(b)?{return Err(err("SandboxViolation"))}}Ok(())}
 pub(super) fn open(root:&Path,anchor:&File,input:&str,total:i64)->Result<Self,SysErr>{
  if !(0..=TOTAL).contains(&total){return Err(err("InvalidRange"))}
  let parts=parts(input)?;let held=walk(root,&parts)?;if identity(&held[0])?!=identity(anchor)?{return Err(err("SandboxViolation"))}
  let parent=held.last().ok_or(err("InvalidPath"))?;let leaf=parts.last().ok_or(err("InvalidPath"))?;
  if unsafe{libc::flock(parent.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0{return Err(err(if std::io::Error::last_os_error().raw_os_error()==Some(libc::EWOULDBLOCK){"AlreadyExists"}else{"Unsupported"}))}
  absent(parent,leaf)?;let random=crate::secure_random::secure_random_bytes(16).map_err(|_|err("IoError"))?;
  let stage=CString::new(format!(".wang-stage-{}",hex::encode(random))).map_err(|_|err("IoError"))?;
  let fd=unsafe{libc::openat(parent.as_raw_fd(),stage.as_ptr(),libc::O_CREAT|libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC|libc::O_RDWR,0o600)};
  if fd<0{return Err(last())}let file=unsafe{File::from_raw_fd(fd)};let id=identity(&file)?;
  let w=Self{parts,held,file,stage,id,total,offset:0,cleanup:true};
  w.file_ok(0)?;if !w.exact(&w.stage)?{return Err(err("FileChanged"))}w.revalidate(root)?;Ok(w)
 }
 pub(super) fn append(&mut self,root:&Path,offset:i64,data:&[u8])->Result<i64,SysErr>{
  if offset!=self.offset||offset<0||offset>self.total||data.is_empty()||data.len()>WINDOW||data.len() as i64>self.total-offset{return Err(err("InvalidRange"))}
  self.revalidate(root)?;self.file_ok(offset)?;if !self.exact(&self.stage)?{return Err(err("FileChanged"))}
  self.file.write_all(data).map_err(ioe)?;let next=offset+data.len() as i64;self.file_ok(next)?;if !self.exact(&self.stage)?{return Err(err("FileChanged"))}self.offset=next;Ok(next)
 }
 fn cleanup_stage(&mut self)->Result<bool,SysErr>{
  if !self.cleanup{return Err(err("InvalidHandle"))}self.cleanup=false;
  if !self.exact(&self.stage)?{return Err(err("FileChanged"))}
  if unsafe{libc::unlinkat(self.parent().as_raw_fd(),self.stage.as_ptr(),0)}!=0{return Err(last())}Ok(true)
 }
 pub(super) fn abort(mut self)->Result<bool,SysErr>{self.cleanup_stage()}
 pub(super) fn commit(mut self,root:&Path)->Result<PublishReceipt,SysErr>{
  if self.offset!=self.total{return Err(err("InvalidRange"))}
  self.revalidate(root)?;self.file_ok(self.total)?;if !self.exact(&self.stage)?{return Err(err("FileChanged"))}absent(self.parent(),self.leaf())?;self.file.sync_all().map_err(ioe)?;
  self.revalidate(root)?;self.file_ok(self.total)?;if !self.exact(&self.stage)?{return Err(err("FileChanged"))}
  self.cleanup=false;let fd=self.parent().as_raw_fd();
  if unsafe{libc::renameatx_np(fd,self.stage.as_ptr(),fd,self.leaf().as_ptr(),libc::RENAME_EXCL)}!=0{
   let error=std::io::Error::last_os_error();if error.raw_os_error()==Some(libc::EEXIST){self.cleanup=true;return Err(err("AlreadyExists"))}
   return Ok(PublishReceipt{committed:false,visibility_known:false,path_stable:false,durable:false,accepted_bytes:self.offset,warning:"PublicationUnknown"})
  }
  let stable=self.revalidate(root).is_ok()&&self.file_ok(self.total).is_ok()&&self.exact(self.leaf()).unwrap_or(false);
  let _=self.parent().sync_all();Ok(PublishReceipt{committed:true,visibility_known:true,path_stable:stable,durable:false,accepted_bytes:self.total,warning:if stable{"DurabilityUnconfirmed"}else{"PathAndDurabilityUnconfirmed"}})
 }
}
impl Drop for Writer{fn drop(&mut self){if self.cleanup{let _=self.cleanup_stage();}}}
