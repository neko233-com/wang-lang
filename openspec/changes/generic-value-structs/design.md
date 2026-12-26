## Design

- `register_struct` inserts the prefilled value `StructDef` and calls `register_generic_class` for templated value structs; `prove_template` enforces 1–2 params, 1–4 fields, no methods/interfaces/annotations and value-scalar or parameter field kinds.
- Construction reuses generic-field inference/explicit tuple logic; value structs accept only int32/int64/uint32/uint64/float32 concrete parameter types and fixed scalar fields use `check_expr(..., Some(expected))` so float/integer literals lower to the exact field type.
- Concrete instances clone the template with `type_params` cleared, fields substituted, `generic_instance` set to the template/parameter tuple; layout::check and AOT register-storage skip abstract templates while computing/verifying layouts for concrete value instances.
- WBC `hybrid/build.rs` value type metadata includes generic value instances so constructor/field lowering resolves the private type handle.
