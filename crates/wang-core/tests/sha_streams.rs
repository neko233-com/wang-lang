use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry}};
fn check(s:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),s.into())])}
#[test]
fn sha_exact_types_and_declared_crypto_capability(){
    for source in [
        "fn bad(x:int32){Crypto.Sha256Begin(x);} fn main(){}",
        "fn bad(x:uint64){Crypto.Sha256Finish(x);} fn main(){}",
        "fn bad(x:int64){Crypto.Sha256Append(x,0,\"text\");} fn main(){}",
        "fn bad(x:float64){Crypto.Sha256Abort(x);} fn main(){}",
    ]{assert!(check(source).is_err(),"{source}");}
    let s="pub fn Probe()->int64{return Result.UnwrapOr(Crypto.Sha256Begin(0),0 as int64);} fn main(){}";
    let (_,bytes,report)=build_lib2_project(check(s).unwrap(),"sha-typed").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut image=Lib2Image::decode(&bytes).unwrap();assert!(image.required_capabilities.iter().any(|x|x=="Crypto"));
    image.required_capabilities.retain(|x|x!="Crypto");assert!(Lib2Image::decode(&image.encode().unwrap()).is_err());
}
#[cfg(not(target_arch="wasm32"))]
#[test]
fn sha_wbc_roots_do_not_share_handles(){
    let s=r#"
pub fn Begin()->int64{return Result.UnwrapOr(Crypto.Sha256Begin(0),0 as int64);}
pub fn Abort(id:int64)->bool{return Result.UnwrapOr(Crypto.Sha256Abort(id),false);}
fn main(){}
"#;
    let (_,bytes,report)=build_lib2_project(check(s).unwrap(),"sha-root").unwrap();assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut a=HybridRegistry::new();let mut b=HybridRegistry::new();a.load(&bytes).unwrap();b.load(&bytes).unwrap();
    let begin=a.export_names().into_iter().find(|x|x.ends_with(".Begin")).unwrap();let abort=a.export_names().into_iter().find(|x|x.ends_with(".Abort")).unwrap();
    let id=a.call_export(&begin,&[]).unwrap();assert!(matches!(id,BcValue::I64(x)if x>0));
    let other=b.call_export(&begin,&[]).unwrap();assert_ne!(id,other);
    assert_eq!(b.call_export(&abort,&[id]).unwrap(),BcValue::I64(0));
    assert_eq!(a.call_export(&abort,&[id]).unwrap(),BcValue::I64(1));
    assert_eq!(b.call_export(&abort,&[other]).unwrap(),BcValue::I64(1));
}
