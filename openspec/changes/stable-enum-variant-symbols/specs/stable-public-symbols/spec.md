## ADDED Requirements

### Requirement: Durable enum variant member symbols
Public top-level enums carrying `@WangSymbol` MUST allow `@WangSymbol(id = "...")` on their variants. A variant symbol ID MUST hash `(package_id, module, "variant", declared_id, owner_symbol_id)`, reject private/unmarked owners and malformed/duplicate IDs within the same owner, allow reuse across different owners, and remain stable across enum/variant rename and variant reordering.

#### Scenario: Rename and reorder variants
- **WHEN** an annotated enum and its annotated variants are renamed or reordered while keeping the owner/variant explicit IDs
- **THEN** `wang stable-symbols --json` returns the same `wsym1:` IDs and `kind: "variant"`.

#### Scenario: Cross-owner reuse and rejection
- **WHEN** two different annotated enums use the same variant ID, or one enum duplicates a variant ID / annotates a variant of an unmarked/private enum
- **THEN** cross-owner variants get different IDs and invalid declarations fail with `E_STABLE_SYMBOL`.
