# Verification (candidate)

- `cargo test -p wang-cli --test resumable_task_parity --offline`: 27/27 passed (VM and hosted native exact stdout/stderr parity after final ancestor await migration and `ancestor await refused` assertion).
- `cargo test -p wang-core --test async_direct_continuation --offline`: 3/3 passed (direct TaskOutcome continuation, impure fallback, VM ancestor-cycle refusal).
- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict`: 1 passed.
- `target/debug/wang test tests/DirectAsyncContinuation.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `rg -n 'await .*(\.Join\(|\.Await\(|Task\.Join\()' crates/wang-cli/tests/support/*.wang`: 0 matches; `rg -n '^\s*let wait_outcome_\d+ = await ' ... | wc -l`: 111.
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-082421.log`, stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1199 files) passed.
