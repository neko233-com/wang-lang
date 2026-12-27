## Context

Metadata already encodes strings and supports checked nameof and typeof paths. Invoking runtime methods by arbitrary string would bypass the host registration boundary.

## Goals / Non-Goals

Validate function declarations and return their source names. Do not add arbitrary evaluation, method invocation or changes to the VM or WyABI.

## Decisions

Treat dotted paths and unquoted callback slots as syntax references. Validate them against collected signatures, fold to string values before metadata consumers and retain the explicit names in source queries. Resolve bare names from the containing class before searching the current module. Preserve bare predicate field names and ordinary button labels.

## Risks / Trade-offs

The compiler verifies parameter counts. The host bridge selects the receiver and proves argument type compatibility through normal checked calls.

## Migration Plan

Existing labels and string selectors keep their values. Use quotation marks for a deliberately late-bound callback, or an unquoted reference for validation.

## Player boundary

An explicit CLI invocation selects the player mode before worker threads start. The loader exposes resolved module paths, and the checker rejects Editor directory references, blanks selected declaration and annotation byte spans, and reparses the projected source. AST source.player_text uses the same projector. Game data fields retain their layout. Windows native fragment context and the native test cache separate projection modes.
