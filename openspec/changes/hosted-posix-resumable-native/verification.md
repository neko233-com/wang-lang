# Verification (candidate)

- `cargo test -p wang-cli --test resumable_task_parity --offline`: 27 passed, 0 failed, 0 ignored on macOS arm64; `verify_case` builds `build-bin --no-plugins -o native` on hosted Unix and runs the executable with bounded timeout, matching VM stdout/stderr for all non-deadline continuation fixtures (join/race/two-joins/branch/graph/accumulator/guarded-break/counted-loop/nested-graph/sequence-limit/scope/scope-race/two-race/chain/branch-scope-race/limit-drain).
- Cross-target Linux musl and WebAssembly remain explicit errors (`unsupported_runtime_targets_are_explicit_errors`); hosted `Task.AfterMs` rejection unchanged.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-011500.log`, stdlib 4326/1 skipped, tests 52437/3 skipped, examples 49/1 skipped).
