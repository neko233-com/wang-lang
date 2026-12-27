## Why

Durable `@WangSymbol` identities covered top-level declarations and class/struct/interface members but not enum variants. Enum payload/case names are source-level API in match/case usage, and consumers need stable opt-in IDs that survive variant renames and declaration reordering without treating display names or ordinals as identity.

## What Changes

- Parse annotations on enum variants (both integral and payload enums) and expose them in the AST query (`wang ast --json` variant `annotations`).
- Declare enum variants as public members of their enum owner in `stable_symbols`: require a public top-level enum carrying `@WangSymbol` and an explicit `@WangSymbol(id=...)` on the variant; reject private owners, malformed/duplicate annotations and duplicate IDs within the same enum.
- Derive variant identity from the existing member tuple `(package_id, module, "variant", declared_id, owner_iid)`; allow the same explicit ID across different enum owners or top-level symbols; keep identity stable across enum/variant rename and reordering, and change it with owner explicit ID/module/kind.
- Add parser/checker/query/positive/negative tests and update docs/specs/changelog.

## Impact

Additive opt-in syntax and query rows for enum variants; existing top-level and field/method identities unchanged. Unknown/non-WangSymbol annotations on variants remain inert as elsewhere. No ABI, layout or container format changes.
