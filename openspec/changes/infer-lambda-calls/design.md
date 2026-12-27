## Context

Mapping needs a result type before the checker can type subsequent expressions. Checking the expression twice in the caller would mutate resolution, specialization and ownership state twice.

## Decisions

Read concrete signatures without running calls or specializing templates. Share fixed builtin signatures with ordinary checks. Resolve module aliases and concrete receiver keys, and keep the existing deferred callback body check for argument conversions, access control and resource lifetimes. Check lexical scope before moving the expression to a module helper.

## Risks

Capture attempts hidden inside arguments can accidentally bind module symbols. Reject them before lowering. Generic, async and dynamic signatures outside the supported inference subset require an explicit named adapter.
