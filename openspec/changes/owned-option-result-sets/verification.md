# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionSet.test.wang --strict`: 2 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionSet.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `target/debug/wang run tests/OwnedOptionSet.test.wang`: prints `owned option/result sets passed`.
- `cargo test -p wang-cli --test wbc_owned_set --offline`: 1/1 (VM vs WBC stdout parity).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 including Set rejections.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-022610.log`, stdlib 4326/1 skipped, tests 52448/3 skipped, examples 49/1 skipped).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2.
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
