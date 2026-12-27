## Why

WBC `HybridRegistry` only copied same-named same-register-type `hot var` values. Class instances marked `@WangSchema` kept old display-named objects, so field renames, added/retired fields and schema compatibility checks did not work on `.wanglib` hot reload even though section 13 already carries durable SchemaId/FieldId metadata.

## What Changes

- Retain decoded section 13 schema identities on `LoadedLib`.
- Validate `@WangSchema` evolution before global initialization: missing schema/marking toggle, class/module change, version downgrade, same-version edits, field type changes, removed active fields without `@WangReservedField`, reused/removed reserved IDs and wire changes reject with `E_HOT_SCHEMA_INCOMPATIBLE`.
- Migrate hot `Ref` globals whose old value is a schema-marked class instance: match fields by declared field ID, retain values across field rename/reorder, copy across aliases, default newly added fields from their type (zero/empty/null), discard retired fields, and instantiate with the new class type handle.
- Snapshot/restore the host handle table around candidate loading so failed migrations leave old objects, slots, handles and generation untouched.
- Add direct WBC registry reload tests for migration, reorder, aliases/defaults, all rejection boundaries and handle rollback.

## Impact

WBC hot reload now performs durable field-ID schema migration for flat `@WangSchema` scalar/string/bytes/json class fields. Unmarked class behavior and VM/native paths are unchanged. WBC archives do not encode source `@Default` annotations, so newly added WBC fields use type defaults (0/0.0/empty string/empty bytes/json null); source hot reload remains required when `@Default` expressions/member defaults are needed.
