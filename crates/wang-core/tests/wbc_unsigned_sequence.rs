use wang_core::driver::build_sources;
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use sha2::{Digest,Sha256};
#[test]
fn exact_unsigned_sequence_marker_is_mandatory(){
    let source=r#"
pub fn Probe()->uint64 {
    const a:[uint64]=[9223372036854775808,18446744073709551615];
    AssertEq(a.Len(),2);
    return a[1];
}
fn main(){}
"#;
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"typed-u64-sequence").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let key=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&key,&[]).unwrap(),BcValue::I64(-1));
    let body=&bytes[..bytes.len()-32];
    let target=u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;
    let mut at=16+target;let mut marker=None;
    while at<body.len(){
        let size=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;
        let end=at+37+size;if body[at]==28{marker=Some((at,end));}at=end;
    }
    let (start,end)=marker.expect("required section28");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut forged=body.to_vec();forged[end-1]^=1;
    let digest=Sha256::digest(&forged[start+37..end]);forged[start+5..start+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&forged).is_err());
}
