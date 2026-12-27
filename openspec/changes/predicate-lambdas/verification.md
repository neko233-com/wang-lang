# Verification (candidate)

- `cargo test -p wang-cli --test wbc_predicate_lambdas --offline`: 2/2 passed (`predicate_lambdas` VM/WBC/native 6 tests including `Option.OrElse(() => ...)`, format check; rejection cases `E_LAMBDA_CONTEXT`, arity mismatch, non-bool predicate, captured outer local).
- `tests/PredicateLambdas.test.wang`: VM/native 6/6, WBC archive matches VM stdout/stderr; `cargo test -p wang-core --test match_patterns --offline`: 6/6.
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (full workspace check/test and stdlib/tests/examples suites; log recorded in `docs/change-records.md` §5).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1`: passed.
