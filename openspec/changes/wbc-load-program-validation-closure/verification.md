# Verification (candidate)

- `cargo test -p wang-core --lib hybrid::program --offline`: 4/4 passed (roundtrip + internal reference/range/debug rejects).
- `cargo test -p wang-core --lib hybrid::vm::tests::program_section_must_align_with_image_methods --offline`: 1/1 passed (exception/resume/import/frame rejects).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: all targets passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-080802.log`, stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped); `check-capability-docs.ps1 -Wang ./target/debug/wang` and `wang format . --check` (1199 files) passed.
