## Design

- Checker: `direct_call_result` returns `Type::Task` for free void async functions; `Await` on `Type::Task` returns synthetic nominal payload-enum key `$taskoutcome:void`. Pattern checking accepts only `TaskOutcome.Ready()/Cancelled()/Failed()` with exhaustive coverage.
- IR: `Compute`/`Inputs` gain `AwaitOutcome` (opcode `await.outcome`). Scalar register lowering emits `BUILTIN_TASK_AWAIT_OUTCOME` (607) with `Kind::PayloadEnum` result; VM/WBC/AOT encode tag words `((ordinal+1) << 32)` matching payload cases.
- Execution: VM direct unit async calls go through `launch_task(..., scoped=true, fallible=true)`; WBC lowers to `Op::FnRef` + `Op::TaskLaunch`; AOT emits `TaskLaunch::Fallible`; await waits target terminal state and maps Completed/Cancelled/Failed to ordinals 0/1/2. AOT async worker functions are marked `fallible_task_frame` so Panic records task failure.
