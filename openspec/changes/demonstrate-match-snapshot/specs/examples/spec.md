## ADDED Requirements

### Requirement: Shared match snapshot

The example MUST produce deterministic match decisions for VM, WBC and native on the same in-memory inputs.

#### Scenario: Tie and replay
- **WHEN** connected players tie and a disconnected player has a higher score
- **THEN** the active player with the smallest ID wins in either input order.

#### Scenario: Invalid snapshot
- **WHEN** a frame is stale, malformed, empty or contains duplicate IDs
- **THEN** the function returns a typed error without changing the caller's roster.

#### Scenario: Full lobby
- **WHEN** the roster grows from sixteen valid players to seventeen
- **THEN** the first frame selects the highest score and the second rejects the oversized roster before ranking.
