## ADDED Requirements

### Requirement: Conserved anonymous map callbacks
Wang MUST accept single-parameter non-capturing lambda `x => expr` in `List`/`Array`/`ReadOnlyList.Map`, `Option.Map`/`Option.AndThen`, `Result.Map`/`Result.MapErr`/`Result.AndThen`/`Result.OrElse` when the result type is conservatively inferable from literals, the parameter, arithmetic/comparison/logical operators, explicit casts, module globals and `Option.Some/None`/`Result.Ok/Error` constructors with input-payload hints. Inferred lambdas MUST compile through the same synthesized named function path across VM, WBC and native AOT. Capturing outer locals, method/field/free-function calls and non-inferable result types MUST be rejected with `E_LAMBDA_CONTEXT`.

#### Scenario: List and combinad map lambdas
- **WHEN** a program uses `[1,2,3].Map(x => x * 2)`, `Option.Map(Option.Some(4), v => v + 1)`, `Result.Map(ok, v => v + 1)` and `Result.MapErr(err, e => e * 3)`
- **THEN** VM, WBC and native AOT produce identical results and exit status.

#### Scenario: Inference boundary rejection
- **WHEN** a map lambda captures an outer local, calls an arbitrary function/method or has mismatched lambda arity
- **THEN** checking fails with `E_LAMBDA_CONTEXT` and no backend executes it.
