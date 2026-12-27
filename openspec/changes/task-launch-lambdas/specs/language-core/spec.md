## ADDED Requirements

### Requirement: Zero-argument task lambdas
`Task.Launch`, `Task.LaunchScoped`, `Task.LaunchFallible` and `Task.LaunchWith` MUST accept a non-capturing zero-argument lambda `() => expr` as the worker when the expression is a valid void task body. Capturing outer locals or supplying lambda parameters MUST be rejected; `Task.LaunchResumable` keeps its named async worker rule. Behavior MUST match across VM, WBC and native AOT.

#### Scenario: Launch with zero-arg lambda
- **WHEN** a program starts tasks via Launch/LaunchScoped/LaunchFallible/LaunchWith with `() => Io.Println(...)` and joins them
- **THEN** all task bodies execute and VM, WBC and native AOT output matches.

#### Scenario: Reject captures and parameters
- **WHEN** a task lambda references an outer local or declares a parameter
- **THEN** checking fails with an actionable diagnostic and no backend executes it.
