//! Fresh process-owned C runtime objects for ordinary Mac arm64 native tests.
//! No cross-process cache, no arbitrary compiler wrappers, no altered link semantics.
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{OnceLock, atomic::{AtomicUsize, Ordering}};
use sha2::{Digest, Sha256};
use target_lexicon::Triple;

use crate::{hosted_runtime_source, hosted_runtime_types, runtime_c_flags, HOSTED_C_OPTIONS};

// Ordinary C compiles can finish in parallel before sharing amortizes
// preparation. Keep default small/high-parallel or unmeasured worker counts
// on the ordinary lane; the admission controls only reuse, never selection.
pub(super) fn batch_admitted(files: usize, jobs: usize) -> bool {
    let workers = jobs.clamp(1,256).min(files);
    match workers {
        1|2 => files >= 3,
        3|4 => files >= 8,
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct Session(OnceLock<Option<Prepared>>);

impl Session {
    pub(super) fn objects(&self, target: &Triple) -> Option<(&Path, &Path)> {
        if target != &Triple::host() || env::var_os("WANG_MACOS_TEST_RUNTIME_REUSE") == Some("0".into()) {
            return None;
        }
        let prepared = self.0.get_or_init(|| match Prepared::new(target) {
            Ok(p) => Some(p),
            Err(error) => { trace(if error.kind() == io::ErrorKind::Unsupported { "unavailable" } else { "io-unavailable" }); None }
        }).as_ref()?;
        let verify_started = std::time::Instant::now();
        if &prepared.target != target || !prepared.compiler.is_current()
            || !prepared.runtime.is_current(&prepared.compiler, target) || !prepared.types.is_current(&prepared.compiler, target) {
            trace("invalidated");
            return None;
        }
        if env::var_os("WANG_AOT_TIMING").is_some() {
            eprintln!("[timing] macos-test-runtime-verify-us={}", verify_started.elapsed().as_micros());
        }
        trace("hit");
        Some((&prepared.runtime.path, &prepared.types.path))
    }
}

fn trace(event: &str) {
    if env::var_os("WANG_AOT_TIMING").is_some() {
        eprintln!("[timing] macos-test-runtime={event}");
    }
}

fn unavailable() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "unavailable exact default Apple Clang runtime")
}

struct Prepared {
    _stage: Stage,
    target: Triple,
    compiler: Compiler,
    runtime: PreparedObject,
    types: PreparedObject,
}

