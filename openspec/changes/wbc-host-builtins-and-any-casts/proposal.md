## Why

Remaining WBC runtime gaps rejected valid VM programs after lowering: `Net.TcpSendWindow`, `Http.Get/Post`, `Net.HttpFetch` and `Http.Serve` were missing from the WBC host-call runtime, while dynamic `Channel.TryReceive()` scalar casts only supported loose `any -> i64` conversion for 32/64-bit integers. Websocket and complete `Sys.Sync*` dispatch also lacked focused VM/WBC differential coverage.

## What Changes

- Route `Net.TcpSendWindow` through `net_call_registry` with the same checked owner/window bounds as VM; share canonical `Http.Get/Post` and `Net.HttpFetch` helpers between VM and WBC; make WBC `Http.Serve` resolve the named handler in the loaded program and invoke it through the same single-connection HTTP loop.
- Add WBC builtins 615–618 (`ANY_CAST_INT`, `ANY_CAST_BOOL`, `ANY_CAST_F64`, `ANY_CAST_STR`) with target tags and runtime recovery matching `checked_any_cast`: exact integer width/sign fit, strict bool, exact float32 roundtrip, and string type check; update lowering for all scalar casts out of `any`.
- Add VM/WBC parity and rejection tests for dynamic TryReceive casts, Net echo windows, HTTP clients/fetch/serve, WebSocket listen/error dispatch and all Sys.Sync primitives.

## Impact

Append-only WBC builtin IDs 615–618; existing archives and wire format remain valid. WBC `Http.Serve` now works when invoked through the loaded-library runtime (including CLI/embed/host registries) and explicitly errors without a loaded program context. Native AOT source limits for dynamic `any` casts and Net windows are unchanged and documented. No ABI/layout/archive format change.
