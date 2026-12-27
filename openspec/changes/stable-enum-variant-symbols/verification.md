# Verification (candidate)

- `cargo test -p wang-cli --test stable_symbols --offline`: 7/7 passed (enum variant stability across enum/variant rename and reorder, cross-owner ID separation, duplicate/private/malformed rejection alongside existing symbol tests).
- `cargo test -p wang-core --test wang_symbol_check --offline`: 1/1 passed (ordinary `wang check` validates variant annotation shape/owner/duplicate rules).
- `cargo test -p wang-cli --bin wang ast_query --offline`: 3/3 passed.
- `cargo check --workspace --all-targets --offline`: passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-110147.log`; stdlib 4326/1 skipped, tests 52465/3 skipped, examples 49/1 skipped).
