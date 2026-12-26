# Verification (candidate)

- `target/debug/wang test tests/GenericValueStruct.test.wang --strict`: 1 passed (VM).
- `target/debug/wang test tests/GenericValueStruct.test.wang --strict --native`: 1 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-cli --test wbc_generic_value_struct --offline`: 1/1 (VM vs WBC parity).
- `cargo test -p wang-core --test generic_value_struct --offline`: 2/2 layout + rejection tests.
- `cargo test -p wang-core --test value_struct --offline`: 3/3 (updated generic value struct declaration rejection).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-041119.log`, stdlib 4326/1 skipped, tests 52454/3 skipped, examples 49/1 skipped).
- `check-capability-docs.ps1`, `check-readmes.ps1` and `wang format . --check` passed.
