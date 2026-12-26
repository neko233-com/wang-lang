# Verification (candidate)

- `target/debug/wang test tests/ResultOwnedCombinators.test.wang`: 1 passed (VM).
- `target/debug/wang test tests/ResultOwnedCombinators.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `target/debug/wang build-bin tests/ResultOwnedCombinators.test.wang --vm -o ...`: executable prints `result owned combinators passed`.
- `cargo test -p wang-cli --test wbc_result_owned --offline`: 1 passed (VM ↔ WBC archive output parity).
- `cargo test -p wang-core --test result_owned_combinators --offline`: 2 passed (VM execution + checker rejections).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-001901.log`, stdlib 4326/1 skipped, tests 52435/3 skipped, examples 49/1 skipped).
