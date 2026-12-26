## Design

- `ClassTemplate` stores `arity` separately from `fields`; `prove_template` permits repeated ordinals but rejects templates missing any parameter and limits one getter per field.
- Getter proof matches `self.<field>` by field name first and verifies its ordinal equals the getter return slot, avoiding ambiguity when fields share a parameter.
- `check_generic_class_constructor` tracks field-initialization seen bits separately from per-parameter inferred types; repeated slots compare concrete types for equality and report `E_GENERIC_CLASS_INFERENCE` on mismatch. Concrete tuple length is `arity`.
- Instances clone template fields and assign each field type from `concrete_types[ordinal]`, so `Pair<T>` instances have two fields with the same concrete type and `Triple<A,B>` fields map A/B/A.
