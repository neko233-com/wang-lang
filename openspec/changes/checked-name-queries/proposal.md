## Why

Inspector annotations, field bindings and ordinary reflection calls often repeat class and member names as strings. Misspellings survive a build and only surface when the editor loads a panel.

## What Changes

- Add checked, non-evaluating nameof and typeof queries to ordinary expressions.
- Admit declaration paths in annotation arguments and lower results to existing string values.
- Preserve declaration visibility, literal reflection checks, shadowing and backend behavior.

## Capabilities

### New Capabilities

### Modified Capabilities

- `annotations-reflection` adds checked string queries.

## Impact

Shared Wang parser, checked project, AST query reporting, tests and reference docs. No runtime operation or ABI change.
