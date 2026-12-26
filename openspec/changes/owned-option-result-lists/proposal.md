## Why

Owned `Option<string/bytes>` and single-owned-arm `Result` already worked as locals, parameters, returns, class fields and globals, but every generic container rejected them. Applications could not keep optional text/bytes or recoverable results in lists, blocking the owned container slice.

## What Changes

- Allow direct owned `Option`/`Result` payloads as `List` / `ReadOnlyList` elements in checker type resolution, expressions, calls, class fields and non-hot globals.
- Support list reads/writes (`Push`/`Add`, `Insert`, `Get`, `Set`, `Pop`, `Remove`/`RemoveAt`, `Clear`, `AddRange`, `Fill`, `Truncate`, `Swap`, `Reverse`, `Last`, `Len`, index read/write) with reference-counted element copies and overwrite release in VM, WBC and native AOT.
- Add WBC hosted `SEQ_SUM_*` builtins and allow `InlineSum` host handle compatibility in register verification; extend AOT lowering to retain/release owned list elements across mutation operations.
- Keep explicit rejection for other containers (`Set`/`Queue`/`Map`/`Array`), nested `List<List<...>>`, and list operations needing element equality/callbacks (`Contains`/`IndexOf`/`CountOf`/`RemoveValue`/Linq).

## Impact

Language surface extension for containers. Existing non-owned list behavior, syntax, ABI/layout/archive format and other container rejections are unchanged.
