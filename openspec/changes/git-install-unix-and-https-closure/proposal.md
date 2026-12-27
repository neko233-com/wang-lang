## Why

Exact Git member first install (`wang get . --install <alias> --commit <sha>`) was restricted to Windows and its HTTPS origin check rejected explicit ports, leaving F04 HTTPS root/subpackage first-install closure incomplete on macOS/Linux and impossible to exercise against the loopback TLS fixture.

## What Changes

- Implement Unix `OwnedStage` custody in `manifest/install/stage.rs`: device/inode identity, symlink-refusing ordinary directory checks, held-directory cleanup, and no-replace publication via `renameat2(RENAME_NOREPLACE)` on Linux/Android or `renamex_np(RENAME_EXCL)` on macOS/iOS.
- Admit optional decimal ports in exact HTTPS install origins while preserving the host character/shape policy.
- Extend `git_https_fixture` with transitive `require` HTTPS selection/update/offline lock reuse and HTTPS subpackage first-install tests; update packages/plan/changelog/records.

## Impact

`--install` now works on Windows, macOS and Linux with the same lock v3/offline semantics; other targets explicitly reject with `E_GIT_INSTALL_SCOPE`. HTTPS exact install accepts explicit ports for loopback/self-hosted origins. No lock/archive/ABI format changes.
