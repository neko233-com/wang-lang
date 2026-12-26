## ADDED Requirements

### Requirement: Owned Option/Result class fields and globals
Ordinary non-generic class fields and non-hot module globals MUST accept owned `Option<string>`, `Option<bytes>` and single-owned-arm `Result<string/bytes, ...>` / `Result<..., string/bytes>` with explicit initialization. Construction, reads, copies, field/global assignment and self-assignment MUST preserve payload contents and ownership, releasing the previous value only after acquiring the right-hand side; empty string/bytes MUST remain distinct from `None`. VM, WBC and native AOT MUST agree. Containers, erasure, async/task signatures, FFI, `hot` owned globals, `Reflect.New` default construction and `Reflect.FieldSet` MUST reject explicitly. Missing owned global initializers MUST report `E_GLOBAL_INIT_REQUIRED`.

#### Scenario: Field copy and overwrite stay independent
- **WHEN** an owned `Option<string>` field is copied to a local and then overwritten with `Some("")` or `None`
- **THEN** the saved copy retains its original text while the field reflects the new value, and the refcount-backed box remains valid in VM, WBC and AOT.

#### Scenario: Self-assignment does not dangle
- **WHEN** an owned field or non-hot global is assigned to itself (`box.ok = box.ok` / `global = global`)
- **THEN** the right-hand value is retained before the previous slot is released and the result remains readable.

#### Scenario: Reflection and hot globals stay closed
- **WHEN** a class with an owned field is passed to `Reflect.New`/`Reflect.FieldSet`, or an owned `hot var` global is declared
- **THEN** checking rejects with the stable reflection or context diagnostic.
