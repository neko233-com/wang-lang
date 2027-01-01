#!/usr/bin/env python3
"""One authenticated R16 archive materialization for the same isolated runner link; no PE execution or archive upload."""
import hashlib, importlib.util, json, os, re, shutil, sys, tomllib
from pathlib import Path as P
sys.dont_write_bytecode=True
R16_PATH="scripts/maintainer-arm64-authenticated-secure-archive.py"
R16_GIT="841433f96d2d1b11f75e1fe4c43046e94d4a8a9d"
R16_SHA="2ab54f9ef13f46037ec56e92900b0f7a298a752bbd74403ac29bc3d5f3311c26"
R16_RECEIPT_SHA="6b81e70d5c3f61d609f503f35947b4f7ec8f75d5892b89717abd0b91f518f04e"
ANCHOR=P("/home/runner/work/_temp/wang-arm64-msys2-custody-53090478777-1")
# Exact selected actual R16 metadata, no historical vendor object bytes.
PINS=json.loads(r'''{"build_argv":["/home/runner/work/_temp/wang-arm64-msys2-custody-53090478777-1/tools/prefix/bin/cargo","build","--offline","--locked","--release","--lib","--target","aarch64-pc-windows-gnullvm","-j2","-vv","--message-format=json-render-diagnostics"],"archive":{"bytes":34081304,"sha256":"0549cd31a47b8c2fd732c303c91a4e21a99ce4c420295f46f85eff4ffb2afd7c"},"graph_sha256":"3eab3d2312138625c6b12046c1560c41aca72e9eb82ea398ac85d4ead1f3873c","graph_structure_sha256":"7f97b7d4b9a23ccb596fbfa9ce7e45c1569001cd8125ecfa725ca02ad0030cf4","member_map_sha256":"005e8b27da956d38f6597937da6d25dae4359d5dddea1d9be019bf96be96a440","required_definitions_sha256":"5f4beeec77ac93fc76ee253337453f1e37b07833323fdaf2638bdc81a51ec4a5","actual_staticlib_stable":{"argv_sha256":"cb10f7b6ef0a77ca7d768062f70c2c763bac47914270dc82b1278914d62ef90b","crate":"wang_secure_stock_runtime","crate_types":["staticlib"],"manifest_dir":"frozen-source/crates/wang-secure-stock-runtime","out_dir":"rebuild/target/aarch64-pc-windows-gnullvm/release/deps","rustc_sha256":"df13f58759c0662831983e3a6501c63c1fc12ea60ec4e1d1ac35e5fe43c500c0","source_entry":"src/lib.rs","target":"aarch64-pc-windows-gnullvm"},"generated":[{"path":"rebuild/target/aarch64-pc-windows-gnullvm/release/deps/libtokio-b2c8b0145f2a8a59.rlib","archive_sha256":"32a1e358cb8234c14bb02d553526d77d80c22ac7c33af77fd3d7d63e846258ca"},{"path":"rebuild/target/aarch64-pc-windows-gnullvm/release/deps/libwindows_sys-d2c57f4ddfdd4de5.rlib","archive_sha256":"e8de8ae6ee476008c76ebf4716fd2694719d397e32a495a1c800907052549f25"}],"allowlist":[{"argv_count":34,"argv_sha256":"334f78235f3c8cd8d0265ff2af37bd93bf08529352aaf25ed01fe260e49d7d1e","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/20d6a080d7761227-montgomery.o","source":"crypto/fipsmodule/bn/montgomery.c","source_sha256":"dabd7d93bb368b9841bccb8ceae2bf9a358e31a183a610afdffbeff360e44f94"},{"argv_count":34,"argv_sha256":"cc316fc2f1c81b1e296dfc3a0eff3a2deb5ad379b701ec7221a37f0f8b9a9b88","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/20d6a080d7761227-montgomery_inv.o","source":"crypto/fipsmodule/bn/montgomery_inv.c","source_sha256":"d70a47e5db6c01d1df334dcf2bada013c93836e10d922ca0f0611c638b55d359"},{"argv_count":34,"argv_sha256":"0921f290b53a862363efd53a678cbf27a926c49d5b97ecb39542652a22d61d99","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/2b18790154092d07-aes_nohw.o","source":"crypto/fipsmodule/aes/aes_nohw.c","source_sha256":"a78fb13eaf6704c6ab4109efc77dc14cabcefd7c8c78cd983e4daad97bbce42b"},{"argv_count":34,"argv_sha256":"4261a79e323367448b6507a2e991edc5e52dd00be09c56cf216ce56db88c93ed","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/8948ea8e62ee340e-constant_time_test.o","source":"crypto/constant_time_test.c","source_sha256":"bf5812781fb3fdd1e46ddc92124a74d821e77130af2593b22b196762e78607b9"},{"argv_count":34,"argv_sha256":"2aa216c8af2ce0fdc75ed1b0ccc81e59f7d67dde24da8275d09b6b10ae86b6b9","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/8948ea8e62ee340e-mem.o","source":"crypto/mem.c","source_sha256":"5a4c1090e7e7309815c1d7f73e7ca8412761b1b8bb556cf471ce7c7e26a18503"},{"argv_count":34,"argv_sha256":"92691808704a92c401fbd65b770b6eb940d3fe82ce3aa81d2373a0d1cf1f0818","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/9fa4cd275cb9daeb-limbs.o","source":"crypto/limbs/limbs.c","source_sha256":"f99051c9960ee135cc2ff9ef6c5798d97874b98d388ecef7df79c1067dd68cd6"},{"argv_count":34,"argv_sha256":"514c43f57409c90f1b7a92f3f90fcf47a692998cb7161ef2d3993c3c235b7730","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-ecp_nistz.o","source":"crypto/fipsmodule/ec/ecp_nistz.c","source_sha256":"d5d2359807cea970cdbd059935322890a5535c39b8abf633d4324656392d527d"},{"argv_count":34,"argv_sha256":"0ad546fd388ef5549829bbe70c2eb57466ba4fd4c39fc0cd1cea31eeb6796dbc","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-gfp_p256.o","source":"crypto/fipsmodule/ec/gfp_p256.c","source_sha256":"d7bbcc9c22d1885a465b41c6fbb4b4f7e5f22eed9566da6c8a52dfe2bfce1bf5"},{"argv_count":34,"argv_sha256":"db3bf22f72a566fb32a0b87a22a8111c0a22d06ae3ff40f94878cdf06e292d14","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-gfp_p384.o","source":"crypto/fipsmodule/ec/gfp_p384.c","source_sha256":"9a134536f0ac03d8f1e0bed849501a7a1b77754bb9cb2361d20e1acb26c5b757"},{"argv_count":34,"argv_sha256":"ef196854830bfbc0222966cf19555d8b7cf2216e874a22a3bea873b0d6558bbd","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-p256-nistz.o","source":"crypto/fipsmodule/ec/p256-nistz.c","source_sha256":"033e609fc9709c20f4b46c54760a1386a439b95585759bbd7ebaa3024a051133"},{"argv_count":34,"argv_sha256":"f3fee36c6842532219884bd3c6283922c3c087475663cddcebb31ce8defcd35a","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-p256.o","source":"crypto/fipsmodule/ec/p256.c","source_sha256":"359181086054d3ac46ab1ef7f736f3716c5dce2f6f2170ec9861cbf8f83c9ae3"},{"argv_count":34,"argv_sha256":"923388f5fd0c33f224871c2e12229ae219079366b25752bd5e6a95d3b5535d28","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/b9fed4bd5e786284-curve25519.o","source":"crypto/curve25519/curve25519.c","source_sha256":"92f82432d2a75e3b82f3d9b697be12af42e737809126b81635a64307d6f08a63"},{"argv_count":34,"argv_sha256":"a9036bb658c35ed8e8b9dfd685f9207a11f876b07b57c7d69dabe8a9f72836a1","g3_index":24,"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/e288d65bf9bc9ef0-poly1305.o","source":"crypto/poly1305/poly1305.c","source_sha256":"ef9031a370c97e16e7784eb70a982bf718734058ed960fd4c76f08385f03f2f7"}],"allowlist_sha256":"cb72de44cf93ea4829681dd9f00c63a5550dabd6c60b16f208af5ca404698b41","corrected_roster":[{"name":"20d6a080d7761227-montgomery.o","trace":{"argv_count":34,"argv_sha256":"334f78235f3c8cd8d0265ff2af37bd93bf08529352aaf25ed01fe260e49d7d1e","effective_argv_sha256":"2103bfd12e82e5af48486f65690e647c3dfd4ed53e8ad8ee7cfe6d220e13a4ea","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":1525,"sha256":"1fede32a8d2e72f189f81210e450979b091251accd9041b622716837512b66bf"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/20d6a080d7761227-montgomery.o","source":"crypto/fipsmodule/bn/montgomery.c","source_sha256":"dabd7d93bb368b9841bccb8ceae2bf9a358e31a183a610afdffbeff360e44f94"}},{"name":"20d6a080d7761227-montgomery_inv.o","trace":{"argv_count":34,"argv_sha256":"cc316fc2f1c81b1e296dfc3a0eff3a2deb5ad379b701ec7221a37f0f8b9a9b88","effective_argv_sha256":"166728b36284ef4421425f370e55bd655ff6b4a33984b9601fc835b597e334e7","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":729,"sha256":"fb022a506ade45aad73bea05120310471ab4bb7511050bc4fe9b6b0a2f6fa13a"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/20d6a080d7761227-montgomery_inv.o","source":"crypto/fipsmodule/bn/montgomery_inv.c","source_sha256":"d70a47e5db6c01d1df334dcf2bada013c93836e10d922ca0f0611c638b55d359"}},{"name":"2b18790154092d07-aes_nohw.o","trace":{"argv_count":34,"argv_sha256":"0921f290b53a862363efd53a678cbf27a926c49d5b97ecb39542652a22d61d99","effective_argv_sha256":"7f54acac24fc411e9ca2fc14fb8b74d67e0d92fbe4301348bb1ba6d9de0c3ef8","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":8805,"sha256":"c6a8d04750c37a32dd7468c5746753c5a5dac233bc9153d34eeb39f94152989f"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/2b18790154092d07-aes_nohw.o","source":"crypto/fipsmodule/aes/aes_nohw.c","source_sha256":"a78fb13eaf6704c6ab4109efc77dc14cabcefd7c8c78cd983e4daad97bbce42b"}},{"name":"8948ea8e62ee340e-constant_time_test.o","trace":{"argv_count":34,"argv_sha256":"4261a79e323367448b6507a2e991edc5e52dd00be09c56cf216ce56db88c93ed","effective_argv_sha256":"12983b928ae9bc4196d4d45ae23dbd61958475ba27c2368fa67ca07ad22733de","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":2252,"sha256":"dbfec9ee121988e9136bc69d49042b5f4548d964a333d3d6ae2a07f84df76329"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/8948ea8e62ee340e-constant_time_test.o","source":"crypto/constant_time_test.c","source_sha256":"bf5812781fb3fdd1e46ddc92124a74d821e77130af2593b22b196762e78607b9"}},{"name":"8948ea8e62ee340e-mem.o","trace":{"argv_count":34,"argv_sha256":"2aa216c8af2ce0fdc75ed1b0ccc81e59f7d67dde24da8275d09b6b10ae86b6b9","effective_argv_sha256":"a47ff7c2a72ff581262029f736b3cab4005c0b7fd92efb9ec16e2a12241ef9da","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":943,"sha256":"537ccaf30d0702624499ed7efacb2e87576b9a07103b1e9afc5fce331ae4d7ba"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/8948ea8e62ee340e-mem.o","source":"crypto/mem.c","source_sha256":"5a4c1090e7e7309815c1d7f73e7ca8412761b1b8bb556cf471ce7c7e26a18503"}},{"name":"9fa4cd275cb9daeb-limbs.o","trace":{"argv_count":34,"argv_sha256":"92691808704a92c401fbd65b770b6eb940d3fe82ce3aa81d2373a0d1cf1f0818","effective_argv_sha256":"9a4266d2c1036bdad199144e07a00872caa0fce8baf3dbccf4163d8a9a830688","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":4987,"sha256":"bcd4db40d82d47a152c12c0123d1d73a9ff84bf99f8a576cb5232031ea7ce8de"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/9fa4cd275cb9daeb-limbs.o","source":"crypto/limbs/limbs.c","source_sha256":"f99051c9960ee135cc2ff9ef6c5798d97874b98d388ecef7df79c1067dd68cd6"}},{"name":"abdfa25550f18ac7-ecp_nistz.o","trace":{"argv_count":34,"argv_sha256":"514c43f57409c90f1b7a92f3f90fcf47a692998cb7161ef2d3993c3c235b7730","effective_argv_sha256":"2c3bfdc6b07a8cb090f9248b777a42e23f574185e33ea748e0fd49279efa4c1f","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":1027,"sha256":"778b8714a7f8cf0eeaf56fa37588c0465e63b087f270069eb577a22895f8f3fa"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-ecp_nistz.o","source":"crypto/fipsmodule/ec/ecp_nistz.c","source_sha256":"d5d2359807cea970cdbd059935322890a5535c39b8abf633d4324656392d527d"}},{"name":"abdfa25550f18ac7-gfp_p256.o","trace":{"argv_count":34,"argv_sha256":"0ad546fd388ef5549829bbe70c2eb57466ba4fd4c39fc0cd1cea31eeb6796dbc","effective_argv_sha256":"df5f8fb69ae2c79bf0fd3b4f8010941f2c4ad4bc66b181ad1369e1a43cecdd5b","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":396,"sha256":"61bab7c477cac8c2a4fc01a578bf3c41019916bac35973f8ec61393206c58cac"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-gfp_p256.o","source":"crypto/fipsmodule/ec/gfp_p256.c","source_sha256":"d7bbcc9c22d1885a465b41c6fbb4b4f7e5f22eed9566da6c8a52dfe2bfce1bf5"}},{"name":"abdfa25550f18ac7-gfp_p384.o","trace":{"argv_count":34,"argv_sha256":"db3bf22f72a566fb32a0b87a22a8111c0a22d06ae3ff40f94878cdf06e292d14","effective_argv_sha256":"3da8825ce4e69a2c43e246621ec758574b8e9db8f32f7e812edcf8fa630aa1db","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":10274,"sha256":"1bcfb7b35631621d66f8b48b5bd8c98fb78decbff3255422ea8491378b266660"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-gfp_p384.o","source":"crypto/fipsmodule/ec/gfp_p384.c","source_sha256":"9a134536f0ac03d8f1e0bed849501a7a1b77754bb9cb2361d20e1acb26c5b757"}},{"name":"abdfa25550f18ac7-p256-nistz.o","trace":{"argv_count":34,"argv_sha256":"ef196854830bfbc0222966cf19555d8b7cf2216e874a22a3bea873b0d6558bbd","effective_argv_sha256":"f81e667ecee9672095208652a0a94f4c15f80a78388eb9f6b70a15dc8cd72e18","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":156394,"sha256":"603873bd4f6e066a42eedd32c04d25ff26338eac0ead9715ef5d54ad62bdace2"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-p256-nistz.o","source":"crypto/fipsmodule/ec/p256-nistz.c","source_sha256":"033e609fc9709c20f4b46c54760a1386a439b95585759bbd7ebaa3024a051133"}},{"name":"abdfa25550f18ac7-p256.o","trace":{"argv_count":34,"argv_sha256":"f3fee36c6842532219884bd3c6283922c3c087475663cddcebb31ce8defcd35a","effective_argv_sha256":"7527d44f12607225a30a647d2fa269752dbf34f1b5681f85fe0e8640c6ac3f77","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":396,"sha256":"e5b711bb8d5df00a4d0f87271e56ba72765d6be6755f1868a7beb2145ced7b1d"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/abdfa25550f18ac7-p256.o","source":"crypto/fipsmodule/ec/p256.c","source_sha256":"359181086054d3ac46ab1ef7f736f3716c5dce2f6f2170ec9861cbf8f83c9ae3"}},{"name":"b9fed4bd5e786284-curve25519.o","trace":{"argv_count":34,"argv_sha256":"923388f5fd0c33f224871c2e12229ae219079366b25752bd5e6a95d3b5535d28","effective_argv_sha256":"f4760e84d6c110a0c3fa5ecd5ceb0530c788a536dbc45881412b27c285963549","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":72358,"sha256":"d44180ce39fd4d4346eecf511552f126c2a086a53978c3d6bda9bb9427e04aca"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/b9fed4bd5e786284-curve25519.o","source":"crypto/curve25519/curve25519.c","source_sha256":"92f82432d2a75e3b82f3d9b697be12af42e737809126b81635a64307d6f08a63"}},{"name":"e288d65bf9bc9ef0-poly1305.o","trace":{"argv_count":34,"argv_sha256":"a9036bb658c35ed8e8b9dfd685f9207a11f876b07b57c7d69dabe8a9f72836a1","effective_argv_sha256":"0197e4354da754c3c8d5235036d0dff6eb861dd2b29a5b542c33e9359819d1d0","g0_index":34,"g3_index":24,"mode":"debug-free","object":{"bytes":2249,"sha256":"698c03d739a13f1018b3c82c34565f4eb1834133cd10f8440bf9dc2d0825a0f3"},"output":"aarch64-pc-windows-gnullvm/release/build/ring-8034f023ebd06c36/out/e288d65bf9bc9ef0-poly1305.o","source":"crypto/poly1305/poly1305.c","source_sha256":"ef9031a370c97e16e7784eb70a982bf718734058ed960fd4c76f08385f03f2f7"}}],"roster_sha256":"a1d87d5fd14b6082cf72ee0457f35b1d0afe31f30c6431893ddedcf387a7bc6b","tool_authority_sha256":"2faa590913323a089e2ba45e8882884272427415f24753c10ede9ed0282a92b5","tool_receipt_sha256":"d650e15e6175134c9c04a2c0e74efa0ac843c43f0230de4dade78050a82fa5d7","msys2_custody_sha256":{"CustodyInspection.json":"432931dccf691be496efe3af6b8b6479cd57f9121e46b29072167b9fe095dbe5","Keyring.json":"fc9c31d153ab038b1acea6958d594027557b412f097baa37e2e6527ed5bd2723","compiler-rt-auth.json":"95099c6b6de416f3282347e1dafe0e30a7286443778180d1ad9c87e3797c895a","compiler-rt-observed.json":"e21848abfa77456f495efb6f8b9e5f29eb0eed5434347f1f371f66d7ca2689fe","crt-auth.json":"b37dada3e56b8b2c202512c1e41ca4c2d7777b7dbd1a46c7fbaa12f88435b823","crt-observed.json":"f00dbb5414eee59e7ed2654fcb929da884ca8dbefd2e7f6cd1589b760880b6d9","headers-auth.json":"f35b2c38d5caf4dfc62f247cf3be3fcf67292d9cac39e7bc346b34ba75f95425","headers-observed.json":"887f6f6f717d0f0605cacadb9465b24586c77dc0af8bb45b88c8581aba835f28"},"cc_adapter_stable":{"argv_target":"--target=aarch64-pc-windows-gnu","canonical_zig_target":"aarch64-windows-gnu","external_definition":"wang_secure_cc_adapter_probe","include_roots":["authenticated Zig resource","signed MSYS2 headers"],"object":{"bytes":451,"format":"COFF","machine":"aa64","sha256":"c01b78c1315dcd845b32ef0ce161b21f7d78f3611088fcb7d2c4a6636f3aa8cf"},"scope":"signed Zig adapter include and AA64 object compile only; no PE execution","source_sha256":"27506b2cce613cd8e1d161fc2c56fb0b649075851ddc1dd1f36287ee28f1516c","wrapper_sha256":"07978b4f9d9c91cd1af16b6826b118c2c690265912eabf9868097d8d9cd7ddd3"},"source_preflight_sha256":"fe6b5e159e765906be77d3b4b0b6ab81129dbd3e780aef11f0da12a6217a2b8d","source_hashes":{"crates/wang-h2-runtime/Cargo.lock":"dcf58e7e65b2d69c8791b7cb1208e5f9605fed04dbaa8e24a50b3c2f3b3b99ee","crates/wang-h2-runtime/Cargo.toml":"236fe9e1f457e549ed263ac275e44087007b2194b34caf7864213383854d1b56","crates/wang-h2-runtime/src/lib.rs":"2d88ff0e515f1938bdceb18992897183822f06b2fe7cbcbc956b84aaf823267b","crates/wang-h3-runtime/Cargo.lock":"345ab5951a5ca6e58f76c88567671eb5b52c0d4e35aabae393e9acef33d90bbb","crates/wang-h3-runtime/Cargo.toml":"c443cbb8eddace58957dc938490dcf72f3891aac92d9c2cbdce232fac7935e89","crates/wang-h3-runtime/src/lib.rs":"398846b01307ac6a03b2ab133701d7c29becd5967d68597d4cfcd58bdd928179","crates/wang-h3-runtime/src/main.rs":"55be1d258422f3af8b898bcef264309e0c6ea807f1d12ceae7b8214bec905fd6","crates/wang-h3-runtime/src/metadata.rs":"17e8de68fc87327cb5d90743b546dfef86a7434261f344dc3cbb1713eda1859a","crates/wang-h3-runtime/src/transport.rs":"d0d67cfbde32a0f23198a23129e1b25d048dc15102b29690ea445cdef3c6492e","crates/wang-secure-stock-runtime/Cargo.lock":"c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67","crates/wang-secure-stock-runtime/Cargo.toml":"997bd103533e63e04bea61ce98d949428b01ccd4fc6c84d0f66c786c1263acf3","crates/wang-secure-stock-runtime/src/lib.rs":"4ec221e5e931694a8d8627448156aa1e29f530413e2b93eb5c8633c6a3f34096","crates/wang-tls-runtime/Cargo.lock":"77241896085d6c5267079833e7448aa824d5fc27b45f08db316a5ac1ce4002cf","crates/wang-tls-runtime/Cargo.toml":"372c28d47d5cb81a055520dcb082865c40a5a3109432c4ed0f6d742444160f49","crates/wang-tls-runtime/src/lib.rs":"1cb965446d9f7fee5cb9dc4781081e5a04ad103b5877831920b0de5bf5514b88"},"lock_sha256":"c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67","registry_acquisition":{"bad":[],"complete":true,"expected_count":83,"extra":[],"map_sha256":"9cd6b3a94144545eb466f30b90483e5d58a9a3e65de9ac9a125483513203cfe0","missing":[],"verified_count":83},"short_provenance_sha256":"863a04dc5b835e3cf2bc8fdd175d40135033ee8f0c3fa914529eb5319056c41e","notices_sha256":"73d13e38d9d0b32a0903e9bb5c4c894c00d2857d71665a04e7a8b05af7b9875b","source_commit":"3c41e2cc9650de83ab737f700d7a980de5924756","source_tree":"f5718f3f48b3112125bdcd8207173422bdb98167","run_id":"53090478777","attempt":"1","notice_bytes":872473,"provenance_bytes":1500228}''')
def require(ok,msg):
    if not ok:raise ValueError(msg)
