## Why

WBC program globals only encoded I32/I64/F64/Ref and rejected module globals typed int8/int16/uint8/uint16/float32 as unsupported; scalar functions reading/writing them failed WBC lowering with `UnknownSymbol("global ...")`. Narrow global reads also could not widen to int32/int64 in returns/initialization.

## What Changes

- Extend `GlobalEntry.reg_type` with append-only codes 4=I8, 5=I16, 6=U8, 7=U16, 8=F32; physical slots still map to I32/F64. Existing 0..3 encodings remain unchanged.
- Lower narrow/float32 globals through existing GlobalGet/Set opcodes and initialization graph.
- Allow direct global reads and cheap same-sign lossless integer widening when assigning/returning a narrow global without enabling general mixed-width arithmetic inside scalar register lowering.
- Add VM/native/WBC fixture and hot reload type-change rejection test.

## Impact

Closes WBC lowering gap for narrow and float32 module globals and prevents hot reload from preserving a narrow global value across a type/width change. Program wire field `reg_type` gains new allowed values 4..8; no section layout changes beyond existing u8 field.
