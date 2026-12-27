# Verification (candidate)

- `cargo test -p wang-core --test wbc_hot_schema --offline`: 7/7 passed (field-ID migration across rename/reorder/retire; alias + type defaults; same-version reorder vs edit; missing/type/identity/global-type/removed-schema/marking/reserved-reuse rejections; handle/generation rollback; schema accessor).
- `cargo test -p wang-core --test wbc_schema_identity --test wbc_memory_lifecycle --offline`: 13/13 + 2/2 passed.
- `cargo test -p wang-core --lib hybrid --offline`: 173/173 passed.
- `cargo test -p wang-cli --test wbc_examples_corpus --test watch_archive --offline`: passed.
- `cargo test -p wang-cli --test foundation --offline`: 11/11 passed; `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang` passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-110147.log`; stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped).
- WBC cancellation pre-start slot release fix: `cargo test -p wang-cli --test resumable_task_parity --test wbc_resumable_frames --offline` passed; LimitDrain repeated 85 runs with 0 failures.
