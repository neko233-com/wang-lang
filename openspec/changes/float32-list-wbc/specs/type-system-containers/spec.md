## ADDED Requirements

### Requirement: Basic float32 list lowering
`List<float32>` and `[float32]` literals MUST support basic list operations (`Len`, `Get`, `Set`, index read/write, `Insert`, `Pop`, `Clear`, `Contains`, `IsEmpty`, `Last`, `IndexOf`, `CountOf`) and `ReadOnlyList<float32>` query views across VM, WBC and native AOT. Unsupported scalar list mutators and loop float accumulators MUST remain explicit lowerings gaps rather than silently changing semantics.

#### Scenario: float32 literal list operations
- **WHEN** code creates a `List<float32>` from a literal, mutates elements and runs read-only queries
- **THEN** VM, WBC and native AOT produce identical results without type/register mismatch diagnostics.
