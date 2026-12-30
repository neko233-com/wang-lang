//! Private stock Windows ARM64 pre-codegen scope guard.
//! This is not a proof of the late regalloc spill frame. Actual metadata
//! and instructions remain mandatory before any object/PE publication.
//! Candidate compiler-only inline probing avoids known outline panic;
//! no probed or large frame is admitted by the post-codegen verifier.
use cranelift_codegen::{ir::{Function,Signature,ArgumentPurpose,StackSlotKind,types},isa::CallConv};
const QUALIFIED_SMALL_FIXED_FRAME:u32=496;
fn err(s:&str)->String{format!("Windows ARM64 native frame unqualified: {s}")}
fn align16(n:u32)->Result<u32,String>{n.checked_add(15).map(|v|v&!15).ok_or_else(||err("stack extent overflow"))}
fn signature_bound(s:&Signature)->Result<u32,String>{
    if s.call_conv!=CallConv::WindowsFastcall||s.returns.len()>2{return Err(err("unsupported physical calling convention/results"));}
    for p in s.params.iter().chain(s.returns.iter()){
        if p.purpose!=ArgumentPurpose::Normal||!matches!(p.value_type,types::I8|types::I16|types::I32|types::I64|types::F32|types::F64){
            return Err(err("unsupported physical parameter/return shape"));
        }
    }
    // With <=8 total scalar arguments, no outgoing stack args. The
    // conservative bound reserves 16 bytes for every argument beyond 8,
    // even when another register class could carry it. Do not infer
    // actual late outgoing slots or spills from this estimate.
    let extra=u32::try_from(s.params.len().saturating_sub(8)).map_err(|_|err("call parameter count width"))?;
    extra.checked_mul(16).ok_or_else(||err("call stack bound overflow"))
}
pub(super) fn explicit_small_frame(f:&Function)->Result<u32,String>{
    if !f.dynamic_stack_slots.is_empty(){return Err(err("dynamic stack slots"));}
    let incoming=signature_bound(&f.signature)?;
    if incoming>QUALIFIED_SMALL_FIXED_FRAME{return Err(err("large incoming stack argument extent"));}
    let mut explicit=0u32;
    for slot in f.sized_stack_slots.values(){
        if slot.kind!=StackSlotKind::ExplicitSlot||slot.align_shift>4{return Err(err("unsupported slot kind/alignment"));}
        explicit=explicit.checked_add(align16(slot.size)?).ok_or_else(||err("stack sum overflow"))?;
        if explicit>QUALIFIED_SMALL_FIXED_FRAME{return Err(err("large explicit frame before codegen"));}
    }
    let mut outgoing=0u32;
    for s in f.dfg.signatures.values(){outgoing=outgoing.max(signature_bound(s)?);}
    let bound=explicit.checked_add(outgoing).ok_or_else(||err("stack extent overflow"))?;
    if bound>QUALIFIED_SMALL_FIXED_FRAME{return Err(err("large explicit/outgoing frame before codegen"));}
    Ok(bound)
}
