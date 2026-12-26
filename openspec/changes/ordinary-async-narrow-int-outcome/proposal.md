## Why

After unit, int32 and bool `TaskOutcome` slices, the remaining fixed-width integer return types that fit the 32-bit nominal payload word still executed synchronously when called. The next slice covers `int8`, `int16`, `uint8`, `uint16` and `uint32` ordinary async functions with exact lane semantics.

## What Changes

- Make direct calls to top-level `async fn` returning `int8`/`int16`/`uint8`/`uint16`/`uint32` return inferred `Task<T>` and queue on the current scope.
- Make `await task` deliver nominal `TaskOutcome<T>` with exhaustive `Ready(v)`/`Ready(_)`, `Cancelled()` and `Failed()` patterns; preserve exact binding width/signedness and reject wrong lane binding types, shadowing and arity errors.
- Store/project results across VM, WBC and native AOT (`TaskValue::Bits`, WBC builtins 610–614, AOT lane masks).
- Add VM/WBC/native parity and rejection tests; migrate affected documentation. No compatibility fallback.

## Impact

Breaking: direct calls to narrow-integer top-level async functions no longer return scalars synchronously, and `await` delivers `TaskOutcome<T>` instead of the scalar. Other value types (int64/float/owned), general non-blocking state machines and the 29 continuation fixtures remain future work. No archive/ABI version change.
