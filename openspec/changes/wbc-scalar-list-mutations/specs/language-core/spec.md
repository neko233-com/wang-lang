## ADDED Requirements

### Requirement: WBC scalar list mutation and float32 loops
WBC MUST support scalar list `AddRange`, `Fill`, `Truncate`, `Swap`, `Reverse`, `Remove`, `RemoveAt` and `RemoveValue` for int32/int64/float32/float64/bool/string elements with VM-identical success values and bounds rejection. `float32` compound assignments and loops MUST round every operation in binary32 through the F32 arithmetic builtins and match VM/native results.

#### Scenario: Scalar list mutations
- **WHEN** a program runs AddRange/Swap/Reverse/Fill/RemoveAt/Remove/RemoveValue/Truncate on scalar and string lists
- **THEN** VM, native AOT and WBC produce identical results; out-of-bounds remove fails with `remove index out of bounds`.

#### Scenario: Float32 loops and compound assignments
- **WHEN** a program accumulates `float32` values in locals, class fields or list indices using `+=`/`-=`/`*=`/`/=`
- **THEN** each step rounds to binary32 and matches VM/native, including loop accumulation order.
