# Verification (candidate)

- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-core --test async_direct_continuation --offline`: 2/2 (proved direct continuation + impure-capture fallback).
- `cargo test -p wang-cli --test wbc_direct_async_continuation --offline`: 1/1 (VM/WBC ready-path parity; WBC still uses ordinary task wait for cancellation).
- `cargo test -p wang-cli --test resumable_task_parity --offline`: 27/27 (all 30 support fixture files migrated to direct launches, no `Task.LaunchResumable` remains in `crates/wang-cli/tests/support/*.wang`).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-074036.log`, stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1199 files) passed.
