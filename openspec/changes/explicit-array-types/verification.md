# Verification (candidate)

- `target/debug/wang test tests/ExplicitArrayTypes.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/ExplicitArrayTypes.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_explicit_array --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test explicit_array_types --offline`: 2/2 (resolution, VM execution, rejection matrix).
- `cargo test -p wang-core --test owned_storage --offline`: 2/2 (updated explicit Array boundary).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-043717.log`, stdlib 4326/1 skipped, tests 52455/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1` and `wang format . --check` (1190 files) passed.
