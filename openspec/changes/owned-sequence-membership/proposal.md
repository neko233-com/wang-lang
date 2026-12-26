## Why

Owned Option/Result sequences supported mutation and indexing but rejected membership operations (`Contains`/`IndexOf`/`CountOf`/`RemoveValue`), forcing manual scans and leaving WBC lowering gaps for those methods.

## What Changes

- Allow structural-equality `Contains`/`IndexOf`/`CountOf`/`RemoveValue` on owned `List`/`ReadOnlyList`/inferred `Array` sequences.
- Add WBC hosted `SEQ_SUM_INDEX_OF`/`COUNT_OF`/`REMOVE_VALUE` builtins over `values_equal`.
- Emit AOT structural-equality scan loops using the existing owned-sum comparator; `RemoveValue` removes and releases the matched slot.
- Keep Linq callback methods (`Where`/`Map`/`Any`/`All`/`Count`/`First`) explicitly rejected.

## Impact

Extends membership operations for owned sequences across VM/WBC/native AOT without layout/ABI/archive format changes.
