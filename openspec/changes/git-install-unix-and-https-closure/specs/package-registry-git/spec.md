## ADDED Requirements

### Requirement: Cross-platform explicit Git member install and HTTPS closure
`wang get . --install <alias> --commit <sha>` MUST perform exact named Git member first install with the same held-directory, lock v3 and offline reuse contract on Windows and Unix (macOS/Linux), while other targets reject explicitly. Admitted HTTPS install origins MUST support an optional explicit decimal port without weakening host/path admission.

#### Scenario: Root and subpackage fixture coverage
- **WHEN** the HTTPS installation suite starts with an empty cache
- **THEN** HTTPS fixture coverage MUST include transitive `require` selection/update and offline lock reuse as well as root and subpackage empty-cache first install.

#### Scenario: Subpackage HTTPS first install on Unix
- **WHEN** a direct `git_package` subdir is installed with `--install --commit` from a trusted loopback HTTPS origin
- **THEN** the install writes lock v3, subsequent offline get/check/run succeed using the installed snapshot, and an untrusted CA leaves no lock

#### Scenario: Transitive requirement over HTTPS
- **WHEN** a root HTTPS dependency declares a transitive HTTPS dependency with a `require` range
- **THEN** first install selects the highest matching tag, updates only on explicit `--update`, and offline get/run/check reuse the pinned lock
