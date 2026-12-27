## Why

The last legacy fixture await for an ancestor (`await ancestor.Await()`) was retained as a boolean control returning false, while a new ordinary `await ancestor` on a proven continuation must be explicitly refused rather than fabricating Ready/Cancelled/Failed or terminating the process. VM and native AOT also need identical refusal diagnostics and task-failure semantics.

## What Changes

- VM continuation Armed `Cycle` delivery records a task panic (`capture_task_panic`) and returns `E_TASK_PANIC` instead of an untagged runtime error, matching AOT task-panic output and keeping the process alive.
- AOT continuation `Cycle` outcome path records the checked task failure before fail/trap, so a fallible task marks failure and returns instead of exiting the process.
- Migrate the final `ResumableTaskScope.wang` `await ancestor.Await()` to `let wait_outcome = await ancestor;` + `TaskOutcome` projection, retain an independent synchronous `own.Join()` false assertion, and assert the new await ancestor task fails without an answer.
- Update resumable parity expected outputs and add/retain ancestor refusal coverage.

## Impact

All 111 fixture awaits across 30 support files now use `await task`/`TaskOutcome`; legacy boolean await syntax remains only as explicit public API. Awaiting an ancestor inside a proven continuation now predictably fails the task with identical VM/AOT panic diagnostics. WBC nonblocking continuation and general arbitrary state machines remain future work.
