## Context
The repository has local Windows and Kiri verification and a hosted multi-platform release.

## Goals / Non-Goals
Validate dependencies and step structure locally. Leave runner expressions, permissions, and actual builds to their real environments.

## Decisions
Reuse the locked serde_yaml parser. Limit input size. Separate read-only inspection from explicit invocation of the trusted repository's existing Kiri script. Never interpret workflow text as a shell command.

## Risks / Trade-offs
Static checks cannot guarantee hosted success. Distinguish the modes in output and docs.
