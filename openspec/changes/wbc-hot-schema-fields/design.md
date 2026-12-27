## Design

- `LoadedLib` keeps `schema_identities` from `Lib2Image::decode` and exposes `schema_identities()`.
- `validate_hot_schema_evolution` runs in `prepare_load` before new global initialization when replacing an existing image. It retains strict same-version field map equality; bumped versions allow renames/added fields/retired IDs but preserve ID-type mappings, forbid downgrade, tombstone reuse/removal, reserved wire changes, class/module rename and marking toggles.
- `prepare_load` snapshots `HostHandleTable` and restores it on any decode/verify/init/migration error.
- `GlobalStorage::copy_hot_from` matches hot globals by logical module name + declaration name. Ref globals run `migrate_wbc_hot_ref`: if the old handle is an `Obj` matching a hot schema, find the new schema by `schema_id`, verify the new global default object's class when present, build a new object keyed by schema fields sorted by declared ID, copy old values by old field name for retained IDs, fill new type defaults, insert one new handle and reuse it for aliased old handles in the same load.
- Schema field defaults cover bool, signed/unsigned integers, floats, string, bytes and json (`null`); unsupported types reject.

- WBC resumable workers keep their initial `WorkerInput` vector in a shared slot owned by both the worker runner closure and a task cancellation hook; `Task.Cancel`/`Task.CancelAndJoin` drop unclaimed inputs and finalize the task synchronously, closing the race where dormant captures were held by not-yet-scheduled OS threads.
