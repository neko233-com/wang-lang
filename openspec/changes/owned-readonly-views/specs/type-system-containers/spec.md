## ADDED Requirements

### Requirement: Owned read-only container views
Owned `List<T>`, `Array<T>`, and `ReadOnlyList<T>` MUST convert to `ReadOnlyList<T>`, owned `Map<K,T>` to `ReadOnlyMap<K,T>`, and owned `Set<T>` to `ReadOnlySet<T>` while sharing storage and preserving element ownership. Mutation methods, index assignment, element-type mismatches, and mutable reverse conversions MUST remain rejected.

#### Scenario: Passing owned arrays as read-only lists
- **WHEN** `Array<Option<string>>` or `[Option<string>]` is assigned/passed to `ReadOnlyList<Option<string>>`, and similar Map/Set views are used
- **THEN** VM, WBC, and native AOT check and execute consistently with the mutable underlying container and reject writes through the read-only view.
