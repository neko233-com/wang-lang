## ADDED Requirements

### Requirement: Owned Option string/bytes payloads
Checked `Option<string>` and `Option<bytes>` MUST be usable as local values and ordinary synchronous function parameters/returns. Construction, matching, `IsSome`/`IsNone` and `UnwrapOr` MUST preserve owned text/bytes and distinguish empty values from `None` across VM, WBC and native AOT. Owned `Map`/`AndThen`/`OrElse`/`Filter` MUST accept named synchronous callbacks returning supported scalar or owned payloads/Options with lazy `OrElse`; empty text/bytes MUST remain `Some`; fields/globals/containers/async/task/FFI and anonymous closures MUST be rejected explicitly; same-layout whole-value `==`/`!=` on owned sums MUST compare tags and payload contents structurally across VM, WBC and native AOT. `Result.ToOption` MUST accept owned Ok/Err Results and map Ok to the corresponding owned or scalar Option; `Option.OkOr` MUST support scalar or one-owned-arm Result outputs (e.g. `Option<string>` to `Result<string, int32>` and `Option<int32>` with string error) across VM, WBC and AOT; combinators MUST reject non-Option callbacks, unsupported return payloads and mismatched `OrElse` layouts at check time.

#### Scenario: Empty text is Some not None
- **WHEN** `Option.Some("")` is matched or tested
- **THEN** `IsSome` is true and unwrap returns empty string, distinct from `Option.None()`.

#### Scenario: Owned structural equality
- **WHEN** two `Option<string>` or owned `Result` values with identical tags and payload contents are compared with `==`
- **THEN** VM, WBC and native AOT report equal; differing contents or tags report unequal.
