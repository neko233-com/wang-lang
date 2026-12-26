## Design

- `Dependency` gains an optional `require` string. Validation restricts it to legacy `git` dependencies without `tag`/`branch`/`path`/member/workspace selectors and parses it with the existing `portable_release::range_plan` stable requirement grammar.
- Tag discovery lives in `manifest/update.rs` (or a helper submodule): run isolated `git ls-remote --tags --refs <origin>` under the admitted transport protocol, parse `refs/tags/<name>`, accept canonical stable `X.Y.Z` or `vX.Y.Z` names, evaluate the requirement, and choose the highest semantic version. Non-semver tags are ignored; malformed/unadmitted origins and Git failure are explicit errors; duplicate tag spellings for the same version are rejected as ambiguous.
- `manifest/graph.rs::Selections::edge` normalizes a version dependency into an effective explicit `tag` dependency before existing reference, cache, fetch and lock logic:
  - If a lock row exists and mode is not `Update`, reuse its `tag` selector and tag name after checking the requirement; no remote query occurs.
  - For `Update`, or when no lock pin exists, query remote tags and choose the highest matching version.
  - If the locked tag no longer satisfies `require`, fail with `E_GIT_VERSION_REQUIREMENT` directing explicit update.
- The effective dependency runs through the existing tag fetch/checkout, immutable-tag guard, lock row encoding and `UpdateRollback` transaction. Two parents that choose the same tag converge; different effective tags collide through existing lock conflict/reference diagnostics.
- `--update` remains fully guarded: any discovery, fetch, validation, graph or lock failure restores touched checkouts, selector stamps, new cache slots and old lock bytes.

## Non-goals

Registry-hosted catalogs, prerelease ranges, OR ranges, per-parent duplicate packages in one lock file, and retracting already fetched Git objects are not included.
