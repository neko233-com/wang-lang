// Explicit, reviewed single-file apply. Not a multi-file transaction, an
// adversarial filesystem CAS, or a crash-durable journal. Mac/Linux only;
// systems without atomic exchange refuse before touching the source.
use super::*;
use super::{import_alias::plan_import_alias_mode,builtin_alias::plan_builtin_alias_mode};

pub const APPLY_ALIAS_FORMAT:&str="wang-refactor-import-apply/1";
const APPLY_SCOPE:Refusal=Refusal{code:"E_IMPORT_APPLY_SCOPE",message:"apply admits one ordinary local source with no dependencies or lock"};
const APPLY_UNSUPPORTED:Refusal=Refusal{code:"E_IMPORT_APPLY_UNSUPPORTED",message:"atomic reviewed source exchange is unavailable"};
const APPLY_IO:Refusal=Refusal{code:"E_IMPORT_APPLY_IO",message:"could not acquire exact local file custody or stage source"};

#[derive(Debug,Serialize)]
pub struct AliasApplyReceipt {
    pub status:&'static str,
    pub path:String,
    pub plan_sha256:String,
    pub before_sha256:String,
    pub after_sha256:String,
    pub recovery_file:Option<String>,
}

struct Review {
    plan_sha:String,
    inputs:Vec<SnapshotInput>,
    file:PlannedFile,
}
fn review(project:&Path,file:&str,old:&str,replacement:&str,snapshot:&str,plan:&str,builtin:bool)->Result<Review,Refusal>{
    if !is_sha256_pin(snapshot)||!is_sha256_pin(plan){return Err(INPUT);}
    let (p,inputs,file)=if builtin {
        let p=plan_builtin_alias_mode(project,file,old,replacement,Some(snapshot),true)?;
        (p.plan_sha256,p.inputs,p.file)
    } else {
        let p=plan_import_alias_mode(project,file,old,replacement,Some(snapshot),true)?;
        (p.plan_sha256,p.inputs,p.file)
    };
    if p!=plan{return Err(PLAN_MISMATCH);}
    if inputs.iter().any(|i|i.path=="wang.lock"&&i.sha256.is_some()){return Err(APPLY_SCOPE);}
    Ok(Review{plan_sha:p,inputs,file})
}

pub fn apply_import_alias(project:&Path,file:&str,old:&str,replacement:&str,
    snapshot:&str,plan:&str,builtin:bool)->Result<AliasApplyReceipt,Refusal> {
    #[cfg(any(target_os="macos",target_os="linux"))]
    { unix::apply(project,file,old,replacement,snapshot,plan,builtin,||{}) }
    #[cfg(not(any(target_os="macos",target_os="linux")))]
    {
        let _=(project,file,old,replacement,snapshot,plan,builtin);
        Err(APPLY_UNSUPPORTED)
    }
}

