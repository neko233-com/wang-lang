# Compile speed: measured incremental checks and native build stages

This is a separate P1 performance workstream, not a change to the 21 P0
correctness-domain denominator. Prefer exact reuse over guessing that an
unchanged public name means an unchanged checked interface. Diagnostics,
ownership, permission/profile/lock admission, stable type/layout identity
and invalidation take priority over a faster incorrect answer.

## Current baseline (Mac arm64, Wang 1.0.10)

Run the bounded, POSIX-only supervisor on two exact read-only compiler binaries:

```sh
python3 scripts/verify-check-session-speed.py \
  --baseline /absolute/path/to/baseline-wang --baseline-sha256 EXACT_BASELINE_SHA \
  --candidate /absolute/path/to/candidate-wang --candidate-sha256 EXACT_CANDIDATE_SHA
```

Omit the candidate pair for a baseline-only audit. No user project or package
is edited, fetched, executed or built by this check supervisor. It creates a
small deterministic five-module source-only fixture (241 functions, four
leaf modules with ordinary local class ownership and one entry) in an owned
temporary directory; exact fixture SHA-256
`e18444203b4600917beeeb6a7d141bb77c934fee9ee1d654d8d2f3829f37ab0b`.
It waits for each bounded JSON frame, records wall time before write through
complete LF response, checks current source changes, and compares six unique
states with ordinary cold `wang check --ownership --json`. The deliberate
signature failure and missing-source failure retain their diagnostics. The A/B
compares every response byte on the same paths before asserting any speedup.
The historical test-plan source is copied separately with strict mode: four
E_BORROW_WRITE errors remain real, cold/session responses 2/2 identical; no
ownership suppression or artificial positive benchmark.

Exact baseline from public private-field stage `008cb9d9`, compiler SHA-256
`f8c5daa1757346a36f697b7c3f73bfe9a8284be9930397fc53f743970bb11e94`.
Two short Mac baseline runs measured 12 warm frames each, medians 2.832 and
2.294 ms, cold one-shot 34.381 and 29.678 ms. First run real leaf-body edit
16.044 ms, signature rejection 14.974 ms, signature repair 13.331 ms,
restored files 17.496 ms. Warm traces: five syntax hits, one exact semantic hit
and zero fresh semantic checks; leaf edit four syntax hits and one miss,
no semantic hit and one fresh check. Six distinct ordinary cold responses
matched session bytes on each run. These small samples include OS noise and
exclude process startup for warm requests; they are not native build times,
large-project estimates, sustained performance or final platform acceptance.

## Actual architecture and next measurements

- `SourceWatchSession` and `ParseCache` already reuse exact process-local
  source bytes/checked graph identity and a limited closed checked-body replay;
  each attempt rediscovers and authorizes imports, lock/profile/config inputs.
- Current Win64 ordinary native cache separately keys checked inputs,
  source/toolchain/options and exact object artifacts. Other host-native
  compilation and persistent module-query reuse are independent gaps.
- Existing `WANG_AOT_TIMING=1` reports frontend aggregate, AOT creation,
  codegen/cache miss, object writing and linker stages. This does not yet
  attribute all frontend parsing, semantic check, ownership and lowering.
- First narrow measured optimization: avoid re-running a successful immutable
  checked graph's ownership projection when the exact admitted graph identity
  and ownership mode are unchanged. Any new source/graph or failed request
  must not get a stale result. This is a check-session speed scope, not build.
- Next: interface-versus-implementation fingerprints and fine dependency
  edges, reuse only proven unchanged queries downstream of implementation-only
  changes; codegen still consumes the new implementation. Then safely reuse
  check results into build/test, independent artifact keys and reproducible
  native outputs. Measure loader/parse/check/ownership/lowering/codegen/link
  separately, cache hit/miss, real leaf change and exported signature
  invalidation; compare exact outputs/errors. Establish cold, warm and
  incremental P50/P95 on each actual desktop target before broader claims.

