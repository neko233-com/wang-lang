## Why
Inventory slots, network snapshots and entity updates often use the offset and value together. One loop should evaluate the input once. Editor services currently fail to index even a single-name sequence loop because its generated identifiers have no source token.

## What Changes
Add `for offset, value in sequence` with immutable zero-based indices. Preserve the single-name forms and restrict pair bindings to sequences. Keep hidden identifiers out of local navigation and rename.

## Capabilities
### Modified Capabilities
- `language-core`

## Impact
Parser, editor index, VM/WBC/native parity tests and language reference. Existing AST, ABI and container unchanged.
