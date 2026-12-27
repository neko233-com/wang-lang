## Why

`@WangSymbol` identities covered public top-level declarations and `@WangSchema` covered numeric field IDs, but public class/interface fields and methods could not opt into persistent source identities. Member identities need to be explicitly scoped to a checked public owner and remain stable across owner/member renames and field reordering without weakening existing top-level validation or trusted-session export bindings.

## What Changes

- Extend `@WangSymbol` shape validation and `wang stable-symbols --json` `symbols` rows to public fields and public methods (including interface methods) of public top-level class/struct/interface declarations that themselves carry a valid `@WangSymbol`.
- Reject member marks on private owners, owners without `@WangSymbol`, private methods, malformed marks and duplicate explicit member IDs within the same owner; allow the same explicit member ID under different owners or top-level with distinct identities.
- Derive member `wsym1:` identities from the package binding ID, canonical module path, member kind (`field`/`method`), explicit member ID and the owner's stable symbol ID; exclude display names, field order, offsets and type keys.
- Keep trusted-session `snapshot_exports` restricted to top-level `@WangSymbol` functions so member marks never become callable service exports.

## Impact

Existing top-level symbol IDs and `wang-stable-symbols/1` protocol fields are unchanged; member rows are additive when explicitly marked. Member identities now survive owner/member renames and field reorder within the same package version/module, and change on module/owner/kind changes. Enum variants and automatic migration chains remain out of scope.
