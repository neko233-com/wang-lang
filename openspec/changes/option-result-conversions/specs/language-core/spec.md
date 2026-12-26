## ADDED Requirements

### Requirement: Result.ToOption scalar conversion
Checked scalar `Result<Ok, Err>` without owned string/bytes payloads MUST support `Result.ToOption(result)` returning `Option<Ok>`: Ok payloads become `Some(payload)`, Error discards its payload and becomes `None`. VM, WBC and native AOT MUST agree including wide/split Ok payloads. Non-Result operands and owned Result payloads MUST be rejected at check time.

#### Scenario: Ok and Error conversion
- **WHEN** `Result.ToOption(Result.Ok(42))` and `Result.ToOption(Result.Error(-7))` are evaluated
- **THEN** the results are `Option.Some(42)` and `Option.None()` respectively across VM, WBC and native AOT.

#### Scenario: Owned payload refusal
- **WHEN** `Result.ToOption` receives `Result<string, int32>`
- **THEN** checking reports `E_RESULT_TO_OPTION_OWNED`.

### Requirement: Option.OkOr scalar conversion
Checked scalar `Option<Ok>` with a supported scalar error expression MUST support `Option.OkOr(value, error)` returning `Result<Ok, Err>`: `Some(payload)` becomes `Result.Ok(payload)`, `None` becomes `Result.Error(error)`. Receiver then error MUST evaluate eagerly once; unsupported/owned payload combinations and non-Option operands MUST be rejected at check time across VM, WBC and native AOT.

#### Scenario: Ok and Error conversion
- **WHEN** `Option.OkOr(Option.Some(42), -7)` and `Option.OkOr(Option.None(), -7)` are evaluated
- **THEN** results are `Result.Ok(42)` and `Result.Error(-7)` respectively.
#### Scenario: Scalar error restriction
- **WHEN** the error expression is a string/bytes or the Ok payload is `float64`
- **THEN** checking rejects with `E_OPTION_OK_OR_PAYLOAD`.
