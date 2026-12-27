## ADDED Requirements

### Requirement: Current owner at a native lexical exit

The native backend MUST release each checked owning local's current value once on each exit path. A successful replacement MUST retire the old value exactly once. A failed right-hand side MUST leave the old value available for cleanup.

#### Scenario: Replacement and alias

- **WHEN** a helper returns a cloned Arc into a mutable local and an inner alias goes out of scope
- **THEN** the previous observer sees no owner, the alias releases only its own claim and the local releases the replacement at its own lexical exit

#### Scenario: Checked test failure

- **WHEN** an assertion interrupts a scope after a strong or weak reference was reassigned
- **THEN** only the current value of the reassigned local is released on the failure edge

#### Scenario: Observing a borrowed strong receiver

- **WHEN** Wang evaluates `StrongCount()` on a borrowed Rc or Arc
- **THEN** the receiver holds one temporary reference during observation, released before the next expression, while weak receivers do not add a strong reference
