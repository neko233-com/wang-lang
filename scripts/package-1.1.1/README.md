# Wang 1.1.1 per-target packaging handoff (maintainer tooling)

This is an inert-tested, not-yet-wired next-version slice. It does not change
the published scoped Wang 1.1.0 packages, workflows, tags, qualification
receipts or global Latest. It does not build, test, install, dispatch, upload or
publish a package. A ready handoff is **packaging custody only**, never an
actual target execution or release decision.

## Why

A five-target build matrix can upload each exact target package and status as
soon as that row is complete. Waiting for the all-target collector before
starting an independent package smoke unnecessarily delays the ready targets.
The new planner checks just the requested row. No other selected target has
to be present. It does not weaken the final aggregate/global release gate.

## Integration guard (not enabled yet)

- The reviewed **same-folder 1.1.1** `Freeze.py` and `Collect.py` must be
  present, checked in, and bound to the genuine original frozen run/checkout.
  `Freeze.STATIC` must include this script in its exact source readset.
  Their production Mac-first cross-package contracts and actual toolchain
  receipts must be established separately. The versioned sibling verifiers
  are present, but the policy is unapproved and real package eligibility is
  not yet established; the CLI never imports 1.1.0 or spoofs the original
  workflow environment.
- In a future original packaging run, after the exact selected target's
  package and successful terminal status have become available, stage both
  verified artifact directories under an owned immutable staging root.
  Preserve the canonical names `package-<target>-attempt-<attempt>` and
  `status-<target>-attempt-<attempt>`. Supply the same verified freeze and
  shared Wasm directories. Never treat a missing/pending or wrong-attempt
  artifact as a success. Do not launch a native test in a packaging job.
- Use the actual frozen source and run authority. The approved 1.1.1
  `Freeze.check_freeze` and `check_wasm` are reused, and the exact target
  receipt/status is checked by `Collect.status_row` and `verify_row`;
  no duplicate archive/MSI/SDK verifier. For a future genuinely ready row
  the maintainer invocation is:

  ```sh
  python3 -I -B scripts/package-1.1.1/TargetHandoff.py <target> <freeze.json> <wasm-dir> <packages-dir> <statuses-dir>
  ```

  It emits one bounded canonical JSON decision to stdout. Pending status or
  artifact returns no handoff; unsuccessful status blocks; malformed/wrong
  identity raises. Only a fully verified row emits `state=ready`, the
  exact receipt/files, and a deterministic `handoff_key`; nothing is
  launched or persisted by this process.
- A separately implemented controller must verify actual GitHub run/job
  terminal success, immutable artifact metadata and exact raw package bytes
  from the corresponding run/attempt, and retain the ready receipt with
  its exact key. Deduplicate only identical completed keys, not target
  names. The target's own actual qualification job can then start without
  waiting for all other targets or the aggregate collector. The handoff
  alone is not that qualification receipt. No automatic dispatch is enabled
  by this source. The aggregate collector and all-five same-source/global
  promotion remain independent; never overwrite old artifacts.

## Platform and resource boundaries

Mac ARM64 is the future primary packaging host only when the exact Rust
host/target, linker/sysroot/SDK, licenses, providers and formal package
formats are proved. A tool installed on the Mac does not prove a usable
cross chain. Do not modify system configuration or require a user's C
toolchain; `CWANG=0` remains the product default. Use a single frozen
source/Wasm input, bounded shared cache, and isolated per-target outputs.
A currently unproved target may use the genuine free standard target runner
only as necessary, without blocking other rows. Actual qualification remains
separate: Mac ARM64 native, Linux x64/ARM64 genuine Kiri guest, Windows
matching OS/ISA native standard runner when needed. Read-only MSI extraction
and CLI execution are not normal install/repair/upgrade/uninstall proof.

Retain per-row elapsed packaging, package-ready to smoke-start delay, smoke
elapsed and final upload/readback separately. Do not assert speedup until a
real A/B demonstrates it. Clean only owned disposable staging after verified
release readback and no remaining consumer; preserve useful bounded caches,
source, receipts and unrelated files.

