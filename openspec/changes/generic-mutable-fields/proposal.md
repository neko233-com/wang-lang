## Why

Inferred generic classes required every field to be `readonly`, preventing natural mutable scalar layouts such as `class Cell<T> { value: T; count: int32; }` from using the checked generic-class specialization path.

## What Changes

- Allow inferred generic class fields to be declared `readonly` or mutable.
- Keep constructor obligations (each field initialized once in declaration order), per-parameter concrete type agreement and getter slot/type verification.
- Allow assignments and compound assignments to mutable fields using the instance's concrete field type; keep `readonly` fields unwritable and reject mismatched types.

## Impact

Extends inferred generic class field layout and assignment support without changing runtime class representation, ABI, archive format or non-generic classes.
