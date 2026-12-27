## Context

Kiri rejected AsyncUnitOutcome and DirectAsyncContinuation on the same x86_64 musl host. Static linking already includes WResume and pthreads.

## Decisions

Keep the decision in wang-aot targets. Compare full triples so architecture and libc both count. Use the existing scheduler, owned captures and cancellation code. The CLI parity test selects a different CPU architecture when verifying rejection.

## Risks

Exercise teardown, cancellation and bounded capacity with the existing timeout. Cross-target POSIX and unsupported APIs keep their early diagnostics.
