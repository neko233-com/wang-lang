//! Initial exact last-operand scalar class ownership transfer. No class return ABI.
use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,abi::{AbiType,TypeHandle},bytecode::{Value,Op},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
class Cell{value:int32;}
var trace:int32=0;
fn sink(previous:int32,take cell:Cell)->int32{return previous+cell.value;}
fn forward(take cell:Cell)->int32{return sink(cell.value,cell);}
fn normal(cell:Cell)->int32{return cell.value;}
fn before()->int32{trace+=1;return trace;}
fn fail(take cell:Cell){trace=cell.value;Panic("take-failed");}
pub fn Probe()->int32{
    const initial=new Cell{value:20};const first=forward(initial);
    const second=forward(new Cell{value:21});
    var cell=new Cell{value:8};var nested:int32=0;
    {const cell=new Cell{value:15};nested=forward(cell);}
    const fourth=forward(cell);cell=new Cell{value:31};
    return first+second+nested+fourth+normal(cell);
}
pub fn Ordered()->int32{trace=0;const cell=new Cell{value:8};return sink(before(),cell);}
pub fn Failure(){const cell=new Cell{value:42};fail(cell);}
pub fn Trace()->int32{return trace;}
fn main(){}
"#;
fn archive()->(Lib2Image,Vec<u8>){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (image,bytes,report)=build_lib2_project(checked,"private-last-take").unwrap();
    assert_eq!(report.skipped_functions,0,"{report:?}");assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{report:?}");(image,bytes)
}
#[test]
fn scalar_take_owns_forwarded_root_and_reinit_shadow_failure(){
    let (image,bytes)=archive();assert_eq!(image.encode().unwrap(),bytes);
    let target=image.image.methods.iter().find(|m|m.name=="sink").unwrap();assert!(target.has_private_class_take_abi());
    assert!(matches!(target.abi.params.last(),Some(AbiType::PrivateClassTake(_))));
    let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let name=|r:&HybridRegistry,suffix:&str|r.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
    let probe=name(&r,".Probe");let ordered=name(&r,".Ordered");let failure=name(&r,".Failure");let trace=name(&r,".Trace");let mut live=None;
    for _ in 0..8{
        assert_eq!(r.call_export(&probe,&[]).unwrap(),Value::I32(159));
        assert_eq!(r.call_export(&ordered,&[]).unwrap(),Value::I32(9));assert_eq!(r.call_export(&trace,&[]).unwrap(),Value::I32(1));
        assert!(r.call_export(&failure,&[]).unwrap_err().to_string().contains("take-failed"));assert_eq!(r.call_export(&trace,&[]).unwrap(),Value::I32(42));
        let mut handles=r.handles().live_handles();handles.sort_unstable();assert!(handles.iter().all(|h|matches!(r.resolve_handle(*h),Some(wang_core::Value::Str(_)))));
        if let Some(old)=&live{assert_eq!(&handles,old);}else{live=Some(handles);}
    }
    assert!(r.call_method_handle(image.image.image_id.0,target.handle,&[Value::I32(1),Value::Ref(0)]).is_err());
}
#[test]
fn take_marker_malformed_formals_and_stale_caller_refused(){
    let (image,bytes)=archive();
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==37{assert!(body[off+37..end].starts_with(b"wang.lexical-class-owner/3"));marker=Some((off,end));}off=end;}
    let(start,end)=marker.expect("exact take owner marker");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut bad=image.clone();let sink=bad.image.methods.iter_mut().find(|m|m.name=="sink").unwrap();sink.abi.params[1]=AbiType::PrivateClassTake(TypeHandle(0));assert!(bad.encode().is_err());
    let mut bad=image.clone();let sink=bad.image.methods.iter_mut().find(|m|m.name=="sink").unwrap();sink.flags.0|=wang_core::hybrid::image::MethodFlags::EXPORTED;assert!(bad.encode().is_err());
    let mut bad=image.clone();let sink=bad.image.methods.iter().find(|m|m.name=="sink").unwrap().code.unwrap().method;
    let method=bad.image.methods.iter().find(|m|m.name=="Ordered").unwrap().code.unwrap().method as usize;
    let ops=&mut bad.code.methods[method].code;let pc=ops.iter().position(|i|i.op==Op::CallLocal&&i.imm==sink).unwrap();let call=ops[pc];assert_eq!(call.c,2);
    // The transferred last argument's scratch register is dead, even if a
    // malicious unsigned image attempts to read it as an ordinary field.
    let field=bad.image.types.iter().take_while(|t|t.name!="Cell").map(|t|t.fields.len() as u32).sum();
    let get=wang_core::hybrid::bytecode::Instruction::new(Op::GetField,call.a,call.b+1,0,field);
    ops[pc+1]=get;assert!(bad.encode().is_err());
}
#[test]
fn missing_direct_take_preparation_keeps_caller_and_exact_transfer_clears_aliases(){
    use wang_core::hybrid::{abi::FieldHandle,bytecode::VmHost,vm::{HybridHost,HostHandleTable,LoadedLib}};
    let (image,bytes)=archive();let lib=LoadedLib::decode(&bytes).unwrap();
    let caller=image.image.methods.iter().find(|m|m.name=="Ordered").unwrap().code.unwrap().method as usize;
    let callee=image.image.methods.iter().find(|m|m.name=="sink").unwrap().code.unwrap().method as usize;
    let code=&image.code.methods[caller].code;
    let (new_pc,new)=code.iter().enumerate().find(|(_,i)|i.op==Op::NewOwnedObj).unwrap();
    let call_pc=code.iter().position(|i|i.op==Op::CallLocal&&i.imm==callee as u32).unwrap();
    let field=FieldHandle(image.image.types.iter().take_while(|t|t.id.0!=new.imm).map(|t|t.fields.len() as u32).sum());
    let mut handles=HostHandleTable::new();{
        let mut host=HybridHost::new(&mut handles,None,Some(lib.symbols()));host.enter_owner_frame(false);
        let root=host.new_class_owner(caller,new_pc,TypeHandle(new.imm)).unwrap();
        host.set_field(root,field,Value::I32(8)).unwrap();
        let args=[Value::I32(3),Value::Ref(root)];
        assert!(host.validate_direct_class_mut_call(caller,call_pc+1,callee,&args).is_err());
        host.enter_owner_frame(false);
        let error=host.prepare_lexical_class_args(callee,&args).unwrap_err();assert!(format!("{error:?}").contains("exact pending direct call"));
        let refused=host.finish_using_owner_frame(Err(error));host.leave_owner_frame(&refused);
        assert_eq!(host.get_field(root,field).unwrap(),Value::I32(8));
        // Only the exact checked callsite may install the transfer. All old
        // caller aliases are cleared after callee success and retirement.
        host.validate_direct_class_mut_call(caller,call_pc,callee,&args).unwrap();host.enter_owner_frame(false);
        host.prepare_lexical_class_args(callee,&args).unwrap();assert_eq!(host.get_field(root,field).unwrap(),Value::I32(8));
        let result=host.finish_using_owner_frame(Ok(Value::I32(11)));host.leave_owner_frame(&result);assert_eq!(result.unwrap(),Value::I32(11));
        let mut regs=[Value::Ref(root),Value::I32(9),Value::Ref(root)];host.clear_transferred_class_aliases(callee,&args,&mut regs);
        assert_eq!(regs,[Value::Ref(0),Value::I32(9),Value::Ref(0)]);
        let result=host.finish_using_owner_frame(Ok(Value::I32(0)));host.leave_owner_frame(&result);assert!(result.is_ok());
    }assert!(handles.live_handles().is_empty());
}
#[test]
fn source_take_alias_and_post_consume_read_are_rejected(){
    for source in [
        "class Cell{value:int32;}fn drop(take c:Cell){}fn main(){const c=new Cell{value:1};drop(c);AssertEq(c.value,1);}",
        "class Cell{value:int32;}fn drop(take c:Cell){}fn main(){const c=new Cell{value:1};const alias=c;drop(c);AssertEq(alias.value,1);}",
    ]{assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err());}
}
