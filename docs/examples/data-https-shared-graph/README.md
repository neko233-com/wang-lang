# Exact Flink and Doris HTTPS graph / 双数据服务精确依赖图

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

A small cold package acquisition and compile/check fixture, not a running data
pipeline. The root application requests distinct `flink_https` and
`doris_https` aliases. Each uses its own repository root at the same exact
commit and shares one immutable root+HTTPS HTTP dependency. Six v3 package
rows resolve to three source repositories. The check exercises both typed
adapter signatures; the network code is never executed.

```sh
WANG_GATE_COMPILER=/path/to/exact/historical/wang bash docs/examples/data-https-shared-graph/RunColdGraph.sh
```

Explicit named-branch reachable pins: Flink
`6756500f59b76df3aa8deb219072e679fd021da6`, Doris
`6d315c7569e5ec9349e26e58db328db7e86d6edd`, HTTP
`10438542735efc1cada32c6839fe6da36e35032d`.
An isolated, fresh WANG_HOME is created. The script verifies six exact
rows/three source snapshots, disables all Git transport, checks ownership,
verifies unchanged lock and removes its own scratch. No actual cluster or
TLS network is used.

Observed with Wang1.0.10 Mac compiler SHA256
`b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed`:
- Cold acquisition wall 28.85s (user1.26s/system1.09s), includes network.
- Offline strict check wall 1.95s (user0.99s/system0.68s).
  14 modules/353 functions/62 structs, ownership OK.
- Unchanged lock SHA256
  `bf8fdd4d8fce21597d69e6a7f491e9f0eefb282cba6974d08d42ed2a79cd59d0`.

One observed run, not comparative throughput or compile-time benchmark.
No real Doris/Flink, streaming, exactly-once, remote service or production
claim. Independent prior native synthetic TLS gates are separate.

双 HTTPS 子包使用不同应用别名，HTTP 根/子包在精确同一源版本，仅六行
v3 锁、三个代码库。显式冷安装后禁止 Git，严格所有权检查两适配器类型，
不实际执行网络。安装与检查耗时分别记录；非对比性能/真实集群/跨服务事务
验收。仅删除本次临时目录，不修改用户缓存。
