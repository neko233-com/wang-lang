# Verification (candidate)

- `target/debug/wang test tests/GenericMutableFields.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/GenericMutableFields.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_generic_mutable --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test generic_class_mutable --offline`: 1/1.
- `cargo test -p wang-core --test generic_classes --test generic_class_pairs --offline`: 12/12.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-034506.log`, stdlib 4326/1 skipped, tests 52453/3 skipped, examples 49/1 skipped).
- `check-capability-docs.ps1`, `check-readmes.ps1` and `wang format . --check` passed.
