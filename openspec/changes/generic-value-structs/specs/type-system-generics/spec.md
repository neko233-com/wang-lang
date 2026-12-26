## ADDED Requirements

### Requirement: Inferred generic value struct layouts
A value `struct` with one or two type parameters and 1–4 fields MUST support fields whose types are bare declared parameters or fixed `int32`, `int64`, `uint32`, `uint64` or `float32` scalars, with every parameter appearing at least once. Construction MUST infer concrete parameter types from fields or accept an explicit scalar tuple; shared parameters MUST agree. Concrete private instances MUST compute POD layouts by declaration order and preserve whole-value copy semantics on VM, WBC and native AOT. Unsupported field types (`bool`, `string`, `float64`, arrays, nested structs), methods, interfaces, annotations, unused parameters, mismatched shared types and bad explicit tuples MUST fail checking with explicit diagnostics.

#### Scenario: Generic value struct layout and copies
- **WHEN** `struct ScalarPair<T> { x:T; y:T; }` is constructed as `{ x:11, y:22 }` and `ScalarPair<int64>`, and `MixedShape<A,B>` mixes parameters and fixed scalars
- **THEN** layouts match declaration order/alignment, whole-value copy keeps old values, explicit tuples use parameter arity, and VM/WBC/native outputs match.

#### Scenario: Unsupported generic value struct shapes stay rejected
- **WHEN** a generic value struct declares bool/string/float64/nested fields, methods, an unused parameter or code passes mismatched shared parameter types
- **THEN** checking fails without materializing an invalid POD layout.
