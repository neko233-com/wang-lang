# Verification (candidate)

- `cargo test -p wang-cli --test wbc_list_mutations --offline`: 1/1 passed (VM/native/WBC scalar list mutations for int32/int64/float32/float64/bool/string, float32 loop accumulation and local/field/index compound assignments, VM/WBC out-of-bounds remove rejection).
- `cargo test -p wang-core --test list_mutations_lowering --offline`: 2/2 passed (VM fixture + checker argument rejection).
- `cargo test -p wang-aot --lib wbc_backend --offline`: 9/9 passed (known builtins 0..=635 and seq-mutate family).
- `cargo test -p wang-core --lib hybrid --offline`: 174/174 passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-122130.log`; stdlib 4326/1 skipped, tests 52469/3 skipped, examples 49/1 skipped).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
