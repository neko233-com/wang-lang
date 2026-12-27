## ADDED Requirements

### Requirement: WBC unsigned and narrow channel transfer parity
WBC channel transfer MUST preserve unsigned and narrow integer payload semantics for `Send`, `TrySend`, `Receive`, `ReceiveOr`, `TryReceive` and `TryReceiveOption`. Unsigned values MUST remain `uint` dynamic values for `any` casts and overflow mismatches MUST report the same diagnostic as VM.

#### Scenario: Unsigned high-bit values roundtrip
- **WHEN** WBC and VM send `uint8` 200, `uint32` 4000000000, `uint64` max and `int8` -5 through channels and cast `TryReceive()` results
- **THEN** outputs match and casting unsigned high values to narrower signed types fails identically
