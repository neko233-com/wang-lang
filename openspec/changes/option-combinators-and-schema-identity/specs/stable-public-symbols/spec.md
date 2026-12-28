## ADDED Requirements

### Requirement: Package-scoped persistent schema and field identities
The stable-symbol query MUST list explicit `@WangSchema` and `@WangRecord` declarations under `schemas`, with `SchemaId` derived from `(package namespace, contract kind, declared schema id)` and `FieldId` derived from `(SchemaId, declared numeric field id)`. Schema IDs MUST survive package version changes, class renames and field reordering. Field IDs MUST survive renames and tombstones. Deleted numeric IDs MUST NOT be reused by another declaration.

#### Scenario: Version and field evolution
- **WHEN** a schema increments version, renames its class or fields, reorders fields, and retains a removed field as reserved
- **THEN** the schema ID, surviving field IDs and reserved field ID stay unchanged while newly added field IDs are distinct.

#### Scenario: Package isolation
- **WHEN** two packages use the same declared schema ID under different `[package].stable_id` namespaces
- **THEN** their schema and field IDs are distinct.
