## Design

- `Decl` carries an optional `Owner` (kind/module/public/annotations) for fields, methods and interface methods. Fields of checked struct/class declarations and methods discovered in `project.functions`/interfaces are included; generic instances and associated default-factory backings stay excluded.
- `annotation()` validates member shape: the member itself must be public (methods `is_pub`; fields are public by language; interface methods are public) and the owner must be public and carry a valid `@WangSymbol`. Owner parse errors propagate.
- `collect_checked` derives the owner `wsym1:` identity using the existing top-level tuple `(package_id, module, owner_kind, owner_declared_id)`. Member identity uses `(package_id, module, member_kind, member_declared_id, owner_iid)`, and duplicate tag keys are scoped by `owner_iid` (or empty for top-level). Only top-level `fn` declarations call the export binding callback.
- `symbols` continues to be sorted by `symbol_id`; member rows use `kind` `field` or `method` and their checked display name. No archive/section/ABI format changes.
