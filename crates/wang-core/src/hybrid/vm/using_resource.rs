//! Opaque lexical reader ownership. Private reserved handles are neither
//! general HostSlots nor transferable process-resource pins.
use super::*;
use std::cell::Cell;
use std::sync::atomic::AtomicU64;
pub(super) const USING_TAG:u32=0xffff_fffc;
static NEXT_USING:AtomicU64=AtomicU64::new(1);

pub(super) fn is_lease(value:BcValue)->bool{
    matches!(value,BcValue::Ref(h) if (h>>32)as u32==USING_TAG)
}
pub(super) fn is_builtin(id:u32)->bool{
    use super::super::bytecode::*;
    matches!(id,BUILTIN_USING_ACQUIRE_READER|BUILTIN_USING_IS_OK|BUILTIN_USING_ERROR|BUILTIN_USING_RELEASE|BUILTIN_USING_READER_SIZE|BUILTIN_USING_READER_RANGE)
}
fn invalid()->VmError{VmError::Native("E_RESOURCE_OWNER: invalid, expired, foreign, or out-of-order using lease".into())}

#[derive(Debug,Clone)]
pub(super) struct Lease{
    owner_depth:usize,
    namespace:Arc<()>,
    kind:crate::ir::resource_using::ResourceKind,
    state:LeaseState,
}
#[derive(Debug,Clone)]
enum LeaseState{
    Open(Rc<OwnedToken>),
    Failed(HostValue),
}
#[derive(Debug)]
struct OwnedToken { raw:Cell<Option<i64>>,kind:crate::ir::resource_using::ResourceKind }
impl OwnedToken{
    fn get(&self)->Option<i64>{self.raw.get()}
    fn take(&self)->Option<i64>{self.raw.take()}
}
// Backup only for an unexpectedly abandoned in-process table; the normal
// explicit scope/frame path reports every finalizer failure.
impl Drop for OwnedToken{
    fn drop(&mut self){if let Some(raw)=self.raw.take(){if let Err(error)=crate::builtins::release_using_resource(self.kind,raw){eprintln!("E_RESOURCE_CLEANUP: abandoned checked owner: {error}");}}}
}

