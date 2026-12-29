# Module identity, type names and capability namespaces

A Wang source file is a module. There is no source `package` declaration; distribution metadata, manifest dependency keys, Git coordinates and locked revisions are not source-level type namespaces.

Each module has one exact nominal type namespace shared by class, struct, interface and enum. The first declaration in lexical source order owns its name; a later duplicate is rejected once as E_DUPLICATE_TYPE, with the later span and a note naming the first declaration location. Different modules may each declare `Cell`; `East.Cell` and `West.Cell` retain independent checked nominal identity, including through container/ownership type wrappers. A mismatched same-short-name diagnostic qualifies both types using the current exact module aliases and source paths. Case is exact; no global type-name uniqueness or case folding.

## Embedded module names and legacy distribution compatibility

The compiler's embedded module registry uses one static canonical PascalCase identity for each entry, never multiple promoted copies or inferred lowercase matching. Most names follow the physical source stem; the facades `IoStreams`, `FileSystem` and `OperatingSystem` deliberately avoid colliding with the native intrinsic namespaces `Io`, `Fs` and `Os`. `TimerWheel` is a new embedded module and has no lowercase embedded alias; `timerwheel` remains an independent external distribution key.

An explicitly enumerated historical embedded name resolves the same stock module identity as its canonical spelling. Both imports in one build resolve one module, preserving nominal identity, source bytes and the canonical logical path. Existing archive-supplied member links are not rewritten. New canonical embedded imports require a distinct PascalCase code-visible alias and cannot substitute an unrelated supplied link or manifest dependency under a reserved embedded name. Existing declared external dependency keys and explicit aliases retain exact compatibility until semantic migration; new templates and tools should generate PascalCase code-visible names. This does not rename remote repositories or signed distribution coordinates.

### Final canonical release direction (user decision, 2026-12-30 01:42)

The preceding exact legacy mapping is a verified **current transition**, not
a permanent normal-language compatibility requirement. The final release
will use canonical PascalCase at ordinary compiler/runtime/API boundaries
and reject retired source spellings or formats explicitly. Where necessary,
an explicit reviewed migration-only reader/planner is separate from normal
loading, activation and execution. Never silently change signed artifact,
lock, Git distribution or stored data identities; do not reinterpret old
bytes under new semantics. Compiler-owned sources, templates, tools and
fixtures must be migrated and verified first; old external Git repositories
are migrated **after** the language release. Until the actual rejection gate
lands, the documented exact current transition behavior below is still
implemented, not a claim the new rule already rejects old spellings.

## Separate policy authority

A compiler-owned imported module uses the canonical policy token `package:<CanonicalName>`. The historical exact lowercase spelling maps to this same imported-module authority; deny wins across the equivalent spellings. Native capabilities are distinct exact tokens: `package:IoStreams` or legacy `io` never grants native `Io`, and native `Io` never grants the imported facade. The same applies to file system and operating system facades. The source, linked-memory, VM reload, and archive capability checks use the same mapping. Old WBC archives with explicit legacy capability tokens use that mapping; old supplied archive links and external distribution identity are retained.

AOT explicit imported-module exclusions match the exact canonical package token and embedded source identity, not a casefolded native/file stem. The older raw explicit native pruning interface remains a separately documented compatibility path. The external package graph/lock controller continues to distinguish exact dependency keys and package origins.

## Scoped verification

Exact stock0 compiler `e1490b1e0b614314a0d2e9e2e654c8f0e5adbfacffd7d944587dd0ea371b119f`: actual core canonical identity/module policy/stdlib policy 35/35, registry2/2 and API routing3/3, original F2InlineResult exact same-layout nonowned identity cast WBC2/2 (formerly both unsupported) and source/native2/2 each. The core tests include module-local lexical duplicate diagnostics, qualified cross-module types, disk and linked-memory canonical/legacy identity, package/native authority in both directions, denial precedence and legacy WBC capability admission. No release-platform or general registry-wide native parity claim.

Final corrected stock0 CLI `4068185b00be7e56c1feab80af39c1cd830d1541219e9e5edf509dff0a72ad0c`: canonical identity compatibility group 7/7 (including exact historical external aliases and qualified nested type names), then separately affected administrative prune regression 1/1. Actual Win64 stock cross-link: `--prune io` rejected native `Io.Eprintln` before output; `--prune package:IoStreams` produced a PE executable without suppressing the intrinsic. This proves the specific native/package exclusion direction, not physical Windows execution. The embedded TimerWheel suite on the earlier exact compiler above passed interpreter, WBC and Mac native 8/8 each, with strict ownership diagnostics zero.
