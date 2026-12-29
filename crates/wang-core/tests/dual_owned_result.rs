//! Dual-owned Result descriptor admission and rejection boundaries.
use std::collections::HashMap;
use wang_core::hybrid::bytecode::{verify_unit, BytecodeError, Instruction, MethodCode, MethodSig, Op, RegType, VerifyContext};
use wang_core::types::{InlineSum, SumPayload};

#[test]
fn both_owned_result_descriptors_verify_only_valid_typed_arms() {
    let natives = HashMap::new();
    let fields = HashMap::new();
    let ctx = VerifyContext { natives: &natives, fields: &fields };
    let make = |layout: u32, arm: u8, payload: RegType| MethodCode {
        sig: MethodSig::new(vec![payload], RegType::Ref),
        num_regs: 2,
        code: vec![Instruction::new(Op::SumMake, 1, 0, arm, layout), Instruction::new(Op::Ret, 1, 1, 0, 0)],
        pool: vec![], handlers: vec![],
    };
    for ok in [SumPayload::OwnedStr, SumPayload::OwnedBytes] {
        for err in [SumPayload::OwnedStr, SumPayload::OwnedBytes] {
            let layout = InlineSum::Result(ok, err);
            let code = layout.code();
            assert_eq!(InlineSum::from_result_types(&ok.ty(), &err.ty()), Some(layout));
            assert_eq!(InlineSum::from_code(code), Some(layout));
            for arm in [0, 1] {
                verify_unit(&[make(code, arm, RegType::Ref)], &ctx).unwrap();
                assert!(matches!(verify_unit(&[make(code, arm, RegType::I32)], &ctx), Err(BytecodeError::TypeMismatch { .. })));
            }
            assert!(matches!(verify_unit(&[make(code, 2, RegType::Ref)], &ctx), Err(BytecodeError::BadTag(_))));
        }
    }
    assert!(matches!(verify_unit(&[make(255, 0, RegType::Ref)], &ctx), Err(BytecodeError::BadTag(_))));
    let bad_float_owned = InlineSum::Result(SumPayload::Float(wang_core::types::FloatTy::F32), SumPayload::OwnedStr).code();
    assert!(matches!(verify_unit(&[make(bad_float_owned, 0, RegType::Ref)], &ctx), Err(BytecodeError::BadTag(_))));
}
