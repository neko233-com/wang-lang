## Why

Map, Set and Queue containers lacked the read-only `IsEmpty()` query already available on lists, and WBC lowering had no method arm for it.

## Changes

- Add `IsEmpty()` to Map/ReadOnlyMap, Set/ReadOnlySet and Queue in the checker.
- Implement VM and AOT container emptiness checks and WBC lowering via existing `BUILTIN_SEQ_IS_EMPTY`.

## Impact

Adds a read-only query only; container storage, ownership and archive formats are unchanged.
