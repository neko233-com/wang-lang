## Why

The nonblocking continuation engine previously delivered only the legacy boolean Join/Await result. Ordinary `await task` must deliver the nominal three-state `TaskOutcome<void>` inside proven continuation functions, and the 29 continuation fixtures should migrate their worker-awaits to that syntax while keeping the legacy bool API available only for the explicit ancestor/cross-check control.

## What Changes

- Extend `ContinuationPlan` to accept unit `Task` `AwaitOutcome` sites and skip spilling the immediate nominal outcome binding while keeping the scalar bool binding as a spill.
- VM resume delivery maps Completed/Cancelled/Failed to `TaskOutcome<void>` word ordinals and explicitly errors on Cycle (ancestor cycle) without fabricating an outcome.
- Native AOT runtime resume delivery carries terminal codes (0/1/3/4, with 2 retained as release sentinel), updates the resume thunk/ready-await materialization, and preserves legacy bool conversion.
- Migrate 110 fixture await sites to `let outcome = await task;` with exhaustive `TaskOutcome.Ready()/Cancelled()/Failed()` bool projection; retain one legacy ancestor `await ancestor.Await()` control in `ResumableTaskScope.wang` and add explicit new-await ancestor refusal coverage.

## Impact

Continuation workers can now use ordinary `await task` and yield `TaskOutcome<void>` without changing scheduler/worker/scope/capacity behavior. `await ancestor` on a proven continuation is explicitly refused on VM (and AOT trap) instead of returning a fabricated outcome; the one legacy ancestor fixture remains on bool semantics until the ancestor fixture/cross-check is updated. WBC continuation frames and general arbitrary control-flow state machines remain future work. No archive/ABI change.
