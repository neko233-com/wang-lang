## Why
Building MatchSnapshot for Windows ARM64 enters an unimplemented Cranelift object relocation and terminates the compiler.

## What Changes
Emit the native ARM64 COFF page relocation records for address materialization, retaining the Windows target ISA, symbols and calling convention. Reject unrepresentable fixups with a compiler diagnostic.

## Capabilities
### Modified Capabilities
- `distribution`

## Impact
Wang AOT object emission, cross-target tests, deployment documentation. No new dependencies, serialization or fallback backend.
