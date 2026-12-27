# Verification (candidate)

- `cargo test -p wang-core --test wang_symbol_check --offline`: 1/1 passed (valid field/method/interface marks; reject unmarked owner, private owner, private method, malformed/duplicate annotations).
- `cargo test -p wang-cli --test stable_symbols --offline`: 6/6 passed (member owner-scoped distinct identities, exact `wsym1:` tuple values, rename/field reorder stability, rejection cases, existing schema/field and lock tests).
- `cargo test --workspace --all-targets --offline --no-fail-fast`: passed (included in fast-check `cargo-test-all-targets`).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-083345.log`; stdlib 4326 passed/1 skipped, tests 52465 passed/3 skipped, examples 49 passed/1 skipped; `cargo-check-all-targets`, `cargo-test-all-targets`, `format` passed).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
- `target/debug/wang format . --check`: 1199 file(s) checked, 0 formatted.
