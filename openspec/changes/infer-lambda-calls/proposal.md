## Why

Game queries such as `players.Map(p => p.Score())` and message transforms such as `Result.Map(frame, s => s.Trim())` currently fail before the checker looks up their concrete signatures.

## What Changes

Infer result types for concrete field reads, direct synchronous calls and known builtin signatures. Keep the existing private callback and validate its body with ordinary type and ownership rules. Reject lexical captures even when a module symbol has the same name.

## Impact

Only the checker, collection query specification, user documentation and regression fixtures change. Syntax, AST, VM, Cranelift, WBC and ABI stay unchanged.
