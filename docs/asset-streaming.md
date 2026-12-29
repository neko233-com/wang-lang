# Bounded asset streaming (targeted contract)

The SHA-256 stream session accepts **owned bytes**, not hex text, and reuses
the existing Rust sha2/native SHA-256 compression implementation. No
third-party tool/foreign archive is needed by the official stock target.

| Exact API | Result |
|---|---|
| Crypto.Sha256Begin(total:int64) | Result<int64,string> |
| Crypto.Sha256Append(handle:int64,offset:int64,data:bytes) | Result<int64,string> |
| Crypto.Sha256Finish(handle:int64) | Result<string,string> |
| Crypto.Sha256Abort(handle:int64) | Result<bool,string> |

Begin declares total 0..1TiB (logical, no payload allocation). Each nonempty
append must be the exact current offset, <=1MiB and within declared total.
An invalid range fails before changing the digest; success gives accepted
next offset. Finish consumes valid handle, returns lowercase 64-character
SHA-256 if exact total, or Incomplete on short input (also consumed).
Abort consumes the handle. Reused/unknown ID fails InvalidHandle; at most
64 simultaneous sessions per VM root or native process; monotonically
assigned distinct namespace, no pointer addresses. VM/WBC share the
root-owned registry with its workers/resumptions, independently hosted VM
roots do not share sessions. Native sessions are process-scoped and
serialized, not cryptographic authorization. Explicit abort all unfinished
sessions; native process exit removes registry. No replay after finish.
InvalidRange, CapacityExceeded, InvalidHandle, Incomplete and provider
errors are recoverable typed results. No filesystem permissions are
required for pure digest state; Crypto capability is required. Hot candidate
state mutation is not a pure publication-time operation.

## Mac ordinary cooperating held writer

`fs.open_cooperating_byte_writer(path,total)` is separate from strict existing
`open_new_byte_writer`. It is admitted on macOS arm64 for **ordinary
cooperating callers in an independently owned private directory**. It is
not the Linux anonymous descriptor-only publication profile. Linux strict
O_TMPFILE/link contract remains unchanged; Mac strict open remains
Unsupported. Win cooperating open is not provided by this Mac scope.

Known total 0..1TiB, exact sequential <=1MiB windows and same
`append_byte_writer/commit_byte_writer/abort_byte_writer` handle contract.
Before opening, require current write/traverse capability and held nofollow
ancestry anchored to current sandbox, same local APFS/HFS device, relevant
directories effective UID owned/no foreign write/no extended ACL, final
directory0700 and cooperative exclusive directory flock. Random stage
creation uses existing checked OS entropy, exclusive new regular
single-link file0600. Held inode/entry/size are rechecked before/after
writes and before commit; no copy/delete fallback, no implicit mkdir or
overwrite. Failed write consumes handle. Abort closes and attempts
exact-owned stage cleanup, including after grant revoke; replaced/stale
entry not deleted. Registry/root reset drops previously owned stage only
if exact identity can still be established. A crash or uncooperative
mutation can leave an orphan explicitly requiring independent reconciliation;
never scan/delete unknown files.

The final no-replace operation is Darwin renameatx_np(RENAME_EXCL), which
atomically protects an occupied destination but is **not source-handle
identity under malicious same-UID rename races**. Mode, ACL, lock and
pre/post checks are not protection against a hostile same-UID process or
privileged actor. A moved held directory may still receive publication;
`pathStable` only describes revalidation, not an unconditional pathname
sandbox invariant. Do not use for protected state, independently monotonic
trust anchors, or adversarial same-owner storage. Output consumer must
independently verify expected complete digest. Before publication errors
close/clean exact stage; unknown/possible visibility must never retry or
delete, regardless of apparent destination. Inspect every receipt flag:
committed, visibilityKnown, pathStable, durable, exact decimal acceptedBytes
and warning. Ordinary Mac profile always reports durable=false; sync calls
are best effort/no crash-durability proof. Independently protected install/
activation transaction remains separate. Physical user installation is not
part of this API.

## Validation boundaries

Earlier isolated maintainer-only prototype used exact existing native
SHA compressor plus independent hashes, 108 boundary/split vectors and
Rust sha2 state tests, actual held 41 windows of public NotoSansSC-Regular.ttf
10,559,284 bytes SHA256
d45f67f0a7c0ca3f256950777ce6a61cc7ce5f9696d02900cbbaac25f8aa7d16.
Separate ordinary APFS proof in owned private synthetic directory verified
split bytes, exclusive lock/collision, short/logical abort, stage replacement
(no foreign deletion), parent move and invalid owner mode. These isolated
maintainer proofs are not evidence of integrated stock compiler/provider
acceptance. Integrated proof is the affected CLI
`sha_stream_and_cooperating_writer` and target asset-specific actual gates;
no unstaged platform support or whole signed GUI image publication claim.

Fixture commands (only after frozen compiler/providers and actual availability):
`cargo test --offline --locked -j1 -p wang-core --lib sha_stream::tests`;
`cargo test --offline --locked -j1 -p wang-cli --test sha_stream_and_cooperating_writer`.
These are maintainer compiler validation, not end-user dependencies. Actual
consumer uses explicit CWANG=0; no retry via hosted mode.

## Integrated exact stock0 gate

Frozen Wang1.0.10 compiler SHA256
`b0b70e536c15cfb93a9718e68f0fd65470ee0edc696f9b744ae5f0246e9d0c5e`.
The consolidated actual Mac arm64 CLI group passed both tests (SHA and
ordinary cooperating writer), each exercising strict VM, WBC and stock0
native lanes. Core SHA kernel2/2 and exact typed/archive/independent WBC root
tests2/2 also passed. SHA empty/abc/split/interleaved/exact window/64 slots/
logical 1TiB abort/short consumption verified; Mac exact bytes/no-overwrite/
exclusive directory conflict/empty/partial/offset/revoke/cleanup actual.
Linux x64 stock0 SHA and mixed Ed25519 actual Kiri guest; Windows x64
stock0 SHA/mixed Ed25519 actual Wine compatibility, not physical Windows.
See consolidated target asset receipts. No native Mac adversarial claim,
no protected commit or whole large GUI image publication in this core gate.