impl Prepared {
    fn new(target: &Triple) -> io::Result<Self> {
        let started = std::time::Instant::now();
        let compiler = Compiler::capture()?;
        if env::var_os("WANG_AOT_TIMING").is_some() {
            eprintln!("[timing] macos-test-runtime-tool-capture-us={}", started.elapsed().as_micros());
        }
        let stage = Stage::reserve()?;
        let runtime = compiler.compile(&stage.0.join("base"), target, &hosted_runtime_source(target))?;
        let types = compiler.compile(&stage.0.join("types"), target, &hosted_runtime_types())?;
        if !compiler.is_current() || !runtime.is_current(&compiler, target) || !types.is_current(&compiler, target) {
            return Err(unavailable());
        }
        Ok(Self { _stage: stage, target: target.clone(), compiler, runtime, types })
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    dev: u64, ino: u64, size: u64, mode: u32, uid: u32,
    mtime: i64, mtime_nsec: i64, ctime: i64, ctime_nsec: i64,
}

impl From<&fs::Metadata> for Stamp {
    fn from(m: &fs::Metadata) -> Self {
        Self { dev: m.dev(), ino: m.ino(), size: m.len(), mode: m.mode(), uid: m.uid(),
            mtime: m.mtime(), mtime_nsec: m.mtime_nsec(), ctime: m.ctime(), ctime_nsec: m.ctime_nsec() }
    }
}

struct ObservedFile { original: PathBuf, canonical: PathBuf, stamp: Stamp }
impl ObservedFile {
    fn capture(original: &Path) -> io::Result<Self> {
        if !original.is_absolute() { return Err(unavailable()); }
        let canonical = original.canonicalize()?;
        let metadata = fs::metadata(&canonical)?;
        if !metadata.is_file() { return Err(unavailable()); }
        let result = Self { original: original.to_owned(), canonical, stamp: Stamp::from(&metadata) };
        if !result.is_current() { return Err(unavailable()); }
        Ok(result)
    }
    fn is_current(&self) -> bool {
        self.original.canonicalize().is_ok_and(|p| p == self.canonical)
            && fs::metadata(&self.canonical).is_ok_and(|m| Stamp::from(&m) == self.stamp)
    }
}

struct Tool { file: ObservedFile, digest: [u8;32] }
impl Tool {
    fn capture(path: &Path) -> io::Result<Self> {
        let file = ObservedFile::capture(path)?;
        if file.stamp.uid != 0 || file.stamp.mode & 0o022 != 0 || file.stamp.mode & 0o111 == 0 { return Err(unavailable()); }
        let digest = root_tool_digest(&file, 256 * 1024 * 1024)?;
        if !file.is_current() { return Err(unavailable()); }
        Ok(Self {file,digest})
    }
}

struct Compiler {
    environment: Vec<(OsString,OsString)>,
    tools: [Tool;3], // fixed system cc shim, xcrun, actual Apple Clang
    sdk: PathBuf,
    sdk_canonical: PathBuf,
    resources: PathBuf,
    triple: String,
    version: String,
}

fn sorted_env() -> Vec<(OsString,OsString)> {
    let mut current: Vec<_> = env::vars_os().collect();
    current.sort_unstable();
    current
}

fn run(command: &mut Command) -> io::Result<Vec<u8>> {
    let result = command.output()?;
    if !result.status.success() { return Err(unavailable()); }
    Ok(result.stdout)
}
fn query(program: &Path, environment: &[(OsString,OsString)], args: &[&str]) -> io::Result<String> {
    let output = run(Command::new(program).env_clear().envs(environment.iter().cloned()).args(args))?;
    let text = String::from_utf8(output).map_err(|_| unavailable())?;
    if text.len() > 16384 || text.trim().is_empty() { return Err(unavailable()); }
    Ok(text.trim().to_owned())
}
fn resolve_default_cc(env: &[(OsString,OsString)]) -> io::Result<PathBuf> {
    let path = env.iter().find(|(n,_)| n=="PATH").map(|(_,v)| v).ok_or_else(unavailable)?;
    // Explicit CC=cc is identical to the default. Reject arbitrary wrappers.
    if env.iter().any(|(n,v)| n=="CC" && v!="cc") { return Err(unavailable()); }
    for part in env::split_paths(path) {
        if !part.is_absolute() { return Err(unavailable()); }
        let p = part.join("cc");
        if fs::metadata(&p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0) {
            return if p == Path::new("/usr/bin/cc") { Ok(p) } else { Err(unavailable()) };
        }
    }
    Err(unavailable())
}

impl Compiler {
    fn capture() -> io::Result<Self> {
        let environment=sorted_env();
        let cc=resolve_default_cc(&environment)?;
        let xcrun=Path::new("/usr/bin/xcrun");
        // No nonstandard include, dynamic loader or Clang configuration overrides.
        if environment.iter().any(|(name,_)| {
            let bytes=name.as_os_str().as_bytes();
            [b"CPATH".as_slice(),b"C_INCLUDE_PATH",b"CPLUS_INCLUDE_PATH",b"OBJC_INCLUDE_PATH",
                b"SDKROOT",b"CLANG_CONFIG_FILE",b"CCC_OVERRIDE_OPTIONS"].contains(&bytes)
                || bytes.starts_with(b"DYLD_")
        }) { return Err(unavailable()); }
        let apple=PathBuf::from(query(xcrun,&environment,&["--find","clang"])?);
        let sdk=PathBuf::from(query(xcrun,&environment,&["--show-sdk-path"])?);
        let sdk_canonical=sdk.canonicalize()?;
        if !fs::metadata(&sdk_canonical)?.is_dir() { return Err(unavailable()); }
        let apple_canonical=apple.canonicalize()?;
        let developer = [Path::new("/Library/Developer/CommandLineTools"), Path::new("/Applications/Xcode.app/Contents/Developer")]
            .into_iter().find(|root| apple_canonical.starts_with(root)).ok_or_else(unavailable)?;
        if !sdk_canonical.starts_with(developer) { return Err(unavailable()); }
        let version=query(&cc,&environment,&["--version"])?;
        let triple=query(&cc,&environment,&["-print-target-triple"])?;
        let resources=PathBuf::from(query(&cc,&environment,&["-print-resource-dir"])?).canonicalize()?;
        if !resources.starts_with(developer) { return Err(unavailable()); }
        if !version.starts_with("Apple clang version ") || !triple.starts_with("arm64-apple-")
            || query(&apple,&environment,&["--version"])? != version
            || query(&apple,&environment,&["-print-target-triple"])? != triple
            || PathBuf::from(query(&apple,&environment,&["-print-resource-dir"])?).canonicalize()? != resources {
            return Err(unavailable());
        }
        let tools=[Tool::capture(&cc)?,Tool::capture(xcrun)?,Tool::capture(&apple)?];
        let compiler=Self{environment,tools,sdk,sdk_canonical,resources,triple,version};
        if !compiler.is_current() { return Err(unavailable()); }
        Ok(compiler)
    }
    fn is_current(&self) -> bool {
        let env=sorted_env();
        if env != self.environment || resolve_default_cc(&env).ok().as_ref() != Some(&self.tools[0].file.original)
            || !self.tools.iter().all(|x|x.file.is_current()) {
            return false;
        }
        let xcrun=&self.tools[1].file.original;
        let cc=&self.tools[0].file.original;
        // Verify active developer/SDK selection and actual target/resource identity.
        query(xcrun,&env,&["--find","clang"]).ok().map(PathBuf::from).as_ref()==Some(&self.tools[2].file.original)
            && query(xcrun,&env,&["--show-sdk-path"]).ok().map(PathBuf::from).as_ref()==Some(&self.sdk)
            && self.sdk.canonicalize().is_ok_and(|p|p==self.sdk_canonical)
            && query(cc,&env,&["-print-target-triple"]).ok().as_ref()==Some(&self.triple)
            && query(cc,&env,&["--version"]).ok().as_ref()==Some(&self.version)
            && query(cc,&env,&["-print-resource-dir"]).ok().map(PathBuf::from)
                .and_then(|p|p.canonicalize().ok()).as_ref()==Some(&self.resources)
    }
    fn command(&self) -> Command {
        let mut c=Command::new(&self.tools[0].file.original);
        c.env_clear().envs(self.environment.iter().cloned());
        c
    }
    // Exact driver response for the ordinary C compile flags; do not admit
    // custom Clang config files or changed effective arguments.
    fn driver_receipt(&self, input: &Path, object: &Path, target: &Triple) -> io::Result<[u8;32]> {
        let result = self.command().args(HOSTED_C_OPTIONS).args(runtime_c_flags(target))
            .arg("-###").arg("-c").arg(input).arg("-o").arg(object).output()?;
        if !result.status.success() || !result.stdout.is_empty() || result.stderr.len() > 64*1024 {
            return Err(unavailable());
        }
        let text = std::str::from_utf8(&result.stderr).map_err(|_|unavailable())?;
        if !text.starts_with("Apple clang version ") || text.contains("Configuration file:")
            || !text.contains("\"-cc1\"") {
            return Err(unavailable());
        }
        Ok(Sha256::digest(&result.stderr).into())
    }
    fn compile(&self,directory:&Path,target:&Triple,source:&str)->io::Result<PreparedObject> {
        fs::create_dir(directory)?;
        let input=directory.join("runtime.c");
        let preprocessed=directory.join("runtime.i");
        let deps=directory.join("runtime.d");
        let object=directory.join("runtime.o");
        fs::write(&input,source)?;
        let prep_started=std::time::Instant::now();
        let driver = self.driver_receipt(&input, &object, target)?;
        run(self.command().args(HOSTED_C_OPTIONS).args(runtime_c_flags(target))
            .args(["-E","-MD","-MT","wang-runtime","-MF"]).arg(&deps).arg(&input).arg("-o").arg(&preprocessed))?;
        let raw=bounded_read(&deps,1<<20)?;
        let headers=parse_depfile(&raw)?;
        let first_hash=file_digest(&preprocessed,32*1024*1024)?;
        let canonical_input=input.canonicalize()?;
        let mut observed=Vec::new();
        for header in &headers {
            let file=ObservedFile::capture(header)?;
            // Only the exact captured source and selected SDK/resources are
            // admissible. Refuse arbitrary project or ambient headers.
            if file.canonical != canonical_input && !file.canonical.starts_with(&self.sdk_canonical)
                && !file.canonical.starts_with(&self.resources) { return Err(unavailable()); }
            if file.canonical != canonical_input && (file.stamp.uid != 0 || file.stamp.mode & 0o022 != 0) { return Err(unavailable()); }
            observed.push(file);
        }
        if !observed.iter().any(|f|f.canonical==canonical_input) || observed.len()<2 { return Err(unavailable()); }
        // Discover, stamp, then reproduce the exact preprocessed bytes and dependency
        // list before using them. A header changed during the first pass cannot
        // contribute a stale snapshot with a newer stamp.
        run(self.command().args(HOSTED_C_OPTIONS).args(runtime_c_flags(target))
            .args(["-E","-MD","-MT","wang-runtime","-MF"]).arg(&deps).arg(&input).arg("-o").arg(&preprocessed))?;
        if parse_depfile(&bounded_read(&deps,1<<20)?)? != headers
            || file_digest(&preprocessed,32*1024*1024)? != first_hash
            || !observed.iter().all(|f|f.is_current()) { return Err(unavailable()); }
        let preprocess_us=prep_started.elapsed().as_micros();
        let mut action=Sha256::new();
        let mut field=|bytes:&[u8]| {
            action.update((bytes.len() as u64).to_le_bytes());action.update(bytes);
        };
        field(b"wang-macos-test-runtime-v1");
        field(target.to_string().as_bytes());field(self.sdk_canonical.as_os_str().as_bytes());
        for t in &self.tools {field(&t.digest);}
        for flag in HOSTED_C_OPTIONS.iter().chain(runtime_c_flags(target)) {field(flag.as_bytes());}
        for (name,val) in &self.environment {field(name.as_os_str().as_bytes());field(val.as_os_str().as_bytes());}
        let preprocessed_hash=file_digest(&preprocessed,32*1024*1024)?;
        field(&preprocessed_hash);field(&driver);
        let action_hash: [u8;32]=action.finalize().into();
        let compile_started=std::time::Instant::now();
        run(self.command().args(HOSTED_C_OPTIONS).args(runtime_c_flags(target))
            .arg("-c").arg(&preprocessed).arg("-o").arg(&object))?;
        validate_object(&object)?;
        fs::set_permissions(&object, fs::Permissions::from_mode(0o400))?;
        let observed_object=ObservedFile::capture(&object)?;
        let digest=file_digest(&object,8*1024*1024)?;
        if self.driver_receipt(&input, &object, target)? != driver || !observed_object.is_current() || !observed.iter().all(|f|f.is_current())
            || file_digest(&preprocessed,32*1024*1024)? != preprocessed_hash { return Err(unavailable()); }
        if env::var_os("WANG_AOT_TIMING").is_some() {
            eprintln!("[timing] macos-test-runtime-preprocess-us={preprocess_us},compile-us={}", compile_started.elapsed().as_micros());
        }
        trace("compiled");
        Ok(PreparedObject {path:object,source:input,driver,object:observed_object,headers:observed,digest,_action_hash:action_hash})
    }
}

struct PreparedObject {
    path: PathBuf, source: PathBuf, driver: [u8;32], object: ObservedFile, headers: Vec<ObservedFile>,
    digest:[u8;32], _action_hash:[u8;32],
}
impl PreparedObject {
    fn is_current(&self, compiler: &Compiler, target: &Triple)->bool {
        compiler.driver_receipt(&self.source, &self.path, target).is_ok_and(|d|d==self.driver) && self.object.is_current() && self.headers.iter().all(|f|f.is_current())
            && file_digest(&self.path,8*1024*1024).is_ok_and(|d|d==self.digest)
    }
}

fn bounded_read(path:&Path,limit:u64)->io::Result<String> {
    let mut bytes=Vec::new();
    File::open(path)?.take(limit+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>limit || bytes.is_empty(){return Err(unavailable());}
    String::from_utf8(bytes).map_err(|_|unavailable())
}

fn parse_depfile(raw:&str)->io::Result<Vec<PathBuf>> {
    // Clang -MT uses this exact sentinel. Interpret Makefile continuations
    // and escaped spaces/backslashes; reject unsupported special syntax.
    let input=raw.strip_prefix("wang-runtime:").ok_or_else(unavailable)?;
    let mut paths=Vec::new();let mut name=String::new();let mut chars=input.chars().peekable();
    while let Some(ch)=chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('\n') => {},
                Some(c @ (' '|'\\'|'#'))=>name.push(c),
                _=>return Err(unavailable())
            },
            c if c.is_whitespace()=>{if !name.is_empty(){paths.push(PathBuf::from(std::mem::take(&mut name)));}},
            '$'|'#'|':' => return Err(unavailable()),
            c=>name.push(c)
        }
        if paths.len()>16384||name.len()>4096{return Err(unavailable());}
    }
    if !name.is_empty(){paths.push(PathBuf::from(name));}
    if paths.is_empty()||paths.iter().any(|p|!p.is_absolute()){return Err(unavailable());}
    paths.sort();paths.dedup();Ok(paths)
}
// Large system compiler executables may be hundreds of MiB. The same
// SHA-256 identity is streamed through the fixed platform root-owned
// LibreSSL executable instead of an unoptimized Rust digest in debug builds.
// No inherited provider/config env or PATH, no shell, bounded held-file read.
fn root_tool_digest(receipt: &ObservedFile, limit: u64) -> io::Result<[u8;32]> {
    if receipt.stamp.uid != 0 || receipt.stamp.mode & 0o022 != 0 || receipt.stamp.size == 0
        || receipt.stamp.size > limit || !receipt.is_current() { return Err(unavailable()); }
    let digest_tool = ObservedFile::capture(Path::new("/usr/bin/openssl"))?;
    if digest_tool.canonical != Path::new("/usr/bin/openssl") || digest_tool.stamp.uid != 0
        || digest_tool.stamp.mode & 0o022 != 0 || digest_tool.stamp.mode & 0o111 == 0 { return Err(unavailable()); }
    let file=File::open(&receipt.canonical)?;
    if Stamp::from(&file.metadata()?) != receipt.stamp { return Err(unavailable()); }
    let mut input = (&file).take(limit+1);
    let mut child = Command::new(&digest_tool.canonical).env_clear().env("LC_ALL","C")
        .env("OPENSSL_CONF","/dev/null").current_dir("/private/tmp")
        .args(["dgst","-sha256","-binary"]).stdin(Stdio::piped())
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let copied = match child.stdin.take() {
        Some(mut stdin) => io::copy(&mut input, &mut stdin),
        None => Err(unavailable()),
    };
    if copied.as_ref().ok() != Some(&receipt.stamp.size) {
        let _ = child.kill(); let _ = child.wait(); return Err(unavailable());
    }
    let result=child.wait_with_output()?;
    if !result.status.success() || result.stdout.len()!=32 || !digest_tool.is_current()
        || Stamp::from(&file.metadata()?) != receipt.stamp || !receipt.is_current() { return Err(unavailable()); }
    result.stdout.try_into().map_err(|_|unavailable())
}

