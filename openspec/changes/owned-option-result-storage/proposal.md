## Why

Owned `Option<string/bytes>` and owned `Result` carriers were limited to locals and ordinary synchronous function parameters/returns. Class fields and module globals still rejected inline sums, forcing sentinel/manual marshalling around persistent game/entity state.

## What Changes

- Allow owned `Option<string>/<bytes>` and single-owned-arm `Result<string/bytes, ...>` / `Result<..., string/bytes>` as ordinary non-generic class fields and non-hot module globals.
- Preserve ownership across constructor field copies/transfers, field reads/copies, reassignment (release old, retain/transfer RHS, including self-assignment) and global reads/writes in VM, WBC and native AOT.
- Keep `Reflect.New`, `Reflect.FieldSet`, `hot` owned globals, containers, erasure, async/task and FFI explicitly rejected; missing owned global initializers are rejected.

## Impact

Extends existing owned sum storage without new ABI, archive format, GC or container element representation. Scalar/explicit class field rules and reflection behavior remain.
