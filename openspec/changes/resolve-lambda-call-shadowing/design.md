## Decisions

Follow ordinary bare-name call lookup. A non-callable local is not read by a direct call. Retain capture checks for local function values and packed bindings. Inspect the receiver of a qualified call and every argument. When the parameter shares a function name, infer the result from the function signature and resolve value reads to the parameter.

## Verification

Run `cargo test -p wang-cli --test wbc_lambda_maps --test wbc_predicate_lambdas --test wbc_task_lambdas`.
