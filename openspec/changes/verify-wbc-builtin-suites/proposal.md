## Why

The catalog tracks VM and native success, but coverage of individual WBC primitives does not execute the registered Wang suites. Initial direct runs found rejected casts, incomplete file-stream lowering and a non-canonical binary64 NaN in WBC.

## What Changes

- Compile every registered direct test suite as a verified WBC image and run the checked test entries in isolation.
- Fix lowering and numeric differences found by this corpus while preserving typed IR, numeric storage rules and the existing archive ABI.

## Capabilities

### New Capabilities

- `wbc-builtin-suites` defines the catalog-driven WBC gate for built-in Wang packages.

## Impact

The changes affect the register lowering, WBC host builtins, direct regression tests and the package audit. No new host primitive or production export is needed.
