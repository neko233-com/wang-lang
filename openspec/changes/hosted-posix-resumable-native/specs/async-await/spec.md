## MODIFIED Requirements

### Requirement: R8-resumable-task-join — Explicitly started first Task Join suspension
`Task.LaunchResumable` native execution MUST be admitted on Windows x64 MSVC and on the local hosted Unix target (macOS or Linux glibc where the AOT target equals the host), using `runtime.c`'s `WResume` scheduler and emitted resume thunks. VM execution remains available. Cross targets, Linux musl native builds and WebAssembly MUST remain explicit errors; `Task.AfterMs` remains restricted to the default self-linked Windows x64 MSVC route. Bounded joins, scopes, failures, cancellation, conditionals, counted loops and drain MUST match VM stdout/stderr in native parity tests on hosted Unix.

#### Scenario: Hosted native continuation parity
- **WHEN** a checked `ResumableTaskJoin`/scope/branch/loop fixture is built with `build-bin --no-plugins` on a local macOS or Linux-glibc host and run
- **THEN** it reuses `WResume` dormant frames without occupying workers and produces the same stdout/stderr/exit as the VM.

#### Scenario: Unsupported resumable target stays explicit
- **WHEN** a resumable fixture is built for cross-target Linux musl or WebAssembly, or asks for hosted `Task.AfterMs`
- **THEN** the build fails before emitting an executable with the existing explicit target/hosted diagnostics.
