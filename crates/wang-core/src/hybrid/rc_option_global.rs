//! Exact private root-local Option<Rc<Class>> global slots. The wire marker
//! repeats mandatory program type identity and actual code sites; it is not
//! an authentication replacement for a signed image.
use super::{abi::{AbiType, MethodHandle, TypeHandle}, bytecode::{CodeUnit, Op}, container::Lib2Error,
    image::{ExportKind, MethodFlags, TypeKind, TypeRef, WangImage}, program::WbcProgram, wire::Writer};
use crate::{checker::{CheckedProject, GlobalDef, Res}, types::{InlineSum, InlineVariant, Type}, value::{LocalRcOption, Value}};
use std::{collections::BTreeMap, sync::Arc};

pub(super) fn invalid() -> Lib2Error {
    Lib2Error::InvalidSchemaIdentities("E_RC_OPTION_GLOBAL: invalid exact root-local global identity".into())
}

pub(super) fn source_nominal<'a>(project: &'a CheckedProject, g: &'a GlobalDef) -> Option<&'a str> {
    if g.is_pub || g.hot || !g.mutable || !g.annotations.is_empty() || g.module != project.entry { return None; }
    let Type::RcOption(payload) = &g.ty else { return None; };
    let Type::Rc(inner) = payload.as_ref() else { return None; };
    let Type::Struct(key) = inner.as_ref() else { return None; };
    let class = project.structs.get(key)?;
    if class.is_value || !class.type_params.is_empty() || class.generic_instance.is_some()
        || !class.annotations.is_empty() || !class.implements.is_empty() || class.fields.is_empty()
        || class.fields.iter().any(|(_,ty,annotations)| !annotations.is_empty() ||
            !matches!(ty, Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Enum(_))) { return None; }
    // The initial scope has the genuine default None plus a checked explicit
    // None initializer. Constructors/foreign or graph-dependent root values
    // need their own initialization custody proof.
    let init=g.init.as_ref()?;
    if project.types.get(init.id as usize)!=Some(&g.ty)
        || !matches!(project.resolutions.get(init.id as usize),Some(Res::InlineSum{variant:InlineVariant::None,layout:InlineSum::RcOptionI64}))
    { return None; }
    Some(key)
}

#[derive(Default)]
pub(super) struct Plan {
    pub slots: BTreeMap<u32,TypeHandle>,
    pub init_sites:BTreeMap<u32,(usize,usize)>,
    pub set_sites:BTreeMap<(usize,usize),u32>,
    pub marker: Option<Vec<u8>>,
}
fn scalar_field(ty:&TypeRef)->bool {
    matches!(ty,TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|
        TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64)
}

