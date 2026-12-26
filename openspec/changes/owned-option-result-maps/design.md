## Design

- Checker adds `owned_sum_map` for `Map`/`ReadOnlyMap` whose value is a direct owned `InlineSum`; key must have no inline sum anywhere. Class fields, globals, expression context, method argument guards and `Map.New()` coercion recognize the same shape. `Map.Values` is rejected explicitly.
- VM uses `Value::Map` `Rc<RefCell<Vec<(Value,Value)>>>`; cloning preserves payload `Rc` counts and overwrite/clear/remove drop old values.
- WBC already encodes InlineSum as a Ref handle; adding `ElemOps::InlineSum` reuse makes typed Map Set/Get/GetOr/Has/Remove/Clear/Len/Keys builtins work over `HostValue` clones/structural key lookup.
- AOT: `map_method Set` uses `own_result` and releases the previous slot via `map_get`; `Clear` copies values to a snapshot and pops/releases each before clearing the map; `GetOr` branches on `map_has` to retain an existing value and release an unused owned fallback; `map_access.rs` retains `Get` values and transfers `Remove` values. `Map.Values` and owned-sum keys stay rejected.
