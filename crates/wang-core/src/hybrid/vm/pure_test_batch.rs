//! Closed pure test cohort. Only exact verified nullary direct methods.
use super::*;
use crate::hybrid::bytecode::*;
use crate::hybrid::image::{MethodFlags, TypeRef, TypeKind, TypeDef};
use std::collections::{BTreeSet, HashMap, VecDeque};

pub const PURE_TEST_BATCH_LIMIT: usize = 64;
fn admitted_builtin(id:u32)->bool {
    matches!(id,
        BUILTIN_STRING_LEN..=BUILTIN_BYTES_GET |
        BUILTIN_LIST_NEW..=BUILTIN_QUEUE_NEW | BUILTIN_ARRAY_NEW |
        BUILTIN_SEQ_PUSH_I32..=BUILTIN_SEQ_PUSH_BOOL |
        BUILTIN_SEQ_POP_I32..=BUILTIN_SEQ_POP_BOOL |
        BUILTIN_SEQ_GET_I32..=BUILTIN_SEQ_GET_BOOL |
        BUILTIN_SEQ_SET_I32..=BUILTIN_SEQ_SET_BOOL |
        BUILTIN_SEQ_CONTAINS_I32..=BUILTIN_SEQ_CONTAINS_BOOL |
        BUILTIN_COLLECTION_CLEAR | BUILTIN_SEQ_JOIN_REF |
        BUILTIN_BYTES_FROM_STRING | BUILTIN_BYTES_SET | BUILTIN_BYTES_SLICE | BUILTIN_BYTES_CLEAR |
        BUILTIN_SEQ_IS_EMPTY | BUILTIN_I32_TO_STRING..=BUILTIN_REF_TO_STRING |
        BUILTIN_JSON_PARSE | BUILTIN_JSON_STRINGIFY | BUILTIN_JSON_PRETTY |
        BUILTIN_JSON_GET | BUILTIN_JSON_HAS | BUILTIN_JSON_AS_STRING |
        BUILTIN_JSON_AS_I64 | BUILTIN_JSON_AS_F64 | BUILTIN_JSON_AS_BOOL |
        BUILTIN_JSON_TYPE | BUILTIN_JSON_LEN | BUILTIN_JSON_KEYS |
        BUILTIN_JSON_ORDER_PARSE | BUILTIN_JSON_ORDER_GET | BUILTIN_JSON_ORDER_HAS |
        BUILTIN_JSON_ORDER_KEYS | BUILTIN_JSON_ORDER_REMOVE | BUILTIN_JSON_ORDER_STRINGIFY |
        BUILTIN_JSON_ORDER_AS_I64 | BUILTIN_JSON_ORDER_AS_F64 | BUILTIN_JSON_ORDER_AS_BOOL |
        BUILTIN_JSON_ORDER_AS_STRING | BUILTIN_REF_EQUALS |
        BUILTIN_STRING_EQUALS | BUILTIN_MATH_ABS..=BUILTIN_MATH_PI |
        BUILTIN_ASSERT_BOOL..=BUILTIN_ASSERT_NE_REF | BUILTIN_PANIC |
        BUILTIN_CRYPTO_SHA256..=BUILTIN_CRYPTO_SHA256_HEX |
        BUILTIN_CRYPTO_BASE64_ENCODE..=BUILTIN_CRYPTO_HEX_DECODE |
        BUILTIN_CRYPTO_HEX_ENCODE | BUILTIN_CRYPTO_HEX_DECODE_BYTES |
        BUILTIN_BYTES_IS_VALID_UTF8 | BUILTIN_BYTES_SNAPSHOT_UTF8_WINDOW |
        // These are bounded slices of a fresh case-local byte owner. The
        // ordinary host still checks generation, bounds and owner identity.
        BUILTIN_MEMVIEW_NEW..=BUILTIN_BYTES_VIEW)
}
#[derive(Default)]
struct ConcreteFacts {
    classes:BTreeSet<u32>,
    fields:BTreeSet<u32>,
    methods:HashMap<MethodHandle,u32>,
}
fn scalar_field_type(ty:&TypeRef)->bool {
    matches!(ty,TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|
        TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64)
}
fn scalar_class(def:&TypeDef)->bool{
    def.kind==TypeKind::Class && def.interfaces.is_empty() && def.generic_params==0
        && def.layout.ref_offsets.is_empty() && def.layout.size_bytes<=128 && def.fields.len()<=16
        && def.fields.iter().all(|field|scalar_field_type(&field.ty))
}
fn concrete_facts(lib:&Lib2Image)->Option<ConcreteFacts>{
    let module_ids:BTreeSet<_>=lib.program.as_ref()?.modules.iter().map(|m|m.id).collect();
    let mut facts=ConcreteFacts::default();
    // Same ordered implicit FieldHandle numbering as LoadedSymbols.
    let mut field=0u32;
    for ty in &lib.image.types{
        let admitted=!module_ids.contains(&ty.id.0)&&scalar_class(ty);
        if admitted{facts.classes.insert(ty.id.0);}
        for _ in &ty.fields{
            if admitted{facts.fields.insert(field);}
            field=field.checked_add(1)?;
        }
    }
    if facts.classes.is_empty(){return Some(facts);}
    let plan=super::super::virtual_abi::plan(&lib.image,lib.program.as_ref(),&lib.code).ok()?;
    if !plan.strict{return Some(facts);}
    // The verified runtime's concrete-owner branch returns the same method
    // handle iff the live receiver's pinned nominal type equals the owner.
    // Interface mappings are deliberately not admitted, even single-target.
    let interface_handles:BTreeSet<_>=plan.targets.keys().map(|(_,h)|h.0).collect();
    for m in &lib.image.methods{
        if facts.classes.contains(&m.owner.0)
            && m.flags.0==(MethodFlags::VIRTUAL|MethodFlags::VERIFIED_VIRTUAL)
            && plan.methods.contains(&m.handle)
            && !interface_handles.contains(&m.handle.0)
            && m.params.first()==Some(&TypeRef::Ref(m.owner)){
            if let Some(c)=m.code{
                if c.unit==0 && (c.method as usize)<lib.code.methods.len(){
                    facts.methods.insert(m.handle,c.method);
                }
            }
        }
    }
    Some(facts)
}

