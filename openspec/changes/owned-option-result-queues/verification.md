# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionQueue.test.wang --strict`: 2 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionQueue.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `target/debug/wang run tests/OwnedOptionQueue.test.wang`: prints `owned option/result queues passed`.
- `cargo test -p wang-cli --test wbc_owned_queue --offline`: 1/1 (VM vs WBC stdout parity).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 (includes Queue direct owned acceptance and Queue<Option<int32>>/Set/Map rejection).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-020349.log`, stdlib 4326/1 skipped, tests 52444/3 skipped, examples 49/1 skipped).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 passed.
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
