## Design

- `checker.rs`: extend `Type::ReadOnlyList` method table with `IsEmpty` -> bool, `Last` -> T, `IndexOf`/`CountOf` -> int32.
- WBC bytecode: append IDs 595–606 for Last/IndexOf/CountOf over I32/I64/F64/Bool; signatures mirror scalar element types.
- `ir/register/lower.rs`: route scalar queries to new builtins, owned/ref queries to existing SUM builtins, and IsEmpty to existing builtin; `hybrid/vm.rs` executes scalar queries over HostValue lists using `values_equal`.
- `verify.rs` and `wbc_backend.rs` register/classify the new builtins, with fix for `CONTAINS_I32` param layout.
