## Why

Owned `Option<string/bytes>` and single-owned-arm `Result` values are now supported in `List`/`ReadOnlyList`, but FIFO `Queue` still rejected direct owned element types. Applications need owned optional/result payloads in queues as well.

## What Changes

- Allow direct owned `Option`/`Result` payloads as `Queue` elements in checker type resolution, expressions, calls, class fields and non-hot globals.
- Support `Push`/`Enqueue`, `Peek`, `Pop`/`Dequeue`, `Clear` and `Len` with retained peek copies, transferred pop ownership and per-slot clear release in VM, WBC and native AOT.
- Keep `Set`/`Map`/`Array`, nested containers and equality/callback methods explicitly rejected.

## Impact

Extends the owned container slice to FIFO queues. Existing queue ordering/trap semantics, non-owned containers, syntax, ABI/layout and archive formats are unchanged.