Relevant designs: [Go 1.28 early export/build parallelism](https://go.dev/doc/go1.28),
[Rust red-green query reuse](https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html),
[Rust 2026 fast builds roadmap](https://goals.rust-lang.org/2026/roadmap-fast-builds.html).
Wang already uses Cranelift; the point is less redundant work and sound
invalidation, not another codegen backend or an assumed percentage.

## Exact successful ownership projection reuse (first implementation)

The session still performs ordinary discovery, import/lock/profile policy
admission and checked source validation before any memo lookup. The last
successful projection is keyed by a weak identity of the *same immutable*
checked Arc and exact ownership mode. It stores only successful result JSON,
not diagnostics or source; it does not keep a checked generation alive.
Any failed request clears it, including workspace discovery rejection; each
workspace member is independent. Changed source gets a new graph and passes
ownership again. No protocol output changes. With `WANG_WATCH_STATS=1`,
stderr now reports ownership hit/pass count and microseconds, actual body
checking/replay count and microseconds, and complete request handler
microseconds; prior syntax/semantic counts remain. Handler time does not
include child start or stdout transmission; body time is not total frontend
time.

Combined candidate compiler SHA-256
`020b1af781a2390c0832f7b4340819d602de5e55c7ffccb4f8662fbb2c92cde3`
includes the concurrently tested dual nominal-bound source in addition
to this CLI change. Scoped check-session/workspace tests **7/7** including
strict/relaxed/off mode changes, failed ownership, deletion, recovered
input, changed source/layout/profile/lock and independent member checks.
Two paired actual Mac runs, same five-module fixture and 12 warm frames
each:

| Run | Warm baseline median / max ms | Warm combined candidate median / max ms | Leaf body baseline → candidate ms | Cold one-shot baseline → candidate ms |
| --- | ---: | ---: | ---: | ---: |
| 1 | 2.459 / 3.968 | 0.839 / 1.903 | 16.603 → 17.058 | 771.187 → 35.111 |
| 2 | 2.647 / 5.017 | 1.114 / 1.464 | 17.289 → 16.934 | 35.239 → 38.631 |

Every one of the 24 repeated warm candidate requests had
`semantic_hits=1 ownership_hits=1 ownership_checks=0 ownership_us=0`;
first requests and actual changed successful graphs checked ownership
once. Signature rejection and deleted source made no memo hit. The
historical strict ownership errors were checked afresh twice each and
identical to their cold responses. All 21 baseline and candidate frame
bytes matched per run, with 6 unique ordinary-cold comparisons per
compiler per run; the historical negative matched separately 2/2.
The warm median observations are about 66% and 58% lower, **not** a
same-compiler isolated causal percentage: concurrent source changes and
system noise differ. The first cold 771 ms outlier is retained, not
clipped; these samples support neither a cold nor a leaf-edit speedup,
nor a native build speed claim. The candidate still checks all 241
bodies on that class-bearing leaf mutation. Next same-compiler
cache-disable control and carefully bounded direct imported scalar
interface reuse must be measured separately.

## Same-compiler controls and checked imported scalar interface replay

Exact Wang 1.0.10 compiler SHA-256
`fa4ad0eb8b79f538e8a2b9284b0996d23726175225447dc825b601b45eec1efd`.
Both controls disable only the specific reuse, **never** checking:
`WANG_CHECK_OWNERSHIP_MEMO=0` and `WANG_CHECK_BODY_REPLAY=0`.
They are process-local debugging/measurement controls.

- Ownership projection control (241 functions, 5 modules, 12 warm requests):
  disabled → default warm median **2.365 → 0.754 ms**, max 2.716 → 0.992 ms;
  ownership passes 1 → 0 and hits 0 → 1 on each warm response. All 21
  responses match exactly, six unique ordinary cold states per mode and
  historical strict failures 2/2 each; unchanged initial/cold and changed
  graph still check. Cold one-shot 37.944 → 29.821 ms and actual leaf
  14.764 → 14.143 ms are small observations, not cold/build claims.
- New imported scalar replay: a private, ordinary synchronous signed-i64
  body may replay exact checked slots for direct source-file-qualified
  public ordinary i64 calls. The current target module/name/parameter
  names and types/result, source-file import edge, exact body range and
  source identity are checked again, with bounded private proofs. The
  edited leaf always checks from scratch; global effect/ownership checks
  run on the actual changed graph. Declaration/signature changes, shifted
  slots, unsupported bodies, import changes and failed admission fall
  back. No IR, generated code, persistent cache or arbitrary public
  body/nominal/generic claim. The core regression compares cold checked
  types/resolutions and actual source VM/WBC output after changed leaf
  implementation and alias, with signature and invalid-leaf rejection.
- Actual five-module, 185-function synthetic fixture SHA-256
  `55de853637cceabc704411ef5a9274a68dece7d01ce3d07e6acac000690716f6`.
  Eight actual leaf edits with 180 private ordinary lowercase wrappers
  (initial PascalCase fixture inadvertently made wrappers public, so it
  correctly had zero hits; it is not the measured workload).
  Run `python3 scripts/verify-check-interface-speed.py --compiler PATH --compiler-sha256 SHA`.
  Every response byte matches between the two modes and independent cold
  checks (11 frames and 11 cold checks per mode).
  Disabled → default body checks **185 → 5**, replays **0 → 180** on
  every leaf edit; both run ownership once; signature rejection replays 0.

| Scope | Disabled | Default |
| --- | ---: | ---: |
| Leaf wall median (8 edits) | 3.477 ms | 3.280 ms |
| Leaf wall maximum | 3.776 ms | 3.581 ms |
| Leaf body phase (raw range) | 1072–1214 μs | 805–845 μs |
| Initial request | 11.392 ms | 11.873 ms |

The observed leaf median reduction is about 5.7%, not a general build
speedup. Recording eligibility has an initial cost (body phase 1202 →
2266 μs); the strict check-session scope benefits only if repeated eligible
edits amortize it. Public wrappers remain ineligible. A full checked
interface/export query graph and persisted native build artifacts remain
separate work. Exact core parse-cache tests 23/23 and CLI check-session
8/8 both passed on this compiler. No broader frozen production signoff.

## Process-owned Apple arm64 native test runtime sharing

An isolated native-test output previously compiled the same two embedded C
runtime files independently for every uncached ordinary native test file.
This optimization shares only those two ordinary homogeneous C objects
within one eligible Mac arm64 native-test command. Each test still gets
ordinary source discovery/check/ownership, its own AOT codegen, object,
link, executable and actual test execution. Nothing is persisted or
trusted from a previous process. Windows/Linux, standalone build-bin,
other targets, plugin/appended-host/TLS/H2/H3 variants and explicit compiler
paths retain their prior routes. `WANG_MACOS_TEST_RUNTIME_REUSE=0` disables
sharing only.

The default Apple Clang admission uses root-owned fixed tool paths and
exact SDK/resource and target/version identity, full command environment,
ordinary driver argument receipt and exact transitive SDK header stamps.
The two preprocessing passes must agree in their dependency listing and
SHA256 of actual bytes, with unchanged source/header identity; the prepared
object is private, read-only Mach-O arm64, with recorded digest, and each use
revalidates environment/tool/SDK/driver/header identities and object bytes.
Custom includes/configs, arbitrary compiler paths and ambiguous or changed
inputs fall back to ordinary compilation. The scope trusts immutable
system-installed tooling/SDK (not a hostile concurrent root administrator).
No arbitrary project headers or persistent content-addressed cache.

Initial ordinary exact fa4ad0eb baseline 3 files/one worker was 4.136 s,
without C-specific timers. Early experimental 01ddb581 shared candidate
had the expected 6→2 C compile count (3/3 exact test output; explicit
CC=/usr/bin/cc fallback 6/0), but was **slower**: 5.129→7.186 s.
Actual isolated root Apple Clang 127,819,376-byte SHA-256 measurement:
unoptimized Rust digest 4,640,655 μs versus fixed root-owned
`/usr/bin/openssl dgst -sha256 -binary` 53,108 μs, exact digest equality.
The platform digest is fed a bounded held file, before/after exact
handle/path/tool stamps and 32-byte output required, stripped environment
and no shell/ambient PATH or config. No digest/verification removed.
Oversize input refused. Four focused AOT checks passed (depfile refusal,
tool/path refusal, same-size replacement rejection and digest equality),
plus independent measured admission test 1/1.

Corrected candidate a92ab857 measured same binary A/B (each output exact
case ID, value marker and result, fresh scratch). Two distinct fixture
source SHA256 values: three files
`3d355d3b03e4ba9a9515132ab44a6fe14cb00ce19a6ceb67cce0ac97c739e854`,
eight files `31d4e304fcaac018fc6367c066cbaa47b546105a9069f66f41e1059831f646ff`.

| Files / requested workers | Disable → share wall seconds | Ordinary C → shared C | Result |
| --- | ---: | ---: | --- |
| 3 / 1 (reverse order) | 3.609 → 3.378 | 6 → 2 | 3/3 each; small ~6.4% observation |
| 3 / 2 | 2.448 → 2.047 | 6 → 2 | 3/3 each; ~16.4% observation |
| 8 / 2 | 5.732 → 2.332 | 16 → 2 | 8/8 each; ~59.3% observation |
| 8 / 4 | 2.995 → 2.086 | 16 → 2 | 8/8 each; ~30.4% observation |
| 3 / 4 | 1.383 → 1.999 | 6 → 2 | 3/3 each; **~44.6% slower, rejected** |

Default admission is deliberately conservative: >=3 files with effective
workers 1–2; >=8 with 3–4; higher/unmeasured worker counts ordinary.
The exact final compiler SHA-256
`dfcf9d9e75e08f1c0b124199db22c6e70b78bc9afe0b9bfc68e4a271c417c407`
re-tested 3 files/requested4: ordinary C6/shared0 in both modes, 3/3
exact outcomes (no speed claim for the variable wall times).
At 8 files/requested4 (reverse order), wall **3.104→2.064 s (~33.5%)**;
16 ordinary C compiles→2 shared compiles and 8 validated uses, identical
8/8 results both modes. Tool capture 135 ms, two preprocessed preparations
83+211 ms, two actual C compilation/verification phases 287+861 ms,
per-use verification 81–85 ms, link 34–39 ms each. These phases are not
additive wall because workers run in parallel. The explicit custom compiler
path retained six ordinary compiles/zero shared uses, exact 3/3.
All intermediate private temp outputs were cleaned. Reproduce with
`scripts/verify-native-runtime-speed.py --compiler PATH --compiler-sha256 SHA --compare --files 8 --jobs 4`
and `--expect-fallback --files 3 --jobs 4`. These are small Mac native
test observations, not universal build-bin, Linux/Windows, or production
signoff. Persistent artifact and checked IR build reuse remain separate.

## Native TestFile worker-local syntax reuse

Each ordinary selected native test previously parsed its entire import
closure independently. New worker-local bounded ParseCache retains only
byte-identical canonical-file syntax (cloned AST/source diagnostics), with
aggregate retention budgets across effective workers of 128 modules and
4 MiB *source bytes* (not an RSS bound). One-wave batches and over 16
workers retain nothing. No global loader mutex or checked graph cache:
every file re-discovers its actual TestFile owner, reads current source,
resolves its current imports and admitted package locks/profile, and checks
the new graph with ordinary existing semantics. The full native codegen,
runtime/link handling and execution are unchanged; this is not
cross-process or arbitrary semantic reuse. `WANG_TEST_SYNTAX_REUSE=0`
only disables retention, never source/authority/checking.
With `WANG_AOT_TIMING=1`, exact per-file syntax hit/miss counts and loader
aggregate/check times supplement prior native frontend/codegen/object/link
timing. Loader time includes discovery of imports, actual reads and parsing
or AST copies; it is not pure parser CPU. Worker phase sums are not wall.

Exact compiler SHA-256
`16d90d10f827f457a0c9c04cace0355a275d4e4da490a84887ae202b360f34a5`.
Actual fixture eight files, four shared import modules, 720 private
scalar helpers plus four public entry functions, 72,127 bytes, SHA-256
`be7eb8fa04538bcee0065cd4bb73838969bd7efcdf903488395d02ac76da3665`.
Native test IDs, values and complete stdout identical 8/8 in each mode;
all eight graphs freshly checked in both modes. Both use the same
ordinary/shared C runtime lane admission and no persistent executable
cache. Measured same-compiler disable→default:

| Workers | Actual parse misses / hits | Loader aggregate ms | Fresh check aggregate ms | Native frontend median ms | End-to-end wall s |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | 40/0 → 12/28 | 169.932 → 22.379 | 127.586 → 124.452 | 38.560 → 16.031 | 5.100 → 3.264 |
| 2 (reversed order) | 40/0 → 16/24 | 132.732 → 41.842 | 148.739 → 142.197 | 35.835 → 19.902 | 2.847 → 2.451 |

The observed native frontend median drops ~58.4% / 44.5% on this
shared-import fixture. End-to-end observations ~36% / 14% are small
samples including process/tool OS cache and startup variation (especially
the one-worker first run), not universal build speed. Fresh checks remain
8/8, and the first imported syntax load still misses. Actual warm loader
~1.0–1.7 ms here versus fresh parse/load ~14–25 ms.
The focused core tests 2/2 verify exact changed same-length source, current
semantic/lexical errors, deletion and new alias, unknown profile refusal
without parse, checked types/resolutions and actual source VM results,
plus worker-state retention and ordered reports. Actual installed HTTPS
fixture 1/1 installs exact root+member v3 lock, tests two nested selected
native files with shared local helper and package syntax (0→3 hits);
identical output, cold/cached malformed helper failure same, existing
outside/redirect/unknown/lock refusals preserved and no server requests
after install. VM and WBC runner use their prior entry path in this
native-only stage; further shared worker scope needs targeted proof.

Reproduce using `scripts/verify-test-syntax-speed.py --compiler PATH
--compiler-sha256 SHA --compare --jobs 1` or `--reverse --jobs 2`.

## Legacy persistent native-test executable cache: retired, not a speed claim

The old explicit `--native-cache-dir` route hashed source file paths
**after** loading/checking them, identified the compiler through mutable
path/mtime/size and partial environment, then copied the opaque matching
executable without an artifact-content receipt. A file changed after
checking could key an older checked build under newer bytes; separate
toolchain/link/SDK provenance and artifact integrity were missing.
On exact compiler 16d90d10, an isolated disposable fixture passed first
and produced one legacy entry. Replacing only that entry with inert
non-executable bytes and repeating the command did not recompile: exit1,
incomplete 0/1 and no fresh marker. No user cache was ever read or changed.

The compatibility option remains accepted for native tests but prints an
explicit ordinary-build bypass notice. It does not create, read, write,
copy or remove anything at the supplied legacy path. The old opaque
keying/copy/publication branches are removed, not replaced by a partial
key or another executable filename. Existing checked native codegen,
link/runner and process-owned verified syntax/runtime reuse remain.

Exact compiler SHA-256
`5971478393463dc7aa63ad6f4f634126a4fa9cb8977f6648cca1d5a07be8c83c`,
focused CLI integration 1/1 on Mac: native and VM actual fresh marker 1;
same-length source edit marker 2 in both; pre-existing inert cache
artifact and directory entries unchanged; a non-directory cache path
retained unchanged while ordinary native execution passed. This is a
correctness guard and temporary loss of legacy opaque warm-executable
reuse, not a claimed speed gain. No deletion of existing cache entries.
A future opt-in persistent format must bind the immutable consumed
checked graph, selected configs/locks, actual compiler/target/ISA/options
and complete toolchain/link/SDK inputs to a versioned action, authenticate
and verify separate output content identity, publish atomically and fall
back on any unsupported input. The existing separately scoped in-tree
Win64 native object cache is unaffected.

## Extend measured TestFile syntax reuse to VM and complete WBC

The ordinary VM text directory runner now gives each file worker the
same bounded exact-byte syntax-only cache; existing CWD read lock,
discovery order and single-file execution preserved. VM result JSON
keeps its prior sequential semantics with one bounded worker cache.
WBC result JSON uses its existing bounded file-worker pool, each with
independent syntax; complete WBC image verification/child execution,
unsupported/error handling and timeout unchanged. All routes use the
same real TestFile loader, current package/profile/lock admission and
fresh checked graph per file. No changes to declared test listing,
checked graph/bytecode caching or cross-process artifact reuse.
`WANG_TEST_SYNTAX_REUSE=0` remains a retention-only control.

Exact compiler SHA-256
`086874b8797a3aabd734345283143b7ba3ae11b86b5204c00f2044f99f08111f`.
Same eight-file 72,127-byte shared-import fixture
`be7eb8fa04538bcee0065cd4bb73838969bd7efcdf903488395d02ac76da3665`.
All 8/8 actual case identities, status, counts, diagnostics and output
match per mode (VM text elapsed suffix and JSON `elapsed_ms` only
removed for comparison); each file actually checked in both modes.

| Backend | Disable→default misses/hits | Loader aggregate ms | Fresh check aggregate ms | Frontend median ms | End-to-end ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Ordinary VM, j2, reversed | 40/0 → 16/24 | 123.227 → 46.528 | 155.343 → 163.271 | 36.029 → 21.868 | 153.901 → 120.988 |
| Sequential VM JSON | 40/0 → 12/28 | 106.334 → 22.590 | 116.971 → 121.092 | 27.736 → 16.091 | 240.918 → 161.049 |
| Complete WBC, j2, reversed | 40/0 → 16/24 | 118.756 → 44.294 | 147.999 → 144.319 | 33.209 → 19.182 | 885.420 → 832.775 |

Observed wall differences ~21%, ~33% and ~5.9%; small single-machine
fixtures, not universal rates. Frontend median here is loader+fresh
check per file; phase sums are not parallel wall, and check-time
variation is retained. The actual WBC codegen and independent child
execution were deliberately not skipped.

Focused core TestFile and ordinary VM directory tests 2+4/6 passed;
actual VM JSON9/9 and complete WBC runner4/4, installed HTTPS root/member
v3 nested fixture1/1. Installed actual off/on VM JSON and WBC each
run both selected tests, 0→3 shared syntax hits, exact semantic JSON;
malformed local helper both modes same failure and all existing
lock/path/redirect/undeclared refusals preserved, no server requests
after installation. Reproduce with `scripts/verify-test-syntax-speed.py
--compiler PATH --compiler-sha256 SHA --compare --backend vm --jobs 2
--reverse`, or `--backend vm-json --jobs 1`, or `--backend wbc --jobs 2
--reverse`. This is process-local syntax reuse, not general build-bin
or whole-language production acceptance.

## Local check→complete WBC candidate build session

Actual Mac arm64 compiler SHA-256
`895a2d1d756af2bba35c6ec1a589e2892118e27ef78c41a3d250e9a0096516e1`,
combined with the independently gated private reader source. The subsequent
platform admission restriction only disables unqualified Linux/other
host startup, not the actual Mac branch. A bounded new
`wang build-lib --session` uses the same exact process-local checked graph
and successful strict ownership memo across a check→build sequence.
Always rediscover the explicit local package, current manifest/profile,
local imports and validated lock; raw manifest edits force a new semantic
generation. No dependencies/hooks, installed v3, network, artifact cache
or existing generation writes. Actual consumed raw root manifest, optional
lock absence/bytes and immutable SourceFile text are bound; no fallback
sample or live schema namespace reread. Checked-path WBC lowering uses
captured logical paths. The initial phase refused all explicit persistent
schema identity; the follow-ups admit root-local marked hot/record classes,
including the existing checked graph, typed collection, cross-module
nominal type-map and WNGR2 metadata lanes, from the exact consumed
namespace (see the receipts below). Unsupported provenance or incomplete
metadata refuses; no stripped semantics.
See [protocol, admission and atomic pair publication](query-diagnostics.md#本地-wbc-检查构建候选会话首阶段-mac-arm64).

Actual focused core held-publication/readset 3/3: exclusive directory
rename conflict leaves prior bytes; held output redirect/refusal; bounded
readset, same-length source and optional lock appearance invalidation;
changed checked source at precommit makes no generation, cleans owned
stage and recovers current input. CLI 2/2: session and negative/schema
ordinary-path proof. Existing check-session protocol 7/7. Actual eight
frames, strict ownership, current archive+pack cold byte equality before
and after a real edit, independent WBC registry call (not VM/source
fallback) values 4→5→6, unchanged earlier generation remains 4. Actual
observer saw final generation only with both files. Four immutable
generation pairs, rejected source emitted none, raw manifest comment
forces a fresh check. Unknown frame fields and ninth request rejected
before output. All fixture outputs cleaned.

| Frame | Operation | Semantic hit / fresh check | Ownership hit / pass | Lowering+verification μs | Publication μs | Handler μs |
| --- | --- | --- | --- | ---: | ---: | ---: |
| 1 | Cold check | 0/1 | 0/1 | 0 | 0 | 8427 |
| 2 | Build after check | 1/0 | 1/0 | 1716 | 10265 | 12540 |
| 3 | Same input build | 1/0 | 1/0 | 609 | 11119 | 12299 |
| 4 | Real leaf edit check | 0/1 | 0/1 | 0 | 0 | 1111 |
| 5 | Build after edited check | 1/0 | 1/0 | 865 | 8713 | 10152 |
| 6 | Invalid leaf build | 0/1 | 0/0 | 0 | 0 | 689 |
| 7 | Recovered build | 0/1 | 0/1 | 792 | 10776 | 12310 |
| 8 | Raw manifest change check | 0/1 | 0/1 | 0 | 0 | 868 |

At this historical stage unchanged build requests eliminated duplicate
semantic/ownership work, but still lowered/verified and published a fresh
complete WBC candidate; the small fixture was dominated by file sync/publication.
The process-local archive memo follow-up below now also avoids repeat lowering. No end-to-end A/B
universal speed rate, native build-bin improvement, Linux execution or
Windows support is claimed. Initial public admission is Mac arm64 only;
internal Linux x64 implementation awaits actual target qualification.

### Follow-up: one-entry process-owned WBC archive memo, Mac arm64

Actual grouped compiler SHA-256
`7db8b06f0b1b3c8213bbf9302e8fcb53071ff65d83579e2d7da0a105ca56db78`,
two focused CLI integration tests passed (8 and 5 frames respectively).
`archive_hits/lowering_runs` actual assertions:

- Eight-frame check/build/edit/failure/repair/config sequence:
  0/0, 0/1, 1/0, 0/0, 0/1, 0/0, 0/1, 0/0.
- Five-frame cold/warm/profile edit/invalid source/repair sequence:
  0/1, 1/0, 0/1, 0/0, 0/1.

The warm pair equals the cold bytes and the earlier generation is never
used as cache input: deliberately corrupting only the earlier fixture
output leaves those corrupt bytes unchanged, while the next generation
is independently verified and runs its exact WBC export. Profile and
source/config changes require fresh authority and lowering; failed
source publishes nothing. The held source/manifest/lock readset and
strict ownership are still verified under the existing check contract.
The single private memo is bounded by the existing 32 MiB archive + 2 MiB
sidecar limits; each reuse validates digest, decoded archive, execution
contract and metadata, then publishes atomically under the existing
session budget. No persistent disk cache, cross-member artifact reuse,
declared dependency/hook support, speedup benchmark or other target
acceptance is claimed.

### Follow-up: consumed scalar hot/record identity, Mac arm64

Actual grouped Wang 1.0.10 compiler SHA-256
`ceb6cbd04b3e764bc32041e6459ea4fe8f52a338f63c446ff24e36f31e618d21`:
core held generation tests 4/4, CLI session tests 3/3. The exact parsed
root manifest stable_id (or observed absence), checked Arc, profile,
root and policy are bound to the local artifact readset. Scalar marked
hot and record identities use only that captured namespace and lexical
checked module paths. No live namespace reread; non-scalar/graph or
missing namespace fails closed. Ordinary one-shot lowering unchanged.

The new core test edits the manifest namespace after checking: the old
checked image remains byte-identical with the old namespace, held-input
verification and its publish precommit refuse, no generation is visible.
A fresh check produces the new namespace and different schema ID; mixing
old and new readsets/checked graphs refuses. CLI tests actually compare
old/new dual-marked schema archive and pack bytes with ordinary one-shot
build-lib, including stable schema/field IDs and renamed field metadata.
An independent WBC registry migrates 20→27 via a retained field and new
default, refuses different namespace while preserving 27; missing
namespace and nested graph produce no generation; recovery re-emits
identical candidate bytes, and the two earlier archives remain intact.
The session does not activate anything; the separate registry test is
only present scalar migration/rollback evidence, not signed live update
or full graph identity support. No new Linux or Windows claim.

### Follow-up: consumed graph namespace and portable records, Mac arm64

Actual grouped Wang 1.0.10 SHA-256
`5edf6c7407460ca4ee8c103f7c8e233be5415b8e62a123af64678a59e1905973`:
held generation core 4/4, cross-module hot schema 3/3, portable record
graph 4/4, typed hot schema collections 5/5, CLI WBC session 4/4.
Build lowering has exactly one namespace resolver: only ordinary one-shot
mode reads manifests, whereas scoped mode uses the observed parsed root
namespace for schema identities, cross-module nominal type map, WNGR2
identities and typed hot globals. Scoped mode refuses non-root marked
types, missing namespace, noncanonical checked paths or incomplete marked
identity count. Existing checker/lowering/decoder conditions remain.

The core readset fixture combines all four metadata lanes; changes the
live manifest after checking, then verifies the old bytes remain exactly
identical, old namespace is retained across metadata, publish refuses,
mixed checked graphs/readsets refuse, and the current fresh namespace
differs. Actual strict session old/new fixtures compare complete WBC and
pack with ordinary cold builds, including cross-module nested hot fields,
typed List field and hot root, and Map field. Independent WBC registry
seeded read=35, compatible migration=63 after retained values plus new
defaults; a different namespace is rejected and still reads 63. A WNGR2
nested record exported from the candidate is imported and checks hp=17,
count=2; the new candidate produces the same bytes and accepts the
record. Missing namespace produces no generation and both earlier
archives remain unchanged. No automatic activation, signing, arbitrary
graph support, native build-bin, Linux or Windows session claim.

## Hosted project runtime object cache retirement (correctness before speed)

Actual old 5edf6c74 Mac tiny fixture: default cold runtime C compiled base
352.612ms + types812.435ms, total aot+link1.242s. Rebuilding the same
output with a different explicit compiler wrapper called only the linker
(no C compilation; total .318s). A replaced inert non-object file and
matching adjacent SHA-256 receipt in its own scratch .wang-aot were
accepted as a cached link input; linker correctly failed unknown file
type, no tampered program executed. Source/flags hash and a checksum of
project-writable bytes do not authenticate the C compiler, SDK/header
readset, tool environment or object origin.

Exact replacement compiler Wang1.0.10 SHA-256
`d96b52521219155ef07e0081250776515ac77ad1e186493973f2aef539a770c6`:
runtime stage unit3/3, adjacent Mac runtime5/5, actual CLI1/1. Hosted C
base/types/cross-Windows sync and TLS/H2/H3 shims use fresh process-owned
Unix temp stages with root-owned sticky known parent, held nofollow
directory custody, exclusive mode0700 child, create-new source, bounded
ordinary same-owner single-link C object with held descriptor and
pre-link path/identity/stamp check, and known-leaf-only cleanup. A
matching old project receipt and an existing occupied .wang-aot path
remain untouched. No persistent object or executable cache introduced;
explicit archive inputs remain caller-trusted. Windows host hosted C
diagnostic/cross tooling fails closed until private DACL qualification;
default freestanding Win64 self-link is unchanged.

Actual same-size source edit through a custom CC wrapper: both new
builds invoked two C compiles and one fresh linker, no .wang-aot
argument, real executable emitted fresh markers1/2, inert legacy
object/receipt and occupied regular file remained unchanged. Separate
two default Mac one-shot builds had base286.638/279.154ms,
types892.781/869.333ms, hosted link29.988/29.679ms, total
aot+link1.220/1.188s. The old warm .318s is **not** an acceptable speed
baseline; this deliberately restores the real toolchain cost on each
ordinary output. One-command native test verified C reuse is unchanged:
actual 3 files, 3/3 success, two process-private compiles, three hits.
Linux x64 musl TLS shim with retained explicit trusted archive linked
static ELF SHA256 6521e64723a9ee9aca8644743468b0d0da576f8383259a7adf73445ddd01bc84,
stock Windows x64 PE link SHA256 c2415853cc3b57feedd1a4cb086cd0e59f9d2ac00719cfc297aa5cf782f7fc8e;
link/header evidence only, not runtime execution. H2/H3 Rust archive
fixtures were already cleaned; their changed Rust linkage code compiled,
not separately cross-linked in this wave. All own scratch cleaned.
No user cache files were deleted. Safe process-local codegen and runtime
amortization are independent next measurements, not a revival of this
unverified persistent trust boundary.

The subsequent Windows acceptance-harness update keeps Stable's explicit
hosted diagnostic as a required refusal (synthetic old object/receipt
remain intact, no linked executable/pack), plus default stock PE Hello
and fallible task parity. Resumable task default modes are VM/PE; explicit
Hosted selection raises Unsupported instead of producing a misleading
success. Existing particle-frame hosted prerequisite refusal is unchanged.
All four PowerShell scripts parse on Mac; no Windows fixture execution
receipt yet, and this does not close Windows final acceptance.

## Internal Mac arm64 exact checked native object memo experiment

**No public session or default cache.** The ignored AOT test prototype
uses a single bounded in-memory row with the exact immutable checked
Arc, consumed local source/config digest, current held readset and actual
ISA/triple/ABI/flags/retained-function proof. It reruns strict ownership,
AOT declaration/reachability/ordering and register-storage admission
for every lookup, then retains the complete Wang object, WHM and metadata.
Forced-fresh mode only disables lookup/retention; no checks are skipped.
No persistent artifact, native executable or link result is reused.

Actual exact AOT test binary SHA-256
`70713c09d8175130d9882739cd24b31595db62dae3541ad631f6400f5d25091c`
(grouped Wang1.0.10; CLI ba38a379). Build the existing test binary with
`cargo test --offline --locked -j1 -p wang-aot --lib --no-run`; execute
the exact reported binary directly with
`hosted_object_memo_candidate::actual_mac_immutable_checked_object_memo_and_fresh_links --ignored --exact --nocapture`
and `WANG_AOT_TIMING=1` in the ordinary verified default Apple tool
environment. The Cargo-launched environment itself refused C runtime
reuse before codegen; the exact same binary launched directly in the
ordinary environment passed, with all tool/header/object checks retained.
No environment override bypass. The test is ignored by normal suites
since it needs actual Apple toolchain and native execution.

Tiny local two-module fixture, 128 reachable private scalar functions,
under 16 KiB source, complete object23,192B, WHM14,851B, metadata JSON74B.
One C runtime verified preparation2.006s with two C compiles; each fresh
link revalidates these process-private C objects. Cold admission4.705ms,
codegen31.466ms, fresh link+runtime verification109.877ms. Paired
alternating same-compiler samples (handler = current held input/ownership/
AOT admission + codegen or memo lookup; link excludes a separate explicit
pre-link verifier control, not end-to-end):

| Pair | Mode | Admission ms | Codegen ms | Handler ms | Fresh link + verify ms |
| --- | --- | ---: | ---: | ---: | ---: |
| 0 | Forced fresh | 6.409 | 35.118 | 41.551 | 105.928 |
| 0 | Memo on | 2.126 | 0 | 2.245 | 104.028 |
| 1 | Memo on | 2.209 | 0 | 2.345 | 103.640 |
| 1 | Forced fresh | 2.162 | 29.519 | 31.724 | 102.738 |
| 2 | Forced fresh | 2.766 | 28.440 | 31.230 | 110.018 |
| 2 | Memo on | 2.093 | 0 | 2.209 | 109.835 |

Handler median31.724→2.245ms (92.9% in this exact same-graph fixture),
codegen3→0 in the paired requests. All complete object, WHM and metadata
bytes match forced-fresh. Eight fresh linked native processes ran the expected results (seven old
8260, one edited 8261); a real leaf edit gives new object, fresh miss
codegen35.734ms, fresh link105.398ms, same new object on independent
forced-fresh and next memo hit. Old/mixed readset refused; invalid public
signature fails current checking and stale old readset is rejected.
Actual1/1 passed in 4.47s; owned tiny scratch cleaned. The eight processes
are private proof outputs, not published application generations.

The current ordinary fresh link is **not** a new trusted-linker admission.
Actual Apple driver `-###` includes `-L/usr/local/lib`, `-lSystem` and
absolute selected ld/LTO/clang archive. Current /usr/local/lib is absent
under root-owned nonwritable /usr/local; this is an observed local condition,
not a universal guarantee. A later native session must first prove exact
driver arguments and root-owned nonwritable selected linker/SDK/library
inputs, refuse writable/custom search paths, link fresh and verify held
source again before no-replace executable/pack publication. No claim of
whole build rate, leaf-fragment code reuse, public Mac session, Linux or
Windows qualification.
