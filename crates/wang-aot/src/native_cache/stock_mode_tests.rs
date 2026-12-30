//! Cross-codegen key/leaf proof only: private HMAC test store, not DPAPI or a cross-host cache.
use super::*;
use hmac::{Hmac,Mac};
use wang_core::driver::build_native_source;
use std::sync::atomic::{AtomicUsize,Ordering};
struct TestIdentity(u8);
impl Protector for TestIdentity {
    fn protect(&self,plain:&[u8])->Option<Vec<u8>>{
        let mut mac=Hmac::<Sha256>::new_from_slice(&[self.0;32]).unwrap();mac.update(plain);
        let mut bytes=mac.finalize().into_bytes().to_vec();bytes.extend_from_slice(plain);Some(bytes)
    }
    fn unprotect(&self,data:&[u8])->Option<Vec<u8>>{
        let (tag,plain)=data.split_at_checked(32)?;let mut mac=Hmac::<Sha256>::new_from_slice(&[self.0;32]).unwrap();
        mac.update(plain);mac.verify_slice(tag).ok()?;Some(plain.to_vec())
    }
}
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        loop {let path=std::env::temp_dir().join(format!("wang-stock-mode-test-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&path){Ok(())=>return Self(path),Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("cache fixture: {e}")}}
    }
    fn put(&self,name:&str,text:&str){fs::write(self.0.join(name),text).unwrap();}
    fn store(&self,identity:u8,image:u8)->FilesystemStore<TestIdentity>{FilesystemStore{directory:self.0.clone(),image:[image;32],protector:TestIdentity(identity)}}
}
impl Drop for Fixture{fn drop(&mut self){
    // Only our exclusive private runner; exact small files, no external paths.
    for entry in fs::read_dir(&self.0).unwrap().flatten(){if entry.file_type().is_ok_and(|t|t.is_file()){let _=fs::remove_file(entry.path());}}
    let _=fs::remove_dir(&self.0);
}}
fn plan<'a>(origin:&'a CheckedNativeSource,stock:bool)->AotCompiler<'a>{
    let mut c=AotCompiler::new(origin.build(),false,Some("x86_64-pc-windows-msvc"),Vec::new(),false).unwrap();
    c.stock_no_external_ffi=stock;c
}
#[test]
fn stock_mode_keys_and_changed_leaf_relink_exact_without_cross_host_production_cache(){
    let fixture=Fixture::new();
    fixture.put("wang.toml","[package]\nname='stock-mode'\nentry='Main.wang'\n");
    fixture.put("Main.wang",r#"import "Value.wang" as Value; import "Tools.wang" as Tools; fn main(){Io.Println(Value.Dep(3)+Tools.Independent(4));}"#);
    fixture.put("Value.wang","pub fn Dep(x:int64)->int64{return x+5;}");
    fixture.put("Tools.wang","pub fn Independent(x:int64)->int64{return x*7;}");
    let before=build_native_source(&fixture.0,None).unwrap();let store=fixture.store(77,11);
    let stock=plan(&before,true);let bridge=plan(&before,false);
    assert!(admitted(&before,before.build(),&stock,false));
    let whole=key(&store,&before,&stock);let leaves=leaf_key(&store,&before,&stock);
    assert_ne!(whole,key(&store,&before,&bridge));assert_ne!(leaves,leaf_key(&store,&before,&bridge));
    let mut cold=fragments::Bank::open(&store,leaves);
    let (first,metadata,_,qualification)=stock.compile_with_leaf_cache(Some(&mut cold)).unwrap();
    assert!(qualification.is_none(), "x64 cache does not carry ARM64 unwind qualification");
    assert_eq!((cold.compiled,cold.reused),(2,0));cold.save();store.save(&whole,&first,&metadata);
    assert_eq!(store.load(&whole).unwrap().0,first);
    assert!(store.load(&key(&store,&before,&bridge)).is_none());
    assert!(store.load_leaves(&leaf_key(&store,&before,&bridge)).is_empty());
    assert!(fixture.store(78,11).load(&whole).is_none());
    assert!(fixture.store(77,12).load(&key(&fixture.store(77,12),&before,&plan(&before,true))).is_none());
    fixture.put("Value.wang","pub fn Dep(x:int64)->int64{return x+6;}");
    let after=build_native_source(&fixture.0,None).unwrap();let compiler=plan(&after,true);
    let changed_key=key(&store,&after,&compiler);assert_ne!(changed_key,whole);assert!(store.load(&changed_key).is_none());
    assert_eq!(leaf_key(&store,&after,&compiler),leaves);
    let mut warm=fragments::Bank::open(&store,leaves);
    let (changed,_,_,qualification)=compiler.compile_with_leaf_cache(Some(&mut warm)).unwrap();
    assert!(qualification.is_none(), "x64 cache does not carry ARM64 unwind qualification");
    assert_eq!((warm.compiled,warm.reused),(1,1));assert_ne!(first,changed);
    let fresh=plan(&after,true).compile().unwrap().0;assert_eq!(changed,fresh);
    let obj=fixture.0.join("relink.obj");let a=fixture.0.join("warm.exe");let b=fixture.0.join("cold.exe");
    let link=|bytes:&[u8],out:&Path|{let pe=crate::linker::prepare_ordinary_pe(bytes,&obj,crate::WindowsSubsystem::Console).unwrap();crate::linker::write_prepared_pe(pe,out).unwrap();};
    link(&changed,&a);link(&fresh,&b);assert_eq!(fs::read(&a).unwrap(),fs::read(&b).unwrap());
    warm.save();let bank=(0..WAYS).map(|way|leaf_path(&fixture.0,bucket(&leaves.scope),way)).find(|p|p.is_file()).unwrap();
    let mut corrupt=fs::read(&bank).unwrap();corrupt[0]^=1;fs::write(&bank,corrupt).unwrap();assert!(store.load_leaves(&leaves).is_empty());
    fixture.put("Value.wang","pub fn Dep(x:string)->int64{return 6;}");assert!(build_native_source(&fixture.0,None).is_err());
    // Non-Windows production path remains unavailable even though this
    // private test can exercise exact x64 COFF codegen and PE assembly.
    #[cfg(not(all(windows,target_arch="x86_64",target_env="msvc")))]assert!(NativeObjectCache::open_current().is_none());
}
