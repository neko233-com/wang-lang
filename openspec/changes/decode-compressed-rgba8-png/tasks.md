## Windows validation pending

- [x] Validate the scoped OpenSpec delta.
- [x] Verify .NET fixed and dynamic compressed fixtures on the Windows Wang VM, exact RGBA/alpha, byte and work bounds, and no partial output on length, integrity or filter failure.
- [x] Rerun the two focused stored PNG controls; keep native and platform verification separate.
- [x] Exercise both restricted source projects under `tests/fixtures/png-compressed-policy`: legacy works while explicitly denying zlib, compressed default rejects zlib, and compressed `--profile with_zlib` works.


Canonical source-policy migration (current source check only): the same
restricted fixtures use exact `package:Png`, `package:PngCompressed`,
`package:Zlib`, `package:Binary` and `package:Checksum` as applicable.
The legacy stored PNG fixture retains both package denies; compressed
default still refuses the transitive Zlib import, while `with_zlib` and
the stored fixture pass strict ownership. No additional Windows
execution or native artifact validation is implied.
