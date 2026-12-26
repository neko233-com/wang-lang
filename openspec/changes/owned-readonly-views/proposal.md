## Why

Owned `Array<T>` values converted to `ReadOnlyList<T>` were rejected by the owned-sum coercion guard even though the underlying view conversion is safe and documented.

## What Changes

- Include `Type::Array` as an owned list source in implicit read-only conversion checks.
- Cover `List`/`Array`/`ReadOnlyList` to `ReadOnlyList`, `Map` to `ReadOnlyMap`, and `Set` to `ReadOnlySet` for owned Option/Result elements.
- Verify mutation, index writes, element mismatches, and mutable reverse conversions remain rejected.

## Impact

Fixes owned read-only view passing/storage; no runtime, ABI, layout, or archive change.
