## Design

- `hybrid/vm.rs::abi_type_to_reg` now returns `RegType::I32` for `AbiScalar::I8/I16/I32/U8/U16/U32`.
- `hybrid/vm.rs::type_ref_to_reg` now returns `RegType::I32` for `TypeRef::I8/I16/I32/U8/U16/U32` while `I64/U64` remain `I64`.
- `host_field_to_bc` already converts `HostValue::Int` to `BcValue::I32` for `RegType::I32`; write/read normalization stays driven by scalar register `WrapI32` lowering.
