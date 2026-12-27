## Context

The core detached protected registry already authenticates publisher archives.
Embed owns an independent VM and application value handles.

## Goals / Non-Goals

Use authenticated WBC in the active VM and recover an accepted wire cold.
Download, publishing credentials, platform policy review, and process state
checkpoints belong to the host.

## Decisions

- Opt-in Embed ABI functions carry sized public inputs and no signing secrets.
- Hold a store lease per audience. Atomically replace one authenticated wire
  containing the security epoch. Fail closed on unresolved commit outcomes.
- Preserve the reviewed export boundary and reject changed object layouts while
  host handles are live. Compatible hot globals use the existing VM migration.

## Risks / Trade-offs

The protected directory is a trust boundary. The host restricts writes and
makes platform rollback protections part of its distribution profile.
