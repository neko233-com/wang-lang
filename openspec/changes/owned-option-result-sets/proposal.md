## Why

Owned `Option<string/bytes>` and single-owned-arm `Result` values were supported in lists, queues and maps, but `Set` still rejected them, preventing deduplicated collections of owned optional/result payloads.

## What Changes

- Allow direct owned `Option`/`Result` payloads as `Set`/`ReadOnlySet` elements; reject scalar inline sums, nested containers and `Set.Values` snapshots.
- Support structural-equality `Add`/`Has`/`Remove`, `Clear` with per-slot release, `Len`, class fields and non-hot globals across VM, WBC and native AOT.
- AOT emits scanning loops over stored handles using the shared owned-sum structural equality; duplicate adds release the new value and removals release the removed slot.

## Impact

Extends owned containers to sets. Existing non-owned Set behavior, syntax, layout/ABI and archive format are unchanged.
