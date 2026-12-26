## Design

- `checker::owned_sum_container` includes `Type::Array(inner)` with direct owned payload; `Map.Values`/`Set.Values` explicit rejection blocks are removed. Array expressions now pass context checks; operations share list checking.
- VM `Value::Array` clones `Rc` values; `Map.Values`/`Set.Values` build arrays of cloned values so snapshots keep payload references independently.
- WBC lowers array literals and array methods via existing InlineSum↔Ref sequence builtins; Map/Set Values return hosted list handles with cloned `Value` entries.
- AOT `map_method Values`/`set_method Values` obtain raw snapshot lists and run `emit_owned_sum_retain_all` so each slot owns a strong reference; array mutation paths use the same owned list methods (`own_result`, overwrite release, Clear/Truncate loop release).
- Explicit `Array<...>` annotations remain unsupported by the existing type resolver; equality/callback array methods stay rejected.
