## ADDED Requirements

### Requirement: Multiple nominal interface bounds on ordinary generic functions
An ordinary synchronous free function with one bare type parameter MAY declare one or more nominal interface bounds `T: A`, `T: A + B`. Template bodies MUST be checked against the union of declared interface scalar methods and reject calls outside it or with unsupported scalar signatures. Invalid declarations, arguments and bodies MUST fail with `E_GENERIC_BOUND_DECL` / `E_GENERIC_BOUND_ARGUMENT` / `E_GENERIC_BOUND_BODY` on VM, WBC and native AOT.

#### Scenario: Combined capability interfaces dispatch concrete class
- **WHEN** `Combine<T: IAdd + IMul>(x: T, n: int32)` calls `x.Mul(x.Add(n))` for two concrete classes implementing both interfaces
- **THEN** checking generates one private direct-call specialization per class and VM/WBC/native produce matching results.
- **AND** A concrete call MUST infer one exact class implementing all bound interfaces. Each call site MUST resolve to the originating interface's accessible exact scalar method.

#### Scenario: Duplicate or missing interfaces rejected
- **WHEN** a declaration repeats a bound or combines interfaces sharing a method name, or a call supplies a class missing one interface
- **THEN** checking fails with the corresponding generic-bound diagnostic without emitting an erased fallback.
- **AND** Every bound MUST name a visible interface without type arguments and without duplicate interfaces. Interfaces combined on one parameter MUST NOT share a method name.
