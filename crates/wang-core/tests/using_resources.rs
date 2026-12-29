use wang_core::{driver::build_sources,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue,BUILTIN_USING_ACQUIRE_READER,BUILTIN_USING_RELEASE},container::Lib2Image,vm::{HybridRegistry,host_to_bc}};
fn check(s:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),s.into())])}
const PREFIX:&str="using const reader = Result.Try(Sys.FsOpenByteReader(\"asset.bin\"));";
#[test]
fn checked_using_rejects_every_raw_alias_or_escape(){
    for body in [
      "const alias=reader; return Result.Ok(0 as int64);",
      "return Result.Ok(reader);",
      "reader=0; return Result.Ok(0 as int64);",
      "const box: List<int64> =List.New(); box.Push(reader); return Result.Ok(0 as int64);",
      "const any_value:any=reader;return Result.Ok(0 as int64);",
      "Sys.FsCloseByteReader(reader);return Result.Ok(0 as int64);",
      "Net.LocalAddr(reader);return Result.Ok(0 as int64);",
      "sink(reader); return Result.Ok(0 as int64);",
      "Task.Launch(sink,reader);return Result.Ok(0 as int64);",
      "const copied=reader+1;return Result.Ok(0 as int64);",
    ]{
      let source=format!("fn sink(x:int64){{}} fn bad()->Result<int64,string>{{{PREFIX}{body}}} fn main(){{}}");
      let diagnostics=check(&source).err().expect("using escape unexpectedly accepted");
      assert!(diagnostics.iter().any(|d|d.code.is_some()||d.message.contains("cannot assign to immutable variable `reader`")),"semantic rejection required: {source} {diagnostics:?}");
    }
    for binding in [
        "using var reader=Result.Try(Sys.FsOpenByteReader(\"asset.bin\"));",
        "using const reader=Sys.FsOpenByteReader(\"asset.bin\");",
        "using const reader=Result.Try(fake());",
        "using const reader:int32=Result.Try(Sys.FsOpenByteReader(\"asset.bin\"));",
    ]{
        let source=format!("fn fake()->Result<int64,string>{{return Result.Ok(1 as int64);}} fn bad()->Result<int64,string>{{{binding}return Result.Ok(1 as int64);}} fn main(){{}}");
        assert!(check(&source).is_err(),"unexpected using origin: {source}");
    }
    assert!(check("fn using(x:int64)->int64{return x;} fn main(){const using=1;AssertEq(using,1);}").is_ok());
}
const SOURCE:&str=r#"
pub fn SetRoot(path:string){const r=Sys.FsSetRoot(path);Assert(Json.AsBool(Json.Get(r,"ok")));}
fn two()->Result<int64,string>{
    using const first=Result.Try(Sys.FsOpenByteReader("asset.bin"));
    {
        using const second=Result.Try(Sys.FsOpenByteReader("asset.bin"));
        const size=Result.Try(Sys.FsByteReaderSize(second));
        AssertEq(size,1 as int64);
    }
    return Result.Ok(1 as int64);
}
pub fn Probe()->int64{return Result.UnwrapOr(two(),-1 as int64);}
fn main(){}
"#;
fn export(registry:&mut HybridRegistry,name:&str,args:&[BcValue])->Result<BcValue,wang_core::hybrid::vm::VmModuleError>{
    let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();
    registry.call_export(&key,args)
}
#[cfg(any(target_os="macos",all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
#[test]
fn forged_out_of_order_resource_close_never_leaks_owner_or_runs_unverified_close(){
    use std::{fs,path::PathBuf};
    struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let root=std::env::temp_dir().join(format!("wang-using-forged-{}",std::process::id()));fs::create_dir(&root).unwrap();let scratch=Scratch(root.canonicalize().unwrap());
    fs::write(scratch.0.join("asset.bin"),b"x").unwrap();
    let (_,bytes,report)=build_lib2_project(check(SOURCE).unwrap(),"checked-using").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let base=Lib2Image::decode(&bytes).unwrap();assert_eq!(base.encode().unwrap(),bytes);
    let mut forged=base.clone();let code=forged.image.methods.iter().find(|m|m.name=="two").unwrap().code.unwrap().method as usize;
    let first=forged.code.methods[code].code.iter().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_USING_ACQUIRE_READER).unwrap().a;
    let release=forged.code.methods[code].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_USING_RELEASE).unwrap();release.b=first;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let path=host_to_bc(&Value::str(scratch.0.to_string_lossy().into_owned()),registry.handles_mut());export(&mut registry,"SetRoot",&[path]).unwrap();
    for _ in 0..130{let error=export(&mut registry,"Probe",&[]).unwrap_err().to_string();assert!(error.contains("E_RESOURCE_OWNER"),"{error}");}
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==31{marker=Some((off,end));}off=end;}
    let (start,end)=marker.expect("required section31");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;let digest=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&altered);altered.extend_from_slice(&digest);assert!(Lib2Image::decode(&altered).is_err());
    let mut missing_cap=base.clone();missing_cap.required_capabilities.retain(|cap|cap!="Sys");assert!(missing_cap.encode().is_err());
    let mut clean=HybridRegistry::new();clean.load(&bytes).unwrap();let path=host_to_bc(&Value::str(scratch.0.to_string_lossy().into_owned()),clean.handles_mut());export(&mut clean,"SetRoot",&[path]).unwrap();
    assert_eq!(export(&mut clean,"Probe",&[]).unwrap(),BcValue::I64(1));
}
