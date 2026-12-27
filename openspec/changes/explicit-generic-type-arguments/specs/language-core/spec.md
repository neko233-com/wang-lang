## ADDED Requirements

### Requirement: Explicit generic type arguments
Verified scalar/string generic free functions and concrete-class generic methods MUST accept explicit type arguments `name<Type,...>(args...)`. The number and concrete domain of explicit type arguments and each argument's expected concrete type MUST be checked before instantiating the same private specialization used by inferred calls.

#### Scenario: Explicit free function and method instantiation
- **WHEN** a program calls `identity<int32>(7)`, `pair<int64, string>(...)` and `picker.Choose<string>("x", "y")`
- **THEN** VM, WBC and native AOT produce identical results and exit status.
- **AND** Specialized generic methods MUST retain their owner-qualified identity so VM, WBC and native AOT agree.

#### Scenario: Reject invalid explicit type arguments
- **WHEN** explicit type arguments are supplied to a non-generic function, with wrong count/domain, or with mismatched concrete argument types
- **THEN** checking rejects with an actionable diagnostic and no backend executes it.
- **AND** Non-generic targets, wrong arity/domain and bounded nominal-interface generics MUST be rejected with `E_GENERIC_INFERENCE`.
