## Design

- `examples/Async.wang`: `hold_worker(ready, gate)` signals ready and waits on gate; main launches it, starts `Task.LaunchResumable(collect, target, out)`, asserts waiter not done, releases gate, joins both tasks, receives 427 and prints the legacy player/score line plus `async continuation ok`.
- `examples/SyncCalls.wang`: original Player.load/fetch_score/identity/main converted to `fn` with no `await`, keeping `player = Neko, score = 427` and `sync calls ok`.
- `TypedTaskAwait.test.wang`: both tests become non-async, preserving receiver single-evaluation and List.Join/custom Join semantics without await.
- `foundation.rs`: folding test uses plain `fn add`/`fn main` and asserts the call block has no folded opcode; task alias test asserts no await opcode in sync callers and checks `m0::collect` contains exactly `await.task.join.sync: bool` from the new async demo.
- `language.rs`: order test becomes ordinary `fn` calls producing `value=42`.
- No language/runtime/ABI changes; docs and CI async smoke updated to the new example output.
