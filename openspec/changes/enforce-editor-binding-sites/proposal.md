## Why

Moving a form into a project module could silently lose controls. Some references could select the wrong handler or re-enter the factory.

## What Changes

Check declaration roles across direct imports before synthesizing the entry and report conflicting source locations.

## Capabilities

### Modified Capabilities

- `annotations-reflection` covers editor roles and callback resolution.

- `testing-runner` keeps native waits consistent in the root and worker tasks of a test.

## Impact

Editor diagnostics and previously ambiguous project scripts. No changes to player data or the host ABI.
