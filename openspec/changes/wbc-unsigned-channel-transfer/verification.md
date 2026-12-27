# Verification (candidate)

- `cargo test -p wang-cli --test wbc_dynamic_channel --offline`: 3/3 passed (includes uint8/uint32/uint64/int8 channel roundtrips and unsigned-to-signed rejection parity).
- `cargo test -p wang-aot --lib wbc_backend::tests --offline`: 9/9 passed (builtin IDs 619–622 classified `channel`).
- `cargo test --workspace --all-targets --offline`: passed (included in fast-check).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-091721.log`; stdlib 4326 passed/1 skipped, tests 52465 passed/3 skipped, examples 49/1 skipped; format/check/test all passed).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
- `target/debug/wang format . --check`: 1199 file(s) checked, 0 formatted.
