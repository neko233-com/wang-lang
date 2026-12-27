# Verification (candidate)

- `cargo test -p wang-cli --test wbc_resumable_frames --offline`: 4/4 passed (multi-await, 16 concurrent suspended frames, cancellation/failure outcomes, string/bool/Arc alias values; VM/WBC/native where applicable; Windows-only deadline case gated).
- `cargo test -p wang-cli --test resumable_task_parity --offline`: 27/27 passed; `verify_case` now builds and runs each support fixture through VM, WBC and hosted native (where supported), comparing stdout and stderr.
- `cargo test -p wang-core --lib hybrid --offline`: 173/173 passed (includes WBC suspension counter asserting >=2 frame suspensions for two awaits).
- `cargo test -p wang-aot --lib wbc_backend --offline`: 9/9 passed (opcode 111 named/rejected explicitly).
- `cargo test -p wang-cli --test wbc_direct_async_continuation --test wbc_async_unit_outcome --test wbc_async_i32_outcome --test wbc_async_bool_outcome --test wbc_async_narrow_int_outcome --test wbc_dynamic_channel --test wbc_ownership --test wbc_examples_corpus --offline`: passed.
- Full workspace/fast-check evidence recorded in `docs/change-records.md` §5 and `CHANGELOG.md`.
