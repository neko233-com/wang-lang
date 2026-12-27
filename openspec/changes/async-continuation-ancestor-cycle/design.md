## Design

- VM: in `ExprKind::Await` resume delivery for `Inputs::AwaitOutcome`, `ResumeJoin::Cycle` constructs a runtime error, assigns `captured_task_panic = self.capture_task_panic(message)` and returns with `E_TASK_PANIC` diagnostic code so scheduler suppresses extra stderr printing while the standard panic message is emitted once and the task fails.
- AOT: the `ready_await` Cycle branch calls `emit_checked_task_failure` before `emit_fail`/trap; in fallible task frames this records the panic and branches to the task exit edge, matching VM output and avoiding process exit.
- Fixture: `ResumableTaskScope.wang` keeps a separate synchronous `ancestor_sync_parent` using `own.Join()` to assert false; `constrained` migrates its final wait to `await ancestor` outcome match, with `exercise_ancestor` asserting parent/child failure and empty answer.
