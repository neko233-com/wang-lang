# Verification (candidate)

- `cargo test -p wang-cli --test wbc_task_lambdas --offline`: 2/2 passed (VM/WBC/native parity for Launch/LaunchScoped/LaunchFallible/LaunchWith zero-arg lambda, format check; capture and parameter rejections).
- `tests/TaskLambda.test.wang`: VM/native 1/1; WBC archive output matches VM.
