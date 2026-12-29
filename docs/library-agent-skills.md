# Wang library agent skill maintenance

Each external library should carry its own concise `.agents/skills/<library>/SKILL.md`
and an `AGENTS.md` link at repository root. They help an agent choose real
APIs, understand failure and ownership boundaries, and execute affected local
checks. They are not a generic prompt or runtime acceptance declaration.

The reviewed profiles in `scripts/library_agent_skill_profiles.json` cover the official
catalog and separately enumerated existing public repositories in
`scripts/library_agent_skill_extras.json`. This supplemental inventory does **not**
add entries to the runtime library catalog or change its completion metrics.
The profiles describe
actual entrypoint APIs, workflows and current limitations. The helper reads
the **committed source** and manifest, verifies profile API identifiers and
actual test groups, records a source revision distinct from catalog runtime
evidence, and refuses to overwrite hand-written skills or follow symlink paths.
It does not fetch, commit, push, install, run runtime tests or change visibility.

From Wang root:

```sh
python3 scripts/library_agent_skills.py
python3 scripts/library_agent_skills.py --catalog-only
python3 scripts/library_agent_skills.py --name wang-http --name wang-redis
python3 scripts/library_agent_skills.py --write --name wang-http
python3 scripts/tests/test_library_agent_skills.py
```

Default is audit-only across the catalog and supplemental inventory. Use
`--catalog-only` to report official coverage separately. Frozen historical
mirrors are explicitly read-only skill guidance; deferred-source-reconciliation
entries refuse writes until their source is reconciled and reviewed.
A recorded remote-only publication is not a local checkout check.
 `--write` requires explicit library selection. Audit
reports missing, checked, hand-written-review, stale-profile/source, or errors.
When public API, error semantics, dependencies, test commands or catalog
evidence change, update the reviewed profile and regenerate that one skill
after source verification. An already checked skill is not rewritten merely
because a docs-only commit advanced main. Existing AGENTS guidance is preserved.

Read actual package manifests and source before modifying APIs. Use targeted
checks and test commands printed in the skill; distinguish commands from
previously executed receipts. Keep the shared package cache and clean only
owned scratch fixtures. Never attach real secrets, private paths, credentials
or unsupported production claims to a public skill. Review new scripts and
any source/API changes independently; exact approved docs-only commits should
not include dirty source files or move historical tags.

## Publication evidence

The [machine-readable publication receipt](library-agent-skill-receipts.json)
records the exact reviewed source, skill-only commit and verified public main
head for 94 identified external package repositories. 54/54 catalog libraries
and 40/40 supplemental repositories are published (94 total, including one
historical frozen mirror). The JSON skill was published remotely from exact
public source by approved additive two-file commit; the divergent local
checkout was deliberately untouched. Local audit checks 93 repositories (including 12 immutable manually reviewed skills) and
records one remote-only publication pending local source reconciliation.
These counts are agent documentation coverage, not runtime production
acceptance. Core built-ins, GUI/style, gateway and OpenSpine are separate owner
tracks.

For a multi-package repository, maintain an additional scoped skill and `AGENTS.md` in each distinct package. Verified `wang-http/https`, `wang-ai/https`, `wang-clickhouse/https` and `wang-mysql/tls` child skills are recorded under their parent repository receipts, not counted as additional repositories or runtime catalog rows. Their root and child use an exact application v3 snapshot per repository. AI and ClickHouse children additionally pin exact external HTTP/HTTPS snapshots; MySQL TLS now has an actual compiler-bundled stock0 native cold same-snapshot TLS-only MariaDB proof, earlier archive1 receipt historical.

The additional `wang-jobs/redis` scoped child skill is published (five scoped child skills total); exact Redis root dependency, live local ACL and now verified cold mixed explicit root/member install (resolver cc71171a) are recorded separately. This does not increase the repository or runtime catalog counts.

The additional `hrouter-wang` public package was discovered under a non-wang-* directory name, and its verified indexed-router source and scoped repo skill are recorded as one supplemental repository, not a new official runtime catalog row.

Two additional scoped `wang-orm/postgresql` and `wang-orm/mysql` Agent skill/AGENTS pairs are publicly verified (seven scoped child skills total). Their same-repo root/child exact snapshots plus independently reviewed driver root each produced a cold three-package v3 lock and offline ordinary application synthetic driver proof; installed test-runner and real database acceptance remain separate. Repository count 86 and official runtime catalog count46 unchanged.

