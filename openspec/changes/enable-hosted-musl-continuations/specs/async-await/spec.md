## MODIFIED Requirements

### Requirement: R8-resumable-task-join — Experimental bounded continuation

`Task.LaunchResumable` SHALL accept a named nongeneric async Wang worker returning void, with a checked Task join in its first local binding. R9/R10 extend the same bounded mode to other sequential top-level suspensions. Its frame SHALL have at most four proven slots (including only the awaited Task); scalar and approved handle captures SHALL be validated and owned before registration. R11 specifies how the experimental launch attaches to an existing scope.

#### Scenario: Ready result is injected into the checked continuation

- **WHEN** a newly registered frame awaits a task in the same runtime
- **THEN** a pending frame SHALL consume no worker and the terminal result SHALL schedule its checked continuation once with true for success or false for cancellation or failure without re-running Join

#### Scenario: Direct cancellation and capacity reclamation

- **WHEN** direct cancellation claims a frame before readiness
- **THEN** the body SHALL not execute and captures SHALL be released before terminal publication. Program exit SHALL drain all admitted frames and the 257th simultaneous in-flight frame SHALL fail without executing its body.

#### Scenario: Unproved code or unsupported host

- **WHEN** captures, control flow or the runtime cannot support this experiment
- **THEN** the checker or target SHALL reject the use explicitly, with no blocking fallback. WebAssembly and hot reload remain unsupported.

#### Scenario: Static Linux host and cross targets

- **WHEN** the native triple equals the compiler host, including Linux musl
- **THEN** the hosted runtime uses the same bounded continuation scheduler. Cancellation and successful completion must match VM output.
- **WHEN** host and target triples differ
- **THEN** only the Windows x64 MSVC route is admitted. A different architecture or libc on Linux is a cross target. The independent restrictions on `Task.AfterMs` and `Channel.Select` remain in force.
