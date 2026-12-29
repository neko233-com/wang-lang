//! Shared checked packed storage, private to VM/WBC. No Wang bytes handle publication.
use crate::{Value,ir::{PackedF32,PackedReadWindow},types::PackedElement};
use std::{cell::RefCell,rc::Rc};

pub(crate) type Storage=Rc<RefCell<Vec<u8>>>;
pub(crate) fn allocate(capacity:i64)->Option<Storage> {
    let size=usize::try_from(PackedF32::bytes(capacity)?).ok()?;
    let mut data=Vec::new();
    data.try_reserve_exact(size).ok()?;
    data.resize(size,0);
    let Value::Bytes(storage)=Value::bytes(data) else{unreachable!()};
    Some(storage)
}

pub(crate) fn count_and_capacity(data: &[u8]) -> Option<(i64, i64)> {
    let size = i64::try_from(data.len()).ok()?;
    let capacity = (size - PackedF32::HEADER) / PackedF32::WIDTH;
    if PackedF32::bytes(capacity) != Some(size) {
        return None;
    }
    let count = i64::from(u32::from_le_bytes(data[..4].try_into().ok()?));
    (count <= capacity).then_some((count, capacity))
}

pub(crate) fn pack_lane(element: PackedElement, value: Value) -> Option<u32> {
    match (element, value) {
        (PackedElement::F32, Value::Float(v)) => Some(crate::builtins::numeric_f32_bits(v)),
        (PackedElement::I32, Value::Int(v)) => i32::try_from(v).ok().map(|word| word as u32),
        (PackedElement::U32, Value::UInt(v)) => u32::try_from(v).ok(),
        _ => None,
    }
}

pub(crate) fn unpack_lane(element: PackedElement, bits: u32) -> Value {
    match element {
        PackedElement::F32 => Value::Float(crate::builtins::numeric_f32_value(bits)),
        PackedElement::I32 => Value::Int(i64::from(bits as i32)),
        PackedElement::U32 => Value::UInt(u64::from(bits)),
    }
}

// Never publish a count before the data. The only possible refusal after
// validation is a failed reservation, which leaves the original Vec intact.
pub(crate) fn append(data: &mut Vec<u8>, count: i64, cap: i64, bits: u32,
          grow: fn(&mut Vec<u8>, i64) -> bool) -> bool {
    let Some(next) = PackedF32::next(count, cap) else { return false };
    let Some(total) = PackedF32::bytes(next) else { return false };
    let offset = (PackedF32::HEADER + count * PackedF32::WIDTH) as usize;
    if next != cap && !grow(data, total) {
        return false;
    }
    data[offset..offset + 4].copy_from_slice(&bits.to_le_bytes());
    data[..4].copy_from_slice(&((count + 1) as u32).to_le_bytes());
    true
}



pub(crate) fn lane_range(data:&[u8],at:i64)->Option<std::ops::Range<usize>> {
    let (count,_)=count_and_capacity(data)?;
    if !(0..count).contains(&at){return None}
    let start=usize::try_from(PackedF32::bytes(at)?).ok()?;
    let end=start.checked_add(4)?;
    (end<=data.len()).then_some(start..end)
}
pub(crate) fn read_bits(data:&[u8],index:i64)->Option<u32>{
    Some(u32::from_le_bytes(data.get(lane_range(data,index)?)?.try_into().ok()?))
}
pub(crate) fn write_bits(data:&mut[u8],index:i64,bits:u32)->Option<()> {
    let range=lane_range(data,index)?;
    data.get_mut(range)?.copy_from_slice(&bits.to_le_bytes());Some(())
}
pub(crate) fn copy_from(dst:&mut[u8],dw:PackedReadWindow,src:&[u8],sw:PackedReadWindow,da:i64,sa:i64,count:i64)->Option<bool>{
    let dl=count_and_capacity(dst)?.0;
    let sl=count_and_capacity(src)?.0;
    let (Some(dr),Some(sr))=(dw.copy_bytes(dl,da,count),sw.copy_bytes(sl,sa,count))else{return Some(false)};
    if count!=0{
        // Preflight both slices before the destination write.
        let source=src.get(sr)?;
        let dest=dst.get_mut(dr)?;
        dest.copy_from_slice(source);
    }
    Some(true)
}
pub(crate) fn copy_within(data:&mut[u8],window:PackedReadWindow,da:i64,sa:i64,count:i64)->Option<bool>{
    let len=count_and_capacity(data)?.0;
    if window.copy_bytes(len,0,window.len()).is_none(){return Some(false)}
    let (Some(dst),Some(src))=(window.copy_bytes(len,da,count),window.copy_bytes(len,sa,count))else{return Some(false)};
    if dst.end>data.len()||src.end>data.len()||dst.len()!=src.len(){return None;}
    if count!=0{data.copy_within(src,dst.start);}
    Some(true)
}
