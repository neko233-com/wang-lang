# Verification (candidate)

- `cargo test -p wang-cli --test wbc_narrow_globals --offline`: 1/1 passed (VM/native/WBC int8/int16/uint8/uint16/float32 globals, wrap compound assignments, float32 loop, widening to int32/return).
- `cargo test -p wang-core --test wbc_hot_schema --offline`: 10/10 passed (added hot narrow global type-change rejection preserving old value).
- `cargo test -p wang-core --test scalar_register_vm --offline`: 21/21 passed (existing mixed-width/contextual negation tier boundaries preserved).
- `cargo test -p wang-core --lib hybrid --offline`: 174/174 passed (updated narrow/float32 globals lowering test).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-131207.log`; stdlib 4326/1 skipped, tests 52470/3 skipped, examples 49/1 skipped).
