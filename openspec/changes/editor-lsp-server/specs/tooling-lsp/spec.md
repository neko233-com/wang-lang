## ADDED Requirements

### Requirement: single-document stdio LSP
`wang lsp` MUST speak JSON-RPC 2.0 over stdio with `Content-Length` framing and support initialize/shutdown/exit plus full-sync document open/change/close. It MUST publish parser/lexer diagnostics with UTF-16 ranges and serve single-document definition, references, local rename, hover, document symbol and formatting without loading external projects or writing source files.

#### Scenario: Editor navigation and local rename
- **WHEN** a client opens a valid document and requests definition/references/hover/documentSymbol/rename at a UTF-16 position
- **THEN** the server returns locations/edits derived from the single-buffer symbol index, validating rename names and rejecting non-local targets.

#### Scenario: Diagnostics and formatting
- **WHEN** a document changes to invalid syntax and later changes again
- **THEN** the server publishes diagnostics with severity/source/range and clears them after a valid change; formatting returns a full-document edit only when the formatter changes text.

#### Scenario: Unknown request
- **WHEN** a client sends an unsupported request
- **THEN** the server responds with JSON-RPC method-not-found and keeps serving.
