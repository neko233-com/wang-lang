## ADDED Requirements

### Requirement: Mutable fields in inferred generic classes
An inferred generic class MAY declare `readonly` or mutable fields of bare parameter type or concrete built-in scalar type. Construction MUST initialize each declared field exactly once in declaration order and infer shared parameter types consistently. After the concrete instance type is established, assignment and compound assignment to mutable fields MUST be accepted only when the value matches the concrete field type on VM, WBC and native AOT. `readonly` fields MUST remain rejected for writes, and arrays/unsupported values or mismatched types MUST fail checking.

#### Scenario: Mutable parameter and fixed scalar fields update with concrete types
- **WHEN** `class Cell<T> { value: T; count: int32; }` is constructed with int32 or string `value` and then fields are assigned/updated
- **THEN** VM/WBC/native produce matching updated values and getter results, while assigning a different concrete type or throwing an array into a field fails checking.

#### Scenario: Readonly field stays protected
- **WHEN** an inferred generic class declares a `readonly` field and code assigns to it
- **THEN** checking reports the readonly-field rejection.
