use sha2::{Digest,Sha256};
use wang_core::{BufferHost,Value,Vm,driver::build_sources,hybrid::{build::build_lib2_project,container::Lib2Image,embed_call::{opaque_result,OpaqueResult},image::MethodFlags}};
const SOURCE:&str=r#"
pub fn Snapshot()->[int32] { return [7,9]; }
pub fn Hidden()->bytes { return Bytes.New(1); }
pub fn Narrow(value:int32)->int32 {return value;}
pub fn Unsigned(value:uint64)->uint64{return value;}
pub fn Flag(value:bool)->bool{return value;}
pub fn Notify(){}
"#;
fn archive()->Vec<u8>{
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    build_lib2_project(checked,"embed-export-authority").unwrap().1
}
fn section(bytes:&[u8],kind:u8)->Option<(usize,usize)>{
    let body=&bytes[..bytes.len()-32];
    let mut cursor=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    while cursor<body.len(){
        let len=u32::from_le_bytes(body[cursor+1..cursor+5].try_into().unwrap()) as usize;
        let end=cursor+37+len;
        if body[cursor]==kind{return Some((cursor,end));}cursor=end;
    }None
}
fn resign(mut bytes:Vec<u8>)->Vec<u8>{let hash=Sha256::digest(&bytes);bytes.extend_from_slice(&hash);bytes}
#[test]
fn explicit_opaque_result_requires_exact_marker_and_executable_export(){
    let bytes=archive();let base=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(base.encode().unwrap(),bytes);
    let snapshot=base.image.methods.iter().find(|m|m.name=="Snapshot").unwrap();
    assert_eq!(opaque_result(snapshot),Some(OpaqueResult::Array));
    assert_eq!(opaque_result(base.image.methods.iter().find(|m|m.name=="Hidden").unwrap()),None);
    let (start,end)=section(&bytes,27).expect("required opaque result marker");
    let body=&bytes[..bytes.len()-32];
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    assert!(Lib2Image::decode(&resign(missing)).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;
    let digest=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&digest);
    assert!(Lib2Image::decode(&resign(altered)).is_err());
    let mut forged=base.clone();let method=forged.image.methods.iter_mut().find(|m|m.name=="Narrow").unwrap();
    method.flags=method.flags.with(1<<9);
    assert!(forged.encode().is_err(),"scalar result cannot acquire opaque return authority");
    let mut forged=base.clone();let method=forged.image.methods.iter_mut().find(|m|m.name=="Snapshot").unwrap();
    method.flags=MethodFlags((method.flags.0&!(7<<9))|(7<<9));
    assert!(forged.encode().is_err(),"invalid opaque result mode");
    let mut legacy=base.clone();let method=legacy.image.methods.iter_mut().find(|m|m.name=="Snapshot").unwrap();
    method.flags=MethodFlags(method.flags.0&!(7<<9));
    let legacy=legacy.encode().unwrap();assert!(section(&legacy,27).is_none());
    assert!(Lib2Image::decode(&legacy).is_ok());
}
#[test]
fn exact_wbc_scalar_host_carriers_do_not_use_raw_i64_conversion(){
    let bytes=archive();let mut vm=Vm::new(BufferHost::default());vm.install_embedded_hybrid(&bytes,false,vec![]).unwrap();
    fn invoke(vm:&mut Vm<BufferHost>,suffix:&str,args:&[Value])->Result<Value,wang_core::interp::RuntimeError>{
        let name=vm.hybrid_exports().into_iter().find(|n|n.ends_with(&format!(".{suffix}"))).unwrap();
        let method=vm.embedding_wbc_export_method(&name).unwrap();
        vm.embedding_wbc_call_exact(&name,&method,args)
    }
    assert!(matches!(invoke(&mut vm,"Narrow",&[Value::Int(13)]).unwrap(),Value::Int(13)));
    assert!(invoke(&mut vm,"Narrow",&[Value::UInt(13)]).is_err());
    assert!(invoke(&mut vm,"Narrow",&[Value::Int(i64::MAX)]).is_err());
    assert!(matches!(invoke(&mut vm,"Unsigned",&[Value::UInt(u64::MAX)]).unwrap(),Value::UInt(u64::MAX)));
    assert!(matches!(invoke(&mut vm,"Flag",&[Value::Bool(true)]).unwrap(),Value::Bool(true)));
    assert!(matches!(invoke(&mut vm,"Notify",&[]).unwrap(),Value::Void));
    assert!(matches!(invoke(&mut vm,"Snapshot",&[]).unwrap(),Value::Array(_)));
}
