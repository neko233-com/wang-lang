## ADDED Requirements

### Requirement: float32 named payload enum lane
Named payload enums MUST accept a `float32` payload case alongside unit/bool/integer lanes, preserving all 32 binary32 bits (including signed zero, subnormal, infinity and canonical NaN) through construction and pattern binding across VM, native AOT and WBC. Other 64-bit/float64/string lanes MUST continue to reject at check time.

#### Scenario: Exact bit roundtrip
- **WHEN** a float32 payload contains +0, -0, 1.5, subnormal, max finite, infinity or a NaN raw bit pattern
- **THEN** matching the case yields a float32 value whose `Math.Float32ToBits` matches VM/AOT/WBC and NaN is canonicalized identically.

#### Scenario: Unsupported payloads stay rejected
- **WHEN** a payload enum declares int64, uint64, float64 or string payload lanes
- **THEN** `wang check` rejects the declaration.
