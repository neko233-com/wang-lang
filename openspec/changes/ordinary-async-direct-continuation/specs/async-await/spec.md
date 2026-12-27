## ADDED Requirements

### Requirement: Ordinary direct async calls reuse proven nonblocking continuations
A direct call to a top-level `void async fn` whose body passes the bounded continuation proof and whose direct-call captures are all checked pure locals or scalar literals MUST automatically execute on the nonblocking continuation scheduler (VM and native AOT), without requiring explicit `Task.LaunchResumable`. Calls with impure captures or unproven bodies MUST retain the ordinary async task path.

#### Scenario: Direct fixture launches preserve observations
- **WHEN** continuation fixtures call their proven workers directly instead of `Task.LaunchResumable`
- **THEN** the VM and hosted native outputs/stderr, cancellation, failure, nested child launch, capacity drain and retirement behavior remain identical across the parity suite.
- **AND** Scope, cancellation, failure, capacity and drain behavior MUST match the existing continuation contract.

#### Scenario: Impure or unproven calls stay ordinary
- **WHEN** a direct async call passes a computed/impure capture or targets a body without a continuation proof
- **THEN** no continuation plan is registered and the call runs on the ordinary async task path.
