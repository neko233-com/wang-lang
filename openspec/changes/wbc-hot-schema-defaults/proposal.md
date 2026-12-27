## Why

WBC hot reload migrated durable `@WangSchema` fields by ID, but newly added fields always received the type zero value because the archive did not carry source `@Default` annotations. Source VM/native hot reload already took `@Default(<literal>)` on new fields; `.wanglib` hot reload silently ignored it.

## What Changes

- Add optional `WANGWBC1` section 14 (`schema defaults`) with `WbcSchemaDefaultEntry { schema_id, declared_id, value }` where value is Bool, Int, UInt, Float, Str or explicit Invalid(reason).
- Decode/encode validation: sorted unique `(schema_id, declared_id)`, existing schema id, active field declared id, finite floats, non-empty text within byte/entry/node limits.
- Build collects `@Default` annotations on active `@WangSchema` fields (bool, signed/unsigned integer range-checked, float with float32 canonicalization, string) and records invalid annotations as rejection reasons.
- WBC hot migration uses section 14 defaults for newly added fields; invalid defaults reject the whole candidate with `E_HOT_SCHEMA_INCOMPATIBLE` and restore old generation/handles/values. Archives without section 14 keep type-zero behavior; `@Default(member)` and nested class defaults remain source-only because `@WangSchema` field types do not include enums or classes.

## Impact

Additive optional container section; no ABI or existing section format change. Existing archives without section 14 still load and use type zero for new fields. `@WangSchema` constraints on field types are unchanged.
