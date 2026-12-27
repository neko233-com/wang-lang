## ADDED Requirements

### Requirement: Opt-in signed WBC Embed activation

An explicitly configured Embed engine SHALL admit only publisher-authenticated
updates for its reviewed audience, archive target, ABI, and exported methods.
It SHALL persist an accepted increasing epoch and authenticated wire together.

#### Scenario: Activate and recover

- **WHEN** a newer compatible signed archive is offered while the VM is idle
- **THEN** the same virtual machine retains compatible live state and uses the new code
- **AND** a fresh virtual machine authenticates and loads the accepted wire

#### Scenario: Refuse invalid candidates and keep the incumbent

- **WHEN** authentication, compatibility, rollback or durable publication fails before replacement
- **THEN** the virtual machine retains its previous state and epoch
- **AND** a different signed wire cannot reuse an accepted epoch

#### Scenario: Keep a pinned object for a compatible update

- **WHEN** the host holds a value handle and offers a compatible signed code update
- **THEN** the next frame can use the same handle
- **AND** an update that changes object layouts is refused while those handles are held

### Requirement: Target-specific SDK release artifacts

The release SHALL build the browser Embed SDK, compiler Wasm runtime input,
and protected native Windows x64 Embed SDK from the resolved release commit.

#### Scenario: Call complete WBC from the browser SDK

- **WHEN** a wasm32 host loads a complete bundled WBC archive into Embed ABI 2
- **THEN** scratch layout revision 1 provides instance-local aligned storage for its calls
- **AND** a zero or over-limit reservation leaves the existing allocation intact
- **AND** the browser SDK exposes no protected native code-update symbols

#### Scenario: Verify a compiler Wasm input before staging

- **WHEN** the release compiler receives the browser runtime built by the release workflow
- **THEN** the checkout commit, input commit, input size and digest must agree
- **AND** failure must leave the existing embedded input intact

#### Scenario: Reject a native release SDK missing an ABI symbol

- **WHEN** the protected Windows x64 SDK is packaged
- **THEN** the named DLL exports, import library and native C header must agree
- **AND** browser-only scratch declarations remain outside the native C header
