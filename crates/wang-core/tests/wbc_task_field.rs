use wang_core::driver::build_sources;
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use sha2::{Digest,Sha256};
const SOURCE:&str=r#"
class Flight{ticket:Task;joined:bool;fn Finish()->bool{self.joined=true;return self.ticket.Join();}}
pub class Pool{flights:List<Flight>;pub fn Attach(ticket:Task){self.flights.Push(new Flight{ticket:ticket,joined:false});}pub fn Complete()->bool{const flight=self.flights.Get(0);return flight.Finish();}}
fn Work(){}
fn Start()->Task{return Task.Launch(Work);}
pub fn Probe()->int64{const p=new Pool{flights:List.New()};const task=Start();p.Attach(task);Assert(p.Complete());Assert(task.IsDone());return 42;}
fn main(){}
"#;
#[test]
fn ordinary_task_field_return_parameter_and_list_roundtrip_and_exact_marker(){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"ordinary-task-field-public").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut reg=HybridRegistry::new();reg.load(&bytes).unwrap();let name=reg.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(reg.call_export(&name,&[]).unwrap(),BcValue::I64(42));
    let body=&bytes[..bytes.len()-32];let target=u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;
    let mut at=16+target;let mut marker=None;
    while at<body.len(){let size=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;let end=at+37+size;if body[at]==41{marker=Some((at,end));}at=end;}
    let (start,end)=marker.expect("exact section41");assert!(body[start+37..end].starts_with(b"wang.task-field/1"));
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut forged=body.to_vec();forged[end-1]^=1;let digest=Sha256::digest(&forged[start+37..end]);forged[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);assert!(Lib2Image::decode(&forged).is_err());
}

#[test]
fn custom_host_cannot_enter_task_field_archive(){
    use wang_core::hybrid::{abi::{FieldHandle,MethodHandle,TypeHandle},bytecode::{VmError,VmHost},vm::LoadedLib};
    #[derive(Default)]struct Custom{entered:usize}
    impl VmHost for Custom{
        fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
        fn call_native(&mut self,_:MethodHandle,_:&[BcValue])->Result<BcValue,VmError>{panic!("unexpected native effect")}
        fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected allocation")}
        fn get_field(&mut self,_:u64,_:FieldHandle)->Result<BcValue,VmError>{panic!("unexpected read")}
        fn set_field(&mut self,_:u64,_:FieldHandle,_:BcValue)->Result<(),VmError>{panic!("unexpected write")}
    }
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(checked,"ordinary-task-field-custom").unwrap();
    let lib=LoadedLib::decode(&bytes).unwrap();let name=lib.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let mut host=Custom::default();let error=lib.call_export(&name,&[],&mut host).unwrap_err();
    assert!(format!("{error:?}").contains("E_TASK_FIELD_IDENTITY"));assert_eq!(host.entered,0);
    let checked=build_sources("Main.wang",&[("Main.wang".into(),"pub fn Probe()->int32{return 42;}fn main(){}".into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(checked,"ordinary-task-field-no-marker").unwrap();
    let lib=LoadedLib::decode(&bytes).unwrap();let name=lib.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(lib.call_export(&name,&[],&mut host).unwrap(),BcValue::I32(42));assert_eq!(host.entered,1);
}
