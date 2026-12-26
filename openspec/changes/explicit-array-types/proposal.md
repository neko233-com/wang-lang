## Why

Dynamic arrays were supported by inference and bracket types for scalar elements, but `Array<T>` spelling was rejected and explicit owned `Option/Result` elements were rejected in type positions.

## What Changes

- Parse/resolve `Array<T>` as an alias of `[T]` with the same element-shape checks.
- Permit owned `Option/Result<string/bytes>` dynamic array elements in explicit `Array<...>` and `[...]` type positions alongside existing inferred arrays.
- Reject scalar inline sums, owned Rc options, value structs, SIMD, void, and wrong arity consistently.

## Impact

Adds explicit owned dynamic array type spellings for locals, function signatures, class fields, and non-hot globals. Runtime representation, ABI, and archive format are unchanged.
