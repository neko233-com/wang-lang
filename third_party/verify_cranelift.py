#!/usr/bin/env python3
"""Offline source-custody verifier for the two vendored upstream crates.
No downloads, compilation, global Cargo access, or file mutation.
Run at third_party/verify_cranelift.py in the future integrated checkout.
"""
import hashlib,json,pathlib,tomllib
P=pathlib.Path
base=P(__file__).resolve().parent
root=base.parent
m=json.loads((base/"CRANELIFT-PROVENANCE.json").read_text())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
assert m["format"]=="wang-vendored-cranelift-source/1"
assert sha(base/"CRANELIFT-FINAL-FRAME.patch")==m["upstream_patch_sha256"]
assert set(m["packages"])=={"cranelift-codegen","cranelift-codegen-meta"}
total=0
for name,pkg in m["packages"].items():
 assert pkg["version"]=="0.138.1" and pkg["license"]=="Apache-2.0 WITH LLVM-exception"
 assert pkg["path"]==f"third_party/{name}"
 checkout=base/name
 assert checkout.is_dir() and not checkout.is_symlink()
 rows=pkg["files"]
 for rel,row in rows.items():
  path=P(rel);assert not path.is_absolute() and all(x not in (".","..") for x in path.parts)
  assert all(not (checkout/P(*path.parts[:i])).is_symlink() for i in range(1,len(path.parts)+1))
  actual=checkout/path
  assert actual.is_file() and actual.stat().st_size==row["bytes"] and sha(actual)==row["vendored_sha256"],(name,rel,"source bytes")
  assert (row["vendored_sha256"]!=row["upstream_sha256"])==(rel in pkg["modified_files"])
  total+=1
 assert {str(x.relative_to(checkout)) for x in checkout.rglob("*") if x.is_file() or x.is_symlink()}==set(rows)
 assert sha(checkout/"LICENSE")==pkg["license_sha256"]
assert total==270
# The current root lock may evolve in unrelated packages. Check that the
# two vendored path rows remain exact, and never silently resolve the
# two crates back to a registry source.
lock=tomllib.loads((root/"Cargo.lock").read_text())["package"]
for name in m["packages"]:
 rows=[x for x in lock if x["name"]==name]
 assert len(rows)==1 and rows[0]["version"]=="0.138.1" and "source" not in rows[0] and "checksum" not in rows[0]
print("Verified 270 exact Cranelift source members, original license, reviewed patch and two exact local lock rows.")
