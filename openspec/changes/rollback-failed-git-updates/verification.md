# Verification (candidate)

- `cargo test -p wang-cli --test git_update_rollback --offline`: 2 passed
  - `failed_explicit_update_restores_earlier_cache_checkouts_and_lock`
  - `failed_first_update_removes_newly_cloned_cache_slots`
- `cargo test -p wang-cli --test git_package_unix --offline`: 2 passed (existing update/offline/transport regression).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-003242.log`, stdlib 4326/1 skipped, tests 52435/3 skipped, examples 49/1 skipped; includes `git_update_rollback` 2/2 and `git_package_unix` 2/2).
