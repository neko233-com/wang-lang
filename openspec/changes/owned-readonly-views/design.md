## Design

- Extend `owned_list_coercion` in `checker.rs` with `Type::Array(inner)` alongside `List`/`ReadOnlyList`; `assignable` already allows Array/List to ReadOnlyList and enforces element equality for owned sums.
- Reuse shared runtime container references; ReadOnly* types are checked views over the same storage, so no AOT/WBC representation change is needed.
- Add VM/native/WBC fixture plus checker rejection matrix.
