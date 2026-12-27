## ADDED Requirements

### Requirement: Direct calls and lexical values

The checker MUST distinguish bare function calls from captured values before synthesizing a callback.

#### Scenario: Non-callable local
- **WHEN** a scalar binding and a module function share a name
- **THEN** a direct call inside a mapper or predicate resolves the function as it does in ordinary Wang code.

#### Scenario: Captured values
- **WHEN** a call uses an outer function alias, an outer receiver shadowing an imported namespace, or a captured argument
- **THEN** the checker rejects it with `E_LAMBDA_CONTEXT`.
