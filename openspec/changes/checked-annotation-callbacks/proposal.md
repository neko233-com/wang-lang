## Why

Editor buttons and field predicates should name actual declarations. Literal paths can silently break on spelling mistakes or incompatible method signatures.

## What Changes

Accept function and method references in annotations. Check declarations, visibility and the expected shape of event and predicate callbacks. Preserve late-bound string labels. Expose raw paths through the syntax query and ordinary strings through reflection.

## Capabilities

### New Capabilities

### Modified Capabilities

- `annotations-reflection` adds callback targets and predicate shape checks.

## Impact

Shared AST, parser, checker, query CLI, tests, examples and documentation. Dispatch remains an explicit host operation.

Explicit --strip-editor projects the game surface before signature checks, reflection and code generation. Module and source projection keep declaration bytes out of Web output and isolate native cache identities.
