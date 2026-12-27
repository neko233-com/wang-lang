## Why

WBC awaited tasks by blocking a worker thread inside `join_wbc_task`, so nested awaits consumed one OS thread per suspended frame, could not synchronously release cancelled frames, ignored the 256-task resumable capacity, exited before unjoined roots completed, and deadlocked on synchronous/awaited ancestor joins. VM/AOT already enforce non-blocking continuations, three-state outcomes and structured task terminal rules.

## What Changes

- Add WBC `TaskLaunchAsync` opcode (111) emitted for direct async calls and `Task.LaunchResumable`; keep append-only opcode numbering and classify it explicitly in the WBC AOT backend.
- Add generic WBC suspension frames holding `pc`, target task and live registers. Owned heap values are moved out of the host handle table, deduplicated by host handle so aliases/refcounts survive suspension, and moved back without cloning on resume.
- Add a host resume scheduler that wakes suspended frames when the awaited target reaches a terminal state, refreshes `Task.AfterMs` deadlines, processes cancellation synchronously for suspended frames, and resumes on a fresh worker thread.
- Enforce the shared 256 resumable-task capacity by returning an already-failed task handle without retaining captures; drain all root tasks on normal WBC process exit.
- Match VM/native task semantics: synchronous ancestor `Join` returns false, awaited ancestors fail the current task with `wang: task panic: awaiting an ancestor Task is not allowed`, task failures print `wang: task panic: <message>` once, and cancelled tasks do not print panics or execute post-suspension code.

## Impact

WBC async code no longer blocks a worker while suspended; all 27 `resumable_task_parity` fixtures now also run through WBC with matching stdout/stderr, including branches, loops, nested/deadline frames, cancellation, capacity and drain. Existing WBC single-threaded scalar behavior and native AOT/VM restrictions are unchanged. No ABI or container version change; opcode 111 is append-only.
