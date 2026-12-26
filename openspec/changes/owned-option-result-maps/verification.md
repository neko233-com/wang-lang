# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionMap.test.wang --strict`: 2 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionMap.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `target/debug/wang run tests/OwnedOptionMap.test.wang`: prints `owned option/result maps passed`.
- `cargo test -p wang-cli --test wbc_owned_map --offline`: 1/1 (VM vs WBC stdout parity).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 including Map key/value/value-snapshot rejections.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-021627.log`, stdlib 4326/1 skipped, tests 52446/3 skipped, examples 49/1 skipped).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2.
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
