# Verification (candidate)

- `cargo test -p wang-cli --test wbc_class_narrow_fields --offline`: 1/1 passed (VM/native/WBC narrow class field construction, reads/writes, wrapping compound assignments, narrow argument/return methods).
- `cargo test -p wang-core --lib hybrid --offline`: 174/174 passed.
- `cargo test -p wang-cli --test wbc_class_narrow_fields --test wbc_examples_corpus --test wbc_async_narrow_int_outcome --offline`: passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-120543.log`; stdlib 4326/1 skipped, tests 52468/3 skipped, examples 49/1 skipped).
