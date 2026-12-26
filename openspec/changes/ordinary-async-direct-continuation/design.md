## Design

- Checker: capture eligible direct calls during checking; after checking group by target, skip groups with any non-pure capture, and prove `ContinuationPlan::check` for otherwise eligible unit async workers. Successful fresh plans insert into `project.resumable_tasks` and add a scoped failure root; direct call expr IDs are exempt from continuation-only entry diagnostics. Existing `Task.LaunchResumable` behavior is unchanged.
- VM: in `CallTarget::Function` when an async direct call resolves to a worker with a continuation plan and void return, call `launch_resumable` with evaluated arguments instead of `launch_task` (non-wasm); otherwise existing async launch remains.
- Native AOT: direct async calls with a continuation plan call `emit_resume_launch_key`, sharing `emit_resume_launch` capture coercion/retain/validation and `task_spawn_resumable` with launch-syntax calls.
- `scoped_failure`: continuation `Scan` allows a direct call to an async worker with a proved continuation plan when running inside a continuation root, validating pure captures and arity; other async calls still reject.
- Fixtures: mechanical rewrite of one-line `Task.LaunchResumable(worker, captures...)` into `worker(captures...)`; outputs/stderr assertions in `resumable_task_parity` stay unchanged.
