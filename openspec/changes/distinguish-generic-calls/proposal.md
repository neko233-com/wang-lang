## Why
The angle-bracket scan can join a comparison in one statement to a later `>(` in a different statement. This rejects the built-in ByteMsg233 and JsonWire sources.

## What Changes
Recognize a postfix generic call only for a complete argument list followed by a call. Keep ordinary comparisons, nested type parsing, diagnostics and the syntax depth limit.

## Capabilities
### Modified Capabilities
- `language-core`

## Impact
Parser, generic-call tests, standard library consumers. No layout or ABI change.
