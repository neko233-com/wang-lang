# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionList.test.wang --strict`: 5 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionList.test.wang --strict --native`: 5 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_owned_option_list --offline`: 1/1 (VM vs WBC stdout parity).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2.
- `cargo test -p wang-aot --lib wbc_backend::tests --offline`: 9/9.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-031143.log`, stdlib 4326/1 skipped, tests 52451/3 skipped, examples 49/1 skipped).
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
