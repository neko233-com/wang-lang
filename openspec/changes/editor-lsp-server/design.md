## Design

- `crates/wang-cli/src/lsp.rs` reads/writes LSP frames and keeps an in-memory `uri -> text` document map.
- Positions convert LSP `(line, utf16 character)` to absolute UTF-16 offsets used by `wang_core::editor::Index`; token byte spans convert through `editor::utf16_map` to UTF-16 ranges.
- Diagnostics come from `wang_core::parser::parse_file` (lexer errors included), so incomplete buffers never panic and no project/filesystem load occurs.
- Definition/references/rename/hover/documentSymbol reuse `editor::Index::{new,query}`; `rename` validates via `query(offset, Some(newName))` and emits edits for all symbol offsets. Formatting calls `wang_core::formatter::format_source`.
- Unknown requests return JSON-RPC error -32601; invalid rename returns -32602.
