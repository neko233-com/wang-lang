//! A WBC class's ordinary Channel<int> field owns a genuine typed process
//! resource, not Void or an integer reconstructed from erased host storage.
use wang_core::{driver::build_sources,BufferHost,Value,Vm};
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
const SOURCE:&str=r#"
class Holder{Log:Channel<int>;}
class Peer{Log:Channel<int>;}
fn make()->Holder{const log:Channel<int> = Channel.Create(2);return new Holder{Log:log};}
pub fn Probe()->int64{const value=make();value.Log.Send(19);value.Log.Send(23);Assert(value.Log.Len()==2);const first=value.Log.Receive();const second=value.Log.Receive();value.Log.Close();Assert(value.Log.IsClosed());return first+second;}
pub fn Replace()->int64{const value=make();value.Log.Send(7);const next:Channel<int> = Channel.Create(2);value.Log=next;value.Log.Send(31);return next.Receive();}
fn main(){}
"#;
#[test]
fn exact_i64_channel_field_retains_receiver_after_creator_exit(){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    assert!(checked.structs.values().any(|def|def.name=="Holder"&&def.fields.iter().any(|(name,ty,_)|name=="Log"&&matches!(ty,wang_core::Type::Channel(inner) if **inner==wang_core::Type::Int(wang_core::types::IntTy::I64)))));
    let mut vm=Vm::new(BufferHost::new());vm.load(checked.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(42)));
    assert!(matches!(vm.run_function(0,"Replace",vec![]).unwrap(),Value::Int(31)));
    let (_,bytes,report)=build_lib2_project(checked,"typed-channel-field").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    for (name,expected) in [("Probe",42),("Replace",31)]{
        let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();
        assert_eq!(registry.call_export(&key,&[]).unwrap(),BcValue::I64(expected));
    }
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let target=u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;
    let mut at=16+target;let mut marker=None;
    while at<body.len(){let size=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;let end=at+37+size;if body[at]==29{marker=Some((at,end));}at=end;}
    let (start,end)=marker.expect("required section29");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut forged=body.to_vec();forged[end-1]^=1;let digest=Sha256::digest(&forged[start+37..end]);forged[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);assert!(Lib2Image::decode(&forged).is_err());
}
