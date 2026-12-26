## ADDED Requirements

### Requirement: Continuation await delivery of TaskOutcome
Inside a proven bounded continuation, `await task` on a unit `Task` MUST deliver nominal `TaskOutcome<void>` with `Completed -> Ready()`, `Cancelled -> Cancelled()`, `Failed -> Failed()`, and MUST refuse awaiting an ancestor task rather than fabricating an outcome. Legacy `await task.Join()`/`Await()` boolean sites remain supported but are not used by migrated fixture workers except the explicit ancestor control.

#### Scenario: Fixture workers await TaskOutcome
- **WHEN** the continuation fixtures run after their waits use `let outcome = await task;` and exhaustive three-state bool projection
- **THEN** VM and hosted native output/stderr, cancellation, failure, scope, loops, timers, capacity and retirement observations remain identical across `resumable_task_parity`.

#### Scenario: Ancestor cycle refused
- **WHEN** a proven continuation executes `await ancestor`
- **THEN** VM returns an explicit ancestor-cycle error and no fabricated Ready/Cancelled/Failed outcome is delivered; the legacy boolean control remains isolated.
