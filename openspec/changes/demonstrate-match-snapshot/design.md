## Context

The caller supplies the last accepted frame and a read-only roster. A bounded roster and integer scoring make replay independent of platform and input order.

## Decisions

Reject stale frames, malformed rows and duplicate IDs before ranking. Project eligible scores, use the smaller ID as a tie-breaker, and propagate empty rosters as recoverable errors. The example owns no network or persistent state.

## Verification

Run `cargo test -p wang-cli --test wbc_examples_corpus match_snapshot` and `wang run examples/MatchSnapshot.wang`.
