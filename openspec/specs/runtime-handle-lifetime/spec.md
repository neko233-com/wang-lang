# runtime-handle-lifetime Specification

## Purpose
Bound resource retention without invalidating task or channel observers.

## Requirements

### Requirement: Safe execution-domain retirement

Each supported backend MUST release non-escaping ordinary task and channel storage at a proven last-use or domain-drain boundary. It MUST retain live aliases and unread payloads. Releasing a handle MUST NOT cancel an unfinished worker.

#### Scenario: Closed channel still carries an element

- **WHEN** a sender closes a channel after a successful send
- **THEN** the receiver can drain the accepted element exactly once before storage retirement

#### Scenario: Execution domain drains

- **WHEN** a workload repeats local tasks and channels, then relinquishes the last observer and drains the execution domain
- **THEN** no abandoned registry entry or live backing buffer is required to preserve the result

### Requirement: Typed linked-child proof

The private Win64 fixture MUST validate the typed outcome of a single checked child and execute the addition only for the Ready payload.

#### Scenario: Terminal handoff

- **WHEN** the parent receives the retired child's ready value
- **THEN** the checked int32 suffix runs once and parent resources drain

#### Scenario: Failure, cancellation or rejection

- **WHEN** a child does not produce a usable value
- **THEN** the suffix is skipped and no observer or linked allocation outlives the proven scope

### Requirement: Windows hosted output paths
MSVC batch invocation MUST accept forward slashes in relative output directories.

#### Scenario: Relative directory
- **WHEN** a Windows hosted build uses a relative output directory with a slash
- **THEN** cmd receives a Windows batch path without interpreting it as an option
