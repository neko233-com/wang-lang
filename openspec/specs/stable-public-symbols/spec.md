# 稳定公共符号

## Purpose

Portable read-only source provenance and explicit checked symbol identities without altering executable keys or package artifacts.

## Requirements

### Requirement: SI1-explicit-checked-export — Explicit checked source identities only

The versioned stable-symbol query MUST consume checked public top-level source declarations which opt in via named `@WangSymbol(id = ...)` and an actual manifest with `[package].stable_id`, plus explicit public fields and methods of public top-level class/struct/interface declarations that opt in the same way. It MUST reject malformed, private, unsupported, owner-unmarked or colliding marks and MUST NOT synthesize identity from a short name, local path or transient module ID.

#### Scenario: A public declaration opts into the new query
- **WHEN** a checked package opts into stable identity and marks a public source symbol
- **THEN** the new query returns an ID in `wang-stable-symbols/1`, without changing existing session-local symbol query output

### Requirement: SI2-canonical-stable-binding — Canonical package and module binding

A durable binding MUST encode the declared package namespace and version, the locked Git origin and commit if external, the canonical package-relative UTF-8 module path, declaration kind and explicit symbol ID. It MUST reject duplicate declarations claiming the same binding or conflicting owners for one checked module.

#### Scenario: Rename or reorder without changing identity
- **WHEN** a checked source symbol is renamed or its checkout directory, import aliases or import traversal order changes without changing its identity tuple
- **THEN** the emitted stable ID remains unchanged

#### Scenario: Repeated library names and versions
- **WHEN** multiple locked dependencies expose the same library name or package namespace
- **THEN** different package versions or locked commits MUST distinguish their bound symbols

### Requirement: SI3-read-only-provenance — Reject unsupported or unverified identity

The query MUST verify unique pins and actual installed Git origin and commit without executing Wang code, fetching, switching cache state or rewriting package locks. It MUST refuse identity claims from unlocked/path dependencies or from archive-only inputs (including `.wanglib` / sidecar provenance claims) that lack checked local source, rather than guessing from their display fields.

#### Scenario: Cache or archive cannot prove the declared binding
- **WHEN** the cache is uninstalled, dirty, on another commit or ambiguous, or the input is a `.wanglib` / sidecar claim without checked local source
- **THEN** stable identity is refused without mutating the cache or emitting a partial result (archive input reports `E_STABLE_SYMBOL_ARCHIVE`)

### Requirement: SI4-persistent-schema-fields — Package-scoped schema and field identities

The same `wang-stable-symbols/1` response MUST include `schemas` for checked `@WangSchema` and `@WangRecord` class declarations. A `wsch1:` SchemaId MUST be derived from the package namespace, contract kind and explicit schema ID without package version, module path, class name or field ordering. A `wfld1:` FieldId MUST be derived from that SchemaId and the declared numeric field ID, remaining stable across renames and preserving reserved tombstones without permitting reuse. The query MUST fail without partial output if an included package cannot prove its source identity.

#### Scenario: Version, rename and reorder preserve identities
- **WHEN** a schema increments version, renames its class or fields, reorders fields, and converts a removed field to a reserved field
- **THEN** the schema ID, surviving field IDs and reserved field ID stay unchanged and newly added fields receive distinct IDs.

#### Scenario: Namespace separation
- **WHEN** two checked packages declare the same explicit schema ID under different package stable namespaces
- **THEN** their schema and field identities MUST be distinct.

### Requirement: SI5-explicit-member-identities — Explicit owner-scoped member identities

The `symbols` array MUST include public fields and public methods (including interface methods) marked with a valid `@WangSymbol(id = ...)` on a public top-level class, struct or interface that carries its own valid `@WangSymbol`. A member `wsym1:` identity MUST be derived from the package binding ID, canonical module path, member kind (`field`/`method`), explicit member ID and the owner's stable symbol ID; it MUST NOT depend on display names, declaration order, layout or type keys. Duplicate explicit member IDs within one owner MUST be rejected, while the same member ID under different owners or top-level MUST remain distinct. Private methods, members of private/unmarked owners and other non-public declarations MUST be rejected.

#### Scenario: Member rename and field reorder preserve identity
- **WHEN** a marked class, its marked field/method or their owner is renamed, and marked fields are reordered without changing owner/member explicit IDs or package/module
- **THEN** the surviving member `wsym1:` identities remain unchanged and the emitted `symbols` rows keep their `kind`, `name` and owner-scoped distinctness

#### Scenario: Invalid member marks are rejected
- **WHEN** a field or method is marked on a public owner without its own `@WangSymbol`, on a non-public owner, or a private method is marked, or two members of one owner claim the same explicit ID
- **THEN** ordinary check or the stable-symbol query fails with `E_STABLE_SYMBOL` and emits no partial identity result
