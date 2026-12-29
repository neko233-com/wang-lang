#!/usr/bin/env python3
"""Adapt checked local package entries to the existing Wang-native API renderer."""
import argparse
import hashlib
from html.parser import HTMLParser
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import tempfile
import threading
import tomllib
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
OUTPUT = BUILD / "external-api-reference"
MAX_INVENTORY = 4 * 1024 * 1024
MAX_SOURCE = 1024 * 1024
MAX_ENTRIES = 4096
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_-]{0,127}\Z")
VERSION = re.compile(r"[A-Za-z0-9][A-Za-z0-9.+_-]{0,127}\Z")
KINDS = {"fn": "function", "class": "class", "struct": "struct", "enum": "enum", "interface": "interface"}
OUTPUTS = ("index.html", "en/index.html", "zh-CN/index.html", "search.json")


def pairs_unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def json_bytes(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n").encode()


def safe_path(path, *, exists=False):
    try:
        info = path.lstat()
    except FileNotFoundError:
        if exists:
            raise
        return
    if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400):
        raise ValueError("symlink/reparse path refused")


def bounded_read(path, cap):
    safe_path(path, exists=True)
    if not path.is_file():
        raise ValueError("expected regular file")
    with path.open("rb") as stream:
        data = stream.read(cap + 1)
    if len(data) > cap:
        raise ValueError("input file exceeds cap")
    return data


def project_entry(project):
    manifest = project / "wang.toml"
    raw = bounded_read(manifest, 65536)
    package = tomllib.loads(raw.decode())["package"]
    name, version, entry = package["name"], package["version"], package["entry"]
    if not isinstance(name, str) or not NAME.fullmatch(name) or not isinstance(version, str) or not VERSION.fullmatch(version):
        raise ValueError("unsupported package name/version")
    if not isinstance(entry, str) or len(entry.encode()) > 1024 or "\\" in entry or ":" in entry:
        raise ValueError("unsupported package entry path")
    relative = PurePosixPath(entry)
    if relative.is_absolute() or relative.suffix != ".wang" or any(part in ("..", ".") for part in relative.parts):
        raise ValueError("entry must stay within the explicitly selected package")
    path = project
    for part in relative.parts:
        path = path / part
        safe_path(path, exists=True)
    if not path.is_relative_to(project):
        raise ValueError("entry escapes project")
    return name, version, relative.as_posix(), path, raw


