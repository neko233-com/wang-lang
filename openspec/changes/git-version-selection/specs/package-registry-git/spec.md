## ADDED Requirements

### Requirement: Stable version requirement selection for Git dependencies
A manifest Git dependency MAY declare `require = "<stable requirement>"` using the canonical stable semantic-version requirement grammar (`=`, `^`, `~`, comparison terms combined with comma AND; no prerelease or build metadata). It MUST NOT combine `require` with `tag`, `branch`, `path`, `git_package` or `local_package`. Invalid declarations MUST be rejected at manifest parsing with `E_GIT_VERSION_REQUIREMENT`.

#### Scenario: Discover admissible versions
- **WHEN** a version dependency is unpinned or `wang get --update` is explicit
- **THEN** the resolver MUST query the admitted Git origin tags with isolated `git ls-remote --tags --refs`, consider only safe tag names whose version is canonical stable `X.Y.Z` or `vX.Y.Z`, ignore non-semver tags, and select the highest semantic version satisfying the requirement.

#### Scenario: Ambiguous stable version
- **WHEN** both `X.Y.Z` and `vX.Y.Z` identify the selected version
- **THEN** the resolver MUST reject the ambiguous tag choice.

#### Scenario: Highest matching tag first install
- **WHEN** an origin exposes tags `v1.0.0`, `v1.2.0`, `v1.3.0`, `v2.0.0`, `nightly` and the manifest requires `^1.2.0`
- **THEN** `wang get` installs and locks `v1.3.0` with its verified commit, never `2.0.0` or non-semver tags.
- **AND** the selected tag MUST flow through the existing exact-tag fetch, commit verification, immutable-tag guard, lock row (`selector = tag`, selected tag name, commit) and update rollback transaction.

#### Scenario: Lock reuse stays offline
- **WHEN** a version dependency already has a locked tag satisfying its requirement
- **THEN** ordinary `wang get`/`check`/`run` reuse the locked tag and commit without tag discovery or transport admission; `--update` re-queries tags to advance within the range and failure preserves old lock and rollback state.

#### Scenario: Locked tag no longer satisfies changed requirement
- **WHEN** the manifest requirement no longer matches the locked tag
- **THEN** ordinary resolution fails with `E_GIT_VERSION_REQUIREMENT` and does not silently change the lock; explicit update may select a new tag.

#### Scenario: Transitive version requirements converge or conflict
- **WHEN** two declaring packages require overlapping ranges that select the same tag
- **THEN** the graph resolves that dependency coherently once; if ranges select different tags for the same dependency name and origin, resolution fails through the existing lock conflict/reference diagnostics without downgrading, upgrading or rewriting either parent's lock.

#### Scenario: Missing matching tag
- **WHEN** no stable tag on the origin satisfies the requirement
- **THEN** resolution MUST fail with `E_GIT_VERSION_NO_MATCH` before writing or changing the root lock.
