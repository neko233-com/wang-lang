## ADDED Requirements

### Requirement: Explicit owner-scoped member symbols
The checked stable-symbol query MUST accept `@WangSymbol(id = ...)` on public fields and public methods (including interface methods) of public top-level class/struct/interface declarations that themselves carry a valid `@WangSymbol`. A member `wsym1:` identity MUST be derived from the package binding ID, canonical module path, member kind (`field`/`method`), explicit member ID and the owner's stable symbol ID, without display names, declaration order, layout or type keys.

#### Scenario: Member rename and field reorder preserve identity
- **WHEN** marked owner/member names change or marked fields are reordered while explicit IDs, package binding, module and owner kind stay fixed
- **THEN** surviving member identities remain unchanged and distinct across different owners

#### Scenario: Invalid member marks are rejected
- **WHEN** a member is marked on a private or unmarked owner, a private method is marked, or one owner claims the same explicit member ID twice
- **THEN** ordinary check or the stable-symbol query fails with `E_STABLE_SYMBOL` and emits no partial result
