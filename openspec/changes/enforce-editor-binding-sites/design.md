## Context

The compiler has both the module aliases and parsed annotation paths before lowering.

## Goals / Non-Goals

Use a single validation rule for event roles without reserving third-party annotation names in libraries.

## Decisions

Validate role placement in all direct inputs and reject ambiguous receiver paths. Require an independent host factory. Preserve the source of both conflicting declarations.

## Risks / Trade-offs

Some projects which silently skipped bindings now need a corrected declaration or import alias.
