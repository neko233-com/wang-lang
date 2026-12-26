## Why

`wang get --update` checks out each Git dependency's new tip before the whole
dependency graph, package manifests, locks and root lock publication are
validated. A later failure kept the old root lock but left earlier cache
checkouts advanced and newly cloned cache slots present, which is not a clean
failed-update rollback for F04 closure.

## What Changes

- Snapshot each touched cache path before the first update mutation: existing
  cache repositories record prior HEAD (symbolic or detached), named-slot
  `wang.selector-tip`, and whether the path existed.
- On any later validation, conflict, lock-encoding or root-lock publication
  failure, restore prior HEAD/worktree and selector stamps, and remove newly
  cloned Git cache directories from this update.
- Commit/disarm the rollback transaction only after the root lock (or member
  lock) publishes successfully. Existing update success behavior is unchanged.
- Fetched Git objects may remain in `.git`; concurrency, OS write failure and
  crash recovery are still outside this guarantee.

## Impact

Failure-path package-manager behavior only. No manifest syntax, lock format,
archive format, runtime ABI or successful update semantics change.
