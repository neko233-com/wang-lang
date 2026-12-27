## Why

The editor ran a second parser and reconstructed source files to invoke callbacks. This split checking, execution, diagnostics and player stripping.

## What Changes

Move declaration discovery and direct calls to the Wang checker. Require @Editor.* metadata and a typed host, and remove the legacy dispatch branches. Keep application protocols outside the compiler.

## Capabilities

### Modified Capabilities

- `annotations-reflection` supplies declaration references, editor invocation and player projection.
- `ffi-dllimport` bounds repeated native export lookups during macOS redraws.

## Impact

Wang checker, CLI and editor index, project SDK, consuming editor and examples. The old automatic and handwritten editor bootstrap paths are retired.
