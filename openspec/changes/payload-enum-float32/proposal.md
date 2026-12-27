## Why

Named payload enums supported bool and 1/8/16/32-bit integer lanes but rejected `float32`, leaving an unnecessary gap for exact binary32 tagged values even though the enclosing word has a free low 32-bit lane and the language already defines canonical binary32 bit semantics.

## What Changes

- Add `PayloadLane::Float32` with low-32-bit mask, exact bit encoding/decoding through `f32` bits, canonical NaN normalization matching `Math.Float32FromBits`/`Math.Float32ToBits`, and payload binding type `float32`.
- Allow `Case(float32)` in payload enum declarations; continue rejecting int64/uint64/float64/string lanes.
- Lower WBC payload pack/extract for float32 inputs using existing `BUILTIN_FLOAT32_TO_BITS`/`BUILTIN_FLOAT32_FROM_BITS` and a dedicated I32 temp register; canonicalize WBC float32 bits builtins to match VM/AOT NaN behavior.
- Lower Cranelift AOT payload constructor/pattern binding for float32 via fdemote/bitcast/uextend and ireduce/bitcast/fpromote.
- Add VM/native/WBC fixture covering +0/-0, subnormals, max finite, infinities and canonical NaN.

## Impact

Additive payload lane; existing integer/bool/unit payload enums and word layout unchanged. No ABI/container/layout change. float64 and 64-bit integer lanes remain unsupported because the tagged word only carries 32 payload bits.
