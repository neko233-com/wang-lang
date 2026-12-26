## Design

- `InlineSum::is_explicit_class_field` admits owned payload layouts in addition to the existing scalar Option<bool/int32/uint32> slots. Checker field validation and AOT class slot checks reuse that predicate; field type remains one I64/Ref handle.
- Globals allow owned sum layouts only when initialized; `requires_initializer` includes owned inline sums and non-owned scalar sums remain rejected by global storage. `hot` owned globals are rejected explicitly with E_OPTION_CONTEXT/E_RESULT_CONTEXT.
- VM objects/globals store `Value::OwnedResult` Rc boxes; reads clone values and writes drop old boxes. WBC field/global metadata uses Ref/type code 3: get wraps host sum values into handles, set stores the cloned `HostValue::OwnedResult`, and global init/get/set use existing handle/global slots.
- AOT constructor field initializer applies `own_result` for owned sums (Call/Match transfer, Ident/Field retain); field assignment already retains RHS before releasing previous slot. Global assignment order is fixed to evaluate/retain RHS before loading/releasing the previous owned slot, preventing self-assignment dangling handles. Owned global init uses own_result and `release_globals` releases at frame/test end.
- Reflection FieldWrite keeps inline sums ExplicitOnly; DefaultConstructor rejects classes with owned fields via FieldDefault::check.
