## ADDED Requirements

### Requirement: Native root test sleep

The native VM test runner MUST honor a requested positive Time.SleepMs interval in the test root, as in a native application worker. Captured output, the isolated wall clock and the default nonblocking BufferHost MUST remain independent of this policy.

#### Scenario: A worker publishes a value to an awaiting test

- **WHEN** a test sleeps between atomic acquire loads
- **THEN** each requested wait permits other native threads to make progress without exhausting the loop as a busy poll.
