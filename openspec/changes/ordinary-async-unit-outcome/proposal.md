## Why

Ordinary async functions still executed synchronously and await returned the inner expression type. The first required cutover slice is unit async functions returning void, which must become queued Task handles and whose await must deliver a nominal three-state TaskOutcome.

## What Changes

- Make direct calls to top-level void async functions return `Task`, queueing execution on the current scope in VM/WBC/AOT.
- Make `await task` on unit `Task` deliver `TaskOutcome<void>` with `Ready()`, `Cancelled()`, `Failed()` patterns and exhaustiveness checks.
- Add task outcome execution/lowering across VM, WBC and native AOT, with worker failures recorded as task failure.
- Keep value-returning async signatures and legacy resumable fixture syntax for subsequent migration.

## Impact

Unit async direct calls change from synchronous void to Task, and await over unit Task changes from the old inner-expression behavior to TaskOutcome. Value-returning async functions, typed task payloads, non-blocking general state machines, and the 29 continuation fixtures remain future work.
