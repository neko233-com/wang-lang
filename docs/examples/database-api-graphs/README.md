# Reviewed database API documentation graphs

**Historical pinned receipt, not a current canonical-source acceptance gate.**
The exact dependency commits below contain retired lowercase source imports.
The no-legacy compiler intentionally refuses those unchanged source trees;
renaming only the application aliases would not establish a valid transitive
graph. Keep the exact historical versions, pins, lock hashes and observed
results as evidence. After the external libraries are migrated and newly
pinned, rerun the current canonical graph as a separate acceptance gate.
The archived reproduction script requires its exact historical compiler
and otherwise refuses before acquisition or execution. Do not substitute
an older compiler as a normal workaround for current projects.

Reproduce the checked source-only bilingual API pages for existing reviewed
sibling repositories wang-pg, wang-mysql and wang-orm using exact public
commits. No application is executed. Root entries are checked directly;
optional PG pool and MySQL TLS share the first four-row public v3 graph,
ORM PostgreSQL uses the second three-row exact graph. The latter pins older
PG driver source independently; no conflicting versions in one app.

```sh
WANG_GATE_COMPILER=/path/to/verified/wang bash docs/examples/database-api-graphs/RunApiGraphDocs.sh --check
```

Use `--write` explicitly to regenerate files, no implicit code edit.
Exact compiler Wang1.0.10 SHA256
`2dcb5f22773f6d4a134db167619eaa9b3b5f58f4fabc22b122f50b03136f3882`.
Fresh isolated WANG_HOME, graph lock hashes direct
`eea3ec06c24f89ee6eec5cb86b8ab0ecbf417a9a66943c9dcc37334634729a57` and ORM
`3a8524d597d73c0b956dbab8d410c90318729d3df410ac7c74d0c5b9ac493296`.
Git disabled after acquisition, compiler symbol projection checks exact
immutable child contents and manifest provenance. Output contains only public
source declarations and reviewed bilingual behavior, structural-only entries
are explicitly labeled. All owned scratch removed. No real DB/network/TLS
execution, runtime or production result inferred from docs.
