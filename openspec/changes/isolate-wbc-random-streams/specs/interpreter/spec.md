## ADDED Requirements

### Requirement: VM-local game random stream

The interpreter MUST use one per-VM xorshift64 stream (shifts 13, 7, 17) across source and WBC calls. Explicit seeds MUST be nonzero and used exactly. A worker MUST have its own stream and retain it across suspension.

#### Scenario: Interleaved rooms
- **WHEN** identically seeded VMs interleave source and WBC Random.Int, Random.Float, Math.Random and UUID calls
- **THEN** their draws match the source reference independently, with the top 53 bits used for unit floats, two draws per UUID and no draw for a non-increasing integer interval

#### Scenario: Candidate rejection
- **WHEN** a WBC initializer draws and the candidate fails admission or initialization
- **THEN** subsequent calls see the old stream and exports, while successful replacement commits its draws exactly once
