# Verification (candidate)

- `target/debug/wang test tests/AsyncI32Outcome.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/AsyncI32Outcome.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `target/debug/wang test tests/RcOptionAsyncFrame.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/RcOptionAsyncFrame.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_async_i32_outcome --offline`: 1/1 (VM vs WBC parity including cancelled/failed scoped child aggregation).
- `cargo test -p wang-core --test async_i32_outcome --offline`: 2/2 (VM execution + TaskOutcome<int32> pattern/scope rejection).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-063424.log`, stdlib 4326 passed/1 skipped, tests 52462 passed/3 skipped, examples 49 passed/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1196 files) passed.
