## Context

The parser currently only accepts literal annotation values. Class declarations can precede the classes or fields they mention.

## Goals / Non-Goals

Resolve names symbolically, preserve static types and avoid running an operand. Dynamic object inspection remains available through Reflect.TypeOf. This change does not add a runtime Type object or an executable annotation language.

## Decisions

The checker validates declaration access after collecting signatures. Local value queries use the active scope. Operands are checked and the outer expression ID is preserved when the shared body is folded to a string. Reflection sees the string during its own checking, before IR generation. Annotation paths fold before metadata is prepared, with pending validation once signatures are known.

## Risks / Trade-offs

Short display names can repeat across modules. Existing ambiguous reflection rules still apply. Local and declared functions can shadow a query, so no new globally reserved token is introduced.

## Migration Plan

Keep existing literals when a dynamic lookup is intended. Replace a bound name with a query only when the declaration is available to the compiler. Revert to the string literal for source compatibility with earlier toolchains.
