## ADDED Requirements

### Requirement: WBC narrow and float32 module globals
WBC MUST lower module globals typed int8, int16, uint8, uint16 and float32, preserving distinct type codes in GlobalEntry while using I32/F64 physical slots. Reading, writing, compound assignment and targeted same-sign lossless widening of narrow globals MUST match VM/native. Hot reload MUST reject changing a hot global's narrow/width type.

#### Scenario: Narrow globals roundtrip
- **WHEN** a program initializes and mutates int8/int16/uint8/uint16/float32 globals (including compound wrapping and float accumulation)
- **THEN** VM/native/WBC produce identical values and exit status.

#### Scenario: Hot global type change
- **WHEN** a hot int8 global is replaced by a hot int16 global
- **THEN** WBC reload rejects the candidate and preserves the old value/generation.
