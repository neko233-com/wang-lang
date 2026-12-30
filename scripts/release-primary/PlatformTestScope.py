#!/usr/bin/env python3
# Exact reviewed non-primary integration harness declarations, not a general cfg interpreter.
import argparse, hashlib, json, pathlib, re, subprocess

parser=argparse.ArgumentParser()
parser.add_argument("manifest",type=pathlib.Path)
parser.add_argument("metadata",type=pathlib.Path)
parser.add_argument("lane",choices=["mac-arm64","windows-x64","windows-arm64","linux-x64"])
parser.add_argument("--package")
args=parser.parse_args()
root=pathlib.Path.cwd().resolve()
scope=json.loads(args.manifest.read_text())
assert set(scope)=={"schema","rows"} and scope["schema"]=="wang-release-platform-test-scope/1"
meta=json.loads(args.metadata.read_text())
targets={}
for package in meta["packages"]:
    for target in package["targets"]:
        if target["kind"]!=["test"]: continue
        path=pathlib.Path(target["src_path"]).resolve(strict=True)
        rel=path.relative_to(root).as_posix()
        key=(package["name"],target["name"])
        assert key not in targets and re.fullmatch(r"[A-Za-z0-9_-]+",key[0]) and re.fullmatch(r"[A-Za-z0-9_-]+",key[1])
        targets[key]=rel
paths={v:k for k,v in targets.items()}
assert len(paths)==len(targets)
rows={}
for row in scope["rows"]:
    assert set(row)=={"path","sha256","cfg","lane","features"}
    rel=row["path"]; assert rel in paths and rel not in rows
    assert row["lane"] in ("windows-x64","windows-arm64","linux-x64")
    assert row["features"] in ([],["win64-stock-deadline-native"])
    path=root/rel
    assert path.is_file() and not path.is_symlink()
    b=path.read_bytes()
    assert hashlib.sha256(b).hexdigest()==row["sha256"]
    assert row["cfg"].encode() in b[:1024]
    rows[rel]=row
if args.lane=="mac-arm64":
    # Print exact N/A harnesses for the current package only; unknown zero still fails.
    assert args.package
    for rel,row in sorted(rows.items()):
        package,target=paths[rel]
        if package==args.package: print(target)
else:
    assert args.package is None
    for rel,row in sorted(rows.items()):
        if row["lane"]==args.lane:
            package,target=paths[rel]
            print(json.dumps({"package":package,"target":target,**row},separators=(",",":")))