def capture_symbols(wang, project, env=None):
    # No shell, no install/update, no application execution. Bound the pipe
    # before JSON decoding and kill/reap only this owned compiler on timeout.
    proc = subprocess.Popen([str(wang), "symbols", ".", "--json"], cwd=project,
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
    received = []
    def collect():
        with proc.stdout as pipe:
            received.append(pipe.read(MAX_INVENTORY + 1))
    reader = threading.Thread(target=collect, daemon=True)
    reader.start()
    try:
        reader.join(60)
        if reader.is_alive() or not received or len(received[0]) > MAX_INVENTORY:
            raise ValueError("checked inventory exceeded time/output budget")
        if proc.wait(timeout=5) != 0:
            raise ValueError("wang symbols failed; check the selected package separately")
        data = json.loads(received[0], object_pairs_hook=pairs_unique)
        if data.get("format") != "wang-symbols/1" or data.get("ok") is not True or data.get("diagnostics"):
            raise ValueError("expected successful checked symbol inventory")
        return data
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        reader.join(5)


def inventory_for(wang, project):
    name, version, relative, path, manifest = project_entry(project)
    source = bounded_read(path, MAX_SOURCE)
    checked = capture_symbols(wang, project)
    if source != bounded_read(path, MAX_SOURCE) or manifest != bounded_read(project / "wang.toml", 65536):
        raise ValueError("package entry changed during checking")
    return project_declarations(name, version, relative, path, source, checked)


def project_declarations(name, version, relative, path, source, checked):
    modules = [m["id"] for m in checked["modules"] if Path(m["file"]).is_absolute() and Path(m["file"]).resolve() == path]
    if len(modules) != 1:
        raise ValueError("checked entry module identity mismatch")
    module = modules[0]
    declarations = []
    omitted_globals = 0
    for symbol in checked["symbols"]:
        qualified = symbol["qualified_name"]
        if not qualified.startswith(module + "::"):
            continue
        local = symbol["name"]
        if qualified != module + "::" + local.replace(".", "::"):
            raise ValueError("unexpected compiler qualified name")
        start, end = symbol["start"], symbol["end"]
        if type(start) is not int or type(end) is not int or not 0 <= start < end <= len(source):
            raise ValueError("invalid checked source span")
        # Omit global initializer contents entirely, even if publicly visible.
        if symbol["kind"] == "global":
            omitted_globals += 1
            continue
        kind = KINDS.get(symbol["kind"])
        if kind is None:
            raise ValueError("new checked declaration kind requires review")
        prefix = source[max(0, start-32):start].rsplit(b"\n", 1)[-1]
        modifier = re.search(rb"\b(pub|public)[ \t]+$", prefix) if b"//" not in prefix else None
        leaf = local.rsplit(".", 1)[-1]
        if not leaf or not (modifier or leaf[0].isupper()):
            continue
        span = source[start:end].decode()
        if not re.match(re.escape(symbol["kind"]) + r"\s+" + re.escape(leaf) + r"(?!\w)", span):
            raise ValueError("checked span does not begin with named declaration")
        signature = span if kind == "function" else span.split("{", 1)[0].rstrip()
        if modifier:
            signature = modifier.group(1).decode() + " " + signature
        if len(signature.encode()) > 8192:
            raise ValueError("declaration signature exceeds cap")
        public_kind = "method" if kind == "function" and "." in local else kind
        declarations.append({"id": name + "::" + public_kind + ":" + local, "name": local,
                             "kind": public_kind,
                             "signature": signature, "source": name + "/" + relative,
                             "span": {"start": start, "end": end}})
    types = {d["name"] for d in declarations if d["kind"] in ("class", "struct", "enum", "interface")}
    declarations = [d for d in declarations if "." not in d["name"] or d["name"].split(".", 1)[0] in types]
    return name, version, declarations, omitted_globals


def git_read(repo, args, cap=65536):
    env = {k:v for k,v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT="0")
    result = subprocess.run(["git", "--no-pager", "--no-optional-locks", "-C", str(repo), *args],
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=10, check=True, env=env).stdout
    if len(result) > cap:
        raise ValueError("Git provenance output exceeds cap")
    return result


def git_committed(repo, commit, relative, cap):
    # Exact path inside the committed tree, not revision syntax supplied by a
    # manifest. Bound object size before reading it.
    object_name = commit + ":" + relative
    size = int(git_read(repo, ["cat-file", "-s", object_name], 32))
    if not 0 < size <= cap:
        raise ValueError("committed file exceeds scope")
    data = git_read(repo, ["show", object_name], cap)
    if len(data) != size:
        raise ValueError("committed source size mismatch")
    return data


def locked_specs(owner, aliases):
    manifest = bounded_read(owner/"wang.toml", 65536)
    lock = bounded_read(owner/"wang.lock", MAX_SOURCE)
    owner_manifest = tomllib.loads(manifest.decode())
    owner_lock = tomllib.loads(lock.decode())
    rows = owner_lock.get("packages")
    if owner_lock.get("version") != 3 or not isinstance(rows, list) or len(rows) > MAX_ENTRIES:
        raise ValueError("lock-owner projection requires exact bounded v3 lock")
    index = {r["name"]: r for r in rows}
    if len(index) != len(rows) or len(set(aliases)) != len(aliases):
        raise ValueError("duplicate lock/selection identity")
    deps = owner_manifest.get("dependencies", {})
    result = []
    for alias in aliases:
        if not NAME.fullmatch(alias) or alias not in index or alias not in deps:
            raise ValueError("locked alias must be directly declared and exactly locked")
        locked = index[alias]
        declared = deps[alias].get("git_package", {})
        origin, subdir, commit = locked.get("git"), locked.get("subdir"), locked.get("commit")
        selector, named = locked.get("selector"), locked.get("tag")
        if (not isinstance(origin, str) or len(origin.encode()) > 1024
                or not isinstance(subdir, str) or len(subdir.encode()) > 1024
                or not isinstance(commit, str) or not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", commit)
                or selector not in ("branch", "tag") or not isinstance(named, str)
                or not named or len(named.encode()) > 256
                or any(c in named for c in "\r\n\x00")):
            raise ValueError("unsupported exact named child lock")
        url = urlsplit(origin)
        if url.scheme != "https" or not url.hostname or url.username is not None or url.password is not None or url.query or url.fragment:
            raise ValueError("locked projection currently admits explicit HTTPS Git origins without URL credentials")
        parts = PurePosixPath(subdir).parts
        if not parts or PurePosixPath(subdir).is_absolute() or any(p in (".", "..") or ":" in p or "\\" in p for p in parts) or subdir != "/".join(parts):
            raise ValueError("subdirectory must be canonical and nonescaping")
        if (declared.get("origin") != origin or declared.get("subdir") != subdir
                or declared.get(selector) != named or declared.get("tag" if selector == "branch" else "branch") is not None
                or "require" in declared):
            raise ValueError("locked child differs from explicit named manifest selection")
        result.append((alias, origin, subdir, commit, selector, named))
    return manifest, lock, result


def cached_child_entry(cache, checked, spec):
    alias, origin, subdir, commit, selector, named = spec
    cache_namespace = cache/"pkg"/"installed-v1"
    for part in (cache/"pkg", cache_namespace):
        safe_path(part, exists=True)
    roots = set()
    # Only compiler-returned absolute module paths are considered. Never scan
    # the cache, guess a repo from an alias, or use a basename/name match.
    for module in checked["modules"]:
        raw = Path(module["file"])
        if not raw.is_absolute() or not raw.is_relative_to(cache_namespace):
            continue
        parts = raw.relative_to(cache_namespace).parts
        if len(parts) < 3 or not re.fullmatch(r"[0-9a-f]{64}", parts[0]) or parts[1] != "repo":
            continue
        repo = cache_namespace/parts[0]/"repo"
        if not raw.is_relative_to(repo/subdir):
            continue
        path = cache_namespace
        for part in parts:
            if part in ("..", "."):
                raise ValueError("unexpected module path traversal")
            path = path/part
            safe_path(path, exists=True)
        roots.add(repo)
    candidates = []
    for repo in sorted(roots):
        head = git_read(repo, ["rev-parse", "--verify", "HEAD"]).decode().strip()
        remote = git_read(repo, ["config", "--local", "--no-includes", "--get-all", "remote.origin.url"]).decode().splitlines()
        if head != commit or remote != [origin]:
            continue
        top = Path(git_read(repo, ["rev-parse", "--show-toplevel"]).decode().strip()).resolve()
        expected_ref = "refs/heads/" + named if selector == "branch" else "refs/tags/" + named
        ref = git_read(repo, ["config", "--local", "--no-includes", "--get-all", "wang.install-full-ref"]).decode().splitlines()
        raw_ref = git_read(repo, ["config", "--local", "--no-includes", "--get-all", "wang.install-raw-ref"]).decode().splitlines()
        actual_ref = git_read(repo, ["rev-parse", "--verify", "refs/wang/install-selected"]).decode().strip()
        if top != repo or ref != [expected_ref] or raw_ref != [actual_ref]:
            raise ValueError("installed repo or named selector provenance mismatch")
        child = repo/subdir
        name, version, relative, entry, manifest = project_entry(child)
        # Verify that compiler's checked module is precisely the committed child
        # entry, and that the installed manifest/source match immutable Git.
        if not any(Path(m["file"]) == entry for m in checked["modules"]):
            continue
        if manifest != git_committed(repo, commit, subdir+"/wang.toml", 65536):
            raise ValueError("installed child manifest differs from locked commit")
        source = bounded_read(entry, MAX_SOURCE)
        if source != git_committed(repo, commit, subdir+"/"+relative, MAX_SOURCE):
            raise ValueError("installed child entry differs from locked commit")
        candidates.append((name, version, relative, entry, source, manifest))
    if len(candidates) != 1:
        raise ValueError("missing or ambiguous exact checked child entry for alias " + alias)
    return candidates[0]


def locked_inventories(wang, owner, aliases, cache):
    owner = owner.resolve(strict=True)
    cache = cache.resolve(strict=True)
    manifest, lock, specs = locked_specs(owner, aliases)
    env = dict(os.environ, WANG_HOME=str(cache))
    first = capture_symbols(wang, owner, env)
    before = [cached_child_entry(cache, first, spec) for spec in specs]
    # Check the selected committed source before and after a second lock-owner
    # query. No compiler build, installed cache mutation or lock publication.
    second = capture_symbols(wang, owner, env)
    after = [cached_child_entry(cache, second, spec) for spec in specs]
    if before != after or (manifest, lock, specs) != locked_specs(owner, aliases):
        raise ValueError("locked owner or committed entry changed between checks")
    inventories = []
    provenance = []
    for spec, checked_entry in zip(specs, after):
        name, version, relative, entry, source, child_manifest = checked_entry
        alias, origin, subdir, commit, selector, named = spec
        inventories.append(project_declarations(name, version, relative, entry, source, second))
        provenance.append({"package": name, "alias": alias, "origin": origin,
                           "subdir": subdir, "commit": commit, "selector": selector, "named": named,
                           "lockSha256": hashlib.sha256(lock).hexdigest(),
                           "entrySha256": hashlib.sha256(source).hexdigest(),
                           "manifestSha256": hashlib.sha256(child_manifest).hexdigest()})
    return inventories, sorted(provenance, key=lambda row: row["alias"])


def assemble(wang, projects, metadata_path, *, lock_owner=None, locked_aliases=(), cache_root=None):
    if not 1 <= len(projects)+len(locked_aliases) <= 16:
        raise ValueError("choose 1–16 explicit package entries")
    if bool(locked_aliases) != bool(lock_owner) or bool(lock_owner) != bool(cache_root):
        raise ValueError("locked projection requires lock-owner, locked-alias and cache-root together")
    packages = {}
    entries = []
    omitted = 0
    inventories = [inventory_for(wang, project.resolve(strict=True)) for project in projects]
    provenance = []
    if locked_aliases:
        locked, provenance = locked_inventories(wang, lock_owner, locked_aliases, cache_root)
        inventories.extend(locked)
    for name, version, declarations, count in inventories:
        if name in packages:
            raise ValueError("duplicate package name; select one exact source per package")
        packages[name] = version
        entries.extend(declarations)
        omitted += count
    entries.sort(key=lambda e: e["id"])
    ids = {e["id"] for e in entries}
    if not 1 <= len(entries) <= MAX_ENTRIES or len(ids) != len(entries):
        raise ValueError("empty, duplicate/overloaded identity or excessive inventory")
    metadata = {"format": "wang-api-metadata/1", "entries": []}
    if metadata_path:
        metadata = json.loads(bounded_read(metadata_path, MAX_SOURCE), object_pairs_hook=pairs_unique)
    if metadata.get("format") != "wang-api-metadata/1" or not isinstance(metadata.get("entries"), list):
        raise ValueError("wrong metadata format")
    seen = set()
    for row in metadata["entries"]:
        key = row["id"]
        if key not in ids or key in seen or set(row) != {"id", "en", "zh-CN"}:
            raise ValueError("unknown/duplicate/invalid metadata identity")
        seen.add(key)
        for locale in ("en", "zh-CN"):
            prose = row[locale]
            if set(prose) != {"summary", "details"} or any(not isinstance(text, str) or not text.strip() for text in prose.values()):
                raise ValueError("metadata requires complete reviewed bilingual prose")
    metadata["entries"].sort(key=lambda e: e["id"])
    inventory = {"format": "wang-api-inventory/1", "version": "external entry snapshot: " + ", ".join(k+"@"+v for k,v in sorted(packages.items())),
                 "coverage": "compiler", "entries": entries}
    if provenance:
        inventory["lockedProvenance"] = provenance
    if len(json_bytes(inventory)) > MAX_SOURCE or len(json_bytes(metadata)) > MAX_SOURCE:
        raise ValueError("renderer input exceeds 1 MiB")
    return inventory, metadata, omitted


class PageAnchors(HTMLParser):
    def __init__(self):
        super().__init__()
        self.anchors = []
    def handle_starttag(self, tag, attrs):
        if tag == "article":
            self.anchors.append(dict(attrs)["id"])


def validate_outputs(staging, inventory, metadata):
    outputs = {name: bounded_read(staging / name, MAX_INVENTORY) for name in OUTPUTS}
    search = json.loads(outputs["search.json"], object_pairs_hook=pairs_unique)
    entries = inventory["entries"]
    rows = search["entries"]
    curated = {e["id"] for e in metadata["entries"]}
    if len(rows) != len(entries):
        raise ValueError("renderer count mismatch")
    anchors = []
    for row, expected in zip(rows, entries):
        if any(row[k] != expected[k] for k in ("id", "name", "kind", "signature", "source", "span")):
            raise ValueError("renderer signature/source mismatch")
        anchor = "api-" + hashlib.sha256(row["id"].encode()).hexdigest()
        anchors.append(anchor)
        if row["enHref"] != "en/#" + anchor or row["zhCNHref"] != "zh-CN/#" + anchor or row["semanticMetadata"] != (row["id"] in curated):
            raise ValueError("renderer metadata/anchor mismatch")
    for locale in ("en", "zh-CN"):
        parser = PageAnchors()
        parser.feed(outputs[locale + "/index.html"].decode())
        if parser.anchors != anchors:
            raise ValueError("HTML article anchor order mismatch")
    if search["translationCoverage"]["translatedCount"] != len(curated):
        raise ValueError("renderer coverage mismatch")
    return outputs


def render(wang, inventory, metadata, profile, check):
    if not NAME.fullmatch(profile):
        raise ValueError("expected safe output profile name")
    out = OUTPUT / profile
    paths = [BUILD, OUTPUT, out, out/"en", out/"zh-CN", *(out/f for f in (*OUTPUTS, "inventory.json"))]
    for path in paths:
        safe_path(path)
    BUILD.mkdir(exist_ok=True)
    # Renderer writes only an owned temporary staging directory. Existing output
    # is never opened for writes and no project checkout is modified.
    with tempfile.TemporaryDirectory(prefix=".external-api-", dir=BUILD) as scratch:
        stage = Path(scratch)
        meta = stage / "Metadata.json"
        meta.write_bytes(json_bytes(metadata))
        subprocess.run([str(wang), "script", "--input", "docs/api/Render.script.wang", "--", "-",
                        meta.relative_to(ROOT).as_posix(), stage.relative_to(ROOT).as_posix(), "preview"],
                       input=json_bytes(inventory), cwd=ROOT, timeout=120, check=True)
        outputs = validate_outputs(stage, inventory, metadata)
    outputs["inventory.json"] = json_bytes(inventory)
    for relative, payload in outputs.items():
        target = out / relative
        if check:
            if bounded_read(target, MAX_INVENTORY) != payload:
                raise ValueError("stale local reference: " + relative)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.NamedTemporaryFile(dir=target.parent, prefix=".api-", delete=False) as tmp:
                temporary = Path(tmp.name)
                try:
                    tmp.write(payload)
                    tmp.close()
                    temporary.replace(target)
                finally:
                    temporary.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wang", required=True, type=Path)
    parser.add_argument("--project", default=[], action="append", type=Path, help="explicit local package root; repeat for independently checked packages")
    parser.add_argument("--lock-owner", type=Path, help="explicit exact v3 lock-owning checked application")
    parser.add_argument("--locked-alias", default=[], action="append", help="direct named Git child alias in owner manifest; repeat")
    parser.add_argument("--cache-root", type=Path, help="explicit configured WANG_HOME for lock owner; no acquisition")
    parser.add_argument("--metadata", type=Path, help="optional separate reviewed bilingual metadata")
    parser.add_argument("--profile", required=True, help="unique ignored local output profile name")
    parser.add_argument("--check", action="store_true", help="exact output comparison; no persistent output writes")
    args = parser.parse_args()
    compiler = args.wang.resolve(strict=True)
    inventory, metadata, omitted = assemble(compiler, args.project, args.metadata, lock_owner=args.lock_owner,
                                             locked_aliases=args.locked_alias, cache_root=args.cache_root)
    render(compiler, inventory, metadata, args.profile, args.check)
    print(json.dumps({"entries": len(inventory["entries"]), "curated": len(metadata["entries"]),
                      "structuralOnly": len(inventory["entries"])-len(metadata["entries"]),
                      "omittedGlobalDeclarations": omitted}, sort_keys=True))


if __name__ == "__main__":
    main()
