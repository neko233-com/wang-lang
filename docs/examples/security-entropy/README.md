# Explicit protocol entropy / 显式协议安全随机数

Use the verified [Crypto.SecureRandomBytes](../../secure-random.md)
desktop API. Keep randomness generation distinct from protocol dispatch,
check the typed result, and stop if entropy fails. Do not invent fallback
or automatically retry a previously attempted request. The fixture uses no
service, credential or network. Values are randomly generated only for
shape checks and are never printed.

| Use | Fresh bytes | Format |
|---|---:|---|
| PostgreSQL SCRAM nonce | 24 | 48 lowercase hexadecimal chars |
| PG local pool unique identity seed | 32 | 64 lowercase hex, independently for each pool |
| Redis opaque session/lease/idempotency token | 32 | 64 lowercase hex, fresh where API requires |
| JWT HS256 deployment key | at least 32 | raw bytes or hex key for reviewed SignHs256Hex, keep secret |
| WebSocket client key | 16 | standard padded Base64, not UTF-8 coercion |
| WebSocket client mask (each sent frame) | 4 | 8 hexadecimal chars |

Use independent fresh draws. Never use UUID/legacy seeded PRNG as an
authentication token or cryptographic key. A generated key does not
establish authentication/security policy. Existing protocol APIs retain
explicit caller-supplied nonce/key semantics.

The test code in [EntropyExamples.test.wang](EntropyExamples.test.wang)
uses the binary-safe baseenc module for WebSocket padding and checked
Result propagation. Run only with a verified supported compiler:

```sh
wang test docs/examples/security-entropy/EntropyExamples.test.wang --strict -j 1
wang test docs/examples/security-entropy/EntropyExamples.test.wang --strict --native -j 1
```

调用方显式生成并检查 Result；独立随机值，无隐式重放或弱随机回退。
PG/Redis/JWT/WS 所需格式见表；WebSocket 二进制 Base64 不经 UTF8
转换。测试仅验证格式，不执行网络、不输出随机值，不代表生产认证验收。

Exact Wang1.0.10 compiler SHA256
`d96b52521219155ef07e0081250776515ac77ad1e186493973f2aef539a770c6`:
strict ownership2 modules/44 functions/7 structs, focused Mac VM/native
1/1 each. Checked successful raw lengths/hex/padded Base64 and invalid
length Result; no secret output, no service calls.
