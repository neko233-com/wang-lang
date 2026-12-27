## MODIFIED Requirements

### Requirement: Verify desktop activation before creating a draft

Release builds MUST verify the exact tagged version against the workspace and test activation on Linux x64, Windows x64 and macOS arm64 before producing a draft. Published verification MUST use the triggering repository and valid Wang syntax.

#### Scenario: Rollback and restore

- **WHEN** a tagged candidate and the previous stable release are available
- **THEN** each native runner checks the baseline checksum, runs the candidate from its package, lists both versions, rolls back to the previous binary and reactivates the candidate

#### Scenario: A required asset or installation is invalid

- **WHEN** a package, checksum, version, expected output or activation check fails
- **THEN** no draft is created and the release job reports failure

#### Scenario: Language-only release scope

- **WHEN** verifying a routine language release
- **THEN** preserve mobile target contracts but omit iOS and Android platform runs unless requested. The desktop release matrix still requires six artifacts.

#### Scenario: Verify the selected installer
- **WHEN** a published desktop package is checked
- **THEN** the workflow MUST fetch the installer belonging to the same release and verify its checksum before execution. A separately deployed site may still host an earlier installer.
