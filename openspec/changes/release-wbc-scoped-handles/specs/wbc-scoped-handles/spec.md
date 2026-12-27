## ADDED Requirements

### Requirement: Scoped ownership
WBC SHALL release owned reference-counted locals on all lexical exits and preserve borrowed values, returned references and live global roots.

#### Scenario: Loop, replacement and return
- **WHEN** a block exits by fallthrough, continue, break, return or failure
- **THEN** a clone created by the block no longer contributes to its owner's strong count unless transferred

#### Scenario: Last local owner
- **WHEN** a helper returns only a weak reference to an otherwise unreferenced owner
- **THEN** the caller observes zero owners and an empty upgrade

#### Scenario: Invalid release
- **WHEN** an instruction attempts to release a stale generation, a caller-owned handle or an already released local
- **THEN** execution refuses the operation and preserves all other live references

#### Scenario: Suspension or cancellation
- **WHEN** a worker parks with aliases of an owned Arc
- **THEN** the frame transfers each unique holder once, restores its lifetime at resume or drops it on cancellation
