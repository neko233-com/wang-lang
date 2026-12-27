# Verification (candidate)

- `cargo test -p wang-cli --test wbc_lambda_maps --offline`: 2/2 passed (`lambda_maps_match_vm_native_and_wbc`: VM/WBC/native stderr/stdout parity, format check; `lambda_map_rejections_keep_inference_boundary`: capture/complex call/arity rejections).
- `tests/LambdaMaps.test.wang`: VM/native 3/3; WBC archive output matches VM (`lambda maps passed`).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (log recorded in `docs/change-records.md` §5).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
