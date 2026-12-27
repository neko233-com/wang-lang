## ADDED Requirements

### Requirement: float32 async TaskOutcome
Top-level `async fn ... -> float32` direct calls MUST return `Task<float32>`, and `await task` MUST deliver nominal `TaskOutcome<float32>` matching Ready/Cancelled/Failed across VM, native AOT and WBC. `Ready(v)` MUST bind `float32` preserving canonical binary32 bits; non-exhaustive matches, arity/type/shadowing violations reject at check time.

#### Scenario: Exact binary32 outcome
- **WHEN** a float32 async task returns +0, -0, subnormal, finite, infinity or NaN
- **THEN** awaiting and matching `Ready(v)` yields the canonical binary32 bits consistently in VM/native/WBC.

#### Scenario: Cancel and fail outcomes
- **WHEN** a float32 async task is cancelled or panics
- **THEN** await yields Cancelled or Failed and does not fabricate a Ready float32.
