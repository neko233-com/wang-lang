## Why

`ScalarRegister` lowerer maps narrow 8/16-bit integers to 32-bit physical WBC registers (`kind_reg`), but `LoadedSymbols` mapped `AbiScalar::I8/I16` and `TypeRef::I8/I16` to `RegType::I64`. Classes with `int8`/`int16` fields failed WBC build with `E_HYBRID_STACKMAP ... expected: I64, found: I32`, and narrow signed method signatures disagreed between local code (`MethodCode.sig`) and the image ABI symbol table (`ctx.natives`).

## What Changes

- Map `AbiScalar::I8/I16` and `TypeRef::I8/I16` to `RegType::I32` in `LoadedSymbols` alongside `I32/U8/U16/U32`.
- Add VM/native/WBC fixture covering narrow signed/unsigned class field construction, reads/writes, compound-assignment wrapping, and method calls with narrow parameters/returns.

## Impact

Fixes WBC lowering/loading for narrow signed class fields and virtual method signatures; matches existing scalar register physical slot convention. No change to VM/native semantics, narrow value ranges, archive format or ABI enum numbering.
