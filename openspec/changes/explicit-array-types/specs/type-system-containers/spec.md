## ADDED Requirements

### Requirement: Explicit dynamic array spellings
Dynamic arrays MUST be spellable as `Array<T>` or `[T]` with identical element checks. Owned `Option<string/bytes>` and single owned-arm `Result` elements MUST be accepted in explicit type positions, including locals, function parameters/returns, class fields, and non-hot globals, preserving existing list/array ownership semantics. Scalar inline sums, `Option<Rc<...>>`, value structs, SIMD vectors, `void`, and wrong arity MUST be rejected.

#### Scenario: Explicit owned array annotations
- **WHEN** code declares `let xs: Array<Option<string>> = [Option.Some("a"), Option.None()]` or `[Option<string>]`, passes/returns it via functions, stores it in a class field or non-hot global, and mutates elements
- **THEN** checking, VM, WBC and native AOT accept and share behavior with inferred arrays and release owned payloads on overwrite/clear.

#### Scenario: Invalid explicit array element shapes
- **WHEN** code writes `Array<Option<int32>>`, `Array<Option<Rc<A>>>`, `Array<V>` (value struct), `Array<int32x4>`, `Array<void>`, or two type arguments
- **THEN** checking rejects with the same boundary as `[...]` without constructing an invalid array type.
