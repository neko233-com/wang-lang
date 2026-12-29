# Compare local package graphs across checkouts

Use `wang package-graph . --portable --json` from the directory containing an explicit `wang.toml`. You can also pass that directory and an existing `--profile`. The command writes the versioned `wang-package-graph/portable-1` document to stdout, without building or running the project.

- Local module identity is the pair of a slash-separated package root relative to the selected package and a file path relative to that package. The top package root is `.`. An embedded module instead has a separate identity variant and its registered file.
- Packages, modules, aliases and declared package edges are sorted by these structured identities or names. Two packages with the same declared name are still distinct. A new import cannot renumber unrelated nodes. The graph records resolved aliases separately from declared package names; a relative-file alias is not a package edge.
- A package's SHA-256 refers to the lock bytes consumed in that same check, or is null when there was no lock. This is not a package signature, source or build fingerprint, proof of a Git revision, or approval to execute anything. Graph identity follows locations inside the checkout; moving a file within the tree changes its identity.

Only reachable embedded packages and ordinary path inputs inside the selected tree may be read. An outside, redirected or Git dependency is not resolved by this mode. A failed check returns exit 1, typed diagnostics with safe relative locations where available, and no partial graph. The ordinary non-portable `package-graph` output remains `wang-package-graph/1`.

## Reusable exact host acceptance gate

Run `python3 scripts/verify-module-graph-candidate.py --compiler /path/to/wang --compiler-sha256 EXACT_SHA256`. It needs an already built local CLI and native linker toolchain; it does not run Cargo, fetch Git, read user projects or write the checkout. It constructs tiny disposable package graphs including distinct same-name packages, nested dependency, renamed package alias, same-named local file and embedded module, and separate lock byte identities. It compares exact portable JSON after relocation, runs strict source and checked WBC tests and an actual native binary, then verifies exact native package pruning, profile denial, invalid alias selector and outside-root refusal. Synthetic paths and output are removed by the runner. Named HTTPS acquisition, authenticated historical pin, transitive lock conflict and offline restore are separate real transport gates.

macOS arm64 focused result: **8/8**, compiler SHA-256 `ceb6cbd04b3e764bc32041e6459ea4fe8f52a338f63c446ff24e36f31e618d21`, graph SHA-256 `355bece92caf1aa84845f27c3098fe451d34a22f4a8aed12dd8f8fc57bc745ed`. Windows/Linux must execute the same local fixture against the frozen candidate before signoff.

可复用本地模块关系验收：同名双包、传递依赖、别名、同名本地文件与内置模块、独立锁字节、重定位确定性、源码 VM/WBC/native 实际执行、精确包裁剪及权限/越界拒绝。仅使用临时合成项目，不拉取 Git、不编译 Rust、不修改真实工程。HTTPS 获取、历史 pin、锁冲突和离线恢复仍需独立真实 transport 验收。
