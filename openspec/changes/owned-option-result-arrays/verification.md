# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionArray.test.wang --strict`: 2 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionArray.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `target/debug/wang run tests/OwnedOptionArray.test.wang`: prints `owned option/result arrays passed`.
- `cargo test -p wang-cli --test wbc_owned_array --offline`: 1/1 (VM vs WBC stdout parity).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 including rejection cases.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-023709.log`, stdlib 4326/1 skipped, tests 52450/3 skipped, examples 49/1 skipped).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2.
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
