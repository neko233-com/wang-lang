## Why

Inferred generic classes existed, but generic value `struct` declarations were rejected outright, leaving no checked generic POD value layouts with copy semantics.

## What Changes

- Route `struct` declarations with one or two type parameters into inferred generic template handling.
- Support 1–4 fields of bare parameters or fixed `int32`/`int64`/`uint32`/`uint64`/`float32` scalars; infer/explicit tuples produce concrete private value structs.
- Compute concrete POD layouts in declaration order with existing copy/offset/alignment rules; register concrete instances in WBC value metadata and skip abstract templates in layout/AOT layout checks.
- Reject unsupported value types (bool/string/float64/arrays/nested), methods, interfaces, annotations, unused parameters, mismatched shared parameter types and invalid explicit tuples.

## Impact

Adds a generic value struct slice for local synchronous free functions. Non-generic value structs, generic classes, ABI and archive format are unchanged.
