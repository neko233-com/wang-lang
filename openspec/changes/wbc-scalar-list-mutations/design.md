## Design

- `hybrid/bytecode.rs` defines `BUILTIN_SEQ_FILL_{I32,I64,F64,BOOL}`, `BUILTIN_SEQ_REMOVE_VALUE_*`, `BUILTIN_SEQ_REMOVE_AT_*` (624–635) with explicit register signatures; `ir/register/verify.rs` mirrors signatures, allows F32/F64 carrier compatibility for the F64 variants and accepts F32 binary arithmetic output.
- `ir/register/lower.rs` dispatches scalar list mutation methods by `ElemOps` (reusing `BUILTIN_SEQ_SUM_*` for ref/sum and element-independent mutations), and `hybrid/vm.rs` implements the typed runtime handlers with VM-identical bounds errors.
- `hybrid/lower.rs` allocates an `[F64, F64]` scratch window for F32 arithmetic `Op::Binary` and emits `CallBuiltin` with `BUILTIN_F32_{ADD,SUB,MUL,DIV}`, preserving per-step binary32 rounding; `ir/register/verify.rs` accepts F32 arithmetic with width `None`.
- `wbc_backend.rs` classifies 624–635 under `seq-mutate` and expands known-builtin coverage checks to 0..=635.
