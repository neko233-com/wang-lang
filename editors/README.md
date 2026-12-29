# Wang editor integrations

The Wang distribution builds these four pinned Git submodules. Rider is the primary desktop target. Clone with `--recurse-submodules` or run `git submodule update --init --recursive`.

| Source | Output | Features |
|---|---|---|
| [Rider / IntelliJ IDEA](jetbrains/) | ZIP | TextMate, format, definition, usages, rename via Tools |
| [VS Code](vscode/) | VSIX | TextMate, format, definition, references, hover, outline, rename |
| [OpenIDEA](openidea/) | .oiplugin | Language definition, highlighting, format, definition, hover, occurrences, rename, parser diagnostics |
| [TypeScript](typescript/) | .tgz | Browser and Node ESM API with Wasm, declarations and source-range edits |

The bundled snippets include immutable and mutable bindings (`const`, `var`), typed public module fields (`wang-public-const`, `wang-public-var`), `wang-version` and `wang-test`. The TextMate tests run against the grammar packaged with VS Code and Rider. Pinned TypeScript, JetBrains and OpenIDEA test fixtures are updated by the reviewed patches in [fixtures/](fixtures/) in private build directories. The build fails if a patch no longer applies. Neither compiler inputs nor application source are rewritten. Remove a patch when its submodule pin includes the corresponding fixture updates.

Navigation is single-document. Rename is restricted to parameters, loop variables and local bindings. No LSP or cross-file refactoring. See the [setup, tests and update guide](../docs/editor-plugins.md). Marketplace listing/signing steps and the Wang-authored WebAssembly target are documented in [OpenIDEA marketplace](../docs/openidea-marketplace.md); the signed/listed stage needs GitHub login and a publisher key that are not stored in this repository.

```powershell
pwsh -NoProfile -File ./editors/build.ps1 -IdeHome "D:\IDE\Rider"
```

Run at the Wang root with PowerShell 7.4+, JDK 25+, Node 22+, Rust stable and the wasm32-wasip2 and wasm32-unknown-unknown targets. Build products are in `build/editors/<version>/`. Automated builds do not publish extensions.
