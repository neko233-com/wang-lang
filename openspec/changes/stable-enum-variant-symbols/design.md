## Design

- `ast::EnumVariant` carries `annotations: Vec<Annotation>`; `Parser::parse_enum` reads annotations before each variant name and preserves the existing comma/explicit-value grammar. `wang ast --json` serializes each variant's annotations consistently with other declarations.
- `stable_symbols::declarations` adds an `Owner { kind: "enum", ... }` and a `Decl { kind: "variant", member_public: true, owner: Some(owner), annotations: &variant.annotations }` for every enum variant.
- Existing member validation and identity hashing apply unchanged: owner must be public and annotated, tags are scoped by owner identity, duplicate tags within one owner reject, and `wsym1:` hashes `(package_id, module, "variant", declared_id, owner_iid)`. `snapshot_exports` only binds `fn` declarations so variants never enter export maps.
