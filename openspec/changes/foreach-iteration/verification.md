# Verification (candidate)

- `cargo test -p wang-cli --test wbc_for_each_iteration --offline`: 2/2 passed (`for_each_matches_vm_native_and_wbc`: VM/WBC/native output parity over List/Array/ReadOnlyList/string elements, break/continue/nested/shadowing/side-effect-once, format check; `for_each_rejects_non_indexable_and_immutable_binding`).
- `tests/ForEachIteration.test.wang`: VM/native 2/2; WBC archive output matches VM (`foreach passed`).
