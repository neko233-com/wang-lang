## ADDED Requirements

### Requirement: Ordinary int32 async calls and TaskOutcome<int32>
A direct call to a top-level `async fn` returning `int32` MUST evaluate arguments left-to-right once, queue execution attached to the current scope and return an inferred `Task<int32>`. Awaiting that task inside an async context MUST wait for the terminal state and deliver a nominal `TaskOutcome<int32>` with exhaustive variants `TaskOutcome.Ready(v)` (or `Ready(_)`), `TaskOutcome.Cancelled()`, and `TaskOutcome.Failed()`. VM, WBC, and native AOT MUST agree on success payload, cancellation and failure; invalid, shadowing, non-exhaustive or payload-arity-mismatched patterns MUST be rejected.

#### Scenario: Ready value, cancelled and failed int32 tasks
- **WHEN** int32 async workers are launched directly, awaited successfully, cancelled while gated, or panic
- **THEN** `TaskOutcome.Ready(v)` delivers the exact int32 return value, `Cancelled()` and `Failed()` match their terminal states across VM, WBC and native AOT, and parent task aggregation follows `Failed > Cancel > Completed`.

#### Scenario: Invalid int32 outcome patterns
- **WHEN** an int32 `Ready` pattern omits its binding, uses a non-identifier, has extra arguments or shadows a visible local, or a unit task `Ready` receives a payload
- **THEN** checking rejects with `E_TASK_OUTCOME_PATTERN`, and missing variants reject with `E_MATCH_MISSING`.
