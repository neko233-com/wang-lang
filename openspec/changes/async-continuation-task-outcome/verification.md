# Verification (candidate)

- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-core --test async_direct_continuation --offline`: 3/3 (proved TaskOutcome continuation, impure fallback, VM ancestor-cycle refusal).
- `cargo test -p wang-cli --test wbc_direct_async_continuation --offline`: 1/1 (VM/WBC ready-path parity; WBC remains ordinary task wait for cancellation).
- `cargo test -p wang-cli --test resumable_task_parity --offline`: 27/27 (30 migrated support fixtures, 110 awaits converted to `await task` + `TaskOutcome` match, only `ResumableTaskScope.wang` legacy ancestor control remains, no `Task.LaunchResumable` in support files).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-075458.log`, stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1199 files) passed.
