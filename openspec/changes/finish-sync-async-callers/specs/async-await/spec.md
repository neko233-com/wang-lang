## MODIFIED Requirements

### Requirement: Synchronous callers prepared for the ordinary async cutover
The repository's old synchronous async callers MUST use plain synchronous `fn` calls: `examples/SyncCalls.wang` MUST print `player = Neko, score = 427` and `sync calls ok`; `tests/TypedTaskAwait.test.wang` MUST assert receiver single-evaluation and ordinary List/custom Join without `await`. The `examples/Async.wang` smoke MUST exercise a real checked suspension (`Task.LaunchResumable` with `await target.Join()`) and print `player = Neko, score = 427` and `async continuation ok`. IR query assertions MUST show ordinary calls carry no `await.*` opcode while the async demo retains `await.task.join.sync`.

#### Scenario: Sync and continuation samples remain distinct
- **WHEN** running `examples/Async.wang` and `examples/SyncCalls.wang` and querying `ir` for the migrated test file and async demo
- **THEN** Async prints the continuation marker with a suspended/resumed join, SyncCalls prints the sync marker without async syntax, and the sync caller IR contains no await opcode.
