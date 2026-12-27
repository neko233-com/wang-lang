## Design

- `PayloadLane::Float32` returns `Type::Float(FloatTy::F32)` and mask `0xffff_ffff`; `PayloadCase::encode` stores `(value as f32).to_bits()` and `payload` returns `f64::from(f32::from_bits(bits))`.
- `checker/payload_enum.rs` accepts the `float32` signature name; diagnostics list all lanes. `patterns.rs` includes Float32 among payload-binding lanes.
- Scalar register verifier maps `Kind::Float(F32)` to lane bits 32. WBC lowering adds a fifth payload temporary (`payload_tmp+4`, I32) so pack uses `FLOAT32_TO_BITS` + widen/mask/or and extract uses mask + truncate + `FLOAT32_FROM_BITS` without type-lattice conflicts.
- WBC `BUILTIN_FLOAT32_TO_BITS`/`FROM_BITS` now call shared `numeric_f32_bits`/`numeric_f32_value`, preserving VM/AOT NaN canonicalization.
- AOT constructor fdemotes F64 carrier to F32, bitcasts to I32, zero-extends into the tagged I64 word; pattern binding reduces to I32, bitcasts to F32, promotes to F64 carrier.
