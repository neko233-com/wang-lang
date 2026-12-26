# Verification (candidate)

- `target/debug/wang test tests/OwnedStorageFieldsGlobals.test.wang`: VM 2/2.
- `target/debug/wang test tests/OwnedStorageFieldsGlobals.test.wang --strict --native`: 2/2 passed, 0 unsupported.
- `build-bin --vm` executable prints `owned fields and globals passed`.
- `cargo test -p wang-cli --test wbc_owned_storage --offline`: 1/1 VM/WBC parity.
- `cargo test -p wang-core --test owned_storage --test explicit_class_option_fields --offline`: 2/2 + 3/3.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-005841.log`, stdlib 4326/1 skipped, tests 52437/3 skipped, examples 49/1 skipped).
