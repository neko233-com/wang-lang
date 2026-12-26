## Design

- Checker removes equality method names from the owned-sequence rejection list, keeping callback Linq methods rejected.
- VM already uses `values_equal` for sequence membership; owned Option/Result values compare structurally.
- WBC reuses `BUILTIN_SEQ_CONTAINS_REF` for contains and adds append-only hosted builtins 592–594 for index-of/count-of/remove-value; all use `HostValue` clones and `values_equal`.
- AOT list/array methods call `emit_owned_sum_set_index` for first match, a new `emit_owned_sum_count` loop for counts, and remove matched slots through `list_remove` plus `own(drop, removed)` release.
