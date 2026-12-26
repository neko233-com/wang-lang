# Verification (candidate)

- `target/debug/wang run examples/Async.wang`: prints `player = Neko, score = 427` and `async continuation ok`.
- `target/debug/wang run examples/SyncCalls.wang`: prints `player = Neko, score = 427` and `sync calls ok`.
- Native local build of `examples/Async.wang` prints identical output.
- `target/debug/wang test tests/TypedTaskAwait.test.wang --strict`: 2/2 VM.
- `cargo test -p wang-cli --test foundation --offline`: 11/11 passed.
- `cargo test -p wang-core --test language --offline`: 55/55 passed.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-025332.log`, stdlib 4326/1 skipped, tests 52450/3 skipped, examples 49/1 skipped).
