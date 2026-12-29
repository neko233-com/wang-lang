use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Value, Vm};
use wang_core::hybrid::{abi::{AbiScalar,AbiType,TypeHandle},build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,image::TypeRef,vm::HybridRegistry};
const MAIN:&str=include_str!("../../../tests/fixtures/VerifiedVirtualDispatch/Main.wang");
const CONTRACT:&str=include_str!("../../../tests/fixtures/VerifiedVirtualDispatch/Contract.wang");
const WEST:&str=include_str!("../../../tests/fixtures/VerifiedVirtualDispatch/West.wang");
const EAST:&str=include_str!("../../../tests/fixtures/VerifiedVirtualDispatch/East.wang");
fn checked(main:&str)->Result<Arc<CheckedProject>,Vec<Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),main.into()),("Contract.wang".into(),CONTRACT.into()),("West.wang".into(),WEST.into()),("East.wang".into(),EAST.into())])
}
fn archive()->(Lib2Image,Vec<u8>){
    let (_,bytes,report)=build_lib2_project(checked(MAIN).unwrap(),"verified-virtual").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();
    (image,bytes)
}
fn rejected(image:Lib2Image,original:&[u8]){
    // Bypass the safe container encoder, as a malicious archive writer can.
    // Recompute every affected section digest and the full image digest.
    use sha2::{Digest,Sha256};
    assert!(image.encode().is_err(),"safe encoder accepted malformed virtual metadata");
    let body=&original[..original.len()-32];
    let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut forged=body[..offset].to_vec();
    while offset<body.len(){
        let id=body[offset];
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
        let end=offset+37+len;
        let replacement=match id{
            1=>Some(image.image.encode()),
            2=>Some(image.code.encode()),
            6=>Some(image.program.as_ref().unwrap().encode()),
            _=>None,
        };
        if let Some(payload)=replacement{
            forged.push(id);forged.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            forged.extend_from_slice(&Sha256::digest(&payload));forged.extend_from_slice(&payload);
        }else{forged.extend_from_slice(&body[offset..end]);}
        offset=end;
    }
    let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);
    let error=Lib2Image::decode(&forged).unwrap_err().to_string();
    assert!(error.contains("E_VIRTUAL_SIGNATURE"),"malformed virtual contract: {error}");
}
#[test]
fn same_named_cross_module_interfaces_and_multiple_implementation_dispatch(){
    let project=checked(MAIN).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project,false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(47)));
    let (image,bytes)=archive();
    assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I32(47));
}
#[test]
fn rejects_same_register_signedness_and_nominal_reference_signature_forgery(){
    let (mut signed,bytes)=archive();
    let read=signed.image.methods.iter_mut().find(|m|m.name=="Actor.Read"&&m.code.is_some()).unwrap();
    read.params[1]=TypeRef::U32;read.abi.params[1]=AbiType::Scalar(AbiScalar::U32);
    rejected(signed,&bytes);
    let mut nominal=Lib2Image::decode(&bytes).unwrap();
    let other=nominal.image.types.iter().find(|t|t.name=="Impostor").unwrap().id;
    let use_=nominal.image.methods.iter_mut().find(|m|m.name=="Actor.Use"&&m.code.is_some()).unwrap();
    use_.params[1]=TypeRef::Ref(other);
    rejected(nominal,&bytes);
}
#[test]
fn rejects_duplicate_virtual_target_and_synthetic_module_implementation(){
    let (mut duplicate,bytes)=archive();
    let method=duplicate.image.methods.iter_mut().find(|m|m.name=="Actor.Other").unwrap();
    method.name="Actor.Read".into();
    duplicate.program.as_mut().unwrap().functions.iter_mut().find(|f|f.id==method.handle.0).unwrap().name=method.name.clone();
    rejected(duplicate,&bytes);
    let mut synthetic=Lib2Image::decode(&bytes).unwrap();
    let both=synthetic.image.types.iter_mut().find(|t|t.name=="Both").unwrap();
    both.interfaces.push(TypeHandle(0));
    synthetic.program.as_mut().unwrap().types.iter_mut().find(|t|t.id==both.id).unwrap().interfaces=both.interfaces.clone();
    rejected(synthetic,&bytes);
}
#[test]
fn actual_virtual_call_rejects_non_object_and_forged_nominal_receiver(){
    let (image,bytes)=archive();
    let read=image.image.methods.iter().find(|m|m.name=="WestRead").unwrap().code.unwrap().method as usize;
    let target=image.code.methods[read].code.iter().find(|i|i.op==Op::CallVirtual).unwrap().imm;
    let interface=image.image.methods.iter().find(|m|m.handle.0==target).unwrap().owner;
    let class=image.image.types.iter().find(|t|t.name=="Actor"&&t.interfaces.contains(&interface)).unwrap().id;
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".WestRead")).unwrap();
    // A host slot may carry a numeric type but no verified ObjectCell tag.
    let forged=registry.handles_mut().insert(Value::str("not an object"),class);
    assert!(registry.call_export(&export,&[BcValue::Ref(forged)]).is_err());
    let forged=registry.handles_mut().insert(Value::obj(wang_core::value::Obj{key:"Actor".into(),name:"Actor".into(),fields:vec![("bias".into(),Value::Int(9))]}),class);
    assert!(registry.call_export(&export,&[BcValue::Ref(forged)]).is_err());
    let east=registry.export_names().into_iter().find(|n|n.ends_with(".MakeEast")).unwrap();
    let actual_east=registry.call_export(&east,&[]).unwrap();
    assert!(registry.call_export(&export,&[actual_east]).is_err(),"same-spelled east.Actor implements only east.Reader");
    // Mint a real tag in another loaded generation, then try the current
    // executable's actual virtual dispatch (not just a metadata helper).
    use wang_core::hybrid::{bytecode::VmHost,vm::{HybridHost,HostHandleTable,LoadedLib}};
    let other=LoadedLib::decode(&bytes).unwrap();
    let mut table=HostHandleTable::new();
    let handle=HybridHost::new(&mut table,None,Some(other.symbols())).new_object(class).unwrap();
    let stale=registry.handles_mut().insert(table.resolve(handle).unwrap().clone(),class);
    let error=registry.call_export(&export,&[BcValue::Ref(stale)]).unwrap_err().to_string();
    assert!(error.contains("stale object nominal identity"),"{error}");
}

