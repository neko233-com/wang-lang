## ADDED Requirements

### Requirement: For-each sequence iteration
Wang MUST support `for x in sequence { body }` for indexable sequences (`List<T>`, `Array<T>`, `ReadOnlyList<T>`) by evaluating the sequence once, fixing the length for the loop, binding each element as an immutable copy, and preserving `break`/`continue`/`return`, nesting and lexical shadowing. Non-indexable or non-sequence iterables MUST be rejected at check time. Semantics MUST match across VM, WBC and native AOT.

#### Scenario: Iterate sequences
- **WHEN** a program runs `for x in list`, `for v in array` and `for v in readOnlyList` with break/continue/nested loops
- **THEN** VM, WBC and native AOT produce identical output and exit status, and the iterable expression is evaluated once.

#### Scenario: Reject non-indexable and immutable binding
- **WHEN** iterating a scalar or assigning the loop variable
- **THEN** checking fails with an actionable diagnostic and no backend executes it.
