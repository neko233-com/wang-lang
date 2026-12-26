# Verification (candidate)

- `target/debug/wang test tests/OptionCombinators.test.wang`: 7 passed (new `result_to_option_discards_error_and_preserves_ok_payload`).
- `target/debug/wang test tests/OptionCombinators.test.wang --strict --native`: 7 passed, 0 failed, 0 unsupported.
- `cargo test -p wang-core --test option_combinators --offline`: 2 passed (includes owned/non-Result rejection cases).
- `cargo test -p wang-cli --test wbc_option_combinators --offline`: 1 passed (VM ↔ WBC archive exact output).
