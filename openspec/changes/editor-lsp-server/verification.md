# Verification (candidate)

- `cargo test -p wang-cli --test lsp --offline`: 1/1 passed (stdio Content-Length JSON-RPC; initialize capabilities; didOpen/didChange/didClose diagnostics; definition, hover, references with/without declaration, local rename success and non-local rejection, documentSymbol, formatting, emoji UTF-16 positions, invalid syntax diagnostics, unknown-method -32601, shutdown/exit).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-123647.log`; stdlib 4326/1 skipped, tests 52469/3 skipped, examples 49/1 skipped).
