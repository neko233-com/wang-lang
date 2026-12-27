## ADDED Requirements

### Requirement: Owned Result callback combinators
Checked `Result<Ok, Err>` values with one owned `string`/`bytes` arm MUST support `Result.Map`, `Result.MapErr`, `Result.AndThen` and `Result.OrElse` with named synchronous callbacks. Outputs MUST remain supported single-owned-arm Result layouts. Empty string/bytes payloads MUST be treated as present. VM, WBC and native AOT MUST agree.

#### Scenario: Lazy Result chaining
- **WHEN** an owned Result is passed to `AndThen` or `OrElse`
- **THEN** AndThen and OrElse MUST invoke the callback only on Ok/Error respectively, require the callback Result to preserve the skipped arm's payload type, and otherwise short-circuit.

#### Scenario: Owned Ok transformed to scalar Result
- **WHEN** `Result.Map(Result.Ok("hello"), text_len)` executes where `text_len: (string) -> int32`
- **THEN** it returns `Result.Ok(5)` and `Map` on `Result.Error(5)` preserves the error without invoking the callback.
- **AND** `Map` and `MapErr` MUST transform only the selected variant and preserve the untouched payload.

#### Scenario: Empty owned Error transformed
- **WHEN** `Result.MapErr(Result.Error(""), err_len)` executes
- **THEN** the callback runs once and produces `Result.Error(0)`, not an uninvoked default.

#### Scenario: Both owned arms rejected
- **WHEN** `Result.Map` would produce `Result<string, string>` from a `Result<int32, string>` input
- **THEN** checking rejects the unsupported Result payload.
- **AND** two-owned-arm results, unsupported payloads, wrong callback signatures and non-Result callbacks MUST be rejected at check time.
