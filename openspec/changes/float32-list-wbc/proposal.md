## Why

`List<float32>` failed WBC lowering because scalar register IR collapsed float32 elements to kind F64 while value/get paths kept kind F32, so scalar sequence builtins rejected the register kinds.

## Changes

- Preserve an `ElemOps::F32` kind while routing to existing f64 sequence builtins.
- Relax only scalar-sequence F64 builtin kind checks to accept F32/F64 private carriers.
- Add VM/WBC/native float32 list/read-only tests.

## Impact

Restores basic `List<float32>`/`[float32]` literal and query lowering across all backends; ABI/archive formats unchanged; scalar list mutators and loop float accumulators remain explicit gaps.
