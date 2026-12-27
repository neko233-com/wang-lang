## Context

Annotations and the module import graph are available before expression numbering. A generated entry can use exactly the same checker and executable body lowering as an ordinary source function.

## Goals / Non-Goals

Use static invocation without injecting text or a runtime string evaluator. Keep existing third-party annotations opaque. Avoid engine-specific IPC, new bytecodes and changes to field layout.

## Decisions

Use an imported @Editor.Host factory and method calls on the request it returns. Validate callback roles and identifiers before lowering. Use declaration spans for diagnostics. Reject incompatible modes and reserved legacy spellings. Strip @Editor.Only declarations and editor metadata before deriving any entry.

On macOS, profiling dense lists showed repeated dyld resolution in calls to the same graphics APIs. Use bounded per-thread storage keyed by the retained loader handle and a copy of the complete symbol. Long names use the existing loader path. Do not cache explicit Lib.Open/Lib.Close handles.

## Risks / Trade-offs

The host must match the request contract. Invalid calls are diagnosed at the declaration. Moving an action between classes changes its implicit ID, so use an explicit stable ID for persistent bindings.