impl HybridHost<'_>{
    pub(super) fn reject_using_escape(&self,value:BcValue)->Result<(),VmError>{
        if super::packed_wbc::is_private(value){return Err(VmError::Native("E_PACKED_ESCAPE: private packed carrier cannot cross an erased or external boundary".into()));}
        if is_lease(value){Err(VmError::Native("E_RESOURCE_ESCAPE: using lease cannot cross an erased or external boundary".into()))}else{Ok(())}
    }
    fn resolve_using(&self,value:BcValue)->Result<(u64,Lease),VmError>{
        let BcValue::Ref(id)=value else{return Err(invalid());};
        if !is_lease(value){return Err(invalid());}
        let lease=self.handles.using_leases.get(&id).cloned().ok_or_else(invalid)?;
        if self.symbols.is_none_or(|symbols|!Arc::ptr_eq(&symbols.nominal_namespace,&lease.namespace))||lease.owner_depth!=self.handles.owner_depth||!self.handles.owner_frames.last().is_some_and(|f|f.depth==lease.owner_depth&&f.using_leases.contains(&id)){
            return Err(invalid());
        }
        Ok((id,lease))
    }
    fn close_using_top(&mut self,id:u64)->Result<(),VmError>{
        let (_,lease)=self.resolve_using(BcValue::Ref(id))?;
        if self.handles.owner_frames.last().and_then(|f|f.using_leases.last()).copied()!=Some(id){return Err(invalid());}
        self.handles.active_owners().using_leases.pop();
        self.handles.using_leases.remove(&id);
        match lease.state{
            LeaseState::Failed(_)=>Ok(()),
            LeaseState::Open(raw)=>{
                let raw=raw.take().ok_or_else(invalid)?;
                if let Err(error)=crate::builtins::release_using_resource(lease.kind,raw){
                    self.handles.active_owners().using_failures.push(error);
                    return Err(VmError::Native("E_RESOURCE_CLEANUP: checked lexical finalizer failed".into()));
                }
                Ok(())
            }
        }
    }
    pub(super) fn using_builtin(&mut self,id:u32,args:&[BcValue])->Result<BcValue,VmError>{
        use super::super::bytecode::*;
        use crate::ir::resource_using::ResourceKind;
        if id==BUILTIN_USING_ACQUIRE_READER{
            let [path]=args else{return Err(invalid());};
            let symbols=self.symbols.filter(|symbols|symbols.using_resource_enabled).ok_or_else(invalid)?;
            let namespace=symbols.nominal_namespace.clone();
            if self.handles.owner_depth==0||is_lease(*path){return Err(invalid());}
            // Allocate only a nonreusable opaque identity before acquisition.
            let next=resource::next_id(&NEXT_USING).ok_or_else(invalid)?;
            let lease_id=(u64::from(USING_TAG)<<32)|next;
            let raw=self.call_builtin(BUILTIN_FS_OPEN_BYTE_READER,args)?;
            let BcValue::Ref(raw_handle)=raw else{return Err(invalid());};
            let raw_value=self.handles.resolve(raw_handle).cloned().ok_or_else(invalid)?;
            let expected=InlineSum::Result(SumPayload::Signed(SumWidth::W64),SumPayload::OwnedStr);
            if raw_value.inline_layout()!=Some(expected){return Err(invalid());}
            let state=match (raw_value.inline_variant(),raw_value.inline_payload()){
                (Some(InlineVariant::Ok),Some(HostValue::Int(raw)))=>LeaseState::Open(Rc::new(OwnedToken{raw:Cell::new(Some(raw)),kind:ResourceKind::HeldByteReader})),
                (Some(InlineVariant::Err),Some(error@HostValue::Str(_)))=>LeaseState::Failed(error),
                _=>return Err(invalid()),
            };
            self.handles.remove(raw_handle);
            self.handles.using_leases.insert(lease_id,Lease{owner_depth:self.handles.owner_depth,namespace,kind:ResourceKind::HeldByteReader,state});
            self.handles.active_owners().using_leases.push(lease_id);
            return Ok(BcValue::Ref(lease_id));
        }
        let (handle,lease)=self.resolve_using(*args.first().ok_or_else(invalid)?)?;
        if lease.kind!=ResourceKind::HeldByteReader{return Err(invalid());}
        match id{
            BUILTIN_USING_IS_OK if args.len()==1=>{
                Ok(BcValue::I64(match &lease.state{LeaseState::Open(raw) if raw.get().is_some()=>1,LeaseState::Failed(_)=>0,_=>return Err(invalid())}))
            }
            BUILTIN_USING_ERROR if args.len()==1=>{
                let LeaseState::Failed(error)=lease.state else{return Err(invalid());};
                self.close_using_top(handle)?;
                Ok(host_to_bc(&error,self.handles))
            }
            BUILTIN_USING_RELEASE if args.len()==1=>{
                if !matches!(&lease.state,LeaseState::Open(raw) if raw.get().is_some()){return Err(invalid());}
                self.close_using_top(handle)?;Ok(BcValue::Ref(0))
            }
            BUILTIN_USING_READER_SIZE if args.len()==1=>{
                let LeaseState::Open(raw)=lease.state else{return Err(invalid());};
                self.call_builtin(BUILTIN_FS_BYTE_READER_SIZE,&[BcValue::I64(raw.get().ok_or_else(invalid)?)])
            }
            BUILTIN_USING_READER_RANGE if args.len()==3=>{
                let LeaseState::Open(raw)=lease.state else{return Err(invalid());};
                let [_,BcValue::I64(offset),BcValue::I64(max)]=args else{return Err(invalid());};
                self.call_builtin(BUILTIN_FS_READ_BYTE_READER_RANGE,&[BcValue::I64(raw.get().ok_or_else(invalid)?),BcValue::I64(*offset),BcValue::I64(*max)])
            }
            _=>Err(invalid()),
        }
    }
    pub(super) fn finish_using_owners(&mut self,result:Result<BcValue,VmError>)->Result<BcValue,VmError>{
        let result=match result{Ok(value) if is_lease(value)=>Err(VmError::Native("E_RESOURCE_ESCAPE: using lease cannot return".into())),other=>other};
        if self.handles.owner_frames.last().is_none_or(|f|f.depth!=self.handles.owner_depth){return result;}
        while let Some(id)=self.handles.owner_frames.last().and_then(|f|f.using_leases.last()).copied(){
            let prior=self.handles.owner_frames.last().map(|f|f.using_leases.len()).unwrap_or(0);
            let _=self.close_using_top(id);
            if self.handles.owner_frames.last().is_some_and(|f|f.using_leases.len()==prior){
                // Malformed internal owner metadata must not loop forever.
                self.handles.active_owners().using_leases.pop();
                let current=self.handles.using_leases.get(&id).is_some_and(|lease|lease.owner_depth==self.handles.owner_depth&&self.symbols.is_some_and(|symbols|Arc::ptr_eq(&symbols.nominal_namespace,&lease.namespace)));
                if let Some(lease)=current.then(||self.handles.using_leases.remove(&id)).flatten(){
                    if let LeaseState::Open(raw)=lease.state{
                        if let Some(raw)=raw.take(){if let Err(error)=crate::builtins::release_using_resource(lease.kind,raw){self.handles.active_owners().using_failures.push(error);}}
                    }
                }
                self.handles.active_owners().using_failures.push("invalid lexical owner metadata".to_owned());
            }
        }
        let errors=std::mem::take(&mut self.handles.active_owners().using_failures);
        if errors.is_empty(){return result;}
        let primary=match &result{
            Err(error)=>format!("; primary: {error:?}"),
            Ok(BcValue::Ref(h))=>self.handles.resolve(*h).filter(|v|v.inline_variant()==Some(InlineVariant::Err)).map(|v|format!("; primary: {}",v.display())).unwrap_or_default(),
            _=>String::new(),
        };
        Err(VmError::Native(format!("E_RESOURCE_CLEANUP: {} finalizer(s) failed: {}{}",errors.len(),errors[0],primary)))
    }
}
