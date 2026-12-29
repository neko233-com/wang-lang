use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use wang_core::loader::ParseCache;
use wang_core::manifest::Project;
use wang_core::testing::{build_test_project, build_test_project_cached};
use wang_core::{BufferHost, Vm};

struct Scratch(PathBuf);
impl Scratch {
    fn reserve() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        for _ in 0..16 {
            let dir = std::env::temp_dir().join(format!("wang-test-syntax-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot reserve syntax fixture: {e}"),
            }
        }
        panic!("no exclusive syntax fixture");
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        for name in ["A.test.wang","B.test.wang","Shared.wang","Other.wang","wang.toml","Main.wang"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn observed(build: wang_core::driver::Build) -> String {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build.program, false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    vm.host().take_out()
}

#[test]
fn test_file_cache_reuses_syntax_only_and_rechecks_current_source() {
    let scratch = Scratch::reserve();
    fs::write(scratch.0.join("wang.toml"),"[package]\nname='test-syntax'\nentry='Main.wang'\n").unwrap();
    fs::write(scratch.0.join("Main.wang"),"fn main() {}").unwrap();
    let body = "import \"Shared.wang\" as Shared;\nfn main(){ Io.Println(Shared.Value()); }\n@Test fn Probe() {}\n";
    fs::write(scratch.0.join("A.test.wang"),body).unwrap();
    fs::write(scratch.0.join("B.test.wang"),body).unwrap();
    fs::write(scratch.0.join("Shared.wang"),"pub fn Value()->int { return 3; }").unwrap();
    let first=Project::discover(&scratch.0.join("A.test.wang")).unwrap();
    let second=Project::discover(&scratch.0.join("B.test.wang")).unwrap();
    let mut cache=ParseCache::new(8,65536);
    assert_eq!(observed(build_test_project_cached(&first,None,&mut cache).unwrap()),"3\n");
    assert_eq!(cache.stats().misses,2);
    let warm=build_test_project_cached(&second,None,&mut cache).unwrap();
    let cold=build_test_project(&second,None).unwrap();
    assert_eq!(cache.stats().hits,1); assert_eq!(cache.stats().misses,3);
    assert_eq!(warm.program.types,cold.program.types);
    assert_eq!(warm.program.resolutions,cold.program.resolutions);
    assert_eq!(observed(warm),observed(cold));
    // A same-length leaf implementation change must miss byte comparison,
    // and rejected semantic/lexical content must produce current diagnostics.
    fs::write(scratch.0.join("Shared.wang"),"pub fn Value()->int { return 4; }").unwrap();
    let before=cache.stats();
    let warm=build_test_project_cached(&second,None,&mut cache).unwrap();
    assert_eq!(cache.stats().misses-before.misses,1);
    assert_eq!(observed(warm),"4\n");
    let cold=build_test_project(&second,None).unwrap();
    assert_eq!(observed(cold),"4\n");
    let reject=|diags:Vec<wang_core::Diagnostic>| wang_core::source::render_diagnostics(&diags);
    for invalid in ["pub fn Value()->int { return \"bad\"; }","pub fn Value()->int { return @; }"] {
        fs::write(scratch.0.join("Shared.wang"),invalid).unwrap();
        let cold=reject(build_test_project(&second,None).err().unwrap());
        for _ in 0..2 {
            assert_eq!(reject(build_test_project_cached(&second,None,&mut cache).err().unwrap()),cold);
        }
    }
    fs::remove_file(scratch.0.join("Shared.wang")).unwrap();
    assert_eq!(reject(build_test_project_cached(&second,None,&mut cache).err().unwrap()),reject(build_test_project(&second,None).err().unwrap()));
    fs::write(scratch.0.join("Other.wang"),"pub fn Value()->int { return 7; }").unwrap();
    fs::write(scratch.0.join("B.test.wang"),body.replace("Shared.wang","Other.wang")).unwrap();
    assert_eq!(observed(build_test_project_cached(&second,None,&mut cache).unwrap()),"7\n");
    let before=cache.stats();
    assert!(build_test_project_cached(&second,Some("unknown"),&mut cache).is_err());
    assert_eq!(cache.stats(),before);
}

#[test]
fn worker_local_state_is_retained_and_reports_remain_discovery_ordered() {
    let paths=(0..8).map(|n| PathBuf::from(format!("file{n}"))).collect::<Vec<_>>();
    let actual=wang_core::testing::parallel_files_with_state(&paths,1,||0usize,|count,path| {
        *count+=1; (path.to_owned(),*count)
    }).unwrap();
    assert_eq!(actual.into_iter().map(|(i,(path,count))| (i,path,count)).collect::<Vec<_>>(),
        paths.into_iter().enumerate().map(|(i,path)|(i,path,i+1)).collect::<Vec<_>>());
}
