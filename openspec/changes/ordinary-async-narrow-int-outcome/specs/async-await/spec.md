## ADDED Requirements

### Requirement: Ordinary narrow-integer async calls and TaskOutcome
A direct call to a top-level `async fn` returning `int8`, `int16`, `uint8`, `uint16` or `uint32` MUST evaluate arguments left-to-right once, queue attached to the current scope and return inferred `Task<T>`. Awaiting it MUST deliver a nominal `TaskOutcome<T>` with exhaustive `TaskOutcome.Ready(v)` (or `Ready(_)`, binding type exactly `T`), `TaskOutcome.Cancelled()` and `TaskOutcome.Failed()`. VM, WBC and native AOT MUST agree on boundary values, signedness, cancellation and failure. Wrong binding lane types, shadowing, payload arity errors, unknown cases and non-exhaustive matches MUST be rejected.

#### Scenario: Boundary values across all narrow lanes
- **WHEN** int8 `-128`, int16 `-1`, uint8 `255`, uint16 `65535` and uint32 `4294967295` async workers are awaited, plus cancelling/failing narrow workers
- **THEN** `TaskOutcome.Ready(v)` delivers exact signed/unsigned values across VM, WBC and native AOT, and cancellation/failure match their terminal states.

#### Scenario: Invalid narrow outcome patterns
- **WHEN** `Ready` omits its binding, uses a non-identifier or extra arguments, shadows a local, or binds into a wrong type
- **THEN** checking rejects with `E_TASK_OUTCOME_PATTERN` or type mismatch, and missing variants reject with `E_MATCH_MISSING`.
