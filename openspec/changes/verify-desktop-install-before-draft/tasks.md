## 1. Desktop distribution

- [x] 1.1 Reproduce the old verification fixture failure and missing draft checks.
- [x] 1.2 Add native package activation and rollback to the existing matrix and check draft inputs.
- [x] 1.3 Correct published verification and check workflow syntax and local installation.

## 2. Local evidence

- Before the change, `wang run` rejected the lowercase verification fixture with `unknown variable` for `io`. Both updated fixtures use `Io.Println` and require the exact output `release ok`.
- Parsed both workflows with Ruby YAML, then checked every command block with `bash -n` or the PowerShell parser. Checked six build targets, three native gate targets, draft-only publication and the activation flags.
- On macOS arm64, downloaded the v1.0.4 release and SHA256SUMS once, then used those staged files with the workflow's activation block and an archive of the existing local 1.0.5 CLI. An isolated HOME and prefix exercised install, Hello output, list, rollback and candidate restore. Replacing SHA256SUMS with invalid data rejected the previous package. This local fixture does not certify release artifacts.
- `pwsh -NoProfile -File tests/install-release-checksums.ps1 -ScratchRoot <private-directory>` passed. The Windows-only offline test rejected the macOS scratch path as expected for a non-Windows drive. Windows MSI, Linux, the published smoke and the complete CI workflow require the actual release runs.
