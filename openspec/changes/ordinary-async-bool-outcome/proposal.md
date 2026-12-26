## Why

After the unit and int32 `TaskOutcome` slices, bool-returning ordinary async functions still executed synchronously and `await` returned the inner bool. The next value-type slice in the migration order is `Task<bool>`/`TaskOutcome<bool>`.

## What Changes

- Make direct calls to top-level bool `async fn` queue on the current scope and return inferred `Task<bool>`.
- Make `await task` on `Task<bool>` deliver nominal `TaskOutcome<bool>` with exhaustive `Ready(v)`/`Ready(_)`, `Cancelled()` and `Failed()` patterns; reject missing/extra/non-identifier bindings, local shadowing, wrong binding lane types and non-exhaustive matches.
- Store and project bool results across VM, WBC and native AOT (`TaskValue::Bool`, `BUILTIN_TASK_AWAIT_OUTCOME_BOOL` 609, AOT i8→i64 result storage).
- Add VM/WBC/native parity and rejection tests; migrate affected doc claims. No compatibility fallback.

## Impact

Breaking: direct calls to top-level bool `async fn` no longer return bool synchronously, and `await` delivers `TaskOutcome<bool>` instead of bool. Other value types, general non-blocking state machines and the 29 continuation fixtures remain future work. No archive/ABI version change.