/// Public numeric/Void boundary only. A caller cannot discover and invoke
/// private scalar or reference helpers by raw method handle.
pub(super) fn exported_scalar(image:&WangImage,handle:MethodHandle)->bool {
    image.exports.iter().any(|e|e.kind==ExportKind::Method&&e.handle==handle.0)
        && image.method_by_handle(handle).is_some_and(|m|m.code.is_some()
            && m.flags.contains(MethodFlags::STATIC)
            && m.flags.0&!(MethodFlags::STATIC|MethodFlags::EXPORTED|MethodFlags::HOT_UPDATABLE)==0
            && matches!(m.abi.ret,AbiType::Void|AbiType::Scalar(_))
            && m.abi.params.iter().all(|a|matches!(a,AbiType::Scalar(_))))
}
pub(super) fn plan(image:&WangImage, program:Option<&WbcProgram>, code:&CodeUnit)->Result<Plan,Lib2Error>{
    let Some(program)=program else {return Ok(Plan::default());};
    let mut slots=BTreeMap::new();
    for g in &program.globals {
        if g.reg_type != 9 {if g.rc_option_nominal.is_some(){return Err(invalid());}continue;}
        let nominal=g.rc_option_nominal.ok_or_else(invalid)?;
        let def=image.types.iter().find(|d|d.id==nominal).filter(|d|d.kind==TypeKind::Class&&d.generic_params==0&&d.interfaces.is_empty()&&!d.fields.is_empty()&&d.fields.iter().all(|f|scalar_field(&f.ty))).ok_or_else(invalid)?;
        if !g.mutable||g.hot||nominal.0==0||!program.modules.iter().any(|m|m.id==g.module&&m.is_entry)
            ||!program.types.iter().any(|t|t.id==nominal&&t.mirror_ref==nominal.0&&t.name==def.name&&t.generic_params==0&&t.interfaces.is_empty())
            || slots.insert(g.slot,nominal).is_some() {return Err(invalid());}
    }
    if slots.is_empty(){return Ok(Plan::default());}
    // The first root-local cohort excludes external callbacks/native escape,
    // task/resume and dynamic dispatch in the complete image.
    if !program.resumes.is_empty() || !image.imports.is_empty()
        || image.methods.iter().any(|m|m.flags.contains(MethodFlags::NATIVE))
        || image.exports.iter().filter(|e|e.kind==ExportKind::Method)
            .any(|e|!exported_scalar(image,MethodHandle(e.handle)))
    {return Err(invalid());}
    let init=image.method_by_handle(MethodHandle(program.global_init)).ok_or_else(invalid)?;
    let ic=init.code.filter(|c|c.unit==0).ok_or_else(invalid)?;
    if init.name!="__wang_globals_init"||init.flags.0!=MethodFlags::STATIC||init.owner.0!=0||!init.params.is_empty()||init.ret!=TypeRef::I64 {return Err(invalid());}
    let initializer=code.methods.get(ic.method as usize).ok_or_else(invalid)?;
    if !initializer.handlers.is_empty() || program.exceptions.iter().any(|e|e.function==init.handle.0&&!e.handlers.is_empty())
        || initializer.code.last().is_none_or(|i|i.op!=Op::Ret||i.b!=1)
        || initializer.code.iter().take(initializer.code.len().saturating_sub(1)).any(|i|
            matches!(i.op,Op::Jmp|Op::Jz|Op::Jnz|Op::Ret|Op::Halt|Op::Throw|Op::Rethrow|Op::FinallyEnd)) {
        return Err(invalid());
    }
    let mut by_code=BTreeMap::new();
    for m in &image.methods {if let Some(c)=m.code {
        if c.unit!=0||by_code.insert(c.method,m).is_some(){return Err(invalid());}
    }}
    let mut init_sites=BTreeMap::new();
    let mut set_sites=BTreeMap::new();
    let mut sites=Vec::new();
    for (index,body) in code.methods.iter().enumerate(){
        for (pc,ins) in body.code.iter().enumerate(){
            use Op::*;
            if matches!(ins.op,CallNative|CallVirtual|CallIndirect|MakeFn|MakeDelegate|CallDelegate|MakeScopedCallable|CallScopedCallable|TaskLaunch|TaskLaunchWith|TaskLaunchAsync){return Err(invalid());}
            if ins.op==CallLocal&&ins.imm==ic.method{return Err(invalid());}
            if !matches!(ins.op,GetGlobalI32|GetGlobalI64|GetGlobalF64|GetGlobalRef|SetGlobalI32|SetGlobalI64|SetGlobalF64|SetGlobalRef){continue;}
            if !slots.contains_key(&ins.imm){continue;}
            if !matches!(ins.op,GetGlobalRef|SetGlobalRef)||ins.b!=0||ins.c!=0{return Err(invalid());}
            let index=u32::try_from(index).map_err(|_|invalid())?;
            let method=by_code.get(&index).ok_or_else(invalid)?;
            let f=program.functions.get(method.handle.0 as usize).filter(|f|f.id==method.handle.0&&f.name==method.name&&f.code_index==index).ok_or_else(invalid)?;
            let module=program.modules.iter().find(|m|m.id==f.module).ok_or_else(invalid)?;
            if !method.flags.contains(MethodFlags::STATIC)||method.owner.0!=f.module
                || !image.types.iter().any(|t|t.id==method.owner&&t.kind==TypeKind::Interface
                    && t.name==module.name&&t.fields.is_empty()&&t.interfaces.is_empty()&&t.generic_params==0){
                return Err(invalid());
            }
            if ins.op==SetGlobalRef {
                let site=(index as usize,pc);
                if set_sites.insert(site,ins.imm).is_some(){return Err(invalid());}
                if index==ic.method {
                    let prior=pc.checked_sub(1).and_then(|pc|body.code.get(pc)).ok_or_else(invalid)?;
                    if prior.op!=SumMake||prior.imm!=InlineSum::RcOptionI64.code()
                        || prior.a!=ins.a||prior.b!=0||prior.c!=0||init_sites.insert(ins.imm,site).is_some(){
                        return Err(invalid());
                    }
                }
            }
            sites.push((method.handle.0,method.owner.0,f.module,index,u32::try_from(pc).map_err(|_|invalid())?,ins.imm,ins.op as u8,ins.a));
        }
    }
    if init_sites.len()!=slots.len(){return Err(invalid());}
    let mut w=Writer::new();w.bytes(b"wang.rc-option-global/1");
    w.u32(init.handle.0);w.u32(ic.method);
    w.u32(u32::try_from(slots.len()).map_err(|_|invalid())?);
    for (&slot,&nominal) in &slots {
        let g=program.globals.get(slot as usize).filter(|g|g.slot==slot).ok_or_else(invalid)?;
        let def=image.types.iter().find(|d|d.id==nominal).ok_or_else(invalid)?;
        w.u32(slot);w.u32(g.module);w.str(&g.name);w.u32(nominal.0);w.buf.extend_from_slice(&def.layout_hash);
    }
    w.u32(u32::try_from(sites.len()).map_err(|_|invalid())?);
    for (method,owner,module,index,pc,slot,op,reg) in sites{w.u32(method);w.u32(owner);w.u32(module);w.u32(index);w.u32(pc);w.u32(slot);w.u8(op);w.u8(reg);}
    Ok(Plan{slots,init_sites,set_sites,marker:Some(w.buf)})
}

