//! Preserve the packed/split/boxed ABI across the supported primitive Result matrix.
use std::collections::HashMap;
use wang_core::hybrid::bytecode::{verify_unit, BytecodeError, Instruction, MethodCode, MethodSig, Op, RegType, VerifyContext};
use wang_core::types::{FloatTy, InlineSum, InlineVariant, SumCarrier, SumPayload, SumWidth};
use wang_core::{Value, value::InlineSumValue};

#[test]
fn all_supported_result_layout_codes_and_payload_registers() {
    use SumPayload::*;
    use SumWidth::*;
    let payloads = [Bool, Signed(W8), Signed(W16), Signed(W32), Signed(W64), Unsigned(W8), Unsigned(W16), Unsigned(W32), Unsigned(W64), Float(FloatTy::F32), Float(FloatTy::F64), OwnedStr, OwnedBytes];
    let natives = HashMap::new(); let fields = HashMap::new();
    let ctx = VerifyContext { natives: &natives, fields: &fields };
    let make = |layout: u32, variant: u8, reg: RegType| MethodCode {
        sig: MethodSig::new(vec![reg], RegType::Ref), num_regs: 2,
        code: vec![Instruction::new(Op::SumMake, 1, 0, variant, layout), Instruction::new(Op::Ret, 1, 1, 0, 0)],
        pool: vec![], handlers: vec![],
    };
    let mut seen = std::collections::HashSet::new();
    for ok in payloads { for err in payloads {
        let layout = InlineSum::Result(ok, err);
        assert_eq!(InlineSum::from_result_types(&ok.ty(), &err.ty()), Some(layout));
        assert!(seen.insert(layout.code()));
        assert_eq!(InlineSum::from_code(layout.code()), Some(layout));
        if ok.is_owned() || err.is_owned() { assert_eq!(layout.carrier(), SumCarrier::OwnedResult); }
        else if ok.bits().max(err.bits()) == 64 { assert_eq!(layout.carrier(), SumCarrier::SplitU64); }
        else { assert!(matches!(layout.carrier(), SumCarrier::Packed { .. })); }
        for (tag, codec) in [(0, ok), (1, err)] {
            let reg = match codec {
                Float(_) => RegType::F64,
                Bool | Signed(W64) | Unsigned(W64) => RegType::I64,
                OwnedStr | OwnedBytes => RegType::Ref,
                _ => RegType::I32,
            };
            let wrong = if reg == RegType::Ref { RegType::F64 } else { RegType::Ref };
            verify_unit(&[make(layout.code(), tag, reg)], &ctx).unwrap();
            assert!(matches!(verify_unit(&[make(layout.code(), tag, wrong)], &ctx), Err(BytecodeError::TypeMismatch { .. })));
        }
        assert!(matches!(verify_unit(&[make(layout.code(), 2, RegType::F64)], &ctx), Err(BytecodeError::BadTag(_))));
    } }
    assert_eq!(seen.len(), 169);
    for bad in [0, 184, 255, u32::MAX] {
        assert!(matches!(verify_unit(&[make(bad, 0, RegType::F64)], &ctx), Err(BytecodeError::BadTag(_))));
    }
}

#[test]
fn binary32_packed_and_binary64_split_preserve_raw_payload_words() {
    let packed = InlineSum::Result(SumPayload::Float(FloatTy::F32), SumPayload::Float(FloatTy::F32));
    let minus = InlineSumValue::new(packed, InlineVariant::Err, Some(&Value::Float(-0.0))).unwrap();
    assert_eq!(minus.bits(), (1u64 << 32) | 0x8000_0000);
    let split = InlineSum::Result(SumPayload::Float(FloatTy::F64), SumPayload::Float(FloatTy::F64));
    for tag in [InlineVariant::Ok, InlineVariant::Err] {
        for bits in [0, 0x8000_0000_0000_0000, 0x7ff8_0000_0000_0001] {
            let value = InlineSumValue::new(split, tag, Some(&Value::Float(f64::from_bits(bits)))).unwrap();
            assert_eq!(value.split_words(), Some((bits, u64::from(tag == InlineVariant::Err))));
            assert!(matches!(value.payload(), Some(Value::Float(v)) if v.to_bits() == bits));
        }
    }
}