## Actual local planner evidence

On the existing Mac, Python standard-library isolated in-memory execution
(`python3 -I -B`, no files, installs, downloads or external actions) parsed
the two exact source strings and ran five new inert unit cases, 5/5, exit 0.
The cases cover ready single target while another is absent, missing status
or artifact without calling the row verifier, failed status blocking, wrong
source/run/attempt including an old artifact name refusing, and archive
identity/qualification scope plus deterministic handoff identity. The
callbacks are synthetic, not actual package verification. No real
Freeze/Collect, artifact, toolchain, Kiri, Windows, packaging, dispatch,
installation, qualification or release was exercised. After the next
versioned siblings are reviewed, run one actual owned package custody row
through the genuine verifier before enabling operational handoffs.

## Immutable source-object custody prerequisite

`SourceProof.py` is a read-only prerequisite for the versioned Freeze and
Collect siblings. It checks the exact committed SHA-1 source and tree,
requires the reviewed versioned source policy and selected target subset,
then hashes the required ordinary committed inputs and entire AOT provider
subtree. The record distinguishes Git object identity from raw SHA-256 and
binds the source-policy provider closure. It bounds metadata, blob count,
per-file bytes, total unique bytes and Git process deadlines; it refuses
redirected object alternates, nonordinary paths, missing inputs, duplicate
JSON keys and nonfinite constants or exponent-overflowed floats. No network acquisition or checkout
mutation is requested.

The versioned `Freeze.STATIC` includes this helper and the reviewed
versioned policy and sibling verifiers. Freeze must independently prove the
actual build checkout, runtime/linker/SDK and host, run/attempt and Wasm
identity; Collect must verify real payload custody. SourceProof alone is not
a Freeze, package, handoff or qualification receipt. Missing any versioned Freeze, Collect, policy or package workflow remains
an intentional refusal, as in the earlier source-only stage; historical
1.1.0 verifiers may not substitute for the current versioned inputs.
Historical signed materialization metadata is only immutable source input.

Private local controls used Python's standard library and tiny synthetic Git
objects on Mac: five initial unit cases passed, then only the two affected
policy and local-object controls passed after narrowing nonfinite JSON and
cleanup/self-file checks. No real repository source-proof invocation,
package, actual target, CI dispatch, qualification or release was exercised.
The final affected policy test additionally passed when checking both signed
exponent overflows inside an otherwise valid policy and a finite control.
The CLI self-file comparison is static-reviewed only at this stage. Its
post-execution comparison is not a trust boundary: a future caller must
pin and verify the trusted helper bytes before execution.

## Versioned packaging entry and approval boundary

The 1.1.1 package wrapper, collector and manual build-only workflow are now
separate versioned files, ported from proven packaging mechanics rather than
calling a historical verifier. They retain one exact source, one derived Wasm
input, five independent bounded standard target rows, and separate per-target
package/status artifacts. The collector's all-five package custody is not
functional or installed qualification and never changes release tags or
Latest. Individual handoff rows may be considered independently; each still
requires separate qualification evidence before release. The reusable Mac
cross-producer path needs its own actual toolchain/linker/SDK and run custody;
this workflow is the genuine standard platform fallback, not an assertion
that Mac can produce all targets today.

The new `TargetPolicy.json` is intentionally **unapproved**: no target is
selected, provider closure and target pins are null, and current compiler
source must independently reach 1.1.1. Before dispatch, a maintainer must
review the final provider subtree and all five exact target rows and supply
its actual closure pins, approve the policy, and affirm the exact source,
tree and reviewed SourceProof SHA-256 from outside the candidate checkout.
The preserved target rows are known host/payload/musl/WiX contracts, not
newly measured support. Never fill a pin from a prior or hypothetical asset.
The manual workflow uses read-only repository authority and cannot publish.

