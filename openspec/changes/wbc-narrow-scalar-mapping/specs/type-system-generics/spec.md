## ADDED Requirements

### Requirement: WBC narrow signed register mapping
WBC symbol tables MUST map narrow signed integers (`int8`/`int16`) in fields, ABI signatures and type references to the same 32-bit logical register type used by the scalar register lowerer. Classes with narrow signed fields and methods taking/returning narrow signed/unsigned integers MUST build and execute identically in VM, native AOT and WBC.

#### Scenario: Narrow class fields roundtrip
- **WHEN** a class declares `int8`, `int16`, `uint8` and `uint16` fields and methods
- **THEN** constructing, reading, writing, wrapping compound assignments and calling methods produce identical results in VM, native AOT and WBC.

#### Scenario: Narrow method virtual dispatch
- **WHEN** a concrete class method accepts/returns `int8`, `int16`, `uint8` or `uint16`
- **THEN** WBC verification accepts the call using the image signature and local code signature consistently.
