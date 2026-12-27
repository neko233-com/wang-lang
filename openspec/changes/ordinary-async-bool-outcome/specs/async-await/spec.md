## ADDED Requirements

### Requirement: Ordinary bool async calls and TaskOutcome<bool>
A direct call to a top-level `async fn` returning `bool` MUST evaluate arguments left-to-right once, queue execution attached to the current scope and return an inferred `Task<bool>`. Awaiting that task inside an async context MUST wait for the terminal state and deliver a nominal `TaskOutcome<bool>` with exhaustive variants `TaskOutcome.Ready(v)` (or `Ready(_)`, binding type `bool`), `TaskOutcome.Cancelled()`, and `TaskOutcome.Failed()`.

#### Scenario: True, false, cancelled and failed bool tasks
- **WHEN** bool async workers are launched directly, awaited for true and false results, cancelled while gated, or panic
- **THEN** VM, WBC and native AOT MUST agree on the exact true/false payload of `TaskOutcome.Ready(v)`, the `Cancelled()` and `Failed()` terminal states and parent task aggregation.

#### Scenario: Invalid bool outcome patterns
- **WHEN** a bool `Ready` pattern omits its binding, uses a non-identifier or extra arguments, shadows a visible local, or binds into an `int32` context
- **THEN** the checker MUST reject invalid patterns, shadowing and payload arity errors with `E_TASK_OUTCOME_PATTERN`, lane-type mismatches with a type diagnostic, and non-exhaustive matches with `E_MATCH_MISSING`.
