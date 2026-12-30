//! Checked virtual dispatch: exact interface edge, method ownership and
//! encoded signature. New strict images additionally require tagged receivers.
use super::{
    abi::{AbiScalar,AbiType,MethodHandle,TypeHandle},
    bytecode::{CodeUnit,MethodSig,Op,RegType},
    container::Lib2Error,
    image::{MethodDef,MethodFlags,TypeKind,TypeRef,WangImage},
    program::WbcProgram,wire::Writer,
};
use std::collections::{HashMap,HashSet};

const MARKER:&str="wang.verified-virtual/1";
const ROW_LIMIT:usize=1<<20;

#[derive(Debug,Clone,Default)]
pub(crate) struct VirtualPlan{
    pub strict:bool,
    pub methods:HashSet<MethodHandle>,
    pub targets:HashMap<(TypeHandle,MethodHandle),MethodHandle>,
    pub refs:HashMap<MethodHandle,ReferenceBoundary>,
}
#[derive(Debug,Clone,Default)]
pub(crate) struct ReferenceBoundary{
    pub params:Vec<(usize,TypeHandle)>,
    pub ret:Option<TypeHandle>,
}
fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_VIRTUAL_SIGNATURE: {message}"))}
fn scalar(ty:&TypeRef,abi:AbiType)->bool{
    matches!((ty,abi),
        (TypeRef::Void,AbiType::Void)|(TypeRef::Bool,AbiType::Scalar(AbiScalar::Bool))|
        (TypeRef::I8,AbiType::Scalar(AbiScalar::I8))|(TypeRef::I16,AbiType::Scalar(AbiScalar::I16))|
        (TypeRef::I32,AbiType::Scalar(AbiScalar::I32))|(TypeRef::I64,AbiType::Scalar(AbiScalar::I64))|
        (TypeRef::U8,AbiType::Scalar(AbiScalar::U8))|(TypeRef::U16,AbiType::Scalar(AbiScalar::U16))|
        (TypeRef::U32,AbiType::Scalar(AbiScalar::U32))|(TypeRef::U64,AbiType::Scalar(AbiScalar::U64))|
        (TypeRef::F32,AbiType::Scalar(AbiScalar::F32))|(TypeRef::F64,AbiType::Scalar(AbiScalar::F64)))
}
fn encoded(ty:&TypeRef,abi:AbiType)->bool{
    scalar(ty,abi)||matches!((ty,abi),(TypeRef::Ref(_),AbiType::Ref))
}
fn reg(ty:AbiType)->RegType{
    match ty{
        AbiType::Void=>RegType::Void,
        AbiType::Scalar(AbiScalar::Bool)=>RegType::I64,
        AbiType::Scalar(s) if s.is_float()=>RegType::F64,
        AbiType::Scalar(AbiScalar::I8|AbiScalar::I16|AbiScalar::I32|AbiScalar::U8|AbiScalar::U16|AbiScalar::U32)=>RegType::I32,
        AbiType::Scalar(_)=>RegType::I64,
        _=>RegType::Ref,
    }
}
fn signature(m:&MethodDef)->MethodSig{
    MethodSig::new(m.abi.params.iter().map(|ty|reg(*ty)).collect(),reg(m.abi.ret))
}
fn same_contract(required:&MethodDef,actual:&MethodDef)->bool{
    required.params.get(1..)==actual.params.get(1..)&&required.abi.params.get(1..)==actual.abi.params.get(1..)
        &&required.ret==actual.ret&&required.abi.ret==actual.abi.ret
}

