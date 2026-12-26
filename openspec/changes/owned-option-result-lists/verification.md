# Verification (candidate)

- `target/debug/wang test tests/OwnedOptionList.test.wang --strict`: 4 passed, 0 failed (VM).
- `target/debug/wang test tests/OwnedOptionList.test.wang --strict --native`: 4 passed, 0 failed, 0 unsupported.
- `target/debug/wang run tests/OwnedOptionList.test.wang`: prints `owned option/result lists passed`.
- `cargo test -p wang-cli --test wbc_owned_option_list --offline`: 1/1 (VM vs WBC stdout parity over main and list operations).
- `cargo test -p wang-core --test owned_storage --test f2_inline_option --offline`: owned_storage 2/2 + f2_inline_option passed.
- `cargo test -p wang-cli --test wbc_owned_option_list --test wbc_owned_storage --offline`: both passed.
- `cargo test -p wang-aot --lib wbc_backend::tests --offline`: 9/9 passed after extending builtin family table.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-015507.log`, stdlib 4326/1 skipped, tests 52442/3 skipped, examples 49/1 skipped).
- `check-capability-docs.ps1` and `check-readmes.ps1` passed.
