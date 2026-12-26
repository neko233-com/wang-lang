## ADDED Requirements

### Requirement: Read-only sequence queries
`ReadOnlyList<T>` MUST expose read-only `IsEmpty`, `Last`, `IndexOf`, and `CountOf` in addition to `Len`, `Get`, `Contains`, and string `Join`. Queries MUST work for scalar, string, and owned `Option/Result` elements with VM, WBC, and native AOT parity: `Last` traps on empty, missing `IndexOf` returns -1, and `CountOf` uses structural equality. Mutating methods and index assignment MUST remain rejected.

#### Scenario: Querying read-only views
- **WHEN** a `ReadOnlyList<int32>`, `ReadOnlyList<string>`, or owned `ReadOnlyList<Option<string>>` runs `IsEmpty`/`Last`/`IndexOf`/`CountOf`
- **THEN** VM, WBC, and native produce identical results and mutation calls still fail checking.
