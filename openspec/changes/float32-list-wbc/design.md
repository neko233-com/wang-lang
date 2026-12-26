## Design

- `ElemOps::of` maps `Kind::Float(F32)` to `ElemOps::F32`, keeping `kind() -> Float(F32)` while `push/pop/get/set/insert/contains` still select existing `*_F64` builtins.
- `verify.rs::builtin_kind_compatible` allows `Float(F32)`/`Float(F64)` interchange only for scalar sequence F64 builtins (`SEQ_*_F64`), not global verifier compatibility.
- `lower.rs` query routing includes F32 in the F64 arms; runtime WBC f64 carrier holds exact promoted f32 values.
