## Design

- Extract shared `array_type(module, span, inner)` validation for bracket `TypeRefKind::Array` and explicit `Array<T>`.
- Resolve `Array<T>` only in unqualified generic type position with exactly one argument; other names/arities retain existing diagnostics.
- Allow `InlineSum` elements only when `has_owned_payload()`; reuse `Type::Array` and all existing list/array ownership lowering.
- Update Foundation capability scope and language reference; preserve `owned key` and nested container rejection.