The historical ORM installed test-runner scope blocker was resolved by Wang 6d03c20e; actual independent cold installed nested list/VM/native3/3 each child, offline unchanged locks and refreshed skills c26a697/078d3ac. Live DB remains pending; counts unchanged.

At the database TLS stage: eight separately verified scoped child skill/AGENTS pairs (then 86 repositories, 46 catalog rows). New `wang-pg/tls` and MySQL shared transport child now both passed fresh exact public same-snapshot root+child v3 lock and actual native Linux x64 TLS-only PG16.16/MariaDB11.8.10; older local-source and original cold proofs remain historical.

Six new official partial packages (`wang-kcp`, `wang-s3`, `wang-hdfs`, `wang-spark`, `wang-doris`, `wang-flink`) retain authored, useful manual skills and AGENTS. The explicit `manual_review` check verifies exact public source/skill commit ancestry, manifest and API references, unchanged tracked source/test/manifest and skill/AGENTS scope, no dirty scope and no overwriting. This is document/source audit, not new runtime or service proof.

The subsequent S3 optional `wang-s3/https` child adds a ninth scoped skill/AGENTS pair, actual native Linux x64 TLS1.3 synthetic signed peer nine modes. Exact cold public four-row graph strict/provenance passed (5024e297); root and child are not additional repository rows.

At the earlier big-data stage, 14 scoped child skill/AGENTS pairs: prior nine plus Doris/https, HDFS/https, Spark/https, Spark/standalone and Flink/https. Exact current manual root source reviews unchanged count6; child skill source/receipt, scoped actual and cold evidence are separate in machine receipts. No runtime/production claim from skills.

Prior stage 15 scoped child skill/AGENTS pairs: additional optional wang-pg/pool private single-owner lease receives exact public child skill and AGENTS, actual disposable PostgreSQL and fresh same-source v3 cold installed test. Repository skill totals92 (52 official/40 supplemental) unchanged; child is not another repository or runtime catalog row.

Prior **18** scoped child skill/AGENTS pairs: add verified native PG pool-tls (shared lease engine with local pool), pure crypto SCRAM RFC7677, and local Mongo SCRAM-SHA256 actual disposable standalone CRUD. All exact public source and cold locks are in machine receipts; 52 official +40 supplemental =92 repository skills unchanged. Child scopes not new repositories/catalog rows or production signoff.

Prior **21** scoped child skill/AGENTS pairs included Mongo TLS, Spark Connect scalar subset and MySQL bounded stock0 pool. Prior **26** scoped pairs add installer MSI/DMG/trust, nested signed-DMG and signed Agent preview child scopes, one new official installer repository (53+40=93), not three new repository rows. Separate [official stock CWANG0 policy](library-cwang-policy.md): prior verified93/93 repositories,119 root/member files (original v2 mass audit92/112, then MySQL pool +1 and installer root/five children +6),0 pending; six remote-only preserve local user files. No runtime completion implication.

Previous **28** scoped child pairs added Elasticsearch HTTPS and gRPC HTTPS, both official stock0 exact cold synthetic native22/22 and20/20 respectively. 93 root repositories, 121 AGENTS root/member files, 10 reviewed manual root skills (adds HTTP/Elasticsearch/gRPC), zero pending for the new narrow audit. No new repository rows or full production claims.

Current **31** direct scoped child pairs add Redis TLS and installer setup + signed setup; the new ADK official catalog root makes **54 catalog +40 supplemental =94** public repositories, **94 roots +31 scoped =125 direct AGENTS/skill scopes**, 12 reviewed-manual root skills. The four changed root/manual audits and 13 direct current managed-policy files passed, zero pending; ADK was audited from a separate real clean exact public checkout after its symlink alias was correctly refused by the policy checker. Installer root/eight package roots have exact direct v2 pointers; no fake inherited child count. Actual ADK blocking6/6 VM/WBC/native is not coroutine-first, HTTP cooperative native Mac8 in-flight/one sampled thread is not language async/await; Redis TLS and installer receipts remain scoped. No full runtime revalidation for a docs-only policy audit.
