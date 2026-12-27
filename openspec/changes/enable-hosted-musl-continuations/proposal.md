## Why

On a native Linux musl compiler two checked task suites fail before lowering, even though the static runtime already includes the pthread continuation scheduler.

## What Changes

Use host equality for the local runtime. Retain the explicit Windows x64 MSVC cross route and the separate restrictions for deadlines and selections.

## Capabilities

### Modified Capabilities

- `async-await` allows bounded local musl continuations.

## Impact

Only the native target check and parity tests change. WBC, layout and the C calling convention stay unchanged.
