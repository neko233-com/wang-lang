# Verification (candidate)

- `cargo test -p wang-cli --test wbc_async_float32_outcome --offline`: 1/1 passed (VM/WBC/native `wang test --native`, exact bits incl. -0/subnormal/canonical NaN, cancel/fail/expression).
- `cargo test -p wang-core --test async_float32_outcome --offline`: 2/2 passed (VM flow + pattern/boundary rejections).
- `cargo test -p wang-aot --lib wbc_backend --offline`: 9/9 passed (builtin 623 classified task/cancel).
- Existing async outcome suites: unit/i32/bool/narrow/float32 all passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-113357.log`; stdlib 4326/1 skipped, tests 52467/3 skipped, examples 49/1 skipped).
