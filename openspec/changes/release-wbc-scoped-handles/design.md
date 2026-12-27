## Context

Every WBC reference is a generation-qualified host handle. Returning from a nested method or leaving a block must relinquish its own references even when the outer export continues.

## Decisions

- Track newly allocated ownership values per invocation. Adopt newly created handles into checked bindings and copy borrowed or already-bound values into distinct handles.
- Emit typed internal helpers to end ownership on normal scope exits, break, continue and reassignment. Use frame exit to transfer the return value and clean every other owned value, including errors. Retain host pins and global roots.
- Use only explicit pending and bound handle sets. No tracing, moving of live objects or change to source visibility.
- Preserve the ownership map with deduplicated references at suspension. Resume through the new table's generation-qualified handles. Cancellation drops the parked values.

## Risks

Do not free a caller's handle through borrowed parameters. Refuse stale generations and repeated release. No arbitrary pointer operation may become executable through this path.