def owner_bytes(current_root):
    require(sys.platform=="linux" and os.uname().machine=="x86_64","isolated Linux x64 producer only")
    run=os.environ["GITHUB_RUN_ID"];attempt=os.environ["GITHUB_RUN_ATTEMPT"];candidate=os.environ["CANDIDATE"]
    require(re.fullmatch(r"[0-9]+",run) and re.fullmatch(r"[0-9]+",attempt) and re.fullmatch(r"[0-9a-f]{40}",candidate),"valid current owner identity")
    temp=P(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    require(temp==ANCHOR.parent and current_root==temp/("wang-arm64-msys2-custody-"+run+"-"+attempt) and current_root!=ANCHOR and current_root.is_dir() and not current_root.is_symlink() and current_root.resolve(strict=True)==current_root,"current owned isolated runner root")
    owner=current_root/"OWNER";expected=(run+":"+attempt+":"+candidate+"\n").encode()
    require(owner.is_file() and not owner.is_symlink() and owner.read_bytes()==expected,"exact current owner marker")
    return expected
def cleanup_materialization(current_root):
    expected=owner_bytes(current_root)
    if not ANCHOR.exists() and not ANCHOR.is_symlink():return
    require(ANCHOR.is_dir() and not ANCHOR.is_symlink() and ANCHOR.resolve(strict=True)==ANCHOR,"exact owned materialization anchor")
    owner=ANCHOR/"OWNER"
    require(owner.is_file() and not owner.is_symlink() and owner.read_bytes()==expected,"exact current owner of fresh materialization anchor")
    shutil.rmtree(ANCHOR)
def load_r16(repo):
    p=repo/R16_PATH
    require(p.is_file() and not p.is_symlink() and p.resolve(strict=True)==p,"exact R16 producer path")
    b=p.read_bytes();require(hashlib.sha256(b).hexdigest()==R16_SHA and hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()==R16_GIT,"exact published R16 producer")
    spec=importlib.util.spec_from_file_location("wang_secure_r16_exact",p);require(spec is not None and spec.loader is not None,"R16 module loader")
    r=importlib.util.module_from_spec(spec);spec.loader.exec_module(r);return r
def materialize(repo,current_root):
    # Current run owns both paths, never recreate previous owner or reuse previous data.
    repo=P(repo);current_root=P(current_root);expected=owner_bytes(current_root)
    require(repo.is_dir() and not repo.is_symlink() and repo.resolve(strict=True)==repo,"exact frozen repository path")
    r16=load_r16(repo)
    base=r16.module(repo,r16.BASE,r16.BASE_GIT);c=base.module(repo,"signed_inputs",base.CUSTODY);r4=base.module(repo,"historical_zig_provenance",base.R4)
    current_evidence=current_root/"evidence";c.owned_root(current_root,current_evidence)
    require(not ANCHOR.exists() and not ANCHOR.is_symlink(),"exact materialization pathname must be fresh and absent")
    ANCHOR.mkdir(mode=0o700)
    with (ANCHOR/"OWNER").open("xb") as f:f.write(expected)
    for name in ("evidence","home","tmp"):(ANCHOR/name).mkdir(mode=0o700)
    try:
        return _once(r16,repo,current_root,current_evidence,ANCHOR,base,c,r4)
    except Exception as exc:
        try:
            observed={}
            for name in ("SecureMaterializationToolObserved.json","SecureMaterializationRingObserved.json","SecureMaterializationProvenanceObserved.json","SecureMaterializationObserved.json"):
                p=ANCHOR/"evidence"/name
                if p.is_file() and not p.is_symlink():observed[name]=json.loads(r16.raw(r16.exact_regular_under(p,ANCHOR),64<<10))
            r16.write(current_evidence/"SecureMaterializationFailure.json",{"scope":"one authenticated R16 archive materialization, no PE execution or archive upload","error_type":type(exc).__name__,"stage":r16.CURRENT_STAGE,"message":r16.redact(str(exc),ANCHOR,repo)[:1800],"actual_logs":r16.failure_logs(ANCHOR,repo),"observed":observed})
        except Exception:
            pass
        try:cleanup_materialization(current_root)
        except Exception:raise SystemExit("secure archive materialization failed; owned anchor cleanup refused") from None
        raise SystemExit("secure archive materialization failed; see bounded metadata") from None
def _once(r16,repo,current_root,current_evidence,root,base,c,r4):
    # Existing R16 acquisition and proof routines/commands reused unchanged. Only one corrected build.
    require(sys.version_info>=(3,12),"Python version")
    need,raw,sha,git,canonical,info,write,stage=(r16.need,r16.raw,r16.sha,r16.git,r16.canonical,r16.info,r16.write,r16.stage)
    source,fetch_component,component,signed_std_archives,signed_cc_probe,registry,registry_summary,require_seed,scan_authenticated_sources,write_cc_wrapper,ring_trace_rows,actual_rustc_invocations,short_provenance,observed_generated_matches,inspect_coff_member=(r16.source,r16.fetch_component,r16.component,r16.signed_std_archives,r16.signed_cc_probe,r16.registry,r16.registry_summary,r16.require_seed,r16.scan_authenticated_sources,r16.write_cc_wrapper,r16.ring_trace_rows,r16.actual_rustc_invocations,r16.short_provenance,r16.observed_generated_matches,r16.inspect_coff_member)
    graph_and_notices=r16.graph_and_notices
    SHIMS,VERSION,COMMIT,TARGET,HOST=(r16.SHIMS,r16.VERSION,r16.COMMIT,r16.TARGET,r16.HOST)
    evidence=root/"evidence"
    src=source(repo);lock=tomllib.loads(src["crates/wang-secure-stock-runtime/Cargo.lock"].decode())
    required={"wang_h2_tls_archive_version"}
    for rel,g in SHIMS.items():
        b=raw(repo/rel,1<<20);need(git(b)==g,"shim source guard")
        required.update(re.findall(r"(?m)^extern (?:int(?:32|64)_t|unsigned int)\s+((?:proof_|wang_h[23]_|wang_secure_)[a-z0-9_]+)\(",b.decode()))
    excluded={"wang_h2_event_v2","wang_h2_op","wang_h2_op_https","wang_h3_drain_op","wang_h3_op"}
    need(not required&excluded and len(required)==49,"exact required Rust definition family")
    stage("signed-msys");c.main(current_root,current_evidence)
    need(all(info(current_evidence/n,base.MAX_JSON)["sha256"]==h for n,h in base.CUSTODY_FILES.items()),"prior exact signed custody receipt")
    for n,h in PINS["msys2_custody_sha256"].items():
        data=raw(r16.exact_regular_under(current_evidence/n,current_evidence),base.MAX_JSON)
        need(sha(data)==h,"exact R16 signed custody metadata")
        with (evidence/n).open("xb") as f:f.write(data)
    need(sha(raw(repo/"LICENSE",64<<10))=="87beca26fe32aab3f58a3bac3aa1c8e44bc2c04d216f7632039297a5a8f6a67c","Wang license pin")
    packages=root/"signed-packages";packages.mkdir(mode=0o700)
    for role,name,ver,expected,*_ in c.PKGS:
        f=current_root/"scratch"/(name+"-"+ver+"-any.pkg.tar.zst")
        need(info(f,20_000_000)["sha256"]==expected,"signed MSYS2 input raw")
        observed=json.loads(raw(evidence/(role+"-observed.json"),512<<10))
        base.package_unpack(c,role,f,packages,observed,base.child_env(current_root/"scratch"))
    t=root/"tools";base.fresh(t)
    stage("signed-rust");auth=base.rust_authority(t);need(sha(canonical(auth))==PINS["tool_authority_sha256"],"exact R16 signed Rust authority");write(evidence/"SecureRustAuthority.json",auth)
    signed=tomllib.loads(raw(t/"Manifest.toml",1<<20).decode())
    prefix=t/"prefix";prefix.mkdir(mode=0o700)
    stage("signed-components");components={}
    for pkg,triple,comp in (("rustc",HOST,"rustc"),("cargo",HOST,"cargo"),("rust-std",HOST,"rust-std-"+HOST),("rust-std",TARGET,"rust-std-"+TARGET)):
        row=signed["pkg"][pkg]["target"][triple]
        stem=pkg+"-"+VERSION+"-"+triple
        need(row["available"] is True and row["xz_url"]=="https://static.rust-lang.org/dist/2026-07-09/"+stem+".tar.xz","signed target component row")
        archive=t/(stem+".tar.xz")
        fetch_component(base,row["xz_url"],row["xz_hash"],archive)
        components[stem]=component(base,archive,stem,comp,prefix)
        archive.unlink()
    stage("zig");zigarch=t/(base.ZIG_STEM+".tar.xz");base.fetch(base.ZIG_URL,zigarch,base.ZIG_BYTES,base.ZIG_SHA,base.ZIG_BYTES)
    zigroot=t/"zig";zi=base.tool_unpack(zigarch,zigroot,base.ZIG_STEM,"zig",r4,base.MAX_TOOL_EXPANDED);base.tool_tree_identity(zigroot,zi)
    zig=zigroot/"zig";rustc=prefix/"bin/rustc";cargo=prefix/"bin/cargo"
    env=base.child_env(t);env["LD_LIBRARY_PATH"]=str(prefix/"lib")
    # Exact signed compiler processes; actual host dependencies recorded (not target libraries).
    stage("tool-identity");tools={}
    loader=P("/lib64/ld-linux-x86-64.so.2").resolve(strict=True)
    for n,p in (("rustc",rustc),("cargo",cargo),("zig",zig)):
        elf=base.run([P("/usr/bin/readelf"),"-l","-d",p],t,env,t/(n+"-elf.log"),15).decode("ascii")
        mapped={}
        if "Requesting program interpreter" in elf:
            need("/lib64/ld-linux-x86-64.so.2" in elf,"exact host loader")
            listing=base.run([loader,"--list",p],t,env,t/(n+"-loader.log"),15).decode("ascii")
            for line in listing.splitlines():
                line=line.strip()
                if re.fullmatch(r"linux-vdso\.so\.1 \(0x[0-9a-f]+\)",line):continue
                match=re.fullmatch(r"(?:\S+ => )?(/\S+) \(0x[0-9a-f]+\)",line)
                need(match is not None,"tool loader mapping")
                real=P(match[1]).resolve(strict=True)
                need(real.is_relative_to(prefix) or real.parent==P("/usr/lib/x86_64-linux-gnu"),"tool loader path outside scope")
                mapped[str(real)]=info(real)
            need(mapped,"dynamic tool loader receipt")
        tools[n]={"file":info(p),"loader":info(loader),"mapped":mapped,"elf_sha256":sha(elf.encode())}
    tools["host_linker"]={"cc":info(P("/usr/bin/cc").resolve(strict=True)),"ld":info(P("/usr/bin/ld").resolve(strict=True))}
    rv=base.run([rustc,"-Vv"],t,env,t/"rustc-version.log",30).decode()
    cv=base.run([cargo,"-Vv"],t,env,t/"cargo-version.log",30).decode()
    zv=base.run([zig,"version"],t,env,t/"zig-version.log",30).decode().strip()
    need("release: "+VERSION in rv.splitlines() and "commit-hash: "+COMMIT in rv.splitlines() and "host: "+HOST in rv.splitlines() and cv.startswith("cargo "+VERSION+" ") and zv=="0.14.1","exact tool versions")
    targetdir=prefix/"lib/rustlib"/TARGET/"lib"
    need(targetdir.is_dir() and not targetdir.is_symlink(),"signed target std")
    tools["target_std_map_sha256"]=sha(canonical({p.name:info(p) for p in sorted(targetdir.iterdir()) if p.is_file() and not p.is_symlink()}))
    signed_pins=signed_std_archives(prefix,targetdir);tools["signed_target_archive_pins"]=signed_pins
    write(evidence/"SecureToolInputs.json",{"components":components,"zig":zi,"versions":[rv,cv,zv],"tools":tools})
    observed_tool=info(evidence/"SecureToolInputs.json",4<<20)["sha256"];write(evidence/"SecureMaterializationToolObserved.json",{"expected":PINS["tool_receipt_sha256"],"actual":observed_tool})
    need(observed_tool==PINS["tool_receipt_sha256"],"exact R16 tool identity")
    stage("zig-cc-probe");cc_probe=signed_cc_probe(base,c,root,evidence,zig,zigroot,packages)
    need({k:v for k,v in cc_probe.items() if k not in ("trace_sha256","trace_bytes")}==PINS["cc_adapter_stable"],"exact R16 signed C probe identity")
    source_dir=root/"frozen-source";source_dir.mkdir(mode=0o700)
    for rel,b in src.items():
        p=source_dir/rel;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(b)
    pkg=source_dir/"crates/wang-secure-stock-runtime"
    for d in (pkg,*pkg.parents):
        need(not (d/".cargo/config").exists() and not (d/".cargo/config").is_symlink() and not (d/".cargo/config.toml").exists() and not (d/".cargo/config.toml").is_symlink(),"unreviewed ancestor Cargo configuration")
    seed=root/"registry-seed";seed.mkdir(mode=0o700)
    acq=env|{"CARGO_HOME":str(seed),"RUSTC":str(rustc),"CARGO_NET_RETRY":"0","CARGO_HTTP_TIMEOUT":"30","CARGO_REGISTRIES_CRATES_IO_PROTOCOL":"sparse"}
    stage("registry-fetch");base.run([cargo,"fetch","--locked"],pkg,acq,t/"registry-fetch.log",360)
    need(not (seed/"config").exists() and not (seed/"config.toml").exists(),"no external Cargo config")
    locked=registry(lock,seed,None)
    acquisition=registry_summary(lock,locked,83)
    write(evidence/"SecureRegistryAcquisition.json",acquisition)
    require_seed(acquisition);need(acquisition==PINS["registry_acquisition"],"exact R16 registry acquisition")
    stage("source-preflight");preflight,_=scan_authenticated_sources(prefix,targetdir,signed_pins,lock,seed,locked,set(),False)
    need(len(canonical(preflight))<=128<<10,"compact source preflight inventory")
    write(evidence/"SecureShortSourcePreflight.json",preflight)
    need(preflight["source_inventory_sha256"]==PINS["source_preflight_sha256"],"exact R16 authenticated source preflight")
    need({p:sha(b) for p,b in src.items()}==PINS["source_hashes"] and sha(src["crates/wang-secure-stock-runtime/Cargo.lock"])==PINS["lock_sha256"],"exact R16 frozen sources")
    write(root/"ring-debug-allowlist.json",PINS["allowlist"]);need(info(root/"ring-debug-allowlist.json",32<<10)["sha256"]==PINS["allowlist_sha256"],"exact R16 enrolled Ring debug allowlist")
    # Cargo resolver offline only; no claim of OS network sandbox for signed dependency build scripts.
    # Two isolated same-path passes; only index/cache copied, no extracted sources or build files reused.
    ordinal=1;mode="debug-free"
    stage("registry-copy-"+str(ordinal));active=root/"rebuild";base.fresh(active);home=active/"cargo";home.mkdir(mode=0o700)
    for name in ("index","cache"):
        shutil.copytree(seed/"registry"/name,home/"registry"/name,symlinks=True)
    need(not any(p.is_symlink() for p in home.rglob("*")),"registry cache symlink")
    copied=registry(lock,home,None);require_seed(registry_summary(lock,copied,83));need(copied==locked,"independent registry cache copy mismatch")
    target=active/"target";cc=active/"cc";ar=active/"ar";trace_root=active/"ring-trace";trace_root.mkdir(mode=0o700)
    # Signed MSYS2 header search and authenticated Zig resource; target C only.
    import shlex
    def wrapper(p,args):
        p.write_text("#!/bin/sh\nexec "+shlex.join(map(str,args))+" \"$@\"\n");p.chmod(0o700)
    need(write_cc_wrapper(cc,zig,zigroot,packages)==cc_probe["wrapper_sha256"],"exact signed target adapter wrapper")
    wrapper(ar,[zig,"ar"])
    maps=[(source_dir,"/wang/source"),(active,"/wang/build"),(home,"/wang/registry"),(prefix,"/wang/rust-toolchain")]
    renv=base.child_env(active)|{"LD_LIBRARY_PATH":str(prefix/"lib"),"CARGO_HOME":str(home),"CARGO_NET_OFFLINE":"true","CARGO_REGISTRIES_CRATES_IO_PROTOCOL":"sparse","CARGO_TARGET_DIR":str(target),"RUSTC":str(rustc),
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER":"/usr/bin/cc",
        "CC_aarch64_pc_windows_gnullvm":str(cc),"AR_aarch64_pc_windows_gnullvm":str(ar),
        "WANG_SECURE_RING_MODE":mode,"WANG_SECURE_RING_SOURCE_ROOT":str(home/"registry/src"),"WANG_SECURE_RING_TARGET_ROOT":str(target),"WANG_SECURE_RING_TRACE_ROOT":str(trace_root),
        "RUSTFLAGS":" ".join("--remap-path-prefix="+str(p)+"="+v for p,v in maps),
        "CFLAGS_aarch64_pc_windows_gnullvm":" ".join("-ffile-prefix-map="+str(p)+"="+v for p,v in maps)}
    renv.update({"WANG_SECURE_RING_ALLOWLIST":str(root/"ring-debug-allowlist.json"),"WANG_SECURE_RING_ALLOWLIST_SHA":PINS["allowlist_sha256"]})
    argv=[cargo,"build","--offline","--locked","--release","--lib","--target",TARGET,"-j2","-vv","--message-format=json-render-diagnostics"]
    need([str(x) for x in argv]==PINS["build_argv"],"exact R16 materialization Cargo command")
    stage("cargo-build-"+str(ordinal));base.run(argv,pkg,renv,active/"cargo-build.log",900)
    stage("cargo-metadata-"+str(ordinal));mdbytes=base.run([cargo,"metadata","--offline","--locked","--format-version","1","--filter-platform",TARGET,"--quiet"],pkg,renv,active/"metadata.json",60)
    stage("license-custody-"+str(ordinal));graph,notice=graph_and_notices(json.loads(mdbytes),home,lock,repo,prefix,packages,c)
    ring_trace=ring_trace_rows(active,home,target,locked,json.loads(mdbytes),mode)
    actual_roster=[{"name":name,"trace":row} for name,row in sorted(ring_trace["objects"].items())];write(evidence/"SecureMaterializationRingObserved.json",{"expected":sha(canonical(PINS["corrected_roster"])),"actual":sha(canonical(actual_roster)),"count":len(actual_roster)})
    need(actual_roster==PINS["corrected_roster"],"exact R16 corrected Ring trace and raw object bytes")
    stage("archive-scan-"+str(ordinal));archive=target/TARGET/"release/libwang_secure_stock_runtime.a";blob=raw(archive)
    # Before existing strict parser, preserve actual compact member-kind diagnosis.
    need(blob.startswith(b"!<arch>\n"),"native archive container")
    pos=8;index=0;kinds={};odd=[];ident=hashlib.sha256()
    while pos<len(blob):
        need(index<20000 and pos+60<=len(blob),"archive member count/header")
        hdr=blob[pos:pos+60];name=hdr[:16].rstrip(b" ");size=hdr[48:58].strip()
        need(hdr[58:60]==b"\x60\n" and size.isdigit(),"archive member header")
        size=int(size);start=pos+60;end=start+size;need(end<=len(blob),"archive member extent")
        if name not in (b"/",b"//"):
            body=blob[start:end];kind=c.object_role(body);kinds[kind]=kinds.get(kind,0)+1
            row={"index":index,"header_hex":hdr.hex(),"bytes":size,"sha256":sha(body),"kind":kind}
            ident.update(canonical(row))
            if kind!="AA64-coff" and len(odd)<16:odd.append(row)
        pos=end+(size&1);index+=1
    need(pos==len(blob) and kinds,"archive extent")
    write(evidence/("ArchiveKindPass"+str(ordinal)+".json"),{"counts":kinds,"identity_sha256":ident.hexdigest(),"first_unadmitted":odd})
    need(set(kinds)=={"AA64-coff","AA64-short-import"},"unadmitted native archive member kind; inspect compact diagnosis")
    build_log=raw(active/"cargo-build.log",4<<20);compiler=actual_rustc_invocations(build_log,rustc,target,pkg)
    stage("short-provenance-"+str(ordinal))
    provenance,summary,generated=short_provenance(prefix,targetdir,signed_pins,lock,home,locked,blob,preflight,build_log,compiler,json.loads(mdbytes),target,evidence,ordinal)
    need(summary["output_count"]==kinds["AA64-short-import"],"exact short import population")
    # Record mismatch first; even missing generated evidence cannot erase authenticated-source diagnosis.
    write(evidence/("ShortImportPass"+str(ordinal)+".json"),summary)
    if provenance["unmatched"]:
        candidates=observed_generated_matches(target,provenance["unmatched"],compiler)
        compact={"final_producer":compiler["final"],"unadmitted_generated":candidates}
        need(len(canonical(compact))<=16<<10,"generated import diagnostic cap")
        write(evidence/("ShortImportGenerated"+str(ordinal)+".json"),compact)
        raise ValueError("unmatched authenticated short imports; no producer admission")
    need(len(canonical(provenance))<=4<<20,"bounded exact short import provenance")
    write(evidence/"SecureMaterializationProvenanceObserved.json",{"expected":PINS["short_provenance_sha256"],"actual":sha(canonical(provenance)),"archive":info(archive),"matched":summary["matched_count"],"unmatched":summary["unmatched_count"]})
    need(sha(canonical(provenance))==PINS["short_provenance_sha256"],"exact R16 short import provenance")
    members=base.members(c,blob)
    need(len(members)==sum(kinds.values()) and all(x["kind"] in kinds for x in members),"exact typed native archive member population")
    member_rows=[]
    for x in members:
        if x["kind"]=="AA64-short-import":
            row=next(y for y in provenance["matched"] if y["output"]["index"]==x["index"])
            need(x["sha256"]==row["output"]["sha256"] and x["import"]==row["fields"]["dll"]+"!"+row["fields"]["import_name"],"short import parser consistency")
            member_rows.append({**x,"symbols":sorted(x["symbols"]),"external_symbols":sorted(x["external_symbols"]),"short_provenance":row})
        else:
            actual=inspect_coff_member(blob,x)
            member_rows.append({**x,"symbols":sorted(x["symbols"]),"external_symbols":sorted(x["external_symbols"]),**actual})
    found={}
    for name in sorted(required):
        hit=[x for x in member_rows if name in x["external_symbols"]]
        need(all(x["kind"]=="AA64-coff" for x in hit),"short import cannot define required Rust code")
        need(len(hit)==1 and hit[0]["defined_counts"].get(name)==1 and name in hit[0]["code_definitions"],"missing/ambiguous/non-executable exact Rust definition "+name)
        found[name]={"member":hit[0]["name"],"index":hit[0]["index"],"sha256":hit[0]["sha256"],**hit[0]["code_definitions"][name]}
    proof={"archive":info(archive),"graph":graph,"native_AA64_members":kinds["AA64-coff"],"short_import_members":kinds["AA64-short-import"],"total_archive_members":len(members),"short_provenance_sha256":sha(canonical(provenance)),"actual_staticlib_producer":compiler["final"],"actual_generated_producers":generated,"member_map_sha256":sha(canonical(member_rows)),"required_definitions":found,"build_argv":[str(x) for x in argv],"build_log_sha256":sha(raw(active/"cargo-build.log",4<<20)),"metadata_raw_sha256":sha(mdbytes)}
    stage("materialization-exact")
    write(evidence/"SecureMaterializationObserved.json",{"archive":proof["archive"],"notices_sha256":sha(notice),"provenance_sha256":sha(canonical(provenance)),"graph_sha256":graph["graph_sha256"],"graph_structure_sha256":sha(canonical(graph)),"member_map_sha256":proof["member_map_sha256"],"required_definitions_sha256":sha(canonical(found)),"counts":[kinds["AA64-coff"],kinds["AA64-short-import"],len(members),len(found)]})
    need(proof["archive"]==PINS["archive"] and len(blob)==PINS["archive"]["bytes"] and sha(blob)==PINS["archive"]["sha256"],"exact R16 raw archive bytes")
    need(len(notice)==PINS["notice_bytes"] and sha(notice)==PINS["notices_sha256"] and len(canonical(provenance))==PINS["provenance_bytes"] and sha(canonical(provenance))==PINS["short_provenance_sha256"],"exact R16 notices and provenance")
    need(graph["graph_sha256"]==PINS["graph_sha256"] and sha(canonical(graph))==PINS["graph_structure_sha256"] and graph["nodes"]==69 and graph["registry"]==65 and proof["member_map_sha256"]==PINS["member_map_sha256"] and sha(canonical(found))==PINS["required_definitions_sha256"] and len(found)==49 and (kinds["AA64-coff"],kinds["AA64-short-import"],len(members))==(799,1709,2508),"exact R16 structural and required definition identity")
    stable={k:v for k,v in compiler["final"].items() if k!="raw_invocation_sha256"}
    need(stable==PINS["actual_staticlib_stable"] and [{k:v for k,v in x.items() if k in ("path","archive_sha256")} for x in generated]==PINS["generated"],"exact R16 stable compiler and generated source identity")
    need(source(repo)==src and all(raw(source_dir/p,1<<20)==b for p,b in src.items()),"source drift")
    out=root/"validated-archive";out.mkdir(mode=0o700)
    archive_out=out/"libwang_secure_stock_runtime.a";shutil.copyfile(archive,archive_out)
    notice_out=out/"SecureArchiveNotices.txt";notice_out.write_bytes(notice)
    provenance_out=out/"SecureShortImportProvenance.json";write(provenance_out,provenance)
    need(info(archive_out)==PINS["archive"] and info(notice_out,4<<20)["sha256"]==PINS["notices_sha256"] and info(provenance_out,4<<20)["sha256"]==PINS["short_provenance_sha256"],"exact owned R16 archive and metadata copies")
    receipt={"format":"wang-win-arm64-secure-archive-materialization/1","prior_R16_run":PINS["run_id"],"prior_R16_attempt":PINS["attempt"],"prior_R16_commit":PINS["source_commit"],"prior_R16_receipt_sha256":R16_RECEIPT_SHA,"current_run":os.environ["GITHUB_RUN_ID"],"current_attempt":os.environ["GITHUB_RUN_ATTEMPT"],"current_candidate":os.environ["CANDIDATE"],"exact_prior_raw_archive":True,"build_passes":1,"archive":info(archive_out),"notices":info(notice_out,4<<20),"provenance":info(provenance_out,4<<20),"required_definitions_sha256":sha(canonical(found)),"member_map_sha256":proof["member_map_sha256"],"graph_sha256":graph["graph_sha256"],"source_preflight_sha256":preflight["source_inventory_sha256"],"source_hashes":PINS["source_hashes"],"lock_sha256":PINS["lock_sha256"],"tool_receipt_sha256":PINS["tool_receipt_sha256"],"ring_allowlist_sha256":PINS["allowlist_sha256"],"ring_roster_sha256":PINS["roster_sha256"],"actual_staticlib_producer":compiler["final"],"actual_generated_producers":generated,"registry_acquisition":acquisition,"actual_probe":cc_probe,"provider_release":False,"redistributionAuthorized":False,"executed_PE":False}
    receipt_out=out/"SecureArchiveMaterialization.json";write(receipt_out,receipt);need(info(receipt_out,128<<10)["bytes"]>0,"bounded materialization metadata")
    # Exact owned output only; preserve signed tools/packages for in-run link, discard compiled cache.
    shutil.rmtree(active)
    return {"repo":repo,"root":root,"evidence":evidence,"archive":archive_out,"notices":notice_out,"provenance":provenance_out,"receipt":receipt_out,"packages":packages,"packages_root":packages,"zigroot":zigroot,"zig":zig,"rust_prefix":prefix,"rustc":rustc,"current_root":current_root}
