## Design

- `ScalarRegisterOp::TaskLaunch` carries `resumable`; direct async calls and `Task.LaunchResumable` set it. `hybrid/lower.rs` encodes `TaskLaunchAsync` (111).
- `WbcSuspend`/`WbcResumeFrame` store `pc`, target task id, per-register `Scalar`/`RawHandle`/`Shared(index)` entries and a deduplicated `Vec<SendValue>`. Suspension calls `HostHandleTable::take` and `SendValue::take_value` to transfer Arc/token ownership without adding counts; resume inserts each shared value once and resolves duplicate registers to the same new handle.
- Only value-safe host handles (scalars, strings, Arc, cancellation tokens) can be captured; unsupported live handles keep the existing safe non-suspending path. Registers holding process channel/task/cancel handles stay raw.
- A single resumer thread scans pending suspended tasks, refreshes deadlines, cancels tasks whose cancellation flag is set, then spawns a resume thread for tasks whose target is terminal. `Task.Cancel` drops a suspended frame synchronously and finalizes, so captures/Arc counts are observable immediately.
- `spawn_wbc_task_with` counts pending resumable tasks; at 256 it inserts a failed terminal task without spawning or retaining captures. `TaskLaunchAsync` only stores the resumer for resumable tasks.
- `drain_wbc_tasks` waits for all pending root tasks and fails non-timer unstarted tasks, called by the CLI after a successful WBC main export.
- `join_wbc_task` returns a `Cycle` signal for ancestor/self targets: `Join` returns false, `CancelAndJoin`/`JoinAll` treat it as non-completed, and await builtins raise the exact VM panic message. Task body errors are printed once by `store_wbc_task_body` unless cancellation won.
