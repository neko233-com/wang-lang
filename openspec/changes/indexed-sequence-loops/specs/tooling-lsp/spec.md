## MODIFIED Requirements

### Requirement: Navigation in sequence queries
Local editor indexing MUST preserve source bindings across iteration, callback bodies and explicitly specialized calls. It MUST NOT expose loop temporaries, merge shadowed parameters or report generated uses as source edits.

#### Scenario: Shadowed element names
- **WHEN** the same spelling occurs outside a query, as its lambda parameter and as a loop element
- **THEN** renaming a parameter or element changes only its own source occurrences, and navigation to a generic callee resolves the declaration.
