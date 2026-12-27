## ADDED Requirements

### Requirement: Repeated native export resolution on macOS

The macOS AOT runtime MUST preserve the library and symbol identity of successful raw lookups. Repeated hot lookups MAY reuse a result for that thread while the runtime retains the loaded library. The cache MUST be bounded, own its key bytes and keep loader errors observable.

#### Scenario: A caller reuses the string buffer on different threads

- **WHEN** a caller resolves different exports using the same storage or another thread looks up a thread-local symbol
- **THEN** the runtime returns the export for the current library, bytes and calling thread.

#### Scenario: An invalid symbol shares a cached prefix

- **WHEN** the caller passes an embedded NUL following the name of an earlier successful lookup
- **THEN** validation fails before any cached result can be returned.
