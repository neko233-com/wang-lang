## Design

- Types/checker: add `Type::AsyncTask(Box<Type>)` for inferred ordinary async task results; `direct_call_result` returns `AsyncTask(int32)` for top-level int32 async functions. `await` on `AsyncTask(payload)` returns `task_outcome_type(payload)`; `TaskOutcome` pattern parsing accepts `$taskoutcome:void` (unit) and `$taskoutcome:int32` (single identifier/`_` binding, no shadowing).
- IR/lowering: `Compute::AwaitOutcome`/`Inputs::AwaitOutcome` cover `AsyncTask`; scalar register lowering selects `BUILTIN_TASK_AWAIT_OUTCOME_I32` (608) for int32 payloads and encodes `(1<<32)|u32` for Ready, `2<<32` Cancelled, `3<<32` Failed.
- VM: scheduler `TaskFinishGuard` stores `TaskValue::I32` captured from the async function return; `task_await_outcome_i32` reads the frozen result only for terminal Completed.
- WBC: hosted `WbcTask` tracks parent/children, aggregates `Failed > Cancel > Completed`, waits for children before terminal publication, inherits ancestor cancellation, and returns the int32 result from join/await.
- Native AOT: `wang_task_store_result`/`wang_task_result` store the int32 return on the task record; `emit_task_spawn` stores it for int32 tasks, await outcome builds Ready payload; async int32 workers are fallible task frames.
