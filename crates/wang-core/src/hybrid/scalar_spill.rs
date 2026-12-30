//! Exact checked scalar spill layout for compact-register methods.
use super::bytecode::{CodeUnit,Op,RegType,PoolConst};
use super::program::WbcProgram;
use crate::ir::register::spill::{self,Event};
use std::{collections::BTreeMap,sync::Arc};
pub(crate) type Layouts=BTreeMap<usize,Arc<[u8]>>;
fn scalar(ty:RegType)->bool{matches!(ty,RegType::Void|RegType::I32|RegType::I64|RegType::F64|RegType::Bool)}
pub(crate) fn inspect(program:Option<&WbcProgram>,code:&CodeUnit)->Result<Layouts,&'static str>{
 let mut layouts=Layouts::new();let mut total=0usize;
 for(method,body)in code.methods.iter().enumerate(){
  if !body.code.iter().any(|i|matches!(i.op,Op::SpillLoad|Op::SpillStore|Op::SpillClear)){continue;}
  let program=program.ok_or("missing checked scalar spill program")?;
  if !body.handlers.is_empty()||!scalar(body.sig.ret)||!body.sig.params.iter().copied().all(scalar)
    ||body.pool.iter().any(|c|!matches!(c,PoolConst::I64(_)|PoolConst::F64(_)))
    ||program.resumes.iter().any(|r|program.functions.iter().any(|f|f.id==r.function&&f.code_index as usize==method)){return Err("unsupported scalar spill method shape");}
  if !program.functions.iter().any(|f|f.code_index as usize==method){return Err("missing checked spill method identity");}
  for i in &body.code{
   match i.op{
    Op::Nop|Op::Mov|Op::Const32|Op::Const64|Op::SpillLoad|Op::SpillStore|Op::SpillClear|Op::Ret|Op::Jmp|Op::Jz|Op::Jnz=>{},
    Op::CallLocal=>{let callee=code.methods.get(i.imm as usize).ok_or("missing scalar callee")?;if !scalar(callee.sig.ret)||!callee.sig.params.iter().copied().all(scalar){return Err("non-scalar spill call");}},
    Op::AddI32|Op::SubI32|Op::MulI32|Op::DivI32|Op::AddI64|Op::SubI64|Op::MulI64|Op::DivI64|Op::AddF64|Op::SubF64|Op::MulF64|Op::DivF64|
    Op::EqI64|Op::LtI64|Op::LeI64|Op::GtI64|Op::GeI64|Op::EqI32|Op::LtI32|Op::NegI64|Op::NotI64|Op::ModI64|Op::AndI64|Op::OrI64|Op::WrapI64|Op::IncI64|Op::NeI64|
    Op::ModI32|Op::NeI32|Op::LeI32|Op::GtI32|Op::GeI32|Op::NegI32|Op::IncI32|Op::WrapI32|Op::TruncI64ToI32|Op::WidenI32ToI64|Op::XorI64|Op::ShlI64|Op::ShrSI64|Op::ShrUI64|
    Op::XorI32|Op::ShlI32|Op::ShrSI32|Op::ShrUI32|Op::NegF64|Op::EqF64|Op::NeF64|Op::LtF64|Op::LeF64|Op::GtF64|Op::GeF64|Op::ConvertI32ToF64|Op::ConvertI64ToF64|Op::ConvertF64ToI32|
    Op::ConvertF64ToI64|Op::RemF64|Op::ConvertU32ToF64|Op::ConvertU64ToF64|Op::ConvertF64ToU32|Op::ConvertF64ToU64|Op::LtU32|Op::LeU32|Op::GtU32|Op::GeU32|Op::LtU64|Op::LeU64|Op::GtU64|Op::GeU64|Op::DivU32|Op::RemU32|Op::DivU64|Op::RemU64=>{},
    _=>return Err("unsupported scalar spill operation"),
   }
  }
  let len=body.code.len();
  let layout=spill::prove(len,|pc|{let i=body.code[pc];match i.op{Op::SpillLoad=>Some(Event::Load(i.imm,i.b)),Op::SpillStore=>Some(Event::Store(i.imm,i.b)),Op::SpillClear=>Some(Event::Clear(i.imm,i.b)),_=>None}},|pc|{
   let i=body.code[pc];let next=(pc+1<len).then_some(pc+1);match i.op{Op::Ret=>[None,None],Op::Jmp=>[Some(i.imm as usize),None],Op::Jz|Op::Jnz=>[Some(i.imm as usize),next],_=>[None,next]}
  })?.ok_or("missing scalar spill layout")?;
  total=total.checked_add(layout.len()).ok_or("scalar spill metadata overflow")?;if total>1<<20{return Err("scalar spill metadata budget");}
  layouts.insert(method,Arc::from(layout));
 }
 Ok(layouts)
}
pub(crate) fn section(layouts:&Layouts)->Option<Vec<u8>>{
 if layouts.is_empty(){return None;}let mut bytes=b"wang.scalar-spill/1".to_vec();bytes.extend_from_slice(&(layouts.len() as u32).to_le_bytes());
 for(&method,layout)in layouts{bytes.extend_from_slice(&(method as u32).to_le_bytes());bytes.extend_from_slice(&(layout.len() as u32).to_le_bytes());bytes.extend_from_slice(layout);}
 Some(bytes)
}