fn admitted_code(code:&MethodCode,facts:&ConcreteFacts)->bool {
    if !code.handlers.is_empty() || code.code.len()>8192 || code.pool.len()>256 { return false; }
    let bytes=code.pool.iter().try_fold(0usize,|n,p|n.checked_add(match p {
        PoolConst::Str(s)=>s.len(),PoolConst::Bytes(b)=>b.len(),_=>8,
    }));
    if bytes.is_none_or(|n|n>64*1024){return false;}
    code.code.iter().all(|i|match i.op{
        Op::CallBuiltin=>admitted_builtin(i.imm),
        Op::CallLocal=>true, // exact edge must survive the closed graph proof
        Op::CallVirtual=>facts.methods.contains_key(&MethodHandle(i.imm)),
        Op::NewObj=>facts.classes.contains(&i.imm),
        Op::GetField|Op::SetField=>facts.fields.contains(&i.imm),
        Op::Nop | Op::Mov | Op::Const32 | Op::Const64
        | Op::AddI32 | Op::SubI32 | Op::MulI32 | Op::DivI32
        | Op::AddI64 | Op::SubI64 | Op::MulI64 | Op::DivI64
        | Op::AddF64 | Op::SubF64 | Op::MulF64 | Op::DivF64
        | Op::EqI64 | Op::LtI64 | Op::LeI64 | Op::GtI64 | Op::GeI64
        | Op::EqI32 | Op::LtI32 | Op::Jmp | Op::Jz | Op::Jnz | Op::Ret
        | Op::NegI64 | Op::NotI64 | Op::ModI64 | Op::AndI64 | Op::OrI64
        | Op::WrapI64 | Op::IncI64 | Op::NeI64 | Op::ModI32 | Op::NeI32
        | Op::LeI32 | Op::GtI32 | Op::GeI32 | Op::NegI32 | Op::IncI32
        | Op::WrapI32 | Op::TruncI64ToI32 | Op::WidenI32ToI64
        | Op::XorI64 | Op::ShlI64 | Op::ShrSI64 | Op::ShrUI64
        | Op::XorI32 | Op::ShlI32 | Op::ShrSI32 | Op::ShrUI32
        | Op::NegF64 | Op::EqF64 | Op::NeF64 | Op::LtF64 | Op::LeF64
        | Op::GtF64 | Op::GeF64 | Op::ConvertI32ToF64 | Op::ConvertI64ToF64
        | Op::ConvertF64ToI32 | Op::ConvertF64ToI64 | Op::RemF64
        | Op::ConvertU32ToF64 | Op::ConvertU64ToF64 | Op::ConvertF64ToU32
        | Op::ConvertF64ToU64 | Op::LtU32 | Op::LeU32 | Op::GtU32 | Op::GeU32
        | Op::LtU64 | Op::LeU64 | Op::GtU64 | Op::GeU64
        | Op::DivU32 | Op::RemU32 | Op::DivU64 | Op::RemU64
        | Op::EqRef | Op::NeRef | Op::IsNull=>true,_=>false,
    })
}
// Whole-image local proof memo: inspect each code body at most once and
// propagate invalidity backwards over exact direct edges. Cycles of fully
// admitted methods are closed; runtime depth and the existing child timeout
// still bound execution. On resource exhaustion classification declines.
const MAX_PROOF_METHODS:usize=100_000;
const MAX_PROOF_INSTRUCTIONS:usize=4_000_000;
const MAX_PROOF_EDGES:usize=1_000_000;
fn close_direct_edges(code:&CodeUnit,valid:&mut [bool],facts:&ConcreteFacts)->bool{
    let n=code.methods.len();
    if n!=valid.len() || n>MAX_PROOF_METHODS{return false;}
    let mut reverse=vec![Vec::<usize>::new();n];
    let mut instructions=0usize;let mut edges=0usize;
    for (i,m) in code.methods.iter().enumerate(){
        let Some(next)=instructions.checked_add(m.code.len())else{return false;};
        instructions=next;if instructions>MAX_PROOF_INSTRUCTIONS{return false;}
        if !valid[i]{continue;}
        if !admitted_code(m,facts){valid[i]=false;continue;}
        for ins in m.code.iter().filter(|ins|matches!(ins.op,Op::CallLocal|Op::CallVirtual)){
            let target=match ins.op{
                Op::CallLocal=>ins.imm as usize,
                Op::CallVirtual=>match facts.methods.get(&MethodHandle(ins.imm)){
                    Some(index)=>*index as usize,None=>{valid[i]=false;continue;}
                },
                _=>unreachable!(),
            };
            if target>=n{valid[i]=false;continue;}
            let Some(next)=edges.checked_add(1)else{return false;};
            edges=next;if edges>MAX_PROOF_EDGES{return false;}
            reverse[target].push(i);
        }
    }
    let mut queue:VecDeque<usize>=valid.iter().enumerate().filter_map(|(i,good)|(!*good).then_some(i)).collect();
    while let Some(bad)=queue.pop_front(){
        for &caller in &reverse[bad]{
            if valid[caller]{valid[caller]=false;queue.push_back(caller);}
        }
    }
    true
}
fn simple_type(ty:&TypeRef)->bool{
    matches!(ty,TypeRef::Void|TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|
        TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64|TypeRef::Ref(_))
        || matches!(ty,TypeRef::Array(element) if !matches!(element.as_ref(),TypeRef::Ref(_)|TypeRef::Array(_)|TypeRef::Void) && simple_type(element))
}
fn direct_method(m:&crate::hybrid::image::MethodDef,facts:&ConcreteFacts)->bool{
    (m.flags.0 & !(MethodFlags::STATIC|MethodFlags::HOT_UPDATABLE|MethodFlags::EXPORTED)==0 || facts.methods.contains_key(&m.handle))
        && !m.has_delegate_abi() && !m.has_scoped_callable_abi() && !m.has_nested_sum_abi()
        && !m.has_private_class_owner_abi() && !m.has_private_wide_pod_abi() && !m.has_private_nominal_bound()
        && m.params.iter().all(simple_type) && simple_type(&m.ret)
}
fn closed_direct_methods(lib:&Lib2Image,facts:&ConcreteFacts)->Option<Vec<bool>>{
    let n=lib.code.methods.len();
    if n>MAX_PROOF_METHODS{return None;}
    let mut seen=vec![false;n];let mut valid=vec![false;n];
    for m in &lib.image.methods {
        let Some(c)=m.code else{continue;};
        let i=c.method as usize;
        if c.unit!=0 || i>=n{continue;}
        if seen[i]{valid[i]=false;continue;}
        seen[i]=true;valid[i]=direct_method(m,facts);
    }
    close_direct_edges(&lib.code,&mut valid,facts).then_some(valid)
}
/// Classification only, no runtime authority until exact child verification.
pub fn pure_test_handles(lib:&Lib2Image,handles:&[u32])->BTreeSet<u32>{
    pure_test_plan(lib,handles).map_or_else(BTreeSet::new,|(roots,_)|roots)
}
fn pure_test_plan(lib:&Lib2Image,handles:&[u32])->Option<(BTreeSet<u32>,HashMap<MethodHandle,u32>)>{
    if lib.native_slab.is_some() || lib.source.is_some() ||
        !lib.image.imports.is_empty() || !lib.static_paths.is_empty() ||
        lib.selected_profile.is_some() || lib.policy.as_ref().is_some_and(|p|!p.is_default()) ||
        lib.program.as_ref().is_none_or(|p|!p.globals.is_empty() || p.global_init!=u32::MAX || !p.resumes.is_empty()){
        return None;
    }
    let facts=concrete_facts(lib)?;
    let valid=closed_direct_methods(lib,&facts)?;
    let methods:HashMap<_,_>=lib.image.methods.iter().map(|m|(m.handle.0,m)).collect();
    let mut exports=HashMap::<u32,usize>::new();
    for e in &lib.image.exports{if e.kind==ExportKind::Method{*exports.entry(e.handle).or_default()+=1;}}
    let roots=handles.iter().copied().filter(|h|{
        if exports.get(h)!=Some(&1){return false;}
        let Some(m)=methods.get(h)else{return false;};
        if !m.params.is_empty() || m.ret!=TypeRef::Void ||
            m.flags.0 & !(MethodFlags::STATIC|MethodFlags::HOT_UPDATABLE|MethodFlags::EXPORTED)!=0{return false;}
        m.code.is_some_and(|c|c.unit==0 && valid.get(c.method as usize)==Some(&true)
            && lib.code.methods.get(c.method as usize).is_some_and(|code|code.sig.params.is_empty()&&code.sig.ret==RegType::Void))
    }).collect();
    let virtual_codes=facts.methods.into_iter().filter(|(_,index)|valid.get(*index as usize)==Some(&true)).collect();
    Some((roots,virtual_codes))
}
/// No public raw CodeUnit/host constructor; verify whole image once.
pub struct PureTestBatch{lib:LoadedLib,methods:HashMap<u32,usize>,virtual_codes:HashMap<MethodHandle,u32>}
impl PureTestBatch{
    pub fn decode(bytes:&[u8],handles:&[u32])->Result<Self,String>{
        if handles.is_empty() || handles.len()>PURE_TEST_BATCH_LIMIT{return Err("invalid pure test batch size".into());}
        let image=Lib2Image::decode(bytes).map_err(|e|e.to_string())?;
        let (proof,virtual_codes)=pure_test_plan(&image,handles).ok_or("pure test batch image outside closed scope")?;
        if proof.len()!=handles.len() || handles.iter().any(|h|!proof.contains(h)){return Err("pure test batch proof rejected requested handle".into());}
        let methods=image.image.methods.iter().filter(|m|proof.contains(&m.handle.0))
            .map(|m|(m.handle.0,m.code.expect("proved code").method as usize)).collect();
        let lib=LoadedLib::from_image(image).map_err(|e|e.to_string())?;
        Ok(Self{lib,methods,virtual_codes})
    }
    pub fn run(&self,handle:u32)->Result<(),String>{
        let entry=*self.methods.get(&handle).ok_or("test handle outside exact verified batch")?;
        let mut handles=HostHandleTable::new();
        let mut host=HybridHost::new(&mut handles,None,Some(&self.lib.symbols)).with_lib(&self.lib);
        let ctx=VerifyContext{natives:&self.lib.symbols.natives,fields:&self.lib.symbols.fields};
        super::super::bytecode::run_preverified_pure_test(&self.lib.code,entry,&mut host,&ctx,&self.virtual_codes)
            .map(|_|()).map_err(|e|format!("{e:?}"))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn direct_graph_rejects_transitive_effects_and_accepts_closed_cycles(){
        let body=|op,imm|MethodCode{sig:MethodSig::new(vec![],RegType::Void),num_regs:1,
            code:vec![Instruction::new(op,0,0,0,imm),Instruction::new(Op::Ret,0,0,0,0)],pool:vec![],handlers:vec![]};
        let graph=CodeUnit{methods:vec![
            body(Op::CallLocal,1),body(Op::CallLocal,2),body(Op::CallBuiltin,BUILTIN_IO_PRINT),
            body(Op::CallLocal,4),body(Op::CallLocal,3),body(Op::CallLocal,99),
            body(Op::CallBuiltin,BUILTIN_BYTES_VIEW),
        ]};
        let mut valid=vec![true;7];
        assert!(close_direct_edges(&graph,&mut valid,&ConcreteFacts::default()));
        assert_eq!(valid,vec![false,false,false,true,true,false,true]);
    }
    #[test]
    fn concrete_shape_rejects_reference_fields_interfaces_and_foreign_edges(){
        use crate::hybrid::image::{FieldDef,FieldAccess,TypeLayout};
        let mut ty=TypeDef{id:TypeHandle(5),name:"Counter".into(),kind:TypeKind::Class,generic_params:0,
            fields:vec![FieldDef{name:"Value".into(),ty:TypeRef::I64,offset:0,size:8,access:FieldAccess::Legacy}],
            interfaces:vec![],layout:TypeLayout{size_bytes:8,align_bytes:8,ref_offsets:vec![]},layout_hash:[0;32]};
        assert!(scalar_class(&ty));
        ty.fields[0].ty=TypeRef::Ref(TypeHandle(5));assert!(!scalar_class(&ty));
        ty.fields[0].ty=TypeRef::I64;ty.interfaces.push(TypeHandle(9));assert!(!scalar_class(&ty));
        ty.interfaces.clear();ty.generic_params=1;assert!(!scalar_class(&ty));
        let mut facts=ConcreteFacts::default();
        facts.classes.insert(5);facts.fields.insert(2);facts.methods.insert(MethodHandle(7),1);
        let method=|op,imm|MethodCode{sig:MethodSig::new(vec![],RegType::Void),num_regs:1,
            code:vec![Instruction::new(op,0,0,0,imm),Instruction::new(Op::Ret,0,0,0,0)],pool:vec![],handlers:vec![]};
        assert!(admitted_code(&method(Op::NewObj,5),&facts));
        assert!(!admitted_code(&method(Op::NewObj,6),&facts));
        assert!(admitted_code(&method(Op::SetField,2),&facts));
        assert!(!admitted_code(&method(Op::SetField,3),&facts));
        assert!(admitted_code(&method(Op::CallVirtual,7),&facts));
        assert!(!admitted_code(&method(Op::CallVirtual,8),&facts));
        let graph=CodeUnit{methods:vec![method(Op::CallVirtual,7),method(Op::CallBuiltin,BUILTIN_IO_PRINT)]};
        let mut valid=vec![true;2];assert!(close_direct_edges(&graph,&mut valid,&facts));assert_eq!(valid,vec![false,false]);
    }
    #[test]
    fn direct_test_proof_rejects_effects(){
        let mut method=MethodCode{sig:MethodSig::new(vec![],RegType::Void),num_regs:2,
            code:vec![Instruction::new(Op::CallBuiltin,0,0,1,BUILTIN_ASSERT_BOOL),Instruction::new(Op::Ret,0,0,0,0)],pool:vec![],handlers:vec![]};
        assert!(admitted_code(&method,&ConcreteFacts::default()));
        for id in [BUILTIN_MATH_RANDOM,BUILTIN_TIME_NOW_MS,BUILTIN_TIME_SLEEP_MS,BUILTIN_IO_PRINT,BUILTIN_LOG_INFO,BUILTIN_JSON_ORDER_SET]{
            method.code[0].imm=id;assert!(!admitted_code(&method,&ConcreteFacts::default()),"{id}");
        }
        for op in [Op::CallNative,Op::CallVirtual,Op::CallIndirect,Op::GetGlobalI64,Op::SetGlobalI64,Op::TaskLaunch,Op::SetField]{
            method.code[0].op=op;assert!(!admitted_code(&method,&ConcreteFacts::default()),"{op:?}");
        }
    }
}
