## Design

- `WbcChannelValue` gains `UInt(u64)`. Unsigned send builtins convert `BcValue::I32`/`I64` raw bits into `UInt` so `TryReceive` yields `HostValue::UInt`; converted `Receive`/`ReceiveOr` return raw bits in the target register type and `TryReceiveOption` preserves unsigned values.
- `builtin_signature`/`builtin_sig` define 619–622; `channel_integer_builtin` compatibility lets narrow/unsigned integer kinds share the I32/I64 register class expected by channel builtins while retaining their `Kind` for cast/canonical checks.
- Lowering selects unsigned U32 builtins for U8/U16/U32 elements, U64 builtins for U64, and existing signed I32/I64 builtins for signed widths.
- Tests compare VM/WBC outputs and rejection diagnostics for unsigned high-bit values and narrow signed negatives.