fn file_digest(path:&Path,limit:u64)->io::Result<[u8;32]> {
    let mut file=File::open(path)?.take(limit+1);
    let mut hash=Sha256::new();
    let count=io::copy(&mut file,&mut hash)?;
    if count==0||count>limit{return Err(unavailable());}
    Ok(hash.finalize().into())
}
fn validate_object(path:&Path)->io::Result<()> {
    let mut file=File::open(path)?;
    let mut header=[0;32];file.read_exact(&mut header)?;
    // MH_MAGIC_64, CPU_TYPE_ARM64 and MH_OBJECT, ordinary little-endian Mach-O.
    let len=file.metadata()?.len();
    if header[..4]!=[0xcf,0xfa,0xed,0xfe]||header[4..8]!=[12,0,0,1]
        ||header[12..16]!=[1,0,0,0]||len>8*1024*1024
        ||u32::from_le_bytes(header[20..24].try_into().unwrap()) as u64>len-32 {return Err(unavailable());}
    Ok(())
}

struct Stage(PathBuf);
impl Stage{
    fn reserve()->io::Result<Self>{
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        let root=Path::new("/private/tmp");
        let info=fs::symlink_metadata(root)?;
        if !info.is_dir()||info.mode()&0o1000==0{return Err(unavailable());}
        for _ in 0..16 {
            let n=NEXT.fetch_add(1,Ordering::Relaxed);
            let p=root.join(format!("wang-macos-test-runtime-{}-{n}",std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&p){
                Ok(())=>return Ok(Self(p)),
                Err(e)if e.kind()==io::ErrorKind::AlreadyExists=>{},
                Err(e)=>return Err(e),
            }
        }
        Err(unavailable())
    }
}
impl Drop for Stage{
    fn drop(&mut self){
        for dir in ["base","types"]{
            let p=self.0.join(dir);
            for f in ["runtime.c","runtime.i","runtime.d","runtime.o"]{let _=fs::remove_file(p.join(f));}
            let _=fs::remove_dir(&p);
        }
        let _=fs::remove_dir(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clang_depfile_keeps_exact_paths_and_fails_closed() {
        let paths=parse_depfile("wang-runtime: /a/header.h \\\n /sdk/My\\ Header.h /a/header.h\n").unwrap();
        assert_eq!(paths,[PathBuf::from("/a/header.h"),PathBuf::from("/sdk/My Header.h")]);
        for bad in ["x: /a.h","wang-runtime: ../a.h","wang-runtime: /a$var.h","wang-runtime: /a\\q","wang-runtime:"] {
            assert!(parse_depfile(bad).is_err(),"{bad}");
        }
    }
    #[test]
    fn exact_file_observation_refuses_same_bytes_replacement() {
        let stage = Stage::reserve().unwrap();
        let dir = stage.0.join("base");
        fs::create_dir(&dir).unwrap();
        let original = dir.join("runtime.c");
        let replacement = dir.join("runtime.i");
        fs::write(&original, b"same").unwrap();
        let receipt = ObservedFile::capture(&original).unwrap();
        assert!(receipt.is_current());
        fs::write(&replacement, b"same").unwrap();
        fs::rename(&replacement, &original).unwrap();
        assert!(!receipt.is_current());
    }
    #[test]
    fn explicit_compiler_paths_and_relative_path_are_not_admitted() {
        assert!(resolve_default_cc(&[("PATH".into(), "/usr/bin".into()), ("CC".into(), "/usr/bin/cc".into())]).is_err());
        assert!(resolve_default_cc(&[("PATH".into(), ".:/usr/bin".into())]).is_err());
    }
    #[test]
    fn exact_root_tool_digest_matches_rust_sha_and_records_cost() {
        let environment = sorted_env();
        let clang = PathBuf::from(query(Path::new("/usr/bin/xcrun"), &environment, &["--find","clang"]).unwrap());
        let observed=ObservedFile::capture(&clang).unwrap();
        assert_eq!(observed.stamp.uid,0);
        let started=std::time::Instant::now();
        let slow=file_digest(&observed.canonical,256*1024*1024).unwrap();
        let reference_us=started.elapsed().as_micros();
        let started=std::time::Instant::now();
        let fast=root_tool_digest(&observed,256*1024*1024).unwrap();
        eprintln!("tool digest bytes={} rust_us={} platform_us={}",observed.stamp.size,reference_us,started.elapsed().as_micros());
        assert_eq!(fast,slow);
        assert!(root_tool_digest(&observed, observed.stamp.size-1).is_err());
    }
    #[test]
    fn default_batch_admission_keeps_small_or_unmeasured_parallel_batches_ordinary() {
        for (files,jobs) in [(0,1),(1,1),(2,2),(3,4),(7,4),(8,5),(16,16)] {
            assert!(!batch_admitted(files,jobs),"{files}/{jobs}");
        }
        for (files,jobs) in [(3,1),(3,2),(8,2),(8,3),(8,4)] {
            assert!(batch_admitted(files,jobs),"{files}/{jobs}");
        }
    }
}
