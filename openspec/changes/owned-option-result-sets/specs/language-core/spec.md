## ADDED Requirements

### Requirement: Owned Option/Result set elements
`Set<T>` and `ReadOnlySet<T>` MUST accept a direct owned `Option<string/bytes>` or single-owned-arm `Result` element type. `Set.New`, `Add`, `Has`, `Remove`, `Clear`, `Len`, class fields and non-hot globals MUST preserve values and use structural tag/payload equality on VM, WBC and native AOT.

#### Scenario: Set deduplicates owned Option/Result values structurally
- **WHEN** code adds equal and distinct `Option.Some("x")`, `Option.None()`, `Option.Some(b"")` and `Result.Ok/Error` values and queries/removes/clears them
- **THEN** VM, WBC and native AOT report identical membership, lengths and boolean results with equal handles deduplicated and removed copies released.
- **AND** `Add` MUST reject duplicate equal values without changing length and MUST release the candidate. `Remove` MUST release the removed slot. `Clear` MUST release every remaining slot.

#### Scenario: Unsupported set shapes stay rejected
- **WHEN** source declares `Set<Option<int32>>`, `Set<List<Option<string>>>` or calls `Values()` on `Set<Option<string>>`
- **THEN** checking fails with `E_OPTION_CONTEXT`.
- **AND** the same `E_OPTION_CONTEXT` or `E_RESULT_CONTEXT` rejection MUST cover `Set.Values` snapshots, nested containers, scalar sums and `Array`.
