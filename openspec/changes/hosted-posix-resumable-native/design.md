## Design

- AOT's existing `uses_resumable_tasks` gate accepts Win64 MSVC as before, plus local hosted non-Windows Unix targets (`target == host`, excluding Linux musl). The hosted `runtime.c` already compiles the `WResume` scheduler functions (`wang_task_spawn_resumable`, `wang_resume_arm/discard/dispatch`, pool workers and cancellation) and the compiler already emits the resume thunk for all targets; only the admission guard blocked POSIX.
- `resumable_task_parity` fixtures without `Task.AfterMs` are built with `build-bin --no-plugins -o native` and run under the bounded test timeout on Unix non-musl hosts; stdout/stderr/exit must equal VM output. Windows continues to run the default self-linked PE path.
- `Task.AfterMs` remains ungated? It keeps its Windows MSVC default self-link gate because hosted runtime has no deadline service implementation; cross-target and musl resumable rejection remain explicit with the same message prefix.
