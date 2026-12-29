# Windows cooperating held-stream writer: design and actual OS primitive proof

**Not implemented in the released Wang runtime.** This is a separately scoped
maintainer feasibility receipt and proposed Win64 native profile. No application
installation, MSI/CAB authoring, registry, protected trust commit, AOT library
release or general filesystem production signoff follows from this document.

## Scope

Use the existing optional `fs.open_cooperating_byte_writer(path,total)`
(op94) and existing append/commit/abort operations 87–89; no new IDs. Linux
`fs.open_new_byte_writer` (strict anonymous O_TMPFILE/link publication) remains
explicitly unsupported on Windows. Unlike an anonymous file, a random named
Windows stage exists during writes. This first scope admits cooperating
callers in independently provisioned private local NTFS directories only,
and does not claim protection against malicious same-principal/admin mutation,
all hardlink races or durability of a directory entry.

- Existing read/write/delete/traverse grants required. No implicit grant,
  root selection or parent creation. Exact conservative relative path within
  an explicitly selected fixed local NTFS sandbox root, same-volume no-reparse
  ancestry held with read-only sharing, recorded file/directory IDs and exact
  Win32 final path. Private ACL check begins at admitted sandbox root, not
  arbitrary system ancestors: protected one-owner full-control DACL (directory
  OICI inheritance); reject foreign/broad/inherited ACL, impersonation and
  unsupported volumes. OS APIs dynamically resolved from exact system DLLs;
  no user C/native provider or MSI DLL needed.
- Cap 32 nonreused writer IDs, 0–1 TiB logical declared size without allocation,
  sequential 1 MiB owned byte windows, exact current offset and total; no view,
  partial-success/replay or whole-buffer fallback. Stage names use existing
  checked OS CSPRNG and CREATE_NEW with share 0, explicit owner-only protected
  file DACL, same held file throughout. Require and recheck size, file identity,
  exact stage path, ordinary single link and directory custody before/after
  writes, flush and commit. Observed link count is not an atomic invariant
  against a concurrent sufficiently privileged actor.
- Commit on exact held synchronous file via native FileRenameInformation (10),
  a simple destination leaf and NULL root constrained to its source parent
  (existing op78 physical evidence). No replace, cross-parent or copy/delete
  fallback, reject occupied target. Report distinct committed, visibilityKnown,
  pathStable, durable=false, acceptedBytes decimal string, warning. A file
  flush is not proof of durable namespace power-loss behavior. A successful
  final publication is never undone on close/metadata uncertainty.
- Abort/failure consumes the ID, attempts deletion only on the exact born,
  still identified, ordinary stage handle even after grant revoke, never a
  reopened path. If identity/ACL/share changes make cleanup uncertain, report
  it instead of removing arbitrary data. Unexpected pending rename retains
  exact IO_STATUS_BLOCK, rename buffer, file and directory handles in a
  bounded quarantined slot, never retries/deletes, refuses root reset/reuse;
  an unknown terminal status likewise cannot authorize cleanup of a possibly
  published object. Future actual stock runtime tests must inject ambiguous
  status/cleanup failures. Protected durable anchor and application generation
  activation remain separate.

The isolated draft deliberately keeps the common Types runtime source
byte-identical, using the existing Windows-only Types wrapper around the static
base FS dispatcher. Windows Types input inventory gains one local include;
ordinary Win64 and any consuming Win Ed/D3D12 provider assets must be rebuilt
and verified together when the coordinator admits the source. No unrelated
Linux/Apple source-closure change. The isolated full freestanding Win64
translation unit passed existing maintainer clang syntax check; a future
Wang fixture passed explicit CWANG=0 source ownership check (2 modules,
96 functions, 9 structs) but was NOT executed or released. Neither is stock
runtime acceptance.

## Actual physical Windows local primitive receipt

2026-12-29, existing physical Windows x64 computer, native local fixed NTFS.
An independent PowerShell/.NET P/Invoke maintainer harness used a fresh
randomly named private synthetic temporary directory under existing user
authority. The first attempted harness had a C# definite-assignment error
before any primitive call; its root was removed. One corrected run completed
with:

```text
Win NTFS held writer primitive PASS two windows exact ID/bytes, held parent delete denied, occupied preserved, wrong offset+abort, link-blocked-32
owned root removed=True
```

Observed in that run:

1. The temporary root had a protected explicit one-current-user full-control
   DACL; its drive reported NTFS. Opened and held each ordinary exact directory
   component on the same volume with read-only sharing. A competing DELETE
   handle for the held root was refused.
2. A new random GUID stage in that directory was opened with CREATE_NEW, share
   0, explicit owner file SD, GENERIC_READ|GENERIC_WRITE|DELETE and
   READ_CONTROL/attributes. Two actual writes (2 and 3 bytes) used exact
   sequential offsets and checked the same held identity/size. File was
   flushed, and NtSetInformationFile class10 renamed to a simple target leaf
   without replacement, with the same file ID, held size 5 and exact
   readback `01 02 03 04 05` after close.
3. A separately owned occupied target (one byte `09`) refused rename with
   STATUS_OBJECT_NAME_COLLISION, kept its original content; the owned stage
   was marked through the same file handle for deletion and disappeared.
4. An intentionally wrong next offset was refused by the harness before
   writing; same-handle disposition and close removed the stage. An attempted
   hardlink to an exclusive open stage was refused by Win32 sharing violation
   32 on this host; this is not a general hardlink exclusion guarantee.
5. All exact owned fixture handles/names were cleaned; root absent. No
   broad recursive deletion, real installer, application launch, system
   settings, user files or privilege elevation. No actual pending/unknown
   I/O, directory durability, race-injection or integrated Wang C API proof.

The independent OS harness used only existing PowerShell/.NET and system APIs
for this maintainer gate (no SDK install or operator archive). It is not the
default Wang build workflow. Future stock acceptance requires the exact
compiler-owned Win64 provider, no external toolchain in CWANG=0, full scoped
native fixture including stale handle, permission revoke, root reset,
capacity/size bound, protected ACL, collision, abort, exact postvisibility
receipt, and failure injection. This proof supplements rather than repeats
the existing same-parent regular-file op78 and private MSI ACL receipts.

## 中文边界

Windows 本机 NTFS 小型独立系统原语已实际跑通：持有父目录、排他新建匿名用途
随机暂存名、顺序写入 2+3 B、读取同一文件 ID 与实际内容、同父目录不覆盖提交、
已占用保留、错误偏移拒绝、原持有句柄清理、硬链接尝试被共享冲突拒绝。
临时目录已清理。不是 Wang stock API 实机门禁、更不是安装、MSI 打包或断电
持久性证明。后续 op94 cooperating 实现与 Linux O_TMPFILE 严格匿名实现分离：
固定私有授权根、当前 SID/ACL、精确持有身份、仅新建、已知长度有界窗口、
未知可见性保留原始所有权且绝不重试/盲删。独立保护的信任锚与应用事务不在本范围内。
