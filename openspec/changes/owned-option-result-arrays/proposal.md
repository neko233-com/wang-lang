## Why

Owned `Option`/`Result` values worked in List/Queue/Map/Set, but inferred array literals and `Map.Values()`/`Set.Values()` snapshots still rejected them. Users need independent snapshots and array values of owned payloads.

## What Changes

- Treat inferred `Type::Array<owned>` (array literals and Map/Set Values snapshots) as an owned sequence carrier in checker, retaining the existing list/array operation semantics.
- Allow `Map.Values()` and `Set.Values()` for owned elements and make snapshots hold retained copies in native AOT.
- Extend AOT array mutation ownership handling (already shared with List lowering) and keep explicit `Array<...>` type spelling and equality/callback methods rejected.

## Impact

Extends owned containers to inferred arrays and Map/Set value snapshots. Snapshot values become independent retained copies; syntax, layout/ABI and archive format are unchanged.
