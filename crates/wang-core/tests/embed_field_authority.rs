use sha2::{Digest,Sha256};
use wang_core::{BufferHost,Vm,Value,driver::build_sources,hybrid::{build::build_lib2_project,container::Lib2Image,image::{FieldAccess,TypeKind,TypeRef,layout_hash},embed_fields::WbcWriteError}};
const SOURCE:&str=r#"
pub class Vault { private secret:int32; readonly fixed:int32; visible:int32; text:string; }
pub fn Make()->Vault { return new Vault {secret:19,fixed:29,visible:39,text:"stable"}; }
"#;
fn archive()->Vec<u8>{
    let project=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    build_lib2_project(project,"embed-field-authority").unwrap().1
}
fn section(bytes:&[u8],kind:u8)->Option<(usize,usize)>{
    let body=&bytes[..bytes.len()-32];
    let mut cursor=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    while cursor<body.len(){
        let len=u32::from_le_bytes(body[cursor+1..cursor+5].try_into().unwrap()) as usize;
        let end=cursor+37+len;
        if body[cursor]==kind{return Some((cursor,end));}cursor=end;
    }
    None
}
fn resign(mut bytes:Vec<u8>)->Vec<u8>{let hash=Sha256::digest(&bytes);bytes.extend_from_slice(&hash);bytes}
fn vault(lib:&mut Lib2Image)->&mut wang_core::hybrid::image::TypeDef{
    lib.image.types.iter_mut().find(|ty|ty.kind==TypeKind::Class&&ty.fields.iter().any(|f|f.name=="visible")).unwrap()
}
fn update_layout(ty:&mut wang_core::hybrid::image::TypeDef){ty.layout_hash=layout_hash(&ty.name,ty.kind,&ty.layout,&ty.fields);}
#[test]
fn embed_field_flags_require_canonical_exact_feature_section(){
    let bytes=archive();let image=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(image.encode().unwrap(),bytes);
    let (start,end)=section(&bytes,26).expect("required field authority marker");
    let body=&bytes[..bytes.len()-32];
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    assert!(Lib2Image::decode(&resign(missing)).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;
    let digest=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&digest);
    assert!(Lib2Image::decode(&resign(altered)).is_err());
    let mut forged=image.clone();vault(&mut forged).fields[0].access=FieldAccess::Readonly;
    assert!(forged.encode().is_err(),"field flag changed without layout hash");
    let mut forged=image.clone();let ty=vault(&mut forged);ty.fields[0].size=2;update_layout(ty);
    assert!(forged.encode().is_err(),"noncanonical logical field size");
    let mut forged=image.clone();let ty=vault(&mut forged);ty.fields[0].access=FieldAccess::Legacy;update_layout(ty);
    assert!(forged.encode().is_err(),"partial marked class");
}
#[test]
fn embed_field_authority_pins_exact_loaded_generation_and_legacy_is_read_only(){
    let bytes=archive();
    let mut vm=Vm::new(BufferHost::default());
    vm.install_embedded_hybrid(&bytes,false,vec![]).unwrap();
    let authority=vm.embedding_wbc_field_snapshot().unwrap();
    let name=vm.hybrid_exports().into_iter().find(|x|x.ends_with(".Make")).unwrap();
    let Value::Obj(value)=vm.call_hybrid_export(&name,&[]).unwrap() else{panic!("expected actual WBC object")};
    assert!(matches!(authority.resolve(&value,"visible"),Ok((2,TypeRef::I32))));
    assert!(matches!(authority.resolve(&value,"fixed"),Err(WbcWriteError::Invalid)));
    assert!(matches!(authority.resolve(&value,"secret"),Err(WbcWriteError::Invalid)));
    assert!(matches!(authority.resolve(&value,"unknown"),Err(WbcWriteError::Invalid)));
    let mut legacy=Lib2Image::decode(&bytes).unwrap();
    let ty=vault(&mut legacy);
    for f in &mut ty.fields{f.access=FieldAccess::Legacy;}
    update_layout(ty);
    let legacy=legacy.encode().unwrap();
    assert!(section(&legacy,26).is_none());
    vm.install_embedded_hybrid(&legacy,false,vec![]).unwrap();
    let next=vm.embedding_wbc_field_snapshot().unwrap();
    let Value::Obj(legacy_value)=vm.call_hybrid_export(&name,&[]).unwrap() else{panic!("expected legacy WBC object")};
    assert!(matches!(legacy_value.borrow().get("visible"),Some(Value::Int(39))));
    assert!(matches!(next.resolve(&legacy_value,"visible"),Err(WbcWriteError::Unsupported)));
    assert!(matches!(next.resolve(&value,"visible"),Err(WbcWriteError::Invalid)));
    assert!(matches!(authority.resolve(&value,"visible"),Ok((2,TypeRef::I32))));
    assert!(matches!(authority.resolve(&legacy_value,"visible"),Err(WbcWriteError::Invalid)));
}
