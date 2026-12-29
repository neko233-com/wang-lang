use wang_core::driver::build_sources;
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
const SOURCE:&str=r#"
fn packed()->int32{
    const data: PackedList<int32> = List.NewPackedInt32(1);
    Assert(data.TryPush(5));Assert(data.TryPush(7));
    {
        const edit: PackedWrite<int32> = data.WriteSpan(0,2);
        {
            const child: PackedWrite<int32> = edit.WriteSpan(1,1);
            child.Set(0,-9);
        }
        AssertEq(edit.Get(1),-9);
    }
    return data.Get(0);
}
pub fn Probe()->int32{return packed();}
fn main(){}
"#;
fn invoke(registry:&mut HybridRegistry)->Result<BcValue,wang_core::hybrid::vm::VmModuleError>{
    let key=registry.export_names().into_iter().find(|s|s.ends_with(".Probe")).unwrap();
    registry.call_export(&key,&[])
}
#[test]
fn exact_packed_archive_and_forged_non_top_or_wrong_lane(){
    let project=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(project,"checked-packed").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let base=Lib2Image::decode(&bytes).unwrap();assert_eq!(base.encode().unwrap(),bytes);
    let mut clean=HybridRegistry::new();clean.load(&bytes).unwrap();
    for _ in 0..130{assert_eq!(invoke(&mut clean).unwrap(),BcValue::I32(5));}
    let mut forged=base.clone();
    let idx=forged.image.methods.iter().find(|m|m.name=="packed").unwrap().code.unwrap().method as usize;
    let first=forged.code.methods[idx].code.iter().find(|i|i.op==Op::CallBuiltin&&i.imm==839).unwrap().a;
    let end=forged.code.methods[idx].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==840).unwrap();end.b=first;
    let mut bad=HybridRegistry::new();bad.load(&forged.encode().unwrap()).unwrap();
    for _ in 0..130{let err=invoke(&mut bad).unwrap_err().to_string();assert!(err.contains("E_PACKED_OWNER"),"{err}");}
    let mut wrong=base.clone();
    let get=wrong.code.methods[idx].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==843).unwrap();get.imm=844;
    let mut bad=HybridRegistry::new();bad.load(&wrong.encode().unwrap()).unwrap();assert!(invoke(&mut bad).unwrap_err().to_string().contains("E_PACKED_OWNER"));
    let mut missing_cap=base.clone();missing_cap.required_capabilities.retain(|c|c!="Bytes");assert!(missing_cap.encode().is_err());
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut at=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut row=None;
    while at<body.len(){let len=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;let end=at+37+len;if body[at]==32{row=Some((at,end));}at=end;}
    let (start,end)=row.expect("mandatory section32");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let h=Sha256::digest(&missing);missing.extend_from_slice(&h);assert!(Lib2Image::decode(&missing).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;let h=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&h);let h=Sha256::digest(&altered);altered.extend_from_slice(&h);assert!(Lib2Image::decode(&altered).is_err());
}
