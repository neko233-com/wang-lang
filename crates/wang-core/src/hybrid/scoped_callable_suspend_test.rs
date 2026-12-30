//! Deliberately hostile WBC host return: create a real pinned scoped closure,
//! then inject suspension through actual bytecode CallNative dispatch.
//! Verify the dispatch guard (not merely the helper) unwinds the creator.
use super::{
    abi::{FieldHandle,MethodHandle,TypeHandle},
    bytecode::{self,CodeUnit,Instruction,MethodCode,MethodSig,Op,RegType,Value,VerifyContext,VmError,VmHost,WbcSuspend},
    build::build_lib2_project,
    container::Lib2Image,
    image::MethodFlags,
    vm::{HostHandleTable,HybridHost,LoadedLib},
};
use crate::{driver::build_sources,ir::{delegate::DelegateScalar,scoped_callable::ScopedCallableSig}};
use std::collections::HashMap;

struct Host<'a>{inner:HybridHost<'a>,created:Option<u64>}
impl VmHost for Host<'_>{
    fn call_native(&mut self,_:MethodHandle,_:&[Value])->Result<Value,VmError>{
        Err(VmError::Suspend(Box::new(WbcSuspend{channel_wait:None,pc:1,target:7,regs:vec![],pins:vec![]})))
    }
    fn new_object(&mut self,ty:TypeHandle)->Result<u64,VmError>{self.inner.new_object(ty)}
    fn get_field(&mut self,o:u64,f:FieldHandle)->Result<Value,VmError>{self.inner.get_field(o,f)}
    fn set_field(&mut self,o:u64,f:FieldHandle,v:Value)->Result<(),VmError>{self.inner.set_field(o,f,v)}
    fn make_scoped_callable(&mut self,m:MethodHandle,args:&[Value])->Result<u64,VmError>{
        let handle=self.inner.make_scoped_callable(m,args)?;self.created=Some(handle);Ok(handle)
    }
    fn enter_owner_frame(&mut self,resumed:bool){self.inner.enter_owner_frame(resumed);}
    fn leave_owner_frame(&mut self,result:&Result<Value,VmError>){self.inner.leave_owner_frame(result);}
    fn reject_scoped_callable_suspend(&mut self)->Result<(),VmError>{self.inner.reject_scoped_callable_suspend()}
    fn reject_scoped_callable_escape(&mut self,value:Value)->Result<(),VmError>{self.inner.reject_scoped_callable_escape(value)}
}

#[test]
fn scoped_callable_dispatch_refuses_forged_suspend_and_unwinds_actual_creator(){
    let source="pub fn Probe(seed:int64)->int64{const c:closure() -> int64=()=>seed;return c();}fn main(){}";
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(project,"closure-suspend-dispatch").unwrap();
    let lib=LoadedLib::from_image(Lib2Image::decode(&bytes).unwrap()).unwrap();
    let thunk=lib.image().methods.iter().find(|m|m.flags.contains(MethodFlags::SCOPED_CALLABLE_THUNK)).unwrap().handle;
    let hostile=MethodHandle(u32::MAX-1);
    let natives=HashMap::from([(thunk,MethodSig::new(vec![RegType::I64],RegType::I64)),(hostile,MethodSig::new(vec![],RegType::Void))]);
    let fields=HashMap::new();let ctx=VerifyContext{natives:&natives,fields:&fields};
    let unit=CodeUnit{methods:vec![MethodCode{sig:MethodSig::new(vec![RegType::I64],RegType::Void),num_regs:3,pool:vec![],handlers:vec![],code:vec![
        Instruction::new(Op::MakeScopedCallable,1,0,1,thunk.0),
        Instruction::new(Op::CallNative,2,0,0,hostile.0),
        Instruction::new(Op::Ret,0,0,0,0),
    ]}]};
    let mut table=HostHandleTable::new();
    let mut host=Host{inner:HybridHost::new(&mut table,None,Some(lib.symbols())).with_lib(&lib),created:None};
    let error=bytecode::run(&unit,0,&[Value::I64(9)],&mut host,&ctx).unwrap_err();
    assert!(matches!(error,VmError::Native(ref s) if s.contains("SCOPED_CALLABLE_ESCAPE")),"{error:?}");
    let handle=host.created.expect("actual private closure allocated before hostile suspension");
    let sig=ScopedCallableSig::from_return(&DelegateScalar::I64.ty()).unwrap();
    assert!(host.inner.resolve_scoped_callable(handle,sig).is_err(),"creator slot must now be stale");
    assert!(host.inner.reject_scoped_callable_suspend().is_ok(),"no closure remains active after unwind");
    drop(host);
    assert_eq!(table.live(),0);
}
