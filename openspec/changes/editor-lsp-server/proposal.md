## Why

Wang already exposed a single-buffer `wang editor` symbol query, refactoring previews, formatter and parser diagnostics, but had no Language Server Protocol entry point. Editor integrations had to shell out to the ad-hoc `editor` command.

## What Changes

- Add `wang lsp` speaking JSON-RPC 2.0 over stdio with `Content-Length` framing.
- Implement `initialize` capacities for full document sync, definition, references, rename, hover, document symbol and formatting plus `shutdown`/`exit`.
- Publish lexer/parser diagnostics on `didOpen`/`didChange` with UTF-16 ranges and stable codes; clear diagnostics on `didClose`.
- Serve single-document definitions, references, local renames, hover details via `editor::Symbol::detail()`, document symbols and whole-document formatting.
- Add stdio integration test covering protocol framing, positions including emoji UTF-16 widths, rename validation, formatting, invalid-document diagnostics and unknown-method rejection.

## Impact

New opt-in CLI command; existing `wang editor`, refactor, format and plugins unchanged. Single-buffer only: no cross-file project model, semantic completion or live checker type diagnostics; capabilities do not advertise completion.
