## ADDED Requirements

### Requirement: Owned Option string/bytes payloads
Checked `Option<string>` and `Option<bytes>` MUST be usable as local values and ordinary synchronous function parameters/returns. Construction, matching, `IsSome`/`IsNone` and `UnwrapOr` MUST preserve owned text/bytes and distinguish empty values from `None` across VM, WBC and native AOT.

#### Scenario: Synchronous callbacks retain owned values
- **WHEN** an owned Option is transformed with `Map`, `AndThen`, `OrElse` or `Filter`
- **THEN** the combinators MUST accept named synchronous callbacks returning supported scalar or owned payloads or Options. `OrElse` MUST be lazy and empty text or bytes MUST remain `Some`.

#### Scenario: Conversions across VM, WBC and native AOT
- **WHEN** code converts between supported owned sums
- **THEN** `Result.ToOption` MUST accept owned Ok/Err Results and map Ok to the corresponding owned or scalar Option. `Option.OkOr` MUST support scalar or one-owned-arm Result outputs (e.g. `Option<string>` to `Result<string, int32>` and `Option<int32>` with string error) across VM, WBC and AOT.

#### Scenario: Unsupported callback signatures
- **WHEN** a combinator requires an Option but its callback returns a non-Option, a callback returns an unsupported payload, or `OrElse` layouts differ
- **THEN** checking MUST reject the call.

#### Scenario: Unsupported storage and invocation contexts
- **WHEN** an owned Option is used in a field, global, container, async function, task, FFI call or anonymous closure
- **THEN** checking MUST explicitly reject that use in this change.

#### Scenario: Empty text is Some not None
- **WHEN** `Option.Some("")` is matched or tested
- **THEN** `IsSome` is true and unwrap returns empty string, distinct from `Option.None()`.

#### Scenario: Owned structural equality
- **WHEN** two `Option<string>` or owned `Result` values with identical tags and payload contents are compared with `==`
- **THEN** VM, WBC and native AOT report equal; differing contents or tags report unequal.
- **AND** same-layout whole-value `==` and `!=` MUST compare both tags and payload contents structurally on all three backends.
