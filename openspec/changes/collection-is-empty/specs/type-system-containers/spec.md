## ADDED Requirements

### Requirement: Container emptiness query
`Map<K,V>`, `ReadOnlyMap<K,V>`, `Set<T>`, `ReadOnlySet<T>`, and `Queue<T>` MUST provide `IsEmpty() -> bool`, returning true exactly when the underlying collection has no elements. VM, WBC and native AOT MUST agree for empty/non-empty, owned elements, class fields and read-only aliases; extra arguments MUST be rejected.

#### Scenario: Empty and cleared containers
- **WHEN** code queries `IsEmpty()` before and after inserting/removing/clearing Map/Set/Queue entries and through read-only views/class fields
- **THEN** all backends return matching booleans and invalid arguments fail checking.
