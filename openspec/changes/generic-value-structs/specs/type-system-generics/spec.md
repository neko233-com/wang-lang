## ADDED Requirements

### Requirement: Inferred generic value struct layouts
A value `struct` with one or two type parameters and 1–4 fields MUST support fields whose types are bare declared parameters, fixed `int32`, `int64`, `uint32`, `uint64` or `float32` scalars, non-generic value `struct` records in the same module, or fixed arrays of those scalar/record elements within the 4 scalar-leaf layout limit, with every parameter appearing at least once.

#### Scenario: Generic value struct layout and copies
- **WHEN** `struct ScalarPair<T> { x:T; y:T; }` is constructed as `{ x:11, y:22 }` and `ScalarPair<int64>`, `MixedShape<A,B>` mixes parameters and fixed scalars, and `Packed<T>`/`Blocks<T>` embed non-generic value records and fixed arrays (including `Boxed<T>` inferred with a value record parameter)
- **THEN** layouts match declaration order/alignment, whole-value copy keeps old values, explicit tuples use parameter arity, non-scalar parameter keys encode nominal types, and VM/WBC/native outputs match.
- **AND** Construction MUST infer concrete parameter types from fields (including non-generic value struct parameters) or accept an explicit scalar tuple. Shared parameters MUST agree.
- **AND** Concrete private instances MUST compute POD layouts by declaration order and preserve whole-value copy semantics on VM, WBC and native AOT.

#### Scenario: Unsupported generic value struct shapes stay rejected
- **WHEN** a generic value struct declares unsupported field types (`bool`, `string`, `float64`, classes, generic nested templates or arrays of bare parameters), methods, interfaces, annotations or unused parameters, or a constructor supplies mismatched shared types or bad explicit tuples
- **THEN** checking MUST fail with explicit diagnostics without materializing an invalid POD layout.
