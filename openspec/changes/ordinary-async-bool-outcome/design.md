## Design

- Checker: `direct_call_result` returns `AsyncTask(bool)` for top-level bool async functions; `await` on `AsyncTask(payload)` already returns `task_outcome_type(payload)` (`$taskoutcome:bool`). Pattern parsing maps payload `bool` to `PayloadLane::Bool` with single identifier/`_` binding and shadow rejection; `PayloadCase` stores the bool lane and tags Ready as `1<<32 | bool`, Cancelled `2<<32`, Failed `3<<32`.
- VM: scheduler captures `TaskValue::Bool` from the bool async body return; `task_await_outcome_bool` projects only terminal Completed results.
- WBC: new `BUILTIN_TASK_AWAIT_OUTCOME_BOOL` (609) with `R -> I64` signature and bool payload encoding; scalar register lowering selects it for `AsyncTask(Bool)`.
- Native AOT: bool thunk result is converted from I8 to I64 and stored via `wang_task_store_result`; await outcome masks bit 0 and builds the Ready word. Async bool workers use fallible task frames.
