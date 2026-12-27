## Design

- `hybrid/build.rs::global_reg_code` maps I8/I16/U8/U16/F32 to codes 4/5/6/7/8; `hybrid/vm.rs::global_reg_type` maps codes 4..7 to I32 and 8 to F64; `hybrid/program.rs` accepts 0..=8.
- `ir/register/lower.rs` adds `coerce_global_widen` (same-signedness, non-narrowing integer cast) used for Res::Global and local initialization from a global; general `coerce_kind` contract is preserved so mixed-width arithmetic/contextual negation remain in the structured tier as tested by `scalar_register_vm`.
- Hot reload `copy_hot_from` compares reg_type codes, so i8→i16 now rejects explicitly rather than copying the scalar bits.
