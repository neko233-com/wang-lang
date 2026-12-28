## ADDED Requirements

### Requirement: Source VM resource handle lifetime
The source VM MUST retain a Channel or Task while a reachable local alias, queue payload or worker capture owns it. It MUST unlink unreachable acyclic Channel slots after the final owner is dropped. It MUST unlink ordinary published Task slots only after both terminal publication and final observer release, in either order.

#### Scenario: A queued channel survives close
- **WHEN** a queued channel handle is the last observer and the channel has already closed
- **THEN** its receiver can still drain the queue and observe closure, with the slot released after the last observer leaves

#### Scenario: Running producer outlives its observer
- **WHEN** a worker has not yet published a terminal state and the last observable Task is dropped
- **THEN** producer completion and any child/parent transitions finish first and the matching dead slot retires exactly once

#### Scenario: Refused transfer
- **WHEN** a send is rejected by a full or closed queue
- **THEN** the receiver gains no observer and the rejected capture cannot prevent retirement

### Requirement: Source VM worker compensation
The source VM MUST compensate actual concurrent worker blocking and reuse idle compensation capacity across sequential waits. Cancellation and errors MUST release each blocking registration.

#### Scenario: Sequential receive and nested join
- **WHEN** a worker repeatedly waits for a channel and a single-worker parent waits for its queued child
- **THEN** the child can make progress and sequentially blocking workers reuse the pool high-water mark
