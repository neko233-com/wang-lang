## Why

Ordinary async calls currently always launch a blocking worker task. The repository already proves a bounded nonblocking continuation shape for `Task.LaunchResumable`; ordinary direct calls to such proven workers should reuse that scheduler, allowing the 29 continuation fixtures to stop using the old launch API while preserving their suspension, capacity, cancellation and scope observations.

## What Changes

- Checker collects ordinary direct calls to top-level `void async fn` with pure captured arguments, auto-proves `ContinuationPlan` when possible, and registers failure roots/resumable plans without requiring an explicit `Task.LaunchResumable` call.
- VM and native AOT direct-call paths route proven calls through the existing nonblocking `WResume` scheduler; unproven or impure calls fall back to the ordinary async task path.
- `scoped_failure` permits direct child continuation calls inside resumed continuation bodies.
- Migrate 30 support fixture files (the 29 ledger fixtures plus `TaskResumeWorkerRetire.wang`) from `Task.LaunchResumable(worker, args...)` to `worker(args...)` and retain all existing output/cancel/failure/cleanup observations.
- Add explicit direct-continuation VM/WBC/native tests; document that fixture `await ...Join()` to `TaskOutcome` conversion remains pending.

## Impact

Ordinary direct async calls to proven bounded continuation workers become nonblocking without source launcher syntax. Calls with impure captures or unproven bodies retain the existing ordinary async blocking slice. `Task.LaunchResumable` remains available; fixture bodies still use legacy boolean `await ...Join()` until the TaskOutcome continuation delivery slice lands. No archive/ABI change.
