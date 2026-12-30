//! First exact class var cohort. No take, public ABI, or arbitrary aliases.
use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,abi::{AbiType,TypeHandle},bytecode::{Op,Instruction,Value},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
class Cell{value:int32;}
var trace:int32=0;
fn bump(var a:Cell,var b:Cell){a.value+=b.value;b.value+=1;}
fn fail(var a:Cell){a.value+=40;trace=a.value;Panic("var-failed");}
pub fn Probe()->int32{const a=new Cell{value:2};const b=new Cell{value:5};bump(a,b);AssertEq(a.value,7);AssertEq(b.value,6);bump(a,b);return a.value;}
pub fn Failure()->int32{const a=new Cell{value:2};fail(a);return 99;}
pub fn Trace()->int32{return trace;}
fn main(){}
"#;
fn archive()->(Lib2Image,Vec<u8>){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (image,bytes,report)=build_lib2_project(checked,"private-class-var").unwrap();
    assert_eq!(report.skipped_functions,0,"{report:?}");
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{report:?}");
    (image,bytes)
}
#[test]
fn exact_private_class_var_preserves_caller_and_failure_cleanup(){
    let (image,bytes)=archive();assert_eq!(image.encode().unwrap(),bytes);
    let bump=image.image.methods.iter().find(|m|m.name=="bump").unwrap();
    assert!(bump.has_private_class_mut_abi());assert!(bump.abi.params.iter().all(|p|matches!(p,AbiType::PrivateClassMut(_))));
    let mut r=HybridRegistry::new();r.load(&bytes).unwrap();
    let name=|r:&HybridRegistry,suffix:&str|r.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
    let probe=name(&r,".Probe");let failure=name(&r,".Failure");let trace=name(&r,".Trace");
    assert!(!r.export_names().iter().any(|n|n.ends_with(".bump")));
    let mut live=None;
    for _ in 0..8{
        assert_eq!(r.call_export(&probe,&[]).unwrap(),Value::I32(13));
        assert!(r.call_export(&failure,&[]).unwrap_err().to_string().contains("var-failed"));
        assert_eq!(r.call_export(&trace,&[]).unwrap(),Value::I32(42));
        let mut handles=r.handles().live_handles();handles.sort_unstable();
        assert!(handles.iter().all(|h|matches!(r.resolve_handle(*h),Some(wang_core::Value::Str(_)))));
        if let Some(old)=&live{assert_eq!(&handles,old);}else{live=Some(handles);}
    }
    assert!(r.call_method_handle(image.image.image_id.0,bump.handle,&[Value::Ref(0),Value::Ref(0)]).is_err());
}
#[test]
fn mutable_class_abi_and_overlap_forgery_refused(){
    let (image,_)=archive();
    let mut bad=image.clone();let bump=bad.image.methods.iter_mut().find(|m|m.name=="bump").unwrap();
    bump.abi.params[0]=AbiType::PrivateClassMut(TypeHandle(0));
    assert!(bad.encode().is_err(),"wrong nominal formal");
    let mut bad=image.clone();let bump=bad.image.methods.iter_mut().find(|m|m.name=="bump").unwrap();
    bump.flags.0|=wang_core::hybrid::image::MethodFlags::EXPORTED;
    assert!(bad.encode().is_err(),"public mutable formal");
    let mut bad=image.clone();let target=bad.image.methods.iter().find(|m|m.name=="bump").unwrap().code.unwrap().method;
    let source=bad.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
    let ops=&mut bad.code.methods[source].code;let pc=ops.iter().position(|i|i.op==Op::CallLocal&&i.imm==target).unwrap();
    let call=ops[pc];assert_eq!(call.c,2);assert!(pc>0);
    // A genuine verified argument window now passes the same root twice.
    assert_eq!(ops[pc-1].op,Op::Mov);assert_eq!(ops[pc-1].a,call.b+1);
    ops[pc-1]=Instruction::new(Op::Mov,call.b+1,call.b,0,0);
    let error=bad.encode().unwrap_err().to_string();assert!(error.contains("overlapping mutable class arguments"),"{error}");
}
#[test]
fn private_class_mut_indirect_high_bits_and_libless_host_refuse_before_native(){
    use wang_core::hybrid::{bytecode::{self,CodeUnit,MethodCode,MethodSig,RegType,VerifyContext,VmHost},vm::{HybridHost,HostHandleTable,LoadedLib}};
    let (image,bytes)=archive();let lib=LoadedLib::decode(&bytes).unwrap();
    let bump=image.image.methods.iter().find(|m|m.name=="bump").unwrap().handle;
    let probe=image.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
    // The host intentionally has no LoadedLib, matching worker-side symbol admission.
    let mut handles=HostHandleTable::new();let mut host=HybridHost::new(&mut handles,None,Some(lib.symbols()));
    let error=format!("{:?}",host.call_native(bump,&[]).unwrap_err());assert!(error.contains("mutable class formal requires direct CallLocal"),"{error}");
    let method=MethodCode{sig:MethodSig::new(vec![RegType::Ref],RegType::Ref),num_regs:2,pool:vec![],handlers:vec![],code:vec![Instruction::new(Op::CallIndirect,1,0,0,0),Instruction::new(Op::Ret,1,1,0,0)]};
    let unit=CodeUnit{methods:vec![method;probe+1]};let natives=Default::default();let fields=Default::default();let ctx=VerifyContext{natives:&natives,fields:&fields};
    for raw in [u64::from(bump.0),(1u64<<32)|u64::from(bump.0)]{
        let error=format!("{:?}",bytecode::run(&unit,probe,&[Value::Ref(raw)],&mut host,&ctx).unwrap_err());
        assert!(error.contains("mutable class formal requires direct CallLocal"),"{error}");
    }
}
#[test]
fn source_alias_and_escape_are_not_admitted(){
    // Uppercase defaults to exported even without explicit `pub`; the private
    // WBC var signature must not silently become an exported untyped method.
    let public="class Cell{value:int32;}fn Public(var a:Cell){a.value+=1;}pub fn Probe()->int32{return 1;}fn main(){}";
    let checked=build_sources("Main.wang",&[("Main.wang".into(),public.into())]).unwrap();
    let (image,_,report)=build_lib2_project(checked,"private-class-var-public-negative").unwrap();
    assert_eq!(report.skipped_functions,1,"{report:?}");
    assert!(image.image.methods.iter().all(|m|m.name!="Public"));
    for source in [
        "class Cell{value:int32;}fn pair(var a:Cell,var b:Cell){}fn main(){const x=new Cell{value:1};pair(x,x);}",
        "class Cell{value:int32;}fn forward(var a:Cell){const b=a;}fn main(){}",
    ]{assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err());}
}
