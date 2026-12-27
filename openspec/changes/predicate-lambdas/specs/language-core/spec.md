## ADDED Requirements

### Requirement: Non-capturing predicate lambdas
Wang MUST accept single-parameter non-capturing predicate lambdas `x => expr` in list query predicates (`Where`, `Any`, `All`, `Count(pred)`, `First(pred)`) and `Option.Filter`, plus zero-argument non-capturing lambda callbacks `() => expr` in `Option.OrElse`. The synthesized predicate MUST take the element/payload type and return `bool`; the `OrElse` callback MUST return the input `Option` layout and reject outer local capture. Lambdas MUST compile identically across VM, WBC and native AOT. Non-callback lambda positions, mismatched lambda arity and `match` pattern arrows MUST be distinguished correctly; invalid lambdas MUST be rejected with `E_LAMBDA_CONTEXT`.

#### Scenario: List and Option predicates
- **WHEN** a program uses `xs.Where(x => x > 2)`, `xs.Any(x => x > 2)`, `xs.All(x => x > 0)`, `xs.Count(x => x > 2)`, `xs.First(x => x > 2)` and `Option.Filter(some, v => v > 0)`
- **THEN** VM, WBC and native AOT produce identical results and exit status.

#### Scenario: Rejected lambda boundary
- **WHEN** a lambda is bound as a first-class value, returns a non-bool in a predicate, or references an outer local
- **THEN** checking fails with a stable diagnostic and no backend executes it.
