2026-12-27 macOS arm64

- Reproduced the syntax error on the second binding. The single-binding editor test failed with `Missing declaration: $wang_for_iter_48` and the parameter test failed with `No resolved Wang symbol here`.
- `cargo test -p wang-core --lib editor::tests` passed 28 tests, including UTF-16 navigation, local rename and shadowing.
- `cargo test -p wang-cli --test lsp --test wbc_for_each_iteration --test wbc_lambda_maps --test wbc_predicate_lambdas --test wbc_task_lambdas --test explicit_type_arguments` passed 13 tests. The sequence test compares VM, WBC and native stdout, exercises read-only views, array strings, appending during traversal, early return, nesting and an empty list, and rejects duplicate, immutable, scalar, range and escaped bindings.
- `cargo check --workspace --all-targets --offline` and `wang format . --check` passed. Desktop plugin packaging is a separate release check.
