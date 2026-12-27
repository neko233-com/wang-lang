## ADDED Requirements

### Requirement: Owned Option/Result map values
`Map<K, V>` and `ReadOnlyMap<K, V>` MUST accept a direct owned `Option<string/bytes>` or single-owned-arm `Result` value type when `K` is a supported non-owned key (`bool`, integer, float, `string`, bytes-like per existing Map rules). `Map.New`, `Set`, `Get`, `GetOr`, `Has`, `Remove`, `Clear`, `Len`, `Keys`, class fields and non-hot globals MUST preserve owned values on VM, WBC and native AOT.

#### Scenario: Map preserves owned Option/Result values across mutation
- **WHEN** code sets owned Option/Result values under scalar and string keys, reads copies, overwrites/removes/clears entries, calls GetOr with an owned fallback, and accesses class/global aliases
- **THEN** VM, WBC and native AOT return identical values, held copies remain valid after overwrite/remove/clear, and missing-key traps keep their existing shape.
- **AND** `Get`/`GetOr` MUST return retained copies, `Set` overwriting an existing key MUST release the old value, `Remove` MUST transfer ownership out, and `Clear` MUST release every remaining value.

#### Scenario: Unsupported map shapes stay rejected
- **WHEN** source declares `Map<Option<string>, int32>`, `Map<string, Option<int32>>`, `Map<string, List<Option<string>>>` or calls `Values()` on `Map<string, Option<string>>`
- **THEN** checking fails with `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT`.
- **AND** the same `E_OPTION_CONTEXT` or `E_RESULT_CONTEXT` rejection MUST cover owned-sum keys, nested containers, scalar sums and `Map.Values` snapshots.
