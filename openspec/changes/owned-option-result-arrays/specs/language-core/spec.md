## ADDED Requirements

### Requirement: Owned Option/Result inferred arrays and value snapshots
Inferred `Array<Option<string/bytes>>` and `Array<Result<...>>` values produced by array literals or `Map.Values()`/`Set.Values()` MUST be accepted and MUST support list/array element operations (`Push`/`Add`, `Insert`, `Get`, `Set`, `Pop`, `Remove`/`RemoveAt`, `Clear`, `AddRange`, `Fill`, `Truncate`, `Swap`, `Reverse`, `Last`, `Len`, index read/write) with owned copy/retain/release semantics on VM, WBC and native AOT.

#### Scenario: Owned array literal and Values snapshots stay valid
- **WHEN** code builds `[Option.Some("a"), Option.None()]`, mutates it via index writes/push/insert/fill/truncate/pop/clear, and obtains `Map.Values()`/`Set.Values()` snapshots before mutating/clearing the source container
- **THEN** VM, WBC and native AOT produce identical values and previously read/snapshot payloads remain valid after source mutation.
- **AND** `Map.Values()`/`Set.Values()` snapshots MUST preserve insertion order and hold independent owned copies that survive later map/set mutation or clear.

#### Scenario: Explicit Array type spelling or callback methods stay rejected
- **WHEN** source spells `Array<Option<string>>` as a type annotation or calls `Contains` on an owned array
- **THEN** checking fails with `E_OPTION_CONTEXT`.
- **AND** explicit `Array<...>` type annotations and equality/callback methods (`Contains`/`IndexOf`/`CountOf`/`RemoveValue`/Linq) MUST remain explicit `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT` errors.
