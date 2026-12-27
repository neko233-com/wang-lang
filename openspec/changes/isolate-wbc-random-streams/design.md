## Context

The source interpreter already owns the reference xorshift64 algorithm and rolls back initialization failures. The WBC registry is owned by that VM and creates short-lived host adapters.

## Goals / Non-Goals

Match source and WBC draws with no global state, extra locks or heaps per draw. The VM seed does not govern clocks, worker scheduling, native process seeding or cryptographic randomness.

## Decisions

Store one copyable scalar stream on the registry. A regular call returns its state on success or trap. A load stages the post-initializer state in PreparedLoad and publishes it only after the last fallible binding. A task owns an independent stream and moves its state through the internal resume frame. The host API still requires a nonzero explicit seed. A seeded constructor must never read the wall clock.

## Risks / Trade-offs

WBC UUID generation consumes two draws as in the interpreter. Replaying a seed can repeat UUIDs. Do not use a repeated game seed for globally unique identifiers. Concurrent execution order remains unspecified.
