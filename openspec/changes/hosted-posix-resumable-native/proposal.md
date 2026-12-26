## Why

`Task.LaunchResumable` native continuation execution was restricted to Windows x64 MSVC even though the hosted `runtime.c` already implements the same `WResume` dormant/ready pool, `wang_task_spawn_resumable` validation and continuation delivery. Local macOS/Linux hosts could only run bounded state-machine continuations in the VM, blocking cross-platform async parity evidence.

## What Changes

- Allow native AOT `Task.LaunchResumable` on the local hosted Unix target (macOS, Linux glibc) where target == host, using the existing `WResume` runtime and emitted `wang_resume_thunk_*` code; keep cross-target and Linux musl builds explicitly rejected.
- Extend `resumable_task_parity::verify_case` to build and execute the same fixture natively on hosted Unix hosts, comparing stdout/stderr with the VM for joins, failures, cancellation, scopes, branches, loops, capacity/drain and races.
- Keep `Task.AfterMs`, plugins/hot restrictions, Channel.Select Windows-only gates and all existing VM/Win64 semantics unchanged.

## Impact

Platform admission for an existing native async state-machine path plus parity test coverage. No language syntax, IR, archive, VM, or Windows ABI changes; cross builds and musl remain explicit errors.
