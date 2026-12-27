## Why

WBC channel lowering only handled signed 32/64-bit integer element kinds cleanly: `Channel<uint8/uint16/uint32/uint64>` and narrow signed channels failed IR verification on `Send`/`TrySend` or lost unsigned payload identity through `TryReceive()` dynamic `any` casts. VM keeps `UInt` values with exact width/sign recovery, so WBC needed typed unsigned send paths and unsigned channel value preservation.

## What Changes

- Add append-only WBC builtins 619–622 (`CHANNEL_SEND_U32`, `CHANNEL_TRY_SEND_U32`, `CHANNEL_SEND_U64`, `CHANNEL_TRY_SEND_U64`).
- Add `WbcChannelValue::UInt(u64)` and preserve unsigned values through send/try-send, receive, receiveOr and TryReceive dynamic `any` conversion; add integer register-class compatibility in scalar IR verification for channel integer builtins.
- Lower channel element kinds so signed narrow/32 use existing I32/I64 builtins, unsigned <=32 use U32 unsigned builtins, unsigned 64 uses U64 unsigned builtins.
- Extend VM/WBC differential tests with `Channel<uint8/uint32/uint64>` and `Channel<int8>` positive transfers and unsigned overflow rejection diagnostics.

## Impact

Fixes WBC lowering/runtime for previously failing unsigned/narrow Channel element types. Builtin IDs are append-only and no archive/ABI format changed. VM semantics are unchanged; native AOT limits for dynamic any casts remain documented.
