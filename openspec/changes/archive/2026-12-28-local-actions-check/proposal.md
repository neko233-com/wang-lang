## Why
Routine hosted runs cost time and money. Catch broken workflows before a release.

## What Changes
Add offline checks to the Wang CLI and an explicit entry point to the existing Kiri gate.

## Capabilities
### New Capabilities
- `local-actions-check` checks static workflow structure and delegates trusted Linux tests.

## Impact
CLI and docs only. No remote dispatch, new runner, or execution of YAML shell steps.
