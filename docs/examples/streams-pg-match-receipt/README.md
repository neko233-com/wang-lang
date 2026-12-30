# Synthetic match receipt and side effect reconciliation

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

Run only with idle Kiri and existing cached `postgres:16-alpine` ARM64, local Redis8 executable, and a reviewed Wang1.0.10 compiler. `bash RunMatchResult.sh /path/to/wang` acquires exact two root public sources in a new temporary WANG_HOME then disables Git, checks strict ownership and builds one ordinary native application. Uses synthetic short-lived ACL/password/nonce, random local Redis port and isolated dynamically published loopback PG port, 256MiB/1CPU PG. Never use user DB, production credentials or a shared service. All owned processes and temporary files removed by trap.

Worker A commits unique receipt and effect in one PG transaction, then deliberately closes before ACK (not a process crash test). Worker B claims pending delivery, checks stored fingerprint, does not reapply, and ACKs. Independent server SQL checks both lanes. Actual Mac VM/native both delivered2/receipt1/effect7/pending0; independent final two receipts/two effects sum14. Exactly reviewed public root pins Redis577a8a657def6bc3d5d4efb11ad8da601aca0b9b and PG01ce1b73e797532e48ce15353433acaa2a960e63; lock SHA256 bf668d4857ad98ff0b16544808d2f9ff0aeb8ef10ef0752b54b451a39e4adf79; compiler b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed.

This proves one synthetic at-least-once event with transactional deduplication, not arbitrary exactly-once, crash safety, transactional messaging across DBs, HA, cluster or production acceptance.
