## Design

- Checker method tables expose `IsEmpty() -> bool` for the five container receivers.
- VM call_map/set/queue_method return `Value::Bool(...is_empty())`.
- WBC lower.rs routes Map/Set/Queue/Array/List `IsEmpty` to `BUILTIN_SEQ_IS_EMPTY`; HybridHost already handles Map/Set/Queue/Array/List/Bytes/String.
- AOT map/set/queue methods call existing len runtime functions and compare against zero.