/// For new marked images, verify every virtual descriptor and opcode. Legacy
/// program images still verify represented class/interface edges and exact
/// encoded signatures, but cannot claim the new receiver provenance gate.
pub(crate) fn plan(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<VirtualPlan,Lib2Error>{
    let strict=image.methods.iter().any(|m|m.flags.contains(MethodFlags::VERIFIED_VIRTUAL));
    let mut plan=VirtualPlan{strict,..Default::default()};
    if !strict&&!image.methods.iter().any(|m|m.flags.contains(MethodFlags::VIRTUAL))&&image.types.iter().all(|t|t.interfaces.is_empty()){
        if code.methods.iter().any(|m|m.code.iter().any(|ins|ins.op==Op::CallVirtual)){
            return Err(bad("virtual opcode without a virtual declaration"));
        }
        return Ok(plan);
    }
    let types:HashMap<_,_>=image.types.iter().map(|t|(t.id,t)).collect();
    let methods:HashMap<_,_>=image.methods.iter().map(|m|(m.handle,m)).collect();
    let module_ids:HashSet<_>=program.into_iter().flat_map(|p|p.modules.iter().map(|m|TypeHandle(m.id))).collect();
    if strict&&program.is_none(){return Err(bad("verified virtual dispatch requires exact program metadata"));}
    let mirrors:HashMap<_,_>=program.into_iter().flat_map(|p|p.types.iter().map(|t|(t.id,t))).collect();
    let functions:HashMap<_,_>=program.into_iter().flat_map(|p|p.functions.iter().map(|f|(f.id,f))).collect();
    let mut class_methods:HashMap<(TypeHandle,&str),&MethodDef>=HashMap::new();
    let mut interface_methods:HashMap<TypeHandle,Vec<&MethodDef>>=HashMap::new();
    let mut interface_names=HashSet::new();
    let mut code_counts=HashMap::new();
    for method in &image.methods{if let Some(c)=method.code{*code_counts.entry((c.unit,c.method)).or_insert(0usize)+=1;}}
    for method in &image.methods{
        let virtual_=method.flags.contains(MethodFlags::VIRTUAL);
        let marked=method.flags.contains(MethodFlags::VERIFIED_VIRTUAL);
        if marked&&!virtual_||(strict&&virtual_&&!marked){return Err(bad("partial or nonvirtual verification marker"));}
        if !virtual_{continue;}
        let owner=types.get(&method.owner).ok_or_else(||bad("missing virtual owner"))?;
        if module_ids.contains(&owner.id)||!matches!(owner.kind,TypeKind::Class|TypeKind::Interface)||
            method.flags.contains(MethodFlags::STATIC)||method.params.first()!=Some(&TypeRef::Ref(owner.id))||
            method.abi.params.first()!=Some(&AbiType::Ref)||method.params.len()!=method.abi.params.len()||
            !encoded(&method.ret,method.abi.ret)||
            !method.params.iter().zip(&method.abi.params).all(|(ty,abi)|*ty!=TypeRef::Void&&encoded(ty,*abi))||
            matches!(&method.ret,TypeRef::Ref(handle) if handle.0!=0&&!types.contains_key(handle))||
            method.params.iter().any(|ty|matches!(ty,TypeRef::Ref(handle) if handle.0!=0&&!types.contains_key(handle))
                &&!(owner.kind==TypeKind::Class&&owner.interfaces.is_empty()&&super::channel_field::is_string_param(ty)))||
            (strict&&method.flags.0&!(MethodFlags::VIRTUAL|MethodFlags::VERIFIED_VIRTUAL)!=0){
            return Err(bad("virtual method owner/receiver or encoded signature mismatch"));
        }
        if strict{
            let actual=mirrors.get(&owner.id).ok_or_else(||bad("missing verified virtual owner mirror"))?;
            let function=functions.get(&method.handle.0).ok_or_else(||bad("missing method program mirror"))?;
            if actual.name!=owner.name||actual.mirror_ref!=owner.id.0||actual.interfaces!=owner.interfaces||
                function.name!=method.name||function.code_index!=method.code.map_or(u32::MAX,|c|c.method){
                return Err(bad("virtual owner or method program mirror mismatch"));
            }
        }
        plan.methods.insert(method.handle);
        if strict{
            // Ref(0) is explicitly erased; small packed record carriers have
            // a separate layout contract and are not claimed here.
            let nominal=|ty:&TypeRef|if let TypeRef::Ref(handle)=ty{
                (handle.0!=0&&types.get(handle).is_some_and(|def|matches!(def.kind,TypeKind::Class|TypeKind::Interface))).then_some(*handle)
            }else{None};
            let params=method.params.iter().enumerate().skip(1).filter_map(|(i,ty)|nominal(ty).map(|handle|(i,handle))).collect::<Vec<_>>();
            let ret=nominal(&method.ret);
            if !params.is_empty()||ret.is_some(){plan.refs.insert(method.handle,ReferenceBoundary{params,ret});}
        }
        if owner.kind==TypeKind::Interface{
            if method.name.contains('.')||method.code.is_some()||!interface_names.insert((owner.id,method.name.as_str())){
                return Err(bad("interface declaration must be unique and have no implementation code"));
            }
            interface_methods.entry(owner.id).or_default().push(method);
        }else{
            let (_,simple)=method.name.rsplit_once('.').ok_or_else(||bad("concrete virtual method requires an owner-qualified name"))?;
            if simple.is_empty()||class_methods.insert((owner.id,simple),method).is_some(){
                return Err(bad("duplicate concrete virtual method name"));
            }
            if let Some(c)=method.code{
                if c.unit!=0||code_counts.get(&(c.unit,c.method))!=Some(&1)||code.methods.get(c.method as usize).is_none_or(|body|body.sig!=signature(method)){
                    return Err(bad("virtual concrete code signature or code ownership mismatch"));
                }
            }
        }
    }
    for class in &image.types{
        let mut unique=HashSet::new();
        for &edge in &class.interfaces{
            if class.kind!=TypeKind::Class||module_ids.contains(&edge)||
                types.get(&edge).is_none_or(|t|t.kind!=TypeKind::Interface)||!unique.insert(edge){
                return Err(bad("class implementation edge is duplicate or not a real interface"));
            }
            for required in interface_methods.get(&edge).into_iter().flatten(){
                let actual=class_methods.get(&(class.id,required.name.as_str())).ok_or_else(||bad("missing concrete virtual interface implementation"))?;
                if !same_contract(required,actual){return Err(bad("interface and concrete encoded argument/result signatures differ"));}
                if plan.targets.len()>=ROW_LIMIT||plan.targets.insert((class.id,required.handle),actual.handle).is_some(){
                    return Err(bad("virtual implementation row limit or duplicate edge"));
                }
            }
        }
    }
    // A VM instruction must name the declaration or concrete method handle
    // admitted above. Do not allow a synthetic module's static free method
    // to be reinterpreted as a virtual declaration.
    for method in &code.methods{
        for ins in &method.code{
            if ins.op==Op::CallVirtual{
                let target=MethodHandle(ins.imm);
                if !plan.methods.contains(&target)||methods.get(&target).is_none(){
                    return Err(bad("virtual opcode does not name a verified virtual declaration"));
                }
            }
        }
    }
    Ok(plan)
}

/// Required section payload is derived from verified metadata. No separate
/// caller-controlled method map is trusted. Older readers reject the section.
pub(crate) fn section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    // Ordinary public-only images need no extra maps during encode/decode.
    // LoadedLib separately validates real CallVirtual instructions for every
    // installed image, including a forged instruction in an ordinary image.
    if !image.methods.iter().any(|m|m.flags.contains(MethodFlags::VERIFIED_VIRTUAL)){
        if image.methods.iter().any(|m|m.flags.contains(MethodFlags::VIRTUAL))||image.types.iter().any(|t|!t.interfaces.is_empty()){
            plan(image,program,code)?;
        }
        return Ok(None);
    }
    let plan=plan(image,program,code)?;
    let types:HashMap<_,_>=image.types.iter().map(|t|(t.id,t)).collect();
    let defs:HashMap<_,_>=image.methods.iter().map(|m|(m.handle,m)).collect();
    let mut methods=plan.methods.into_iter().collect::<Vec<_>>();
    methods.sort_by_key(|m|m.0);
    let mut targets=plan.targets.into_iter().collect::<Vec<_>>();
    targets.sort_by_key(|((class,method),_)|(class.0,method.0));
    let mut w=Writer::new();w.str(MARKER);w.u32(methods.len() as u32);
    for handle in methods{
        let method=defs[&handle];w.u32(handle.0);w.u32(method.owner.0);
        w.bytes(&types[&method.owner].layout_hash);w.str(&method.name);
        w.u32(method.code.map_or(u32::MAX,|c|c.method));
        w.u32(method.params.len() as u32);for param in &method.params{param.encode(&mut w);}
        method.ret.encode(&mut w);
    }
    w.u32(targets.len() as u32);
    for ((class,required),actual) in targets{w.u32(class.0);w.u32(required.0);w.u32(actual.0);}
    Ok(Some(w.buf))
}
