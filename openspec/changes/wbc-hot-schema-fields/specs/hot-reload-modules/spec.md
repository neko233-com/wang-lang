## ADDED Requirements

### Requirement: WBC durable field-ID schema migration
WBC hot reload MUST validate and migrate `@WangSchema` class instances using the durable SchemaId/FieldId metadata carried by the archive instead of display names or field offsets. Retained field IDs MUST preserve values across field rename/reorder and object aliasing; newly added fields MUST take type defaults; incompatible schema evolution MUST reject the candidate and preserve the old generation, globals, handles and storage.

#### Scenario: Rename and add fields
- **WHEN** v2 renames a field, adds a new field and retires an old ID via `@WangReservedField`
- **THEN** the old value is readable through the renamed field, the new field reads its type zero/empty default, and the retired value is dropped.

#### Scenario: Same-version reorder vs edit
- **WHEN** v2 reorders fields without bumping version, or changes fields without bumping version
- **THEN** reorder loads preserving values and same-version field edits reject with `E_HOT_SCHEMA_INCOMPATIBLE`.

#### Scenario: Incompatible evolution and rollback
- **WHEN** a candidate removes a schema/tombstone, reuses a tombstone, downgrades, changes field type/class/module, toggles marking or changes a hot global type
- **THEN** loading fails with `E_HOT_SCHEMA_INCOMPATIBLE`, handle count/state is restored and the old generation continues serving.
