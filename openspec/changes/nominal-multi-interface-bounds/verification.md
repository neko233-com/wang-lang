# Verification (candidate)

- `target/debug/wang test tests/NominalMultiBound.test.wang`: VM 1/1.
- `target/debug/wang test tests/NominalMultiBound.test.wang --strict --native`: 1/1.
- `build-bin --vm` executable prints `multi-bound generics passed`.
- `cargo test -p wang-cli --test wbc_nominal_multi_bound --offline`: 1/1 VM↔WBC parity.
- `cargo test -p wang-core --test nominal_multi_bound --test nominal_bounded_generics --offline`: 2/2 + 2/2.
- `cargo test -p wang-core --test nominal_multi_bound --test nominal_bounded_generics --offline`: 2/2 + 2/2 passed.
- `cargo test -p wang-cli --test wbc_nominal_multi_bound --offline`: 1/1 passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-012523.log`, stdlib 4326/1 skipped, tests 52438/3 skipped, examples 49/1 skipped).