#[cfg(any(target_os="macos",target_os="linux"))]
mod unix {
    use super::*;
    use std::{ffi::{CStr,CString},fs::File,io::{Read,Seek,SeekFrom,Write},os::fd::{AsRawFd,FromRawFd},
        os::unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt}},sync::atomic::{AtomicU64,Ordering}};
    static NEXT:AtomicU64=AtomicU64::new(0);
    type Io<T>=std::io::Result<T>;
    #[derive(Clone,Copy,PartialEq,Eq)]
    struct Identity(u64,u64);
    fn identity(f:&File)->Io<Identity>{let m=f.metadata()?;Ok(Identity(m.dev(),m.ino()))}
    fn normal_file(f:&File)->Io<()> {
        let m=f.metadata()?;
        if !m.is_file()||m.nlink()!=1||m.mode()&0o7000!=0{return Err(std::io::Error::other("not ordinary single-link source"));}
        Ok(())
    }
    fn hold_dir(path:&Path)->Io<File>{
        if !path.is_absolute(){return Err(std::io::Error::other("relative directory"));}
        let flags=libc::O_RDONLY|libc::O_DIRECTORY;
        let mut f=File::options().read(true).custom_flags(flags|libc::O_NOFOLLOW|libc::O_CLOEXEC).open("/")?;
        for part in path.components(){
            match part {
                std::path::Component::RootDir=>{},
                std::path::Component::Normal(name)=>{
                    let leaf=CString::new(name.as_bytes()).map_err(|_|std::io::Error::other("invalid directory"))?;
                    f=open_at(&f,&leaf,flags,0)?;
                }
                _=>return Err(std::io::Error::other("nonordinary directory")),
            }
        }
        if !f.metadata()?.is_dir(){return Err(std::io::Error::other("not directory"));}Ok(f)
    }
    #[derive(Clone,Copy,PartialEq,Eq)]
    struct SourceMetadata{
        uid:u32,gid:u32,mode:u32,
        #[cfg(target_os="macos")]
        provenance:Option<OpaqueProvenance>,
    }
    #[cfg(target_os="macos")]
    #[derive(Clone,Copy,PartialEq,Eq)]
    struct OpaqueProvenance { length:usize, bytes:[u8;64] }
    #[cfg(target_os="macos")]
    fn provenance(f:&File)->Io<Option<OpaqueProvenance>> {
        const NAME:&[u8]=b"com.apple.provenance\0";
        let count=unsafe{libc::flistxattr(f.as_raw_fd(),std::ptr::null_mut(),0,0)};
        if count==0{return Ok(None);}
        if count!=NAME.len() as isize{return Err(std::io::Error::other("source has unsupported extended metadata"));}
        let mut names=[0u8;21];
        let got=unsafe{libc::flistxattr(f.as_raw_fd(),names.as_mut_ptr().cast(),names.len(),0)};
        if got!=count||names.as_slice()!=NAME{return Err(std::io::Error::other("source has unsupported extended metadata"));}
        // System-generated opaque provenance is never set, stripped or
        // interpreted. Fresh stage must naturally contain exactly these bytes.
        let mut bytes=[0u8;64];
        let length=unsafe{libc::fgetxattr(f.as_raw_fd(),c"com.apple.provenance".as_ptr(),
            bytes.as_mut_ptr().cast(),bytes.len(),0,0)};
        if length<=0||length as usize>bytes.len(){return Err(std::io::Error::other("unsupported provenance extent"));}
        Ok(Some(OpaqueProvenance{length:length as usize,bytes}))
    }
    fn unadorned(f:&File)->Io<SourceMetadata>{
        normal_file(f)?;
        let m=f.metadata()?;
        if m.uid()!=unsafe{libc::geteuid()}{return Err(std::io::Error::other("source not owned by caller"));}
        #[cfg(target_os="macos")]
        let provenance=provenance(f)?;
        #[cfg(target_os="linux")]
        {
            let xattrs=unsafe{libc::flistxattr(f.as_raw_fd(),std::ptr::null_mut(),0)};
            if xattrs!=0{return Err(std::io::Error::other("source has extended metadata or unsupported xattr check"));}
        }
        #[cfg(target_os="macos")]
        {
            // Same native ACL admission as the existing cooperating writer.
            unsafe extern "C" {
                fn acl_get_fd_np(fd:libc::c_int,kind:libc::c_int)->*mut libc::c_void;
                fn acl_free(acl:*mut libc::c_void)->libc::c_int;
            }
            let acl=unsafe{acl_get_fd_np(f.as_raw_fd(),0x100)};
            if !acl.is_null(){unsafe{acl_free(acl)};return Err(std::io::Error::other("source has ACL"));}
            if std::io::Error::last_os_error().raw_os_error()!=Some(libc::ENOENT) {
                return Err(std::io::Error::other("source ACL check unavailable"));
            }
            let mut st=std::mem::MaybeUninit::<libc::stat>::uninit();
            if unsafe{libc::fstat(f.as_raw_fd(),st.as_mut_ptr())}!=0
                || unsafe{st.assume_init()}.st_flags!=0 {
                return Err(std::io::Error::other("source has flags or unsupported metadata"));
            }
        }
        Ok(SourceMetadata{uid:m.uid(),gid:m.gid(),mode:m.mode()&0o777,
            #[cfg(target_os="macos")]
            provenance,
        })
    }
    fn open_at(parent:&File,name:&CStr,flags:libc::c_int,mode:libc::mode_t)->Io<File>{
        // One leaf relative to a held directory; no symlink traversal.
        let fd=unsafe{libc::openat(parent.as_raw_fd(),name.as_ptr(),flags|libc::O_NOFOLLOW|libc::O_CLOEXEC,mode as libc::c_uint)};
        if fd<0{return Err(std::io::Error::last_os_error());}
        Ok(unsafe{File::from_raw_fd(fd)})
    }
    fn leaf_file(parent:&File,name:&CStr)->Io<File>{
        let f=open_at(parent,name,libc::O_RDONLY|libc::O_NONBLOCK,0)?;
        normal_file(&f)?;Ok(f)
    }
    fn bounded_read(mut f:&File)->Io<Vec<u8>>{
        f.seek(SeekFrom::Start(0))?;
        let mut bytes=Vec::new();
        f.take(loader::REFACTOR_SOURCE_BYTES as u64+1).read_to_end(&mut bytes)?;
        if bytes.len()>loader::REFACTOR_SOURCE_BYTES{return Err(std::io::Error::other("source too large"));}
        Ok(bytes)
    }
    fn same(parent:&File,name:&CStr,id:Identity,bytes:&[u8])->bool{
        leaf_file(parent,name).and_then(|f|Ok(identity(&f)?==id&&bounded_read(&f)?==bytes)).unwrap_or(false)
    }
    fn same_source(parent:&File,name:&CStr,id:Identity,bytes:&[u8],meta:SourceMetadata)->bool{
        leaf_file(parent,name).and_then(|f|Ok(identity(&f)?==id&&unadorned(&f)?==meta&&bounded_read(&f)?==bytes)).unwrap_or(false)
    }
    fn unlink_exact(parent:&File,name:&CStr,id:Identity,bytes:&[u8])->bool{
        // Cooperating local caller only; the exact pre-unlink verification
        // does not purport to lock an adversarial directory namespace.
        if !same(parent,name,id,bytes){return false;}
        (unsafe{libc::unlinkat(parent.as_raw_fd(),name.as_ptr(),0)})==0
    }
    struct Lock<'a>{dir:&'a File,name:CString,id:Identity}
    impl Drop for Lock<'_>{fn drop(&mut self){let _=unlink_exact(self.dir,&self.name,self.id,b"");}}
    fn lock(parent:&File)->Io<Lock<'_>>{
        // Same root lock used by cooperating manifest edits.
        let name=CString::new(".wang-add.lock").unwrap();
        let f=open_at(parent,&name,libc::O_WRONLY|libc::O_CREAT|libc::O_EXCL,0o600)?;
        let id=identity(&f)?;
        Ok(Lock{dir:parent,name,id})
    }
    fn exchange(parent:&File,a:&CStr,b:&CStr)->Io<()>{
        #[cfg(target_os="macos")]
        let rc=unsafe{libc::renameatx_np(parent.as_raw_fd(),a.as_ptr(),parent.as_raw_fd(),b.as_ptr(),libc::RENAME_SWAP)};
        #[cfg(target_os="linux")]
        let rc=unsafe{libc::syscall(libc::SYS_renameat2,parent.as_raw_fd(),a.as_ptr(),parent.as_raw_fd(),b.as_ptr(),libc::RENAME_EXCHANGE)};
        if rc!=0{return Err(std::io::Error::last_os_error());}Ok(())
    }
    fn exact_input_result(root:&LocalWorkspaceRoot,seen:&Review)->bool{
        let Ok(after)=snapshot_mode(root,true) else{return false;};
        if !after.loaded.manifest.dependencies.is_empty(){return false;}
        let mut expected=BTreeMap::new();
        for input in &seen.inputs {
            let sha=if input.path==seen.file.path{Some(seen.file.result_sha256.clone())}else{input.sha256.clone()};
            if expected.insert(input.path.clone(),sha).is_some(){return false;}
        }
        let actual=snapshot_inputs(&after).into_iter().map(|input|(input.path,input.sha256)).collect::<BTreeMap<_,_>>();
        actual==expected
    }
    pub(super) fn apply(project:&Path,file:&str,old:&str,replacement:&str,snapshot:&str,plan:&str,
        builtin:bool,before_exchange:impl FnOnce())->Result<AliasApplyReceipt,Refusal>{
        // Strict prospective checker/ownership proof before any staged bytes.
        let seen=review(project,file,old,replacement,snapshot,plan,builtin)?;
        let (root,base)=open_snapshot_mode(project,Some(snapshot),true)?;
        if !base.loaded.manifest.dependencies.is_empty(){return Err(APPLY_SCOPE);}
        let full=root.admit_file(&root.path().join(file)).map_err(|_|APPLY_SCOPE)?;
        let parent_path=full.parent().ok_or(APPLY_SCOPE)?;
        let parent_path=root.admit_dir(parent_path).map_err(|_|APPLY_SCOPE)?;
        let leaf=CString::new(full.file_name().ok_or(APPLY_SCOPE)?.as_bytes()).map_err(|_|APPLY_SCOPE)?;
        let root_dir=hold_dir(root.path()).map_err(|_|APPLY_IO)?;
        let parent=hold_dir(&parent_path).map_err(|_|APPLY_IO)?;
        let parent_id=identity(&parent).map_err(|_|APPLY_IO)?;
        let _lock=lock(&root_dir).map_err(|_|APPLY_IO)?;
        let original=leaf_file(&parent,&leaf).map_err(|_|APPLY_IO)?;
        let old_id=identity(&original).map_err(|_|APPLY_IO)?;
        let meta=unadorned(&original).map_err(|_|APPLY_SCOPE)?;
        let before=bounded_read(&original).map_err(|_|APPLY_IO)?;
        if hex(&Sha256::digest(&before))!=seen.file.base_sha256{return Err(STALE);}
        let raw=std::str::from_utf8(&before).map_err(|_|APPLY_IO)?;
        let (rederived,replaced)=plan_file(file,raw,seen.file.edits.clone()).map_err(|_|APPLY_IO)?;
        if rederived!=seen.file{return Err(PLAN_MISMATCH);}
        let after=replaced.into_bytes();
        let stage=loop {
            let n=NEXT.fetch_add(1,Ordering::Relaxed);
            let name=CString::new(format!(".wang-refactor-{}-{n}.tmp",std::process::id())).unwrap();
            match open_at(&parent,&name,libc::O_RDWR|libc::O_CREAT|libc::O_EXCL,0o600){
                Ok(f)=>break (name,f),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>return Err(APPLY_IO),
                Err(_)=>return Err(APPLY_IO),
            }
        };
        let (stage_name,mut staged)=stage;
        let new_id=identity(&staged).map_err(|_|APPLY_IO)?;
        let stage_result=(||->Io<()>{
            staged.write_all(&after)?;
            let mode=meta.mode as libc::mode_t;
            if unsafe{libc::fchmod(staged.as_raw_fd(),mode)}!=0{return Err(std::io::Error::last_os_error());}
            if unadorned(&staged)?!=meta{return Err(std::io::Error::other("staged mode/owner/group metadata mismatch"));}
            staged.sync_all()?;
            Ok(())
        })();
        if stage_result.is_err(){
            if let Ok(bytes)=bounded_read(&staged){let _=unlink_exact(&parent,&stage_name,new_id,&bytes);}
            return Err(APPLY_IO);
        }
        // Re-derive from the exact still-current graph after acquiring custody,
        // before the single atomic exchange. Source plan, metadata, and hashes
        // must all still match (lock/stage files are never in the source graph).
        let verified=review(project,file,old,replacement,snapshot,plan,builtin);
        if verified.is_err() || hold_dir(&parent_path).and_then(|f|identity(&f)).ok()!=Some(parent_id)
            || !same_source(&parent,&leaf,old_id,&before,meta) || !same_source(&parent,&stage_name,new_id,&after,meta) {
            let _=unlink_exact(&parent,&stage_name,new_id,&after); return Err(STALE);
        }
        before_exchange();
        if !same_source(&parent,&leaf,old_id,&before,meta) || !same_source(&parent,&stage_name,new_id,&after,meta) {
            let _=unlink_exact(&parent,&stage_name,new_id,&after);return Err(STALE);
        }
        if exchange(&parent,&leaf,&stage_name).is_err(){
            let _=unlink_exact(&parent,&stage_name,new_id,&after);return Err(APPLY_UNSUPPORTED);
        }
        let relative=Path::new(file).parent().unwrap_or(Path::new("")).join(stage_name.to_str().map_err(|_|APPLY_IO)?)
            .to_string_lossy().into_owned();
        let receipt=|status,recovery_file|AliasApplyReceipt{
            status,path:file.to_owned(),plan_sha256:seen.plan_sha.clone(),
            before_sha256:seen.file.base_sha256.clone(),after_sha256:seen.file.result_sha256.clone(),recovery_file
        };
        // Preserve the displaced entry until both exact identities/bytes and
        // the prospective source graph have been verified, not just the target.
        let committed=same_source(&parent,&leaf,new_id,&after,meta)&&same_source(&parent,&stage_name,old_id,&before,meta)
            && hold_dir(&parent_path).and_then(|f|identity(&f)).ok()==Some(parent_id)
            && exact_input_result(&root,&seen);
        if committed {
            return Ok(if unlink_exact(&parent,&stage_name,old_id,&before){receipt("applied",None)}
                else{receipt("applied-backup-retained",Some(relative))});
        }
        // Roll back only our exact published bytes and exact displaced entry.
        // If another actor touched either, preserve both for explicit recovery.
        if same_source(&parent,&leaf,new_id,&after,meta)&&same_source(&parent,&stage_name,old_id,&before,meta)
            && exchange(&parent,&leaf,&stage_name).is_ok()
            && same_source(&parent,&leaf,old_id,&before,meta)&&same_source(&parent,&stage_name,new_id,&after,meta)
        {
            return Ok(if unlink_exact(&parent,&stage_name,new_id,&after){receipt("rolled-back",None)}
                else{receipt("rollback-backup-retained",Some(relative))});
        }
        Ok(receipt("recovery-conflict",Some(relative)))
    }
}

