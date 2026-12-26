## Design

- Continuation plan: `checked_task` accepts `Inputs::AwaitOutcome(inner)` when result is `TaskOutcome<void>` and inner type is `Task`; existing `AwaitTaskJoin` bool remains. `spill` ignores the immediate `PayloadEnum` outcome binding (it is consumed by the following checked match) but retains the following Bool binding/spills.
- VM: `eval` under `AwaitDelivery::Armed` handles `AwaitOutcome` by mapping `ResumeJoin::Terminal(Completed/Cancelled/Failed)` to `1/2/3 << 32` and errors on `Cycle`. `run_resume_step` already re-executes the site instructions starting from the await binding, so the following match computes the bool binding and spills it normally.
- AOT runtime: FS/W resume delivery encodes terminal code 0 completed, 1 cancelled, 3 failed, 4 cycle; value 2 remains the discard/release sentinel. Resume thunk validates result <= 4 after the discard branch. `ready_await` for legacy Join converts code 0 to true; for `AwaitOutcome` emits `1/2/3 << 32` words and refuses cycle with a failure message/trap.
- Scoped failure skip nominal pattern constants during continuation scanning.
- Fixtures: rewrite 110 `let var = await target.Join()/target.Await()/Task.Join(target/matched)` sites to `let wait_outcome_N = await target;` plus exhaustive `TaskOutcome` bool projection; selector matches become parenthesized `await (match ...)`.
