## MODIFIED Requirements

### Requirement: Generic call disambiguation
The parser MUST accept explicit type arguments on function and method calls. Only a complete type list followed by `(` selects this production. A comparison MUST NOT consume unrelated statements or logical operators. The normal type depth limit and empty-list rejection still apply.

#### Scenario: Comparison and generic call in one condition
- **WHEN** parsing `a < b && b > (id<int32>(a))`
- **THEN** both comparisons remain binary operators and only `id` has a type application.

#### Scenario: Independent comparisons in argument and array lists
- **WHEN** a list contains `a < b, c > (d)`
- **THEN** the comma separates two comparisons. In ambiguous multi-argument applications the opening angle bracket MUST touch the callee, as in `pair<int32, bool>(a, true)`.

#### Scenario: Bounds checks before a specialization
- **WHEN** a loop contains `i < count && valid` and a later expression calls `id<int32>(i)`
- **THEN** the first expression remains a comparison and only the call has explicit type arguments.

#### Scenario: Invalid specialization
- **WHEN** a call has empty type arguments or exceeds the syntax depth limit
- **THEN** parsing rejects the input without generating a specialization.
