## Why

The general native binding path retains its initializer as a fixed cleanup value. After reassignment the old value has already been released. Releasing it again on exit can access freed storage and leaks the replacement.

## What Changes

Use a variable-based cleanup for checked owning locals. Keep fixed cleanups for temporary values and preserve the specialized ownership proofs.

## Capabilities

### Modified Capabilities

- `ownership-memory` — current local value on lexical exit.

## Impact

Cranelift code generation only. No runtime ABI, source syntax or archive changes.
