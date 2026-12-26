## Why

The ordinary async/await cutover ledger still listed two synchronous callers using old synchronous `async`/`await` syntax (`examples/Async.wang` and `tests/TypedTaskAwait.test.wang`). They must migrate before the default semantics can switch.

## What Changes

- Move the old synchronous demo to `examples/SyncCalls.wang` with plain `fn` calls and `sync calls ok` output.
- Replace `examples/Async.wang` with a real gated continuation using `Task.LaunchResumable` and `await target.Join()` that prints `player = Neko, score = 427` and `async continuation ok`.
- Convert `tests/TypedTaskAwait.test.wang` to ordinary `fn` calls, update Rust IR/evaluation assertions (`foundation.rs`, `language.rs`), and update active docs, CI and async spec scenario.

## Impact

Only synchronous callers and their evidence move. Default ordinary async call/await semantics remain unchanged; the 29 continuation fixtures and Task<T>/TaskOutcome<T> cutover are still pending.
