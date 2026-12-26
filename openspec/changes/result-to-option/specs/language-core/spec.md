## ADDED Requirements

### Requirement: Result.ToOption scalar conversion
Checked scalar `Result<Ok, Err>` without owned string/bytes payloads MUST support `Result.ToOption(result)` returning `Option<Ok>`: Ok payloads become `Some(payload)`, Error discards its payload and becomes `None`. VM, WBC and native AOT MUST agree including wide/split Ok payloads. Non-Result operands and owned Result payloads MUST be rejected at check time.

#### Scenario: Ok and Error conversion
- **WHEN** `Result.ToOption(Result.Ok(42))` and `Result.ToOption(Result.Error(-7))` are evaluated
- **THEN** the results are `Option.Some(42)` and `Option.None()` respectively across VM, WBC and native AOT.

#### Scenario: Owned payload refusal
- **WHEN** `Result.ToOption` receives `Result<string, int32>`
- **THEN** checking reports `E_RESULT_TO_OPTION_OWNED`.