#[test]
fn marked_virtual_section_required_and_old_unmarked_compatibility_explicit(){
    use sha2::{Digest,Sha256};
    use wang_core::hybrid::image::MethodFlags;
    let (mut image,bytes)=archive();
    let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut marker=None;
    while offset<body.len(){
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
        let end=offset+37+len;
        if body[offset]==24{marker=Some((offset,end));}
        offset=end;
    }
    let (start,end)=marker.expect("required verified virtual section24");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;
    let digest=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&altered);altered.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&altered).is_err());
    for m in &mut image.image.methods{m.flags.0&=!MethodFlags::VERIFIED_VIRTUAL;}
    let old=image.encode().unwrap();
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".WestRead")).unwrap();
    let read=image.image.methods.iter().find(|m|m.name=="WestRead").unwrap().code.unwrap().method as usize;
    let target=image.code.methods[read].code.iter().find(|i|i.op==Op::CallVirtual).unwrap().imm;
    let interface=image.image.methods.iter().find(|m|m.handle.0==target).unwrap().owner;
    let class=image.image.types.iter().find(|t|t.name=="Actor"&&t.interfaces.contains(&interface)).unwrap().id;
    let host=registry.handles_mut().insert(Value::obj(wang_core::value::Obj{key:"Actor".into(),name:"Actor".into(),fields:vec![("bias".into(),Value::Int(9))]}),class);
    assert_eq!(registry.call_export(&export,&[BcValue::Ref(host)]).unwrap(),BcValue::I32(11));
    let nonobject=registry.handles_mut().insert(Value::str("not object"),class);
    assert!(registry.call_export(&export,&[BcValue::Ref(nonobject)]).is_err());
}

