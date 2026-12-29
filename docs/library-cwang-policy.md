# Official Wang library native dependency policy

**Final requirement:** every first-party official Wang library and feature,
including optional TLS, HTTP/2, HTTP/3 and QUIC, and official GUI controls,
layout, styling and platform providers, must support stock `CWANG=0` using
compiler-shipped verified target providers. GUI controls, layout and styling are self-drawn for consistent
cross-platform behavior. Typed official compiler-bundled OS-native convenience
dialogs (such as a selectable system file picker) are allowed alongside an
independent self-drawn fallback; no user-installed third-party GUI libraries. Users must not have to install or configure an
external C toolchain, native archive, dynamic library or system SDK merely
to use an official supported feature. Do not silently fall back to hosted
compilation. External Git is allowed for package acquisition and exact
source custody; the restriction is external compiler/linker/SDK/native
provider dependencies, not Git. A user explicitly supplying their own foreign C ABI/dynamic
library/external provider may select `CWANG=1` only for that separate scope.

The **policy is not runtime acceptance**. Until the stock provider is
implemented and verified, current externally supplied TLS archive `CWANG=1`
gates are transitional compatibility receipts only, never final/default
acceptance. An unset environment on a transitional compiler, a cross-linked
file or guest-ABI execution is not physical host or full platform proof.
Unsupported targets remain explicit gaps. Official providers must not be
reimplemented using ad hoc cryptography or silently linked against the
user's C environment.

## Exact repository publication

Historical final v2 mass audit: **92/92 public Wang library repositories**, 52 catalog +40
supplemental, **112 AGENTS.md files** (92 roots +20 scoped member packages),
0 pending. 86 local normal publications; six exact remote-only docs
publications for `wang-lz4`, `wang-gltf`, `wang-aseprite`, `wang-gpu`,
`wang-json`, `wang-archive`, preserving the users' local dirty/diverged
worktrees and index. Formal owner handled HTTP/S3/HDFS/Spark four repos.
The final read-only audit checked every exact v2 managed marker and current
public main commit, including formal-owned roots; each v1 publication remains
historical and was migrated only where the prior managed bytes matched.
No runtime or dependency files were changed in the mass policy rollout.
A subsequent scoped MySQL pool package added one v2 AGENTS (113 files, 92 repositories); the new official `wang-pc-installer` root and MSI/DMG/trust/nested signed-DMG/Agent preview children add six v2 AGENTS (born v2, no v1 history). Elasticsearch HTTPS and gRPC HTTPS add two new scoped v2 members. Previous incremental count was 93/121. Redis TLS, setup and signed setup add three direct v2 scoped members, and ADK adds one new catalog root (its shorter managed v2 block was explicitly harmonized with the universal rule, preserving all other guidance). Current verified count **94/94 repositories, 125 AGENTS.md files** (94 roots +31 scoped members), 54 catalog +40 supplemental, 88 local normal publications +6 remote-only, zero pending. Exact affected audit four repositories/13 direct files passed, including a real clean exact ADK checkout after symlink path refusal. The original mass audit count remains historical.

See [machine receipts](library-cwang-policy-receipts.json) for all 94 exact
public main refs, member paths, managed block hashes, v1/v2 publication refs
and remote-only boundaries. This count excludes separate core, GUI,
OpenSpine, proxy, BlackEngine/VBuilder owner tracks; it is not a count of
production-ready libraries. The repository catalog and existing source/skill
receipts are separate.

## Maintenance

- `python3 -B scripts/library_cwang_policy.py --workspace .. --name wang-pg`
  reads the exact public main status and managed policy only, without writes.
- `--publish --name <reviewed-library>` is an explicitly authorized docs-only
  update. Default read-only; `--all-reviewed-public` requires explicit
  publication selection. Never rewrite tags, branches or local uncommitted
  files. Exact public clean checkout normal commit; remote-only uses an
  optimistic expectedHeadOid and exact verified AGENTS blobs when conflict
  free. Pending conflicts are reported without modifying them.
- `scripts/library_agent_skills.py --write --name <library>` includes v2
  in generated AGENTS by default, preserves existing rules and rejects a
  conflicting managed section. Existing owner-appended exact policy in
  generated skills is retained. Manual reviewed packages keep hand-authored
  guidance and exact source snapshots.
- Test only affected code when needed: `CWANG=0 wang check .`, scoped VM/WBC
  or stock native gates supported on the target. Do not run hundreds of
  runtime tests merely because documentation changed. Current native TLS
  external-archive examples must be labeled transitional and never default
  acceptance; migrate to stock0 when the bundled provider actually passes.

The focused generator tests verify byte preservation, CRLF, idempotence,
exact v1→v2 migration, conflicting markers and existing authored guidance.