#[derive(Debug)]
pub(super) struct RootStorage {
    namespace:Arc<()>,
    slots:BTreeMap<u32,(TypeHandle,LocalRcOption,bool)>,
    sealed:bool,
}
impl RootStorage {
    pub fn new(namespace:Arc<()>,slots:&BTreeMap<u32,TypeHandle>)->Self{
        Self{namespace,slots:slots.iter().map(|(&slot,&nominal)|(slot,(nominal,LocalRcOption::None,false))).collect(),sealed:false}
    }
    pub fn matches(&self,namespace:&Arc<()>,slots:&BTreeMap<u32,TypeHandle>)->bool{
        Arc::ptr_eq(&self.namespace,namespace)&&self.slots.len()==slots.len()
            &&slots.iter().all(|(&slot,&nominal)|self.slots.get(&slot).is_some_and(|entry|entry.0==nominal))
    }
    pub fn owns_slot(&self,namespace:&Arc<()>,slot:u32,nominal:TypeHandle)->bool{
        Arc::ptr_eq(&self.namespace,namespace)&&self.slots.get(&slot).is_some_and(|entry|entry.0==nominal)
    }
    pub fn completed(&self)->bool{self.slots.values().all(|entry|entry.2)}
    pub fn seal(&mut self)->bool{if !self.completed(){return false;}self.sealed=true;true}
    pub fn get(&self,slot:u32)->Option<LocalRcOption>{let value=&self.slots.get(&slot)?.1;self.exact_value(slot,value).then(||value.clone())}
    pub fn exact_value(&self,slot:u32,value:&LocalRcOption)->bool{
        let Some((nominal,_,_))=self.slots.get(&slot) else {return false;};
        match value {
            LocalRcOption::None=>true,
            LocalRcOption::Shared(_)=>false,
            LocalRcOption::Local(held)=>{
                let Ok(inner)=held.try_borrow() else {return false;};
                let Value::Obj(object)=&*inner else {return false;};
                object.wbc_nominal.as_ref().is_some_and(|(ns,id)|Arc::ptr_eq(ns,&self.namespace)&&*id==nominal.0)
                    && object.class_lease.try_borrow().is_ok_and(|stamp|stamp.is_none())
                    && object.shared_class_init.try_borrow().is_ok_and(|stamp|stamp.is_none())
                    && object.lease.is_none()
            }
        }
    }
    // Validate/clone complete RHS before replacing the previous root owner.
    // No HostSlot or raw BcValue is ever retained by this storage.
    pub fn set(&mut self,slot:u32,value:&LocalRcOption,init:bool)->bool{
        if !self.exact_value(slot,value){return false;}
        let next=value.clone();
        let Some(entry)=self.slots.get_mut(&slot) else{return false;};
        if init&&(self.sealed||entry.2||!matches!(value,LocalRcOption::None)){return false;}
        entry.1=next;if init{entry.2=true;}true
    }
}
