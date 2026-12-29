#!/usr/bin/env python3
"""Verify a frozen Wang CLI's local module identities and native pruning.

No network, Cargo or user project writes. This is a local graph execution gate;
named HTTPS acquisition/lock convergence requires the separate real HTTPS gate.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def digest_file(path: Path) -> str:
    h=hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda:stream.read(1024*1024),b""):
            h.update(block)
    return h.hexdigest()


def put(path: Path, data: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data.encode("utf-8"))


IMPORTS = '''import left as terrain;
import right;
import "minstd.wang" as weights;
import minstd as rng;
'''
BODY = '''const seed: int64 = terrain.weight() + right.weight() + weights.bonus();
AssertEq(seed,16);
AssertEq(rng.step(1),48271);
'''
DEPS = """[dependencies]
left={path='vendor/left'}
right={path='vendor/right'}
"""
PROFILE = '''[modules]
allow=["Io","AssertEq","left","right","rules","minstd"]
[modules.profiles.blocked]
allow=["Io","AssertEq","left","right","rules","minstd"]
deny=["minstd"]
'''
LOCK = "version = 1\n"
RIGHT_LOCK = "version = 1\n# independent selection\n"


def package(root: Path, name: str, deps: str, source: str) -> None:
    put(root / "wang.toml", f"[package]\nname='{name}'\nversion='0.1.0'\nentry='Main.wang'\n{deps}")
    put(root / "Main.wang", source)


def fixture(base: Path) -> Path:
    app = base / "app"
    package(app, "terrain-tool", DEPS + PROFILE, IMPORTS + "fn main() {\n" + BODY + "Io.Println(16);\n}")
    put(app / "Graph.test.wang", IMPORTS + "@Test fn ExactNominalGraph() {\n" + BODY + "}")
    put(app / "wang.lock", LOCK)
    put(app / "minstd.wang", "pub fn bonus() -> int64 { return 4; }\n")
    package(app / "vendor/left", "theme", "[dependencies]\nrules={path='rules'}\n",
            "import rules;\npub fn weight() -> int64 { return rules.weight(); }\n")
    package(app / "vendor/left/rules", "rules", "", "pub fn weight() -> int64 { return 3; }\n")
    package(app / "vendor/right", "theme", "", "pub fn weight() -> int64 { return 9; }\n")
    put(app / "vendor/right/wang.lock", RIGHT_LOCK)
    package(base / "outside", "outside", "", "pub fn weight() -> int64 { return 13; }\n")
    return app


def snapshot(root: Path) -> dict[str, str]:
    return {p.relative_to(root).as_posix(): digest(p.read_bytes())
            for p in sorted(root.rglob("*")) if p.is_file()}


def run(argv: list[str], cwd: Path, env: dict[str, str], expect: int = 0, timeout: int = 45) -> tuple[str, str]:
    p = subprocess.run(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                       encoding="utf-8", errors="strict", timeout=timeout)
    if p.returncode != expect:
        raise RuntimeError(f"{argv[1:]} returned {p.returncode}, expected {expect}: {p.stdout[-3000:]} {p.stderr[-3000:]}")
    return p.stdout, p.stderr


def expected_graph(doc: dict) -> None:
    assert doc["format"] == "wang-package-graph/portable-1" and doc["ok"], doc
    graph = doc["graph"]
    packages = {r["root"]: (r["name"],r["version"],r["lock_sha256"]) for r in graph["packages"]}
    assert packages == {
        ".": ("terrain-tool","0.1.0",digest(LOCK.encode())),
        "vendor/left": ("theme","0.1.0",None),
        "vendor/left/rules": ("rules","0.1.0",None),
        "vendor/right": ("theme","0.1.0",digest(RIGHT_LOCK.encode())),
    }, packages
    def local(root: str, file: str = "Main.wang") -> dict:
        return {"kind":"local","root":root,"file":file}
    app = local(".")
    left, right, rules = local("vendor/left"), local("vendor/right"), local("vendor/left/rules")
    embedded = {"kind":"embedded","file":"minstd.wang"}
    actual = {json.dumps(r["identity"],sort_keys=True):
              {i["alias"]:(i["kind"],i["target"]) for i in r["imports"]}
              for r in graph["modules"]}
    expected = [(app,{"terrain":("package",left),"right":("package",right),
                      "weights":("relative",local(".","minstd.wang")),"rng":("package",embedded)}),
                (local(".","minstd.wang"),{}),(left,{"rules":("package",rules)}),
                (right,{}),(rules,{}),(embedded,{})]
    assert graph["entry"] == app
    assert actual == {json.dumps(k,sort_keys=True):v for k,v in expected}, actual
    edges = {(json.dumps(r["from"],sort_keys=True),r["declared"],json.dumps(r["to"],sort_keys=True))
             for r in graph["package_edges"]}
    assert edges == {(json.dumps(u,sort_keys=True),name,json.dumps(v,sort_keys=True))
                     for u,name,v in [(app,"left",left),(app,"right",right),
                                      (app,"minstd",embedded),(left,"rules",rules)]}, edges


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    a = p.parse_args()
    cli = a.compiler.resolve(strict=True)
    assert digest_file(cli) == a.compiler_sha256, "compiler SHA mismatch"
    windows = platform.system() == "Windows"
    receipt = {"format":"wang-module-graph-candidate/1","compilerSha256":a.compiler_sha256,
               "system":platform.system(),"machine":platform.machine(),"checks":[]}
    with tempfile.TemporaryDirectory(prefix="wang-module-graph-") as tmp:
        work = Path(tmp).resolve()
        first, second = fixture(work/"one"), fixture(work/"two")
        original = snapshot(first.parent)
        assert snapshot(second.parent) == original
        env = os.environ.copy()
        home=work/"home"; home.mkdir()
        scratch=work/"temp"; scratch.mkdir()
        env.update({"WANG_HOME":str(home),"TMPDIR":str(scratch),"TEMP":str(scratch),"TMP":str(scratch),
                    "GIT_ALLOW_PROTOCOL":"none","GIT_TERMINAL_PROMPT":"0","WANG_SANDBOX":str(work)})
        env.pop("WANG_GIT_TRANSPORT",None)
        def wang(args: list[str], cwd: Path=first, expect: int=0) -> tuple[str,str]:
            return run([str(cli),*args],cwd,env,expect)
        graph = wang(["package-graph",".","--portable","--json"])[0]
        expected_graph(json.loads(graph))
        assert wang(["package-graph",".","--portable","--json"],second)[0] == graph
        assert snapshot(first.parent)==snapshot(second.parent)==original
        receipt["portableGraphSha256"]=digest(graph.encode())
        receipt["checks"].append("exact relocation-stable graph and separate same-name identities")
        wang(["check","--ownership","."])
        assert wang(["run","."])[0].strip()=="16"
        for mode in ("VM","WBC"):
            flags=[] if mode=="VM" else ["--wbc","--wbc-timeout-ms","5000"]
            doc=json.loads(wang(["test","Graph.test.wang","--strict","--result-json","-j","1",*flags])[0])
            assert doc["counts"]=={"files":1,"passed":1,"failed":0,"skipped":0,"unsupported":0,"total":1},doc
            receipt["checks"].append(mode+" exact imported nominal graph")
        out=work/"native"
        wang(["build-bin",".","--no-plugins","-o",str(out)])
        binary=out/("terrain-tool.exe" if windows else "terrain-tool")
        assert run([str(binary)],out,env)[0].strip()=="16"
        receipt["checks"].append("native exact imported nominal graph")
        denied=wang(["check",".","--profile","blocked"],expect=1)
        assert "E_MODULE_DENIED" in "".join(denied),denied
        receipt["checks"].append("profile denies actual builtin")
        rejected=work/"alias-rejected"
        error=wang(["build-bin",".","--no-plugins","-o",str(rejected),"--prune=pkg:terrain"],expect=1)
        assert "directly imported external source package" in "".join(error),error
        assert not rejected.exists() or not list(rejected.iterdir())
        receipt["checks"].append("alias cannot select native package pruning")
        # Only this private fixture revision is changed. Import left and right
        # to retain graph identity but make left unreachable at native entry.
        put(second/"Main.wang",IMPORTS+"fn main() { Io.Println(right.weight()+weights.bonus()); }")
        pruned=work/"pruned"
        wang(["build-bin",".","--no-plugins","-o",str(pruned),"--prune=pkg:left"],second)
        binary=pruned/("terrain-tool.exe" if windows else "terrain-tool")
        assert run([str(binary)],pruned,env)[0].strip()=="13"
        manifest=json.loads((pruned/"wang.pack.json").read_text(encoding="utf-8"))
        report=manifest["retention"]
        assert report["requested_pruning"]==["pkg:left"]
        rows=report["modules"]; root=rows[manifest["entry_module"]]
        ids=dict(root["packages"])
        assert ids["left"]!=ids["right"]
        assert rows[ids["left"]]["excluded"] and not rows[ids["right"]]["excluded"]
        receipt["checks"].append("native exact direct package pruning preserves same-name peer")
        put(second/"wang.toml",(second/"wang.toml").read_text(encoding="utf-8").replace(
            "right={path='vendor/right'}","right={path='vendor/right'}\noutside={path='../outside'}"))
        put(second/"Main.wang",IMPORTS+"import outside;\nfn main() { Io.Println(outside.weight()); }")
        escaped=json.loads(wang(["package-graph",".","--portable","--json"],second,expect=1)[0])
        assert not escaped["ok"] and escaped["graph"] is None
        assert escaped["diagnostics"] and all(d["message"]=="could not load a local source or dependency"
                                               for d in escaped["diagnostics"]),escaped
        assert "../outside" not in json.dumps(escaped)
        receipt["checks"].append("portable graph rejects outside root without leaking path")
        assert snapshot(first.parent)==original, "checked fixture modified"
    assert digest_file(cli)==a.compiler_sha256,"compiler changed during proof"
    receipt["passed"]=len(receipt["checks"])
    print(json.dumps(receipt,sort_keys=True))
if __name__=="__main__":
    main()
