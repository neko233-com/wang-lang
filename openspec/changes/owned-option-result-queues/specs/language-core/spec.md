## ADDED Requirements

### Requirement: Owned Option/Result queue elements
`Queue<T>` MUST accept a direct owned `Option<string/bytes>` or single-owned-arm `Result` element type. `Queue.New`, `Push`/`Enqueue`, `Peek`, `Pop`/`Dequeue`, `Clear`, `Len`, class fields and non-hot globals MUST preserve owned payload values and FIFO order on VM, WBC and native AOT. `Peek` MUST return an owned copy safe from later queue mutation, `Pop`/`Dequeue` MUST transfer ownership out of the queue, and `Clear` MUST release every remaining slot. `Set`, `Map`, `Array`, nested containers and equality/callback methods MUST remain explicit `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT` errors.

#### Scenario: Queue preserves owned options and results across FIFO operations
- **WHEN** code enqueues `Option.Some`, `Option.None`, empty string/bytes payloads and `Result.Ok`/`Result.Error`, peeks and holds a copy while popping/clearing, and reads class/global queue aliases
- **THEN** VM, WBC and native AOT return identical values, trap on empty pop/peek as before, and retained peek copies stay valid after the queue changes.

#### Scenario: Unsupported owned queue element types stay rejected
- **WHEN** source declares `Queue<Option<int32>>` or other unsupported containers such as `Set<Option<string>>`/`Map<string, Result<...>>`
- **THEN** checking fails with `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT`.
