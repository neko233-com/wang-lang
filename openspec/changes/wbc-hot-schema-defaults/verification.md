# Verification (candidate)

- `cargo test -p wang-core --test wbc_hot_schema --offline`: 9/9 passed (added bool/int/uint32/float32/string `@Default` migration and invalid annotation rejection preserving old generation; existing durable field-ID migration, aliases, reorder/version, tombstone and handle rollback tests remain green).
- `cargo test -p wang-core --lib hybrid::container --offline`: 11/11 passed (section 14 roundtrip plus unknown schema, unknown field and non-finite float rejection).
- `cargo test -p wang-core --test wbc_schema_identity --test wbc_memory_lifecycle --test f4_stable_field_ids --offline`: passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-115213.log`; stdlib 4326/1 skipped, tests 52467/3 skipped, examples 49/1 skipped).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
