## Why

The supplemental Wang suites reproduce retained loop clones and a weak upgrade after the last local owner returned. WBC currently frees these handles at the end of the outer export.

## What Changes

- Associate newly materialized ownership handles with their creating WBC invocation. Bind checked locals, end their ownership on lexical exits, and unwind outstanding owners on errors.
- Run the remaining standard library corpus explicitly at release time, keeping normal test runs focused.

## Capabilities

### New Capabilities

- `wbc-scoped-handles` covers scoped handle ownership, transfer and rejection.

## Impact

Register lowering and verification, WBC runtime and focused tests. Existing public Wang APIs, WyABI and object layout remain unchanged.
