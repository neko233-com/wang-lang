## Design

- `container.rs` owns `SECTION_SCHEMA_DEFAULTS = 14`, `WbcSchemaDefaultValue`, `WbcSchemaDefaultEntry`, strict value/entry validation and round-trip encoding; `Lib2Image.schema_defaults` carries the decoded entries and `LoadedLib.schema_defaults()` exposes them.
- `hybrid/build.rs::collect_wbc_schema_metadata` emits identities and defaults together. For every active hot schema field with `@Default`, it resolves the single literal in annotation order (positional, `value =`, or invalid), checks `IntTy::wrap` / `UIntTy::max` / float finiteness and binary32 normalization, and stores `Invalid(reason)` instead of failing the build so candidates remain loadable until migration actually constructs that field.
- `hybrid/vm.rs::migrate_wbc_hot_ref` checks section 14 metadata by schema id + declared id for new fields, converts values to `HostValue` at `path.field`, and rejects `Invalid` with `E_HOT_SCHEMA_INCOMPATIBLE` before handle table/generation commit. Unannotated or section-14-less fields fall back to `wbc_schema_default`.
- Error paths preserve old globals, handles and generation through the existing prepare_load snapshot.
