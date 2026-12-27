## Why

Native application hosts need authenticated, monotonic WBC activation on
their existing Embed VM, with state continuity and an offline cold start.

## What Changes

Add opt-in publisher archive functions to the Embed C API. Use the existing
Ed25519 envelope and protect the authoritative wire with an exclusive lease.

## Capabilities

### Modified Capabilities

- `distribution`: protected interpreted WBC activation in an Embed VM.

## Impact

The optional API requires an application-owned update profile and directory.
The ordinary Embed API remains available to trusted local applications.
