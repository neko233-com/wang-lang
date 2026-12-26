## Design

- `manifest/update.rs::UpdateRollback` records one entry per canonical cache
  path in first-touch order. Existing Git repos capture `HEAD^{commit}`,
  optional symbolic ref and selector-tip values via isolated Git commands
  (`configure_named_git`, hooks/fsmonitor disabled, no network). Missing paths
  record `Missing`; non-Git pre-existing paths are left untouched.
- `manifest/graph.rs::Selections` owns the rollback guard. `edge()` watches the
  cache path only in `Mode::Update` when a remote update source exists and
  before resolve/refresh. `Drop` restores all entries unless `commit()` was
  called. `collect()` commits after successful lock publish; `direct()` commits
  after a successful edge resolution.
- Restore uses `symbolic-ref` when prior HEAD was symbolic, `reset --hard` to
  the prior commit (removing files added by the attempted update), and
  restores selector-tip config entries; missing paths with a generated `.git`
  are removed recursively. Rollback failures are reported on stderr without
  masking the original update error.
- Root lock publication already writes atomically and preserves existing bytes
  on failure; the guard covers cache state around that same transaction.
