//! Closed pure test cohort. Only exact verified nullary direct methods.
use super::*;
use crate::hybrid::bytecode::*;
use crate::hybrid::image::{MethodFlags, TypeRef};
use std::collections::{BTreeSet, HashMap};

pub const PURE_TEST_BATCH_LIMIT: usize = 64;
fn admitted_builtin(id:u32)->bool {
    matches!(id,
        BUILTIN_STRING_LEN..=BUILTIN_BYTES_GET |
        BUILTIN_LIST_NEW..=BUILTIN_QUEUE_NEW |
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
        BUILTIN_BYTES_IS_VALID_UTF8 | BUILTIN_BYTES_SNAPSHOT_UTF8_WINDOW)
}
fn admitted_code(code:&MethodCode)->bool {
    if !code.sig.params.is_empty() || code.sig.ret!=RegType::Void ||
        !code.handlers.is_empty() || code.code.len()>8192 || code.pool.len()>256 { return false; }
    let bytes=code.pool.iter().try_fold(0usize,|n,p|n.checked_add(match p {
        PoolConst::Str(s)=>s.len(),PoolConst::Bytes(b)=>b.len(),_=>8,
    }));
    if bytes.is_none_or(|n|n>64*1024){return false;}
    code.code.iter().all(|i|match i.op{
        Op::CallBuiltin=>admitted_builtin(i.imm),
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
/// Classification only, no runtime authority until exact child verification.
pub fn pure_test_handles(lib:&Lib2Image,handles:&[u32])->BTreeSet<u32>{
    if lib.native_slab.is_some() || lib.source.is_some() ||
        !lib.image.imports.is_empty() || !lib.static_paths.is_empty() ||
        lib.selected_profile.is_some() || lib.policy.as_ref().is_some_and(|p|!p.is_default()) ||
        lib.program.as_ref().is_none_or(|p|!p.globals.is_empty() || p.global_init!=u32::MAX || !p.resumes.is_empty()){
        return BTreeSet::new();
    }
    let methods:HashMap<_,_>=lib.image.methods.iter().map(|m|(m.handle.0,m)).collect();
    let mut exports=HashMap::<u32,usize>::new();
    for e in &lib.image.exports{if e.kind==ExportKind::Method{*exports.entry(e.handle).or_default()+=1;}}
    handles.iter().copied().filter(|h|{
        if exports.get(h)!=Some(&1){return false;}
        let Some(m)=methods.get(h)else{return false;};
        if !m.params.is_empty() || m.ret!=TypeRef::Void ||
            m.flags.0 & !(MethodFlags::STATIC|MethodFlags::HOT_UPDATABLE|MethodFlags::EXPORTED)!=0{return false;}
        m.code.is_some_and(|c|c.unit==0 && lib.code.methods.get(c.method as usize).is_some_and(admitted_code))
    }).collect()
}
/// No public raw CodeUnit/host constructor; verify whole image once.
pub struct PureTestBatch{lib:LoadedLib,methods:HashMap<u32,usize>}
impl PureTestBatch{
    pub fn decode(bytes:&[u8],handles:&[u32])->Result<Self,String>{
        if handles.is_empty() || handles.len()>PURE_TEST_BATCH_LIMIT{return Err("invalid pure test batch size".into());}
        let image=Lib2Image::decode(bytes).map_err(|e|e.to_string())?;
        let proof=pure_test_handles(&image,handles);
        if proof.len()!=handles.len() || handles.iter().any(|h|!proof.contains(h)){return Err("pure test batch proof rejected requested handle".into());}
        let methods=image.image.methods.iter().filter(|m|proof.contains(&m.handle.0))
            .map(|m|(m.handle.0,m.code.expect("proved code").method as usize)).collect();
        let lib=LoadedLib::from_image(image).map_err(|e|e.to_string())?;
        Ok(Self{lib,methods})
    }
    pub fn run(&self,handle:u32)->Result<(),String>{
        let entry=*self.methods.get(&handle).ok_or("test handle outside exact verified batch")?;
        let mut handles=HostHandleTable::new();
        let mut host=HybridHost::new(&mut handles,None,Some(&self.lib.symbols)).with_lib(&self.lib);
        let ctx=VerifyContext{natives:&self.lib.symbols.natives,fields:&self.lib.symbols.fields};
        super::super::bytecode::run_preverified_pure_test(&self.lib.code,entry,&mut host,&ctx)
            .map(|_|()).map_err(|e|format!("{e:?}"))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn direct_test_proof_rejects_effects(){
        let mut method=MethodCode{sig:MethodSig::new(vec![],RegType::Void),num_regs:2,
            code:vec![Instruction::new(Op::CallBuiltin,0,0,1,BUILTIN_ASSERT_BOOL),Instruction::new(Op::Ret,0,0,0,0)],pool:vec![],handlers:vec![]};
        assert!(admitted_code(&method));
        for id in [BUILTIN_MATH_RANDOM,BUILTIN_TIME_NOW_MS,BUILTIN_TIME_SLEEP_MS,BUILTIN_IO_PRINT,BUILTIN_LOG_INFO,BUILTIN_JSON_ORDER_SET]{
            method.code[0].imm=id;assert!(!admitted_code(&method),"{id}");
        }
        for op in [Op::CallLocal,Op::CallNative,Op::CallVirtual,Op::CallIndirect,Op::GetGlobalI64,Op::SetGlobalI64,Op::TaskLaunch,Op::SetField]{
            method.code[0].op=op;assert!(!admitted_code(&method),"{op:?}");
        }
    }
}
