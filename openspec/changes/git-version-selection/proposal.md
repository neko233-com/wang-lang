## Why

Ordinary Git dependencies can only pin an explicit `tag` or track a `branch`; F04 still lacks automatic stable-version selection from a real Git origin and a clear conflict chain when transitive parents request incompatible ranges. The portable release solver covers approved offline Windows releases only, not ordinary Wang packages.

## What Changes

- Allow `require = "^1.2.0"` (same stable requirement grammar as local workspace version checks) on a Git dependency that declares neither `tag`, `branch`, `path`, `git_package` nor `local_package`.
- Resolve matching stable tags (`X.Y.Z` or `vX.Y.Z`) from the admitted Git origin with `git ls-remote --tags --refs`, choose the highest version satisfying the requirement, and record the exact selected tag, selector `tag` and commit in `wang.lock`.
- Keep locked pins offline: subsequent ordinary `get`/`check`/`run` reuse the locked tag and commit without tag discovery; `--update` re-queries tags and advances only within the requirement, keeping immutable-tag and rollback guarantees.
- Reject invalid requirements, no matching stable tag and ambiguous same-version tags explicitly; transitive parents that resolve different tags for one dependency name/origin reject with the existing lock conflict chain instead of silently selecting one.

## Impact

Adds one optional manifest selector and remote tag discovery for unpinned/version-updated Git dependencies. Existing explicit `tag`/`branch`/`path` dependencies and lock v1/v2/v3 formats remain unchanged; version dependencies still write standard tag rows. No C ABI, runtime or archive format change.
