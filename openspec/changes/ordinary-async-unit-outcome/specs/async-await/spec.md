## ADDED Requirements

### Requirement: Ordinary unit async calls and TaskOutcome
A direct call to a top-level `async fn` returning `void` MUST evaluate arguments left-to-right once, queue execution attached to the current scope (root when none), and return a `Task` handle instead of running inline. Awaiting that `Task` inside an async context MUST wait for the target terminal state and deliver a nominal `TaskOutcome<void>` with exactly three exhaustive variants: `Ready()`, `Cancelled()`, and `Failed()`. VM, WBC, and native AOT MUST agree on success, cancellation, and failure outcomes; invalid/non-exhaustive patterns MUST be rejected.

#### Scenario: Ready, cancelled and failed unit async tasks
- **WHEN** a unit async worker is launched directly, awaited, then a gated task is cancelled before completion, and a panicking async worker is awaited
- **THEN** outcomes match `TaskOutcome.Ready()`, `TaskOutcome.Cancelled()`, and `TaskOutcome.Failed()` respectively across VM, WBC, and native AOT.

#### Scenario: Invalid outcome patterns
- **WHEN** a `TaskOutcome` match omits a variant, passes a payload argument to a unit variant, names an unknown variant, or constructs `TaskOutcome` outside a pattern
- **THEN** checking rejects with explicit diagnostics.
