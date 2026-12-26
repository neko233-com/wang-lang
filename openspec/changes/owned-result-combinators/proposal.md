## Why

`Result<string/bytes, ...>` and `Result<..., string/bytes>` carriers already support construction, matching, `Result.Try`, `ToOption`/`OkOr`, and scalar callback combinators, but `Result.Map`/`MapErr`/`AndThen`/`OrElse` were checker/AOT-rejected for owned payloads. This forced manual matches around recoverable text/blob results. Extend the existing combinators to owned payloads without introducing GC, anonymous closures or two-owned-arm Results.

## What Changes

- `Result.Map`/`MapErr` transform the selected scalar or owned payload while preserving the untouched arm across VM, WBC and native AOT.
- `Result.AndThen`/`OrElse` invoke a named synchronous callback only on Ok/Error respectively, require the callback Result to preserve the skipped arm payload type, and short-circuit without invoking it.
- Outputs remain single-owned-arm Result layouts; two-owned-arm results, unsupported payloads, wrong callback signatures and non-Result callbacks are rejected at check time. Empty strings/bytes are handled as present payloads.
- Field/global/container/erasure/async/task/FFI restrictions for owned Results remain; anonymous closures remain unimplemented.

## Impact

Pure language/runtime capability extension on the checked inline Result carrier. No C ABI, compact layout, GC or WBC format change. Existing scalar Result combinator behavior is preserved.
