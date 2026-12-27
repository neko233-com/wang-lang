2026-12-27 macOS arm64

- The later comma case reproduced `assert_eq expects two arguments`. `cargo test -p wang-cli --test explicit_type_arguments --test wbc_examples_corpus` passed 7/7 with comparison lists, spaced built-in types and explicit methods.

- Before the fix, `wang format . --check` failed at ByteMsg233.wang:126. The new `start < end && end > (start + 1)` assertion reproduced the same diagnostic.
- `cargo test -p wang-cli --test explicit_type_arguments --offline` passed 2/2 including VM/WBC/native, empty arguments and nested rejected domains.
- `wang format . --check` passed 1,211 files. `wang test crates/wang-core/stdlib/tests --strict -q -j 4` passed 4,326, skipped 1. A call with 40 nested List arguments returned E_SYNTAX_DEPTH.
