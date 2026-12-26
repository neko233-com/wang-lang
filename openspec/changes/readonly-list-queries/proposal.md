## Why

ReadOnlyList exposed only Len/Get/Contains/Join in the checker even though the runtime and AOT backends already supported scalar query methods; WBC also rejected several scalar list query methods and mis-signed `BUILTIN_SEQ_CONTAINS_I32`.

## Changes

- Allow `IsEmpty`, `Last`, `IndexOf`, `CountOf` on `ReadOnlyList<T>`.
- Add WBC scalar sequence query builtins and lowering for Array/List/ReadOnlyList, with owned elements reusing existing sequence-sum builtins.
- Fix `BUILTIN_SEQ_CONTAINS_I32` signature and verify VM/native/WBC parity.

## Impact

Adds read-only query APIs and WBC scalar lowering; mutating ReadOnlyList methods remain rejected and ABI/archive layout is unchanged.
