## Design

- `ClassField` gains `readonly: bool`; `prove_template` accepts both readonly and mutable fields while preserving unique field names, parameter coverage, getter binding and type agreement.
- `register_generic_class` builds the prefilled `readonly_fields` list only from template fields marked readonly; cloned concrete instances inherit that list.
- Constructor checking still requires each declared field exactly once and type-checks each concrete field; mutable scalar and parameter fields work through existing class field assignment lowering on VM/WBC/AOT after concrete field substitution.
- Tests verify instance layout, mutable assignment/compound assignment, readonly refusal and type/array rejection.
