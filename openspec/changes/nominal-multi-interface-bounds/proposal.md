## Why

Ordinary nominal-bounded generic free functions supported only one interface bound per template even though real generic constraints often need independent capability interfaces together (e.g. `IAdd + IMul`). The generic requirements remained partial for multi-constraint declarations.

## What Changes

- Parser accepts `T: InterfaceA + InterfaceB` and records each bound for the same type-parameter ordinal.
- Checker validates all bounds name visible concrete interfaces without type arguments/duplicates, rejects duplicate method names across interfaces, and checks the template body through a private union signature whose method calls must be scalar contract methods.
- Specialization requires one concrete class implementing every bound interface; each concrete call site is rebound to its originating real interface and checks exact accessible scalar implementation/signature.
- Add VM/native/WBC parity fixture and parser/checker rejection tests; keep single-bound and unconstrained specialization behavior unchanged.

## Impact

Language-level generic constraint extension only; specialized instances remain private direct calls, no IR/ABI/archive format change.
