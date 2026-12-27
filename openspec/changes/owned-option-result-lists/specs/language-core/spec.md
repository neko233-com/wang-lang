## ADDED Requirements

### Requirement: Owned Option/Result list elements
`List<T>` and `ReadOnlyList<T>` MUST accept a direct owned `Option<string/bytes>` or single-owned-arm `Result` element type. Creation via `List.New`, element operations (`Push`/`Add`, `Insert`, `Get`, `Set`, `Pop`, `Remove`/`RemoveAt`, `Clear`, `AddRange`, `Fill`, `Truncate`, `Swap`, `Reverse`, `Last`, `Len`, index read/write), class fields and non-hot globals MUST preserve element ownership and values on VM, WBC and native AOT.

#### Scenario: List preserves owned Option/Result payloads across mutation
- **WHEN** code pushes `Option.Some`, `Option.None`, `Option.Some("")`, `Option.Some(b"")` and `Result.Ok`/`Result.Error` values, copies via `Get`, overwrites via `Set`/index assignment, appends with `AddRange`, fills/truncates/removes/clears and reads back after each step
- **THEN** VM, WBC and native AOT produce the same values and independent copied payloads remain valid after the source slot is overwritten or cleared.
- **AND** copies MUST retain independent payload ownership. Overwrites, removals and clears MUST release old slots. `Get`/`Last` MUST return owned copies. `Pop`/`RemoveAt` MUST transfer ownership.

#### Scenario: Unsupported owned containers and operations stay rejected
- **WHEN** source declares `Set<Option<string>>`, `Queue<Result<...>>`, `Map<..., Option<...>>`, `List<List<Option<string>>>`, or calls `Contains`/`Where` on an owned-element list
- **THEN** checking fails with `E_OPTION_CONTEXT` or `E_RESULT_CONTEXT` instead of erasing or falling back.
- **AND** the same `E_OPTION_CONTEXT` or `E_RESULT_CONTEXT` rejection MUST cover `Set`, `Queue`, `Map`, `Array`, nested `List<...>` elements and methods requiring element equality or callbacks (`Contains`, `IndexOf`, `CountOf`, `RemoveValue`, `Where`, `Map`, `Any`, `All`, `Count`, `First`).
