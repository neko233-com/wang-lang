## Why

An ordinary call such as `Score(x)` resolves a module function even when an integer local is named `Score`. The callback capture scanner currently rejects this valid call.

## What Changes

Distinguish a direct callee from value reads. Keep lexical checks for function aliases, method receivers and arguments.

## Impact

Only checked callbacks change. No syntax, execution format or ABI changes.
