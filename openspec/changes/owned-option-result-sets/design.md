## Design

- Checker generalizes `owned_sum_container` to `Set`/`ReadOnlySet`; type resolution, expressions, calls, class fields, globals and `Set.New()` coercion accept direct owned sums while rejecting `Set.Values`.
- VM `Value::Set` stores `Rc`-backed `Value` entries and `call_set_method` uses `values_equal` (structural for owned sums), so Add/Has/Remove/Clear preserve ownership automatically.
- WBC `ElemOps::InlineSum` tag maps to the existing Ref Set builtins over `HostValue::Set`, whose runtime uses `values_equal`, so Add/Has/Remove/Clear/Len work without new builtin ids.
- AOT `set_method` acquires owned values on Add and scans stored handles with `owned_sum_equal`; duplicate adds release the new strong reference, removals remove and release the matched slot, Clear pops/releases every slot; Has returns the scan result without mutating.
