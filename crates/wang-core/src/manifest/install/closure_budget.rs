//! Linux/macOS ARM64 supervised exact closure acquisition. Owned logical stage
//! bytes/entries are observed before, during and after each Git command;
//! RLIMIT_FSIZE is a hard per-file cap, NOT a filesystem quota. No claims
//! about physical peak disk use or platform support outside this lane.
use std::{collections::BTreeSet,fs::{self,File},io::ErrorKind,path::Path,
    process::{Command,Stdio},time::{Duration,Instant}};

const MAX_SOURCES:usize=32;
const MAX_COMMANDS:usize=512;
const MAX_ENTRIES:usize=65_536;
const MAX_TREE_BYTES:usize=8*1024*1024;
const FREE_FLOOR:u64=64*1024*1024;
const BOUND:&str="E_GIT_CLOSURE_BOUND: supervised acquisition budget exceeded";
const UNSAFE_PATH:&str="E_GIT_CLOSURE_PATH: stage is not an ordinary owned tree";

#[cfg(all(target_os="macos",target_arch="aarch64"))]
struct MacGroupAnchor{
    child:Option<std::process::Child>,
    input:Option<std::process::ChildStdin>,
    pid:libc::pid_t,
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
fn mac_observe_child(child:&std::process::Child)->Result<bool,String>{
    let pid=i32::try_from(child.id()).ok().filter(|p|*p>0)
        .ok_or("E_GIT_CLOSURE_ACQUIRE: invalid supervised Mac child identity")?;
    let mut info=unsafe{std::mem::zeroed::<libc::siginfo_t>()};
    let waited=unsafe{libc::waitid(libc::P_PID,pid as libc::id_t,&mut info,libc::WEXITED|libc::WNOHANG|libc::WNOWAIT)};
    if waited!=0{return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac child ownership unavailable".into());}
    let observed=unsafe{info.si_pid()};
    if observed!=0&&observed!=pid{return Err("E_GIT_CLOSURE_ACQUIRE: unexpected supervised Mac child identity".into());}
    Ok(observed==pid)
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
fn mac_reap_child(child:&mut std::process::Child)->Result<std::process::ExitStatus,String>{
    let end=Instant::now()+Duration::from_secs(1);
    loop{
        match child.try_wait(){
            Ok(Some(status))=>return Ok(status),
            Ok(None)=>{},
            Err(error) if error.kind()==ErrorKind::Interrupted=>{},
            Err(_)=>return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac child reap failed".into()),
        }
        if Instant::now()>=end{return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac child reap deadline".into());}
        std::thread::sleep(Duration::from_millis(10));
    }
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
impl MacGroupAnchor{
    fn new()->Result<Self,String>{
        use std::os::unix::{fs::{MetadataExt,PermissionsExt},process::CommandExt};
        let path=Path::new("/bin/cat");
        let trusted=fs::symlink_metadata(path).is_ok_and(|m|m.is_file()&&m.uid()==0&&
            m.permissions().mode()&0o111!=0&&m.permissions().mode()&0o022==0)
            &&path.canonicalize().ok().as_deref()==Some(path);
        if !trusted{return Err("E_GIT_CLOSURE_SCOPE: standard Mac process anchor unavailable".into());}
        // XNU rejects a group whose only member is an unreaped zombie.
        // Hold a live, owned, zero-input system process until group retirement.
        let mut child=Command::new(path).env_clear().stdin(Stdio::piped())
            .stdout(Stdio::null()).stderr(Stdio::null()).process_group(0)
            .spawn().map_err(|_|"E_GIT_CLOSURE_ACQUIRE: cannot start Mac process anchor")?;
        let pid=i32::try_from(child.id()).unwrap_or(0);
        let input=child.stdin.take();
        let anchor=Self{child:Some(child),input,pid};
        anchor.verify_live()?;
        Ok(anchor)
    }
    fn verify_live(&self)->Result<(),String>{
        let child=self.child.as_ref().ok_or("E_GIT_CLOSURE_ACQUIRE: Mac process anchor unavailable")?;
        if self.pid<=0||self.input.is_none()||mac_observe_child(child)?||
           unsafe{libc::getpgid(self.pid)}!=self.pid{
            return Err("E_GIT_CLOSURE_ACQUIRE: Mac process anchor is no longer live and owned".into());
        }
        Ok(())
    }
    fn verify_git(&self,child:&std::process::Child)->Result<(),String>{
        let pid=i32::try_from(child.id()).ok().filter(|p|*p>0)
            .ok_or("E_GIT_CLOSURE_ACQUIRE: invalid supervised Mac Git identity")?;
        // CommandExt::process_group enrolled the child before exec. If it
        // is still live, independently confirm that exact group, allowing
        // only the normal race where an owned child has already exited.
        if !mac_observe_child(child)?&&unsafe{libc::getpgid(pid)}!=self.pid&&
           !mac_observe_child(child)?{
            return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac Git left its owned group".into());
        }
        Ok(())
    }
    fn retire(&mut self)->Result<(),String>{
        use std::os::unix::process::ExitStatusExt;
        if self.child.is_none(){return Err("E_GIT_CLOSURE_ACQUIRE: Mac process anchor already retired".into());}
        let live=self.verify_live().is_ok();
        // No EPERM or other group-signal error is treated as success.
        // The sole owner keeps the anchor PID reserved through this signal.
        let killed=live&&unsafe{libc::kill(-self.pid,libc::SIGKILL)}==0;
        self.input.take(); // Close the never-written pipe even on failure.
        let mut child=self.child.take().expect("checked owned Mac anchor");
        let status=mac_reap_child(&mut child)?;
        if !killed||status.signal()!=Some(libc::SIGKILL){
            return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac group retirement failed".into());
        }
        Ok(())
    }
    fn retire_git(&mut self,child:&mut std::process::Child)->Result<std::process::ExitStatus,String>{
        let enrolled=self.verify_git(child).is_ok();
        let retired=self.retire().is_ok();
        if !enrolled||!retired{
            // Best effort only for this still-owned direct child, never a
            // guessed group, and never a successful outcome on this path.
            if mac_observe_child(child)==Ok(false){let _=child.kill();}
        }
        let status=mac_reap_child(child)?;
        if !enrolled||!retired{return Err("E_GIT_CLOSURE_ACQUIRE: supervised Mac Git group could not retire".into());}
        Ok(status)
    }
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
impl Drop for MacGroupAnchor{
    fn drop(&mut self){
        if self.child.is_some(){let _=self.retire();}
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(in crate::manifest) struct Extent{pub(in crate::manifest) bytes:u64,pub(in crate::manifest) entries:usize}
pub(in crate::manifest) struct Budget{
    deadline:Instant,
    source_limit:usize,
    total_limit:u64,
    file_limit:u64,
    sources:usize,
    commands:usize,
    completed:Extent,
}
impl Budget{
    pub(in crate::manifest) fn new(sources:usize,stage_bytes:u64,file_bytes:u64,seconds:u64)->Result<Self,String>{
        if !cfg!(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))){
            return Err("E_GIT_CLOSURE_SCOPE: supervised cold acquisition requires Linux or macOS ARM64".into());
        }
        if !(1..=MAX_SOURCES).contains(&sources)||!(1024*1024..=1024*1024*1024).contains(&stage_bytes)||
            !(1024..=256*1024*1024).contains(&file_bytes)||file_bytes>stage_bytes||!(1..=300).contains(&seconds){
            return Err(BOUND.into());
        }
        let deadline=Instant::now().checked_add(Duration::from_secs(seconds)).ok_or(BOUND)?;
        Ok(Self{deadline,source_limit:sources,total_limit:stage_bytes,file_limit:file_bytes,sources:0,commands:0,completed:Extent::default()})
    }
    pub(in crate::manifest) fn check_deadline(&self)->Result<(),String>{self.tick()}
    fn tick(&self)->Result<(),String>{
        if Instant::now()>=self.deadline{Err("E_GIT_CLOSURE_TIMEOUT: supervised acquisition deadline".into())}else{Ok(())}
    }
    pub(super) fn begin_source(&mut self)->Result<(),String>{
        self.tick()?;
        self.sources=self.sources.checked_add(1).ok_or(BOUND)?;
        if self.sources>self.source_limit{return Err(BOUND.into())}
        Ok(())
    }
    fn remaining(&self)->Result<Extent,String>{
        Ok(Extent{bytes:self.total_limit.checked_sub(self.completed.bytes).ok_or(BOUND)?,
            entries:MAX_ENTRIES.checked_sub(self.completed.entries).ok_or(BOUND)?})
    }
    fn measure(&self,repo:&Path,transient:bool)->Result<Extent,String>{
        self.tick()?;
        scan(repo,self.remaining()?,self.file_limit,transient)
    }
    pub(super) fn finish_source(&mut self,repo:&Path)->Result<(),String>{
        let amount=self.measure(repo,false)?;
        self.completed.bytes=self.completed.bytes.checked_add(amount.bytes).ok_or(BOUND)?;
        self.completed.entries=self.completed.entries.checked_add(amount.entries).ok_or(BOUND)?;
        Ok(())
    }
    pub(in crate::manifest) fn used(&self)->Extent{self.completed}
    pub(in crate::manifest) fn verify_stage_roster<'a>(&self,repos:impl Iterator<Item=&'a Path>)->Result<(),String>{
        self.tick()?;
        let mut total=Extent::default();let mut count=0usize;
        for repo in repos{
            count=count.checked_add(1).ok_or(BOUND)?;
            if count>self.sources{return Err(BOUND.into());}
            let cap=Extent{bytes:self.total_limit.checked_sub(total.bytes).ok_or(BOUND)?,
                entries:MAX_ENTRIES.checked_sub(total.entries).ok_or(BOUND)?};
            let amount=scan(repo,cap,self.file_limit,false)?;
            total.bytes=total.bytes.checked_add(amount.bytes).ok_or(BOUND)?;
            total.entries=total.entries.checked_add(amount.entries).ok_or(BOUND)?;
        }
        if count!=self.sources||total!=self.completed{return Err("E_GIT_CLOSURE_BOUND: staged source extent changed".into());}
        self.tick()
    }

    // Every network/write command follows the same owned stage and deadline.
    // Output is discarded unless the one bounded tree-inventory file is
    // explicitly supplied. No unbounded pipe or remote diagnostics.
    #[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
    pub(super) fn run(&mut self,repo:&Path,mut command:Command,stdout:Option<File>,output_limit:Option<u64>)->Result<(),String>{
        use std::os::unix::process::CommandExt;
        let measured=self.measure(repo,false)?;
        let remaining=self.remaining()?.bytes.checked_sub(measured.bytes).ok_or(BOUND)?;
        if remaining==0{return Err(BOUND.into());}
        free_space(repo,remaining)?;
        self.commands=self.commands.checked_add(1).ok_or(BOUND)?;
        if self.commands>MAX_COMMANDS{return Err(BOUND.into());}
        let limit=self.file_limit.min(remaining).min(output_limit.unwrap_or(u64::MAX));
        if limit==0{return Err(BOUND.into());}
        // This internal supported Unix lane requires a single child owner and no
        // concurrent wait-any caller. A custom SIGCHLD handler could reap
        // the leader between WNOWAIT and group retirement; refuse it too.
        // This is not a sandbox and does not cover escaped process groups.
        let mut disposition=std::mem::MaybeUninit::<libc::sigaction>::uninit();
        if unsafe{libc::sigaction(libc::SIGCHLD,std::ptr::null(),disposition.as_mut_ptr())}!=0{
            return Err("E_GIT_CLOSURE_SCOPE: cannot inspect child ownership policy".into());
        }
        let disposition=unsafe{disposition.assume_init()};
        if disposition.sa_sigaction!=libc::SIG_DFL||disposition.sa_flags&libc::SA_NOCLDWAIT!=0{
            return Err("E_GIT_CLOSURE_SCOPE: non-default child ownership policy is not admitted".into());
        }
        let mut current=libc::rlimit{rlim_cur:0,rlim_max:0};
        if unsafe{libc::getrlimit(libc::RLIMIT_FSIZE,&mut current)}!=0{
            return Err("E_GIT_CLOSURE_SCOPE: cannot inspect process file limit".into());
        }
        let cap=(limit as libc::rlim_t).min(current.rlim_cur).min(current.rlim_max);
        let hard=libc::rlimit{rlim_cur:cap,rlim_max:cap};
        command.stdin(Stdio::null()).stderr(Stdio::null())
            .stdout(stdout.map(Stdio::from).unwrap_or_else(Stdio::null))
            .process_group(0);
        // Supported Unix pre-exec performs only the resource-limit syscall
        // before exec. No allocation, filesystem operation or user callback.
        unsafe{command.pre_exec(move||{
            if libc::setrlimit(libc::RLIMIT_FSIZE,&hard)!=0{return Err(std::io::Error::last_os_error())}
            Ok(())
        });}
        #[cfg(all(target_os="macos",target_arch="aarch64"))]
        {
            let mut anchor=MacGroupAnchor::new()?;
            command.process_group(anchor.pid);
            let mut child=command.spawn().map_err(|_|"E_GIT_CLOSURE_ACQUIRE: cannot start supervised Mac Git")?;
            loop{
                let admitted=anchor.verify_live().and_then(|_|anchor.verify_git(&child))
                    .and_then(|_|mac_observe_child(&child));
                match admitted{
                    Ok(true)=>{
                        let status=anchor.retire_git(&mut child)?;
                        self.measure(repo,false)?;
                        if status.success(){return Ok(())}
                        return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git command refused".into());
                    },
                    Ok(false)=>{},
                    Err(error)=>{anchor.retire_git(&mut child)?;return Err(error);}
                }
                if let Err(error)=self.measure(repo,true){anchor.retire_git(&mut child)?;return Err(error);}
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        #[cfg(target_os="linux")]
        {
        let mut child=command.spawn().map_err(|_|"E_GIT_CLOSURE_ACQUIRE: cannot start supervised Git")?;
        let stop=|child:&mut std::process::Child|->Result<(),String>{
            // The leader is still owned and unreaped under the single-owner
            // contract; only its same-group descendants are addressed.
            let pid=i32::try_from(child.id()).ok().filter(|pid|*pid>0)
                .ok_or("E_GIT_CLOSURE_ACQUIRE: invalid supervised Git identity")?;
            let group=unsafe{libc::kill(-pid,libc::SIGKILL)};
            let group_ok=group==0||std::io::Error::last_os_error().raw_os_error()==Some(libc::ESRCH);
            if !group_ok{let _=child.kill();}
            let _=child.wait().map_err(|_|"E_GIT_CLOSURE_ACQUIRE: supervised Git reap failed")?;
            if !group_ok{return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git group could not retire".into());}
            Ok(())
        };
        let pid=match i32::try_from(child.id()){Ok(pid) if pid>0=>pid,_=>{stop(&mut child)?;return Err("E_GIT_CLOSURE_ACQUIRE: invalid supervised Git identity".into())}};
        loop{
            // Inspect exit without reaping; reserve leader PID until its
            // process group is retired, even after normal leader exit.
            let mut info=unsafe{std::mem::zeroed::<libc::siginfo_t>()};
            let waited=unsafe{libc::waitid(libc::P_PID,pid as libc::id_t,&mut info,libc::WEXITED|libc::WNOHANG|libc::WNOWAIT)};
            if waited!=0{
                let error=std::io::Error::last_os_error();
                if error.raw_os_error()==Some(libc::ECHILD){
                    // Identity unexpectedly no longer retained. Never signal
                    // a potentially reused process-group number.
                    return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git child ownership lost".into());
                }
                if error.kind()!=ErrorKind::Interrupted{
                    stop(&mut child)?;return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git wait failed".into());
                }
            }else if unsafe{info.si_pid()}!=0{
                if unsafe{info.si_pid()}!=pid{stop(&mut child)?;return Err("E_GIT_CLOSURE_ACQUIRE: unexpected supervised Git identity".into());}
                let group=unsafe{libc::kill(-pid,libc::SIGKILL)};
                let group_ok=group==0||std::io::Error::last_os_error().raw_os_error()==Some(libc::ESRCH);
                let status=child.wait().map_err(|_|"E_GIT_CLOSURE_ACQUIRE: supervised Git reap failed")?;
                if !group_ok{return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git group could not retire".into());}
                self.measure(repo,false)?;
                if status.success(){return Ok(())}
                return Err("E_GIT_CLOSURE_ACQUIRE: supervised Git command refused".into());
            }
            if let Err(error)=self.measure(repo,true){stop(&mut child)?;return Err(error);}
            std::thread::sleep(Duration::from_millis(25));
        }
        }
    }
    #[cfg(not(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
    pub(super) fn run(&mut self,_repo:&Path,_command:Command,_stdout:Option<File>,_output_limit:Option<u64>)->Result<(),String>{
        Err("E_GIT_CLOSURE_SCOPE: supervised cold acquisition requires Linux or macOS ARM64".into())
    }

    /// Before checkout, inspect one exact named-selected commit's full
    /// regular-blob tree using a bounded owned output file. This bounds
    /// uncompressed logical checkout input, not final physical allocation or
    /// the effect of line-ending conversion. Final stage scan still applies.
    pub(super) fn checkout_extent(&mut self,repo:&Path,commit:&str,mut command:Command)->Result<Extent,String>{
        use std::io::{Read,Seek,SeekFrom};
        let path=repo.join(".git").join("wang-closure-tree-inventory");
        if path.parent().and_then(|p|p.canonicalize().ok()).as_deref()!=path.parent(){
            return Err(UNSAFE_PATH.into());
        }
        let mut file=fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path)
            .map_err(|_|UNSAFE_PATH)?;
        let writer=file.try_clone().map_err(|_|UNSAFE_PATH)?;
        command.args(["ls-tree","-r","-l","-z","--full-tree",commit]);
        self.run(repo,command,Some(writer),Some(MAX_TREE_BYTES as u64))?;
        let mut bytes=Vec::new();file.seek(SeekFrom::Start(0)).map_err(|_|UNSAFE_PATH)?;
        (&mut file).take((MAX_TREE_BYTES+1) as u64).read_to_end(&mut bytes).map_err(|_|UNSAFE_PATH)?;
        if bytes.len()>MAX_TREE_BYTES{return Err(BOUND.into());}
        remove_owned_inventory(&file,&path)?;
        let measured=self.measure(repo,false)?;
        let cap=self.remaining()?;
        let checkout=Extent{bytes:cap.bytes.checked_sub(measured.bytes).ok_or(BOUND)?,
            entries:cap.entries.checked_sub(measured.entries).ok_or(BOUND)?};
        tree_extent(&bytes,commit.len(),checkout,self.file_limit)
    }
}

fn scan(root:&Path,cap:Extent,file_cap:u64,transient:bool)->Result<Extent,String>{
    if !fs::symlink_metadata(root).is_ok_and(|m|m.is_dir())||
       root.canonicalize().ok().as_deref()!=Some(root){
        return Err(UNSAFE_PATH.into());
    }
    let mut pending=vec![root.to_owned()];let mut amount=Extent::default();
    while let Some(dir)=pending.pop(){
        match fs::symlink_metadata(&dir){
            Ok(meta) if meta.is_dir()&&dir.canonicalize().ok().as_deref()==Some(dir.as_path())=>{},
            Err(error) if transient&&error.kind()==ErrorKind::NotFound=>continue,
            _=>return Err(UNSAFE_PATH.into())
        }
        let entries=match fs::read_dir(&dir){
            Ok(entries)=>entries,Err(error) if transient&&error.kind()==ErrorKind::NotFound=>continue,
            _=>return Err(UNSAFE_PATH.into())
        };
        for entry in entries{
            let entry=match entry{Ok(entry)=>entry,Err(error) if transient&&error.kind()==ErrorKind::NotFound=>continue,_=>return Err(UNSAFE_PATH.into())};
            let path=entry.path();
            if path.parent()!=Some(dir.as_path())||!path.starts_with(root){return Err(UNSAFE_PATH.into());}
            amount.entries=amount.entries.checked_add(1).ok_or(BOUND)?;
            if amount.entries>cap.entries{return Err(BOUND.into());}
            let meta=match fs::symlink_metadata(&path){
                Ok(meta)=>meta,Err(error) if transient&&error.kind()==ErrorKind::NotFound=>continue,_=>return Err(UNSAFE_PATH.into())
            };
            if meta.is_dir(){
                if path.canonicalize().ok().as_deref()!=Some(path.as_path()){
                    if transient&&!path.exists(){continue}return Err(UNSAFE_PATH.into());
                }
                pending.push(path)
            }else if meta.is_file(){
                if meta.len()>file_cap{return Err(BOUND.into());}
                amount.bytes=amount.bytes.checked_add(meta.len()).ok_or(BOUND)?;
                if amount.bytes>cap.bytes{return Err(BOUND.into());}
            }else{return Err(UNSAFE_PATH.into());}
        }
    }
    Ok(amount)
}
#[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
fn free_space(repo:&Path,remaining:u64)->Result<(),String>{
    use std::os::unix::ffi::OsStrExt;
    let path=std::ffi::CString::new(repo.as_os_str().as_bytes()).map_err(|_|UNSAFE_PATH)?;
    let mut info=std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe{libc::statvfs(path.as_ptr(),info.as_mut_ptr())}!=0{return Err(UNSAFE_PATH.into());}
    let info=unsafe{info.assume_init()};
    let available=(info.f_bavail as u64).checked_mul(info.f_frsize as u64).ok_or(BOUND)?;
    if available<remaining.checked_add(FREE_FLOOR).ok_or(BOUND)?{return Err(BOUND.into());}
    Ok(())
}
#[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
fn remove_owned_inventory(file:&File,path:&Path)->Result<(),String>{
    use std::os::unix::fs::MetadataExt;
    let opened=file.metadata().map_err(|_|UNSAFE_PATH)?;
    let observed=fs::symlink_metadata(path).map_err(|_|UNSAFE_PATH)?;
    if !opened.is_file()||!observed.is_file()||opened.dev()!=observed.dev()||opened.ino()!=observed.ino()||
       path.canonicalize().ok().as_deref()!=Some(path){return Err(UNSAFE_PATH.into());}
    fs::remove_file(path).map_err(|_|UNSAFE_PATH.into())
}
#[cfg(not(any(target_os="linux",all(target_os="macos",target_arch="aarch64"))))]
fn remove_owned_inventory(_file:&File,_path:&Path)->Result<(),String>{Err(UNSAFE_PATH.into())}

fn tree_extent(bytes:&[u8],oid_len:usize,cap:Extent,file_cap:u64)->Result<Extent,String>{
    if bytes.is_empty(){return Ok(Extent::default())}
    if bytes.len()>MAX_TREE_BYTES||bytes.last()!=Some(&0)||!matches!(oid_len,40|64){
        return Err("E_GIT_CLOSURE_TREE: invalid bounded checkout inventory".into());
    }
    let invalid=||"E_GIT_CLOSURE_TREE: invalid regular Git checkout entry".to_owned();
    let mut result=Extent::default();let mut files=BTreeSet::new();let mut dirs=BTreeSet::new();
    for record in bytes[..bytes.len()-1].split(|b|*b==0){
        let tab=record.iter().position(|b|*b==b'\t').ok_or_else(invalid)?;
        let header=std::str::from_utf8(&record[..tab]).map_err(|_|invalid())?;
        let mut fields=header.split_ascii_whitespace();
        let mode=fields.next().ok_or_else(invalid)?;
        if !matches!(mode,"100644"|"100755")||fields.next()!=Some("blob"){return Err(invalid());}
        let oid=fields.next().ok_or_else(invalid)?;
        if oid.len()!=oid_len||!oid.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err(invalid());}
        let size=fields.next().filter(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit()))
            .and_then(|s|s.parse::<u64>().ok()).ok_or_else(invalid)?;
        if fields.next().is_some()||size>file_cap{return Err(BOUND.into());}
        let path=std::str::from_utf8(&record[tab+1..]).map_err(|_|invalid())?;
        if path.is_empty()||path.len()>4096||path.split('/').count()>64||
           path.split('/').any(|part|part.is_empty()||part.len()>255||matches!(part,"."|"..")||
                part.eq_ignore_ascii_case(".git")||part.ends_with(['.',' '])||part.contains(['\\',':'])||part.chars().any(char::is_control))||
           dirs.contains(path)||!files.insert(path){return Err(invalid());}
        // The stage scan counts both files and directories. Count each
        // unique directory prefix before checkout and reject file/dir
        // collisions in either inventory order.
        result.entries=result.entries.checked_add(1).ok_or(BOUND)?;
        for (offset,_) in path.match_indices('/'){
            let prefix=&path[..offset];
            if files.contains(prefix){return Err(invalid());}
            if dirs.insert(prefix){
                result.entries=result.entries.checked_add(1).ok_or(BOUND)?;
                if result.entries>cap.entries{return Err(BOUND.into());}
            }
        }
        result.bytes=result.bytes.checked_add(size).ok_or(BOUND)?;
        if result.entries>cap.entries||result.bytes>cap.bytes{return Err(BOUND.into());}
    }
    Ok(result)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn entry(mode:&str,kind:&str,size:&str,path:&str)->Vec<u8>{
        format!("{mode} {kind} {} {size}\t{path}\0","a".repeat(40)).into_bytes()
    }
    #[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
    #[test]fn supervised_process_group_deadline_and_file_limit(){
        use std::sync::atomic::{AtomicUsize,Ordering};
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let path=std::env::temp_dir().join(format!("wang-closure-budget-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();let scratch=Scratch(path.canonicalize().unwrap());let root=&scratch.0;
        let mut budget=Budget::new(1,1024*1024,1024,5).unwrap();budget.begin_source().unwrap();
        #[cfg(all(target_os="macos",target_arch="aarch64"))]
        {
            let mut missing=Command::new(root.join("missing-executable"));missing.current_dir(root);
            assert!(budget.run(root,missing,None,None).is_err());
            let mut ok=Command::new("/usr/bin/true");ok.current_dir(root);
            assert!(budget.run(root,ok,None,None).is_ok());
        }
        let mut write=Command::new("sh");write.current_dir(root).args(["-c","head -c 2048 /dev/zero > limited"]);
        assert!(budget.run(root,write,None,None).is_err());
        assert!(fs::metadata(root.join("limited")).unwrap().len()<=1024);
        fs::remove_file(root.join("limited")).unwrap();
        // The normal leader exits while a same-group descendant would
        // otherwise create a late marker. Retire the group before reaping.
        let mut stray=Command::new("sh");stray.current_dir(root).args(["-c","(sleep 2; printf late > late)& exit 0"]);
        budget.run(root,stray,None,None).unwrap();
        let mut short=Budget::new(1,1024*1024,1024,1).unwrap();short.begin_source().unwrap();
        let before=Instant::now();
        let mut slow=Command::new("sh");slow.current_dir(root).args(["-c","(sleep 2; printf late > timed)& wait"]);
        assert!(short.run(root,slow,None,None).is_err());
        assert!(before.elapsed()<Duration::from_secs(4));
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!root.join("late").exists()&&!root.join("timed").exists());
        std::os::unix::fs::symlink("/",root.join("redirected")).unwrap();
        assert!(scan(root,Extent{bytes:1024,entries:8},1024,false).is_err());
        fs::remove_file(root.join("redirected")).unwrap();
        budget.finish_source(root).unwrap();
        assert_eq!(budget.used(),Extent::default());
    }
    #[test]fn exact_tree_budget_rejects_nonregular_and_bad_metadata(){
        let cap=Extent{bytes:10,entries:3};
        let mut good=entry("100644","blob","4","src/Main.wang");
        good.extend(entry("100755","blob","6","run"));
        assert_eq!(tree_extent(&good,40,cap,6),Ok(cap));
        for (mode,kind,size,path) in [
            ("120000","blob","1","link"),("160000","commit","1","sub"),
            ("100644","blob","7","large"),("100644","blob","1","../escape"),
            ("100644","blob","1",".git/config"),("100644","blob","1","path\\name"),
            ("100644","blob","-1","bad"),("100644","blob","1","x\ny")
        ]{assert!(tree_extent(&entry(mode,kind,size,path),40,cap,6).is_err());}
        let mut duplicate=good.clone();duplicate.extend(entry("100644","blob","0","run"));
        assert!(tree_extent(&duplicate,40,Extent{bytes:10,entries:4},6).is_err());
        let mut shared=entry("100644","blob","1","src/deep/A");
        shared.extend(entry("100644","blob","1","src/deep/B"));
        assert_eq!(tree_extent(&shared,40,Extent{bytes:2,entries:4},1),Ok(Extent{bytes:2,entries:4}));
        assert!(tree_extent(&shared,40,Extent{bytes:2,entries:3},1).is_err());
        for (a,b) in [("src","src/deep/A"),("src/deep/A","src")]{
            let mut collision=entry("100644","blob","1",a);
            collision.extend(entry("100644","blob","1",b));
            assert!(tree_extent(&collision,40,Extent{bytes:2,entries:8},1).is_err());
        }
        assert!(tree_extent(&good[..good.len()-1],40,cap,6).is_err());
        assert!(tree_extent(&good,40,Extent{bytes:9,entries:3},6).is_err());
    }
}
