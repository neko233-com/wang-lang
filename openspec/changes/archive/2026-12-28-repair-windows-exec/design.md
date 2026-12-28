## Context
cmd parses its switches without CRT quote handling.

## Goals / Non-Goals
Keep direct process creation and avoid modifying command text.

## Decisions
Emit only slash plus one ASCII letter as a bare argument. Keep image paths and all other arguments on their existing quoting path.

## Risks / Trade-offs
A caller explicitly invoking a shell remains responsible for shell interpretation. Test spaces, empty arguments, quotes, Unicode, backslashes, nonzero status and concurrent pipes.
