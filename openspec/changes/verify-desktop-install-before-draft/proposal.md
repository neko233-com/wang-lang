## Why

The release workflow uploads packages before testing installer activation and rollback. The published verification fixture still uses lowercase `io.println`, which fails with an unknown variable.

## What Changes

Use the existing native build runners to test a previous release and the candidate before upload. Validate six artifacts and checksums before creating a draft. Verify the published CLI using current Wang syntax and the triggering repository.

## Capabilities

### Modified Capabilities

- `distribution` — desktop activation, rollback and draft checks.

## Impact

Only the release and verification workflows change. The installer flags, supported targets and manual draft publication policy remain unchanged.
