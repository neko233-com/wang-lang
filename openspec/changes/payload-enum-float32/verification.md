# Verification (candidate)

- `cargo test -p wang-cli --test wbc_payload_enum_float32 --offline`: 1/1 passed (VM/WBC/native `tests/PayloadEnumFloat32.test.wang`, exact +0/-0/subnormal/max finite/infinity/canonical NaN bits).
- `cargo test -p wang-cli --test wbc_payload_enum_widths --offline`: 1/1 passed (existing narrow integer lanes unchanged).
- `cargo test -p wang-core --test payload_enums --offline`: 6/6 passed (float32 payload VM flow plus declaration/context rejections, float64 still rejected).
- `cargo test -p wang-core --test typed_payload_lanes --offline`: 3/3 passed (float32 removed from rejected lanes, float64 remains rejected).
- `cargo check --workspace --all-targets --offline`: passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-112442.log`; stdlib 4326/1 skipped, tests 52466/3 skipped, examples 49/1 skipped).
