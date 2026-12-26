# Verification (candidate)

- `target/debug/wang test tests/OwnedReadOnlyViews.test.wang --strict`: 2 passed (VM).
- `target/debug/wang test tests/OwnedReadOnlyViews.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_owned_readonly_views --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test owned_readonly_views --offline`: 2/2 (VM execution + mutation/mismatch rejection).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-044841.log`, stdlib 4326/1 skipped, tests 52457/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1` and `wang format . --check` (1191 files) passed.
