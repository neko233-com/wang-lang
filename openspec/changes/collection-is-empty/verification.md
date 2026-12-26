# Verification (candidate)

- `target/debug/wang test tests/CollectionIsEmpty.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/CollectionIsEmpty.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_collection_is_empty --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test collection_is_empty --offline`: 2/2 (VM execution + argument rejection).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-053620.log`, stdlib 4326/1 skipped, tests 52460/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1` and `wang format . --check` (1194 files) passed.
