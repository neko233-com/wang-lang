## ADDED Requirements

### Requirement: Explicit update rollback on failure
When `wang get --update` mutates cache checkouts for one or more Git dependencies and a later manifest, lock, graph or root-lock publication check fails, the existing `wang.lock` bytes MUST remain unchanged, already-updated cache repositories MUST be restored to their pre-update HEAD/worktree and named slot selector stamp, and Git cache directories newly cloned by that failed invocation MUST be removed.

#### Scenario: Later dependency manifest failure restores earlier checkout
- **WHEN** an explicit multi-dependency update advances one cache checkout and a later dependency's new tip has an unreadable manifest
- **THEN** the command fails, the root lock bytes are unchanged, all touched cache repositories keep their prior commits and selector stamps, and an offline run still observes the old content.
- **AND** already-fetched Git objects may remain. Concurrent processes, OS write failures and crash recovery are outside this guarantee.

#### Scenario: First update failure removes new cache clones
- **WHEN** a first explicit update clones a valid dependency and then fails on a later dependency
- **THEN** no root lock is written, newly cloned cache Git directories from that invocation are removed, and a repaired retry succeeds.
- **AND** successfully published updates retain normal commit/advance behavior.
