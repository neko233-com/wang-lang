# Verification (candidate)

- `target/debug/wang test tests/AsyncNarrowIntOutcome.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/AsyncNarrowIntOutcome.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_async_narrow_int_outcome --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test async_narrow_int_outcome --offline`: 2/2 (VM execution + TaskOutcome<T> pattern/type rejection).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-071100.log`, stdlib 4326 passed/1 skipped, tests 52464 passed/3 skipped, examples 49 passed/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1198 files) passed.