The trusted versioned Freeze source loads the fixed companion gate from its
selected Git object, then verifies the externally reviewed SourceProof bytes
*before* executing those exact in-memory bytes. Freeze records immutable
source proof and working checkout byte custody separately (PowerShell CRLF
materialization is intentional), binds both to the real run/attempt and
shared Wasm, and verifies the source receipt again on each downstream row
without re-reading every large Git blob. Source proof, freeze and handoff
schemas are not trusted as stand-alone external receipts; the actual trusted
source and run/artifact identity remain required. No old 1.1.0 policy or
verifier can serve as the new authority.

Local synthetic checks: two new SourceGate cases passed, and three new
versioned Freeze binding cases passed. Final seven Python source ASTs, the
manual YAML and five Bash/two PowerShell blocks parsed successfully. These
are read-only scope checks and syntax, not actual compiler build, Wasm,
MSI/SDK, package, hosted workflow, other target, installation or release.

## Independent target custody from an actual package run

The reviewed owner-operated `AcceptanceController.py` is a detached
maintainer entry point, not a runner impersonation or a release command.
Use `python3 -I -B scripts/package-1.1.1/AcceptanceController.py probe
<commit> <tree> <run-id> <attempt> <target> <helper-sha256> <workflow-sha256>`
from the exact trusted source. The supplied source and pins must already
have been approved. The command reads canonical repository, commit,
workflow attempt, jobs and artifact inventory through the existing authorized
GitHub CLI. A target may become custody-ready while other matrix rows remain
running; only its own package job plus shared freeze/Wasm success matter.
The stable package job name is `package-<target>`. Wrong source, attempt,
workflow, artifact identity/digest/expiry or a failed selected job refuses;
missing selected evidence remains pending. Metadata readiness alone neither
proves payload custody nor authorizes release.

For the `verify` mode, supply `--zips` naming an owned directory outside the
source checkout with exactly four raw GitHub artifact ZIPs: freeze.zip,
wasm.zip, package.zip and status.zip. They must be the exact remote ZIP bytes,
not the already-extracted output of a download tool. No automatic download is
performed. The controller re-queries actual metadata, validates raw ZIP
size/SHA-256, checks a bounded classic single-disk central directory before
ZIP parsing, requires exact member inventories, and extracts only known
ordinary member names into private temporary storage. SHA verification,
extraction and recheck use the same held regular descriptor; path replacement
refuses. ZIP64 end/locator, central and local sentinel/extra structures,
NUL aliases, duplicate or overlapping rows and excessive directory metadata
are refused. This is a deliberately bounded classic-format cohort; actual
GitHub package ZIP format support remains to be witnessed. It reuses the
versioned immutable source proof, actual checkout/policy, Wasm, package and
status verifiers. It does not synthesize GITHUB_* variables. A successful
result binds the run/attempt, target, exact artifact ids/digests, source
proof and package handoff; it explicitly requires separate actual target
qualification. It does not run or install the package, publish, or set
Latest. The caller must keep the input ZIPs immutable and use a clean owned
checkout with the reviewed source and checkout EOL materialization.

Actual local tests: four new tiny synthetic metadata/ZIP controls passed,
with an unfinished unrelated job allowed, pending/failed selected rows,
wrong source/attempt/artifact refusals and bounded tiny ZIP extraction and
cleanup. Only the existing affected exact STATIC/policy control was also
rerun successfully, plus final controller Python AST and manual workflow
YAML parsing. Read-only actual GitHub metadata from an older diagnostic
workflow confirmed the field shape (run/attempt/job identity and ZIP
SHA-256/size), not a new package workflow. The affected ZIP case and two new held-path/central-directory controls
then passed on the hardened exact source. These include deterministic path
substitution, valid compressed ZIP/comment, wrong count/extent, NUL alias
and ZIP64 refusal. The held descriptor prevents pathname substitution; it
does not establish immunity to adversarial in-place mutation beyond the
same-byte checks and trusted immutable-input assumption. Bounds constrain
metadata and extracted bytes, not measured total process RSS. No actual
1.1.1 package artifact was downloaded, extracted, installed or qualified in
these controls.
