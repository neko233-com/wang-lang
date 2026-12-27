# Verification (candidate)

- `cargo test -p wang-cli --test explicit_type_arguments --offline`: 2/2 passed (`ExplicitTypeArguments` free functions and `ExplicitTypeArgumentMethods` methods: VM/WBC/native output parity, format check, `wang ast --json` type-apply; rejections for non-generic target, wrong explicit count, unsupported array type, argument type mismatch).
- `tests/ExplicitTypeArguments.test.wang` and `tests/ExplicitTypeArgumentMethods.test.wang`: VM/native 1/1 each; WBC archive output matches VM.
