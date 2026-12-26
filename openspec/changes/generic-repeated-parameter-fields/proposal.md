## Why

Inferred generic classes required exactly one readonly field per type parameter, rejecting natural layouts like `Pair<T>` with repeated fields of one parameter or `Triple<A,B>` with an extra A field.

## What Changes

- Allow each generic type parameter to appear in one or more readonly fields (every parameter must appear at least once).
- Keep instance identity keyed by ordered concrete parameter types, not field count; explicit constructor tuples take parameter arity.
- Require all fields sharing a parameter to infer identical concrete types; bind getters by matching field name and declared parameter slot.
- Preserve rejections for unused parameters, duplicate fields/getters, mismatched shared parameter types and wrong getter slots.

## Impact

Extends inferred generic class layout shapes without changing runtime class representation, ABI, archive format or non-generic classes.
