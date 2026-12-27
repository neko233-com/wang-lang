## Why

WBC scalar register lowering only covered basic list queries/insertion/pop and rejected compound `float32` assignments. `List<T>.AddRange/Fill/Truncate/Swap/Reverse/Remove/RemoveAt/RemoveValue` and `float32` `+=`/loops failed WBC build even though VM/native supported them.

## What Changes

- Add append-only typed builtins 624–635 for scalar `Fill`, `RemoveValue` and `RemoveAt` (i32/i64/f64/bool); reuse 585–594 sequence mutation builtins for `AddRange`/`Truncate`/`Swap`/`Reverse`/`RemoveValue` where signatures are element-independent.
- Lower `Remove`/`RemoveAt`/`AddRange`/`Fill`/`Truncate`/`Swap`/`Reverse`/`RemoveValue` for all scalar and reference element kinds; runtime handles array/list values and bounds rejection.
- Accept `float32` arithmetic in scalar-register `Op::Binary` and emit `BUILTIN_F32_ADD/SUB/MUL/DIV` with scratch operands so compound assignments and expressions round every step in binary32.
- Add VM/native/WBC fixture covering all scalar element kinds, wrapping, loop accumulation, field/index compound assignments and out-of-bounds rejection.

## Impact

Closes documented WBC scalar list mutation and float32 loop accumulation gaps; append-only builtin IDs 624–635 and no ABI/container format change. VM/native behavior is unchanged.
