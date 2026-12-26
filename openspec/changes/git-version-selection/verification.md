# Verification (candidate)

- `cargo test -p wang-cli --test git_version_selection --offline`: 3 passed
  - `require_selects_highest_matching_tag_and_advances_only_on_update`
  - `invalid_requirements_and_no_matching_tag_are_rejected_before_lock`
  - `transitive_requirements_converge_or_report_conflict_chain`
- `cargo test -p wang-cli --test git_https_fixture --offline`: 2 passed (existing HTTPS branch install/update + `https_origin_selects_stable_requirement_tag_and_updates_within_range` over loopback TLS smart-HTTP with certificate rejection and no-verify scrubbing).
- `cargo test -p wang-cli --test git_update_rollback --test git_package_unix --offline`: 4 passed (2+2 rollback/offline regression).
- `cargo test -p wang-core --lib manifest --offline`: 14 passed, 1 ignored (manifest/graph/solver/isolation).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-004318.log`, stdlib 4326/1 skipped, tests 52435/3 skipped, examples 49/1 skipped).
- Existing explicit tag/branch/path package resolution and rollback suites were rerun in the aggregate fast-check.
