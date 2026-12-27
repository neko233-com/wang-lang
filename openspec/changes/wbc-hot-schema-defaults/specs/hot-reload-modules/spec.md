## ADDED Requirements

### Requirement: WBC schema field defaults
WBC hot reload MUST migrate newly added `@WangSchema` fields using the resolved `@Default` literal carried by optional section 14 when present, and type zero values otherwise. Invalid `@Default` metadata MUST reject the candidate with `E_HOT_SCHEMA_INCOMPATIBLE` and preserve the old generation, globals and handles.

#### Scenario: Declared literal defaults
- **WHEN** v2 adds bool, signed/unsigned integer, float32 and string fields annotated with `@Default(<literal>)`
- **THEN** migrated instances read the declared values without running v2 initializers.

#### Scenario: Invalid default annotation
- **WHEN** an added field carries a mismatched, out-of-range or duplicate `@Default` annotation
- **THEN** loading fails with `E_HOT_SCHEMA_INCOMPATIBLE`, old hot values and handles remain intact, and the old generation keeps serving.

#### Scenario: Archive without section 14
- **WHEN** an archive has schema identities but no section 14 defaults section
- **THEN** newly added scalar/string/bytes/json fields receive their type zero values as before.
