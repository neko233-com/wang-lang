## Why

Ordinary `async fn` direct calls already returned `Task<T>`/`TaskOutcome<T>` for unit, bool and narrow/int32 integers, while `float32` remained on the legacy synchronous direct-call path even though the tagged TaskOutcome word has a free 32-bit lane and exact binary32 payload lanes are now supported.

## What Changes

- Treat top-level `async fn ... -> float32` direct calls as `Task<float32>` and `await` as nominal `TaskOutcome<float32>`; accept `TaskOutcome.Ready(v)` binding type `float32` with the existing pattern/shadowing/exhaustiveness checks.
- Add append-only WBC builtin 623 `BUILTIN_TASK_AWAIT_OUTCOME_FLOAT32` carrying canonical low-32 binary32 bits; classify it in `task/cancel`.
- VM scheduler captures float32 async results as canonical f32 bits; interpreter awaits through the shared payload lane; AOT task thunk stores f32 bits and await masks low 32 bits; mark float32 async workers as fallible task frames so Panic yields Failed.
- Add VM/native/WBC fixture covering ±0, subnormal, canonical NaN, cancellation, failure and direct-expression await.

## Impact

Additive async result lane; existing unit/bool/integer TaskOutcome payload words and scheduling are unchanged. No ABI/container change; append-only builtin 623. Other return types (int64/uint64/float64/string/objects) remain on the old path.
