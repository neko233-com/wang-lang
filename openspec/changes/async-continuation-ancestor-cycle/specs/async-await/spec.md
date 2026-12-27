## ADDED Requirements

### Requirement: Ancestor await refusal parity and zero legacy fixture awaits
A proven continuation that executes ordinary `await ancestor` MUST fail its task with the explicit diagnostic message `awaiting an ancestor Task is not allowed`, without fabricating Ready/Cancelled/Failed and without terminating the process in a fallible task. Synchronous `Join()` on an identified ancestor MUST continue to return `false`.

#### Scenario: Ancestor cycle VM/AOT parity
- **WHEN** `ResumableTaskScope.wang` runs the sync ancestor Join control and the new await ancestor refusal scenario on VM and hosted native
- **THEN** `own.Join()` delivers false with `ancestor join delivered false`; `await ancestor` causes child/parent task failure with identical stderr `wang: task panic: awaiting an ancestor Task is not allowed`, empty answer, and process exit 0.

#### Scenario: Support fixtures use ordinary await
- **WHEN** the 30 support fixtures are audited
- **THEN** all await sites MUST use ordinary `await task` and three-state `TaskOutcome` matching. Legacy boolean await syntax remains only as public API.