#[cfg(all(test,any(target_os="macos",target_os="linux")))]
mod tests {
    use super::*;
    use std::{fs,time::{SystemTime,UNIX_EPOCH}};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new()->Self{
            use std::sync::atomic::{AtomicU64,Ordering};
            static NEXT_FIXTURE:AtomicU64=AtomicU64::new(0);
            let root=std::env::temp_dir().canonicalize().unwrap();
            let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let dir=(0..16).find_map(|_|{
                let sequence=NEXT_FIXTURE.fetch_add(1,Ordering::Relaxed);
                let path=root.join(format!("wang-alias-apply-{}-{n}-{sequence}",std::process::id()));
                match fs::create_dir(&path){
                    Ok(())=>Some(path),
                    Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>None,
                    Err(e)=>panic!("fixture create error: {e}"),
                }
            }).expect("could not create unique apply fixture");
            fs::write(dir.join("wang.toml"),"[package]\nname=\"alias-apply-fixture\"\nentry=\"Main.wang\"\n").unwrap();
            fs::write(dir.join("Main.wang"),"import \"Logic.wang\" as logic; fn main() { Io.Println(logic.Value()); }\n").unwrap();
            fs::write(dir.join("Logic.wang"),"pub fn Value() -> int32 { return 7; }\n").unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture{
        fn drop(&mut self){for file in ["Main.wang","Logic.wang","wang.toml"]{let _=fs::remove_file(self.0.join(file));}let _=fs::remove_dir(&self.0);}
    }
    #[test]
    fn apply_requires_exact_plan_and_no_stale_or_conflict_overwrite(){
        use std::os::unix::fs::{PermissionsExt,MetadataExt};
        let f=Fixture::new();
        fs::set_permissions(f.0.join("Main.wang"),fs::Permissions::from_mode(0o640)).unwrap();
        let p=plan_import_alias(&f.0,"Main.wang","logic","Logic",None).unwrap();
        let before=fs::read_to_string(f.0.join("Main.wang")).unwrap();
        assert!(apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&"0".repeat(64),false).is_err());
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),before);
        let changed=unix::apply(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false,||{
            fs::write(f.0.join("Main.wang"),format!("{before}// other writer\n")).unwrap();
        });
        assert!(changed.is_err());
        assert!(fs::read_to_string(f.0.join("Main.wang")).unwrap().ends_with("// other writer\n"),"pre-exchange hook was not reached: {changed:?}");
        fs::write(f.0.join("Main.wang"),&before).unwrap();
        let rollback=unix::apply(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false,||{
            fs::write(f.0.join("Logic.wang"),"pub fn Value() -> int32 { return 8; }\n").unwrap();
        }).unwrap();
        assert_eq!(rollback.status,"rolled-back");
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),before);
        assert!(fs::read_to_string(f.0.join("Logic.wang")).unwrap().contains("return 8"));
        fs::write(f.0.join("Logic.wang"),"pub fn Value() -> int32 { return 7; }\n").unwrap();
        let result=apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false).unwrap();
        assert_eq!(result.status,"applied");
        assert_eq!(fs::metadata(f.0.join("Main.wang")).unwrap().mode()&0o777,0o640);
        assert!(fs::read_to_string(f.0.join("Main.wang")).unwrap().contains("as Logic;"));
        assert!(apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false).is_err());
        assert!(!f.0.join(".wang-add.lock").exists());
        assert_eq!(fs::read_dir(&f.0).unwrap().count(),3);
    }
    #[test]
    fn mixed_local_and_embedded_alias_apply_requires_fresh_review(){
        let f=Fixture::new();
        let old=r#"import "Logic.wang" as logic;
import baseenc;
fn main(){ Io.Println(logic.Value()); Io.Println(baseenc.base64(true).encode(b"f")); }
"#;
        fs::write(f.0.join("Main.wang"),old).unwrap();
        let logic=fs::read(f.0.join("Logic.wang")).unwrap();
        let local=plan_import_alias(&f.0,"Main.wang","logic","Logic",None).unwrap();
        assert!(local.inputs.iter().any(|i|i.path=="<wang-stdlib>/BaseEnc.wang"&&i.sha256.is_some()));
        let old_builtin=plan_builtin_alias_mode(&f.0,"Main.wang","baseenc","BaseEnc",None,true).unwrap();
        let applied=apply_import_alias(&f.0,"Main.wang","logic","Logic",&local.snapshot_sha256,&local.plan_sha256,false).unwrap();
        assert_eq!(applied.status,"applied");
        let middle=fs::read_to_string(f.0.join("Main.wang")).unwrap();
        assert!(middle.contains("import \"Logic.wang\" as Logic;"));
        assert!(middle.contains("import baseenc;"));
        assert!(apply_import_alias(&f.0,"Main.wang","baseenc","BaseEnc",&old_builtin.snapshot_sha256,&old_builtin.plan_sha256,true).is_err());
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),middle);
        let builtin=plan_builtin_alias_mode(&f.0,"Main.wang","baseenc","BaseEnc",None,true).unwrap();
        let applied=apply_import_alias(&f.0,"Main.wang","baseenc","BaseEnc",&builtin.snapshot_sha256,&builtin.plan_sha256,true).unwrap();
        assert_eq!(applied.status,"applied");
        let after=fs::read_to_string(f.0.join("Main.wang")).unwrap();
        assert!(after.contains("import BaseEnc;"));
        assert_eq!(fs::read(f.0.join("Logic.wang")).unwrap(),logic);
        assert_eq!(fs::read_dir(&f.0).unwrap().count(),3);
        let project=Project::discover(&f.0).unwrap();
        assert!(crate::driver::build_project(&project,None).is_ok());
    }
    #[test]
    fn meaningful_extended_metadata_refuses_without_rewrite() {
        use std::os::fd::AsRawFd;
        let f=Fixture::new();
        let p=plan_import_alias(&f.0,"Main.wang","logic","Logic",None).unwrap();
        let source=f.0.join("Main.wang");
        let before=fs::read(&source).unwrap();
        let held=fs::File::options().read(true).write(true).open(&source).unwrap();
        let name=c"user.wang-refactor-test";
        #[cfg(target_os="macos")]
        let rc=unsafe{libc::fsetxattr(held.as_raw_fd(),name.as_ptr(),b"x".as_ptr().cast(),1,0,0)};
        #[cfg(target_os="linux")]
        let rc=unsafe{libc::fsetxattr(held.as_raw_fd(),name.as_ptr(),b"x".as_ptr().cast(),1,0)};
        assert_eq!(rc,0,"synthetic fixture requires actual xattr support");
        assert!(apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false).is_err());
        assert_eq!(fs::read(&source).unwrap(),before);
    }
    #[test]
    fn hardlink_and_symlink_targets_refuse_before_write() {
        let f=Fixture::new();
        let p=plan_import_alias(&f.0,"Main.wang","logic","Logic",None).unwrap();
        let source=f.0.join("Main.wang");
        let linked=f.0.join("Other.wang");
        let before=fs::read(&source).unwrap();
        fs::hard_link(&source,&linked).unwrap();
        assert!(apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false).is_err());
        assert_eq!(fs::read(&source).unwrap(),before);
        fs::remove_file(&source).unwrap();
        std::os::unix::fs::symlink(&linked,&source).unwrap();
        assert!(apply_import_alias(&f.0,"Main.wang","logic","Logic",&p.snapshot_sha256,&p.plan_sha256,false).is_err());
        assert_eq!(fs::read(&linked).unwrap(),before);
        fs::remove_file(&source).unwrap();
        fs::remove_file(&linked).unwrap();
    }
}
