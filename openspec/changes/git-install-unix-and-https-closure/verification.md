# Verification (candidate)

- `cargo test -p wang-cli --test git_https_fixture --offline`: 4/4 passed (root HTTPS install/TLS rejection/update; requirement tag selection/update; transitive requirement + offline get/run/check; subpackage `--install --commit` + offline reuse + untrusted CA refusal).
- `cargo test --workspace --all-targets --offline`: passed (included in fast-check).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-093217.log`; stdlib 4326 passed/1 skipped, tests 52465 passed/3 skipped, examples 49 passed/1 skipped).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
- `target/debug/wang format . --check`: 1199 file(s) checked, 0 formatted.
