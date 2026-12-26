## ADDED Requirements

### Requirement: Ordinary bool async calls and TaskOutcome<bool>
A direct call to a top-level `async fn` returning `bool` MUST evaluate arguments left-to-right once, queue execution attached to the current scope and return an inferred `Task<bool>`. Awaiting that task inside an async context MUST wait for the terminal state and deliver a nominal `TaskOutcome<bool>` with exhaustive variants `TaskOutcome.Ready(v)` (or `Ready(_)`, binding type `bool`), `TaskOutcome.Cancelled()`, and `TaskOutcome.Failed()`. VM, WBC and native AOT MUST agree on true/false payloads, cancellation and failure, with the same parent task aggregation. Invalid, shadowing, lane-type-mismatched, non-exhaustive or payload-arity-mismatched patterns MUST be rejected.

#### Scenario: True, false, cancelled and failed bool tasks
- **WHEN** bool async workers are launched directly, awaited for true and false results, cancelled while gated, or panic
- **THEN** `TaskOutcome.Ready(v)` delivers the exact bool value, `Cancelled()` and `Failed()` match their terminal states across VM, WBC and native AOT.

#### Scenario: Invalid bool outcome patterns
- **WHEN** a bool `Ready` pattern omits its binding, uses a non-identifier or extra arguments, shadows a visible local, or binds into an `int32` context
- **THEN** checking rejects with `E_TASK_OUTCOME_PATTERN`/type mismatch, and missing variants reject with `E_MATCH_MISSING`.