#[test]
fn virtual_concrete_code_signature_and_partial_marker_reject(){
    use wang_core::hybrid::{bytecode::RegType,image::MethodFlags};
    let (mut image,bytes)=archive();
    let method=image.image.methods.iter().find(|m|m.name=="Actor.Read"&&m.code.is_some()).unwrap().code.unwrap().method as usize;
    image.code.methods[method].sig.params[1]=RegType::I64;
    rejected(image,&bytes);
    let mut partial=Lib2Image::decode(&bytes).unwrap();
    partial.image.methods.iter_mut().find(|m|m.name=="Actor.Read").unwrap().flags.0&=!MethodFlags::VERIFIED_VIRTUAL;
    rejected(partial,&bytes);
}

#[test]
fn actual_virtual_wrong_nominal_argument_and_return_fail_closed(){
    let (_,bytes)=archive();
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let caller=forged.image.methods.iter().find(|m|m.name=="Forgeable").unwrap().code.unwrap().method as usize;
    let code=&mut forged.code.methods[caller].code;
    let call=code.iter().position(|i|i.op==Op::CallVirtual).unwrap();
    let arg=usize::from(code[call].b)+1;
    let staged=code[..call].iter_mut().rev().find(|i|i.op==Op::Mov&&usize::from(i.a)==arg).unwrap();
    staged.b=2; // Live third parameter, exact same-layout Impostor.
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let error=registry.call_export(&export,&[]).unwrap_err().to_string();
    assert!(error.contains("E_VIRTUAL_SIGNATURE"),"{error}");
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let method=forged.image.methods.iter().find(|m|m.name=="Actor.Make").unwrap().code.unwrap().method as usize;
    let alternate=forged.image.types.iter().find(|t|t.name=="Impostor").unwrap().id;
    let code=&mut forged.code.methods[method].code;
    let wrong=code.iter().find(|i|i.op==Op::NewObj&&i.imm==alternate.0).unwrap().a;
    code.iter_mut().find(|i|i.op==Op::Ret).unwrap().a=wrong;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".FactoryProbe")).unwrap();
    let error=registry.call_export(&export,&[]).unwrap_err().to_string();
    assert!(error.contains("E_VIRTUAL_SIGNATURE"),"{error}");
}

#[test]
fn public_virtual_collection_result_does_not_mint_static_embed_authority(){
    use wang_core::hybrid::{embed_call::{opaque_result,OpaqueResult},image::MethodFlags};
    let source=r#"
class Rows {
    pub fn Values()->List<string> {var out:List<string> = List.New();out.Push("ok");return out;}
}
pub fn Snapshot()->List<string> {var out:List<string> = List.New();out.Push("static");return out;}
pub fn Probe()->int32 {const rows=new Rows{};const out=rows.Values();AssertEq(out.Get(0),"ok");return out.Len() as int32;}
fn main(){AssertEq(Probe(),1);}
"#;
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(1)));
    let (_,bytes,_)=build_lib2_project(project,"virtual-collection").unwrap();
    let image=Lib2Image::decode(&bytes).unwrap();
    let method=image.image.methods.iter().find(|m|m.name=="Rows.Values").unwrap();
    assert_eq!(method.flags.0,MethodFlags::VIRTUAL|MethodFlags::VERIFIED_VIRTUAL);
    assert_eq!(opaque_result(method),None);
    let snapshot=image.image.methods.iter().find(|m|m.name=="Snapshot").unwrap();
    assert_eq!(opaque_result(snapshot),Some(OpaqueResult::List));
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I32(1));
    let mut forged=image;
    forged.image.methods.iter_mut().find(|m|m.name=="Rows.Values").unwrap().flags.0|=2<<9;
    rejected(forged,&bytes);
}
