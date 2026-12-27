## ADDED Requirements

### Requirement: Mutable fields in inferred generic classes
An inferred generic class MAY declare `readonly` or mutable fields of bare parameter type or concrete built-in scalar type. Construction MUST initialize each declared field exactly once in declaration order and infer shared parameter types consistently.

#### Scenario: Mutable parameter and fixed scalar fields update with concrete types
- **WHEN** `class Cell<T> { value: T; count: int32; }` is constructed with int32 or string `value` and then fields are assigned/updated
- **THEN** after the concrete instance type is established, assignment and compound assignment to mutable fields MUST be accepted only when the value matches the concrete field type on VM, WBC and native AOT. Getter results MUST reflect the updated values.

#### Scenario: Readonly field stays protected
- **WHEN** an inferred generic class declares a `readonly` field and code assigns to it
- **THEN** checking MUST reject writes to `readonly` fields with a readonly-field diagnostic.

#### Scenario: Reject writes to incompatible fields
- **WHEN** a constructor or field assignment uses an array, an unsupported value or a mismatched type
- **THEN** checking MUST fail before execution.
