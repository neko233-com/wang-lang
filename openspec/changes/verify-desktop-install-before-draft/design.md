## Context

Windows provides offline MSI installation. Unix supports activating a staged version directly. All three targets have a native runner in the six-entry build matrix.

## Goals / Non-Goals

Check the actual package, list both versions and prove rollback and reactivation. Cross-built targets retain packaging and integrity gates. No additional release jobs, tools or platform SDKs are needed.

## Decisions

Resolve the most recent published version once. Download one matching previous package and checksums on each native host. Use private runner directories. Extract Unix archives under the installer's version tree and invoke its normal activation command. Give Windows the exact local release directory expected by its offline installer. Run the CLI through the current link, verify version and output, then gate draft creation on the complete matrix.

## Risks / Trade-offs

A missing baseline release or failed checksum must fail the candidate. The release repository needs a published desktop version to roll back to. No previous release is modified.
