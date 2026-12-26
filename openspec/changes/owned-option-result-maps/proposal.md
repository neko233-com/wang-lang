## Why

Owned `Option<string/bytes>` and single-owned-arm `Result` values were supported in lists and queues, but `Map` values still rejected them. Applications need optional/result payloads stored under scalar/string/byte keys.

## What Changes

- Allow direct owned `Option`/`Result` payloads as `Map`/`ReadOnlyMap` values when the key is a non-owned scalar/string/bytes-like key; reject owned-sum keys, nested containers and scalar sums.
- Support `Set`, `Get`, `GetOr`, `Has`, `Remove`, `Clear`, `Len`, `Keys`, class fields and non-hot globals with retained reads, overwrite release, transferred removal and per-value Clear release across VM, WBC and native AOT.
- Reject `Map.Values` snapshots of owned values and keep `Set`/`Array`/nested-container rejections.

## Impact

Extends owned containers to Map values only. Existing Map key/value behavior, syntax, layout/ABI and archive format are unchanged.
