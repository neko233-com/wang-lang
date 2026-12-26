# Verification (candidate)

- `target/debug/wang test tests/OptionOwnedPayloads.test.wang`: 2 passed (VM).
- `target/debug/wang test tests/OptionOwnedPayloads.test.wang --strict --native`: 2 passed, 0 failed, 0 unsupported.
- `target/debug/wang build-bin tests/OptionOwnedPayloads.test.wang --vm -o ...`: executable prints `option owned payloads passed`.
- `cargo test -p wang-cli --test wbc_option_owned --offline`: 1 passed (VM ↔ WBC archive exact output).
- `cargo test -p wang-core --test option_combinators --offline`: 2 passed (scalar execution; owned callback/layout rejection cases).
- Updated scalar Option rejection fixtures to use unsupported container payloads; owned Map/AndThen/OrElse/Filter parity in `OptionOwnedPayloads.test.wang` (VM/WBC/native).
- Owned Option/Result structural equality and owned Map/AndThen/OrElse/Filter combinators covered by `tests/OptionOwnedPayloads.test.wang` across VM, WBC archive (`wbc_option_owned`) and native AOT.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-000700.log`, stdlib 4326/1 skipped, tests 52434/3 skipped, examples 49/1 skipped).

- `Option.OkOr` owned Ok/error arm cases covered by `tests/OptionOwnedPayloads.test.wang` VM/WBC/native.
