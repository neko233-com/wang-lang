## ADDED Requirements

### Requirement: Checked compile-time name queries

Wang MUST check the single operand of `nameof` and `typeof` and return an ordinary string without evaluating the operand. `nameof` MUST return the selected declaration or member spelling. `typeof` MUST return the declared or inferred static type. The checker MUST reject unresolved, inaccessible or malformed targets. Ordinary annotations MUST admit declaration paths for `nameof` and named types for `typeof`. No runtime query opcode or new annotation metadata value is required.

#### Scenario: An imported class exposes a field used by inspector metadata

- **WHEN** source contains `@ShowIf(nameof(lib.Review.enabled))` and lib.Review declares enabled
- **THEN** reflection reads the string enabled, and a misspelled or private declaration is rejected.

#### Scenario: A query contains an index or function call

- **WHEN** `typeof(items.Get(99))` is checked for an empty list of int32
- **THEN** the result is int32 and no access or bounds trap occurs.

#### Scenario: Reflection retains guardrails

- **WHEN** `Reflect.New(typeof(Cell))` selects a short name shared by two classes
- **THEN** the same ambiguity diagnostic is emitted as for a direct string literal.
