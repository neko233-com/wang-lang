//! Private four-word scalar TaskOutcome carrier. This is not a SIMD value,
//! public call ABI, generic Result, or the old 32-bit payload-enum word.
use super::*;
use wang_core::ir::WideTaskKind;

pub(super) fn pack(builder: &mut FunctionBuilder, bits: Value, tag: Value) -> Value {
    debug_assert_eq!(builder.func.dfg.value_type(bits), types::I64);
    debug_assert_eq!(builder.func.dfg.value_type(tag), types::I32);
    let zero = builder.ins().iconst(types::I32, 0);
    let one = builder.ins().iconst(types::I32, 1);
    let ready = builder.ins().icmp(IntCC::Equal, tag, one);
    let no_bits = builder.ins().iconst(types::I64, 0);
    let bits = builder.ins().select(ready, bits, no_bits);
    let shift = builder.ins().iconst(types::I64, 32);
    let upper = builder.ins().ushr(bits, shift);
    let lo = builder.ins().ireduce(types::I32, bits);
    let hi = builder.ins().ireduce(types::I32, upper);
    let mut value = builder.ins().splat(types::I32X4, zero);
    value = builder.ins().insertlane(value, lo, 0);
    value = builder.ins().insertlane(value, hi, 1);
    builder.ins().insertlane(value, tag, 2)
}

pub(super) fn is_tag(builder: &mut FunctionBuilder, value: Value, tag: u8) -> Value {
    debug_assert!((1..=3).contains(&tag));
    let actual = builder.ins().extractlane(value, 2);
    let reserved = builder.ins().extractlane(value, 3);
    let tag_matches = builder.ins().icmp_imm_s(IntCC::Equal, actual, i64::from(tag));
    let reserved_zero = builder.ins().icmp_imm_s(IntCC::Equal, reserved, 0);
    let matched = builder.ins().band(tag_matches, reserved_zero);
    if tag == 1 { matched } else {
        let lo = builder.ins().extractlane(value, 0);
        let hi = builder.ins().extractlane(value, 1);
        let both = builder.ins().bor(lo, hi);
        let inactive_zero = builder.ins().icmp_imm_s(IntCC::Equal, both, 0);
        builder.ins().band(matched, inactive_zero)
    }
}

pub(super) fn ready_payload(builder: &mut FunctionBuilder, value: Value, kind: WideTaskKind) -> Value {
    // Caller must have checked the Ready tag of the exact nominal outcome.
    let lo = builder.ins().extractlane(value, 0);
    let hi = builder.ins().extractlane(value, 1);
    let lo = builder.ins().uextend(types::I64, lo);
    let hi = builder.ins().uextend(types::I64, hi);
    let shifted = builder.ins().ishl_imm(hi, 32);
    let bits = builder.ins().bor(lo, shifted);
    if kind == WideTaskKind::Float64 { builder.ins().bitcast(types::F64, MemFlagsData::new(), bits) } else { bits }
}
