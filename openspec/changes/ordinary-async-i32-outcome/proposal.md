## Why

The unit async cutover established `Task`/`TaskOutcome<void>`, but value-returning async functions still executed synchronously and `await` returned the inner value directly. The next required slice is ordinary top-level `async fn` returning `int32`, which must queue as `Task<int32>` and deliver a nominal `TaskOutcome<int32>` from `await`.

## What Changes

- Make direct calls to top-level `async fn` returning `int32` evaluate arguments once, queue on the current scope and return inferred `Task<int32>`.
- Make `await task` on `Task<int32>` deliver `TaskOutcome<int32>` with exhaustive `Ready(v)`/`Ready(_)`, `Cancelled()` and `Failed()` patterns; reject missing/extra/non-identifier payload bindings, local shadowing and non-exhaustive matches.
- Store and project int32 results across VM, WBC and native AOT (`TaskValue::I32`, `BUILTIN_TASK_AWAIT_OUTCOME_I32` 608, AOT task result runtime).
- Align WBC hosted task scope aggregation (parent/child counts, `Failed > Cancel > Completed`, wait for children, inherited cancellation) with VM/AOT.
- Migrate affected async-view, result-contract, IR and fixture tests from transparent await to explicit outcome matching. Do not add compatibility fallbacks.

## Impact

Breaking: direct calls to top-level int32 `async fn` no longer return `int32` synchronously, and `await` delivers `TaskOutcome<int32>` instead of `int32`. Other value types, general non-blocking state machines and the 29 continuation fixtures remain future work. No archive/ABI version change.
