## ADDED Requirements

### Requirement: Structural membership on owned Option/Result sequences
Owned `Option`/`Result` elements in `List`, `ReadOnlyList` and inferred `Array` MUST support `Contains(value)`, `IndexOf(value)`, `CountOf(value)` and `RemoveValue(value)` using the same tag/payload structural equality as `==` on VM, WBC and native AOT. `IndexOf` MUST return the first index or `-1`; `CountOf` MUST count all equal slots; `RemoveValue` MUST remove the first equal slot, release its owned payload and return whether a slot was removed. Linq callback methods MUST remain explicit `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT` errors.

#### Scenario: Membership queries match structural equality
- **WHEN** code queries `Contains`/`IndexOf`/`CountOf`/`RemoveValue` with equal but separately constructed Option/Result values and removes a slot while preserving a held copy
- **THEN** VM, WBC and native AOT produce identical booleans/indices/counts, update length correctly, and held copies remain valid.

#### Scenario: Linq callbacks stay rejected
- **WHEN** code calls `Where`/`Map`/`Any`/`All`/`Count`/`First` on an owned sequence
- **THEN** checking fails with `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT`.
