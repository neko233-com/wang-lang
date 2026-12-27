## ADDED Requirements

### Requirement: Repeated parameter fields in inferred generic classes
An inferred generic class with one or two type parameters MUST accept one or more readonly fields whose types are bare declared parameters or concrete built-in scalar types (`bool`, fixed-width signed/unsigned integer, float or `string`), provided every declared parameter appears in at least one field. Runtime behavior MUST match on VM, WBC and native AOT.

#### Scenario: Repeated parameter fields build exact layouts
- **WHEN** `class Pair<T> { readonly left:T; readonly right:T; }` is constructed with two int32 values, two strings or explicit `Pair<int32>`, and a `Triple<A,B>` mixes A/B/A fields
- **THEN** each instance maps its fields to ordered concrete parameter types, getters return exact slots, and VM/WBC/native outputs match.
- **AND** Instance identity and explicit constructor tuples MUST use ordered parameter types, not field count.

#### Scenario: Mismatched shared parameter stays rejected
- **WHEN** constructing `Pair<T>` with an int32 left field and int64 right field
- **THEN** fields sharing a parameter MUST map to the same concrete type at construction. Differing concrete arguments MUST be rejected with `E_GENERIC_CLASS_INFERENCE` without falling back to erasure.

#### Scenario: Fixed scalar field placement
- **WHEN** a generic class mixes parameter fields and fixed scalar fields
- **THEN** Fixed scalar fields MUST be type-checked exactly at construction and occupy their declared layout positions without consuming a parameter slot.

#### Scenario: Getter slots and declaration validity
- **WHEN** the checker validates a declaration and its getters
- **THEN** Each field MAY have at most one no-argument synchronous getter returning that same field, and the getter's declared return type/slot MUST match the field's parameter or fixed scalar type.
- **AND** Duplicate fields/getters, unused parameters and wrong getter slots (including returning a different field's parameter slot) MUST remain `E_GENERIC_CLASS_DECL` errors without falling back to erasure.
