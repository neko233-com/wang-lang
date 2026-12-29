#!/usr/bin/env python3
"""Portable, targeted UTF-8 acceptance against the existing Windows corpus."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/wang-cli/tests/support/Utf8StringUnits.wang"
WINDOWS_RECEIPT = ROOT / "crates/wang-cli/tests/utf8_byte_offsets.rs"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def digest_file(path):
    h=hashlib.sha256()
    with path.open("rb") as f:
        for buf in iter(lambda:f.read(1<<20),b""): h.update(buf)
    return h.hexdigest()


def existing_golden():
    # Reuse the existing independent Rust golden rather than maintaining two
    # copies. Parse only the small literal concat, never execute Rust text.
    text = WINDOWS_RECEIPT.read_text()
    block = text.split("const GOOD: &str = concat!(\n", 1)[1].split("\n);", 1)[0]
    pieces = []
    for line in block.splitlines():
        match = re.fullmatch(r'\s*"((?:\\.|[^"\\])*)",\s*', line)
        require(match is not None, "UTF-8 golden changed literal format")
        body = match[1]
        def escape(m):
            token = m[0]
            if token.startswith("\\u{"):
                return chr(int(token[3:-1], 16))
            table = {"\\n": "\n", "\\0": "\0", '\\"': '"', "\\\\": "\\"}
            require(token in table, "unknown Rust golden escape")
            return table[token]
        pieces.append(re.sub(r"\\u\{[0-9a-fA-F]+\}|\\.", escape, body))
    return "".join(pieces).encode("utf-8")


def check_bytes(name, actual, expected):
    if actual != expected:
        common = min(len(actual), len(expected))
        first = next((i for i in range(common) if actual[i] != expected[i]), common)
        raise RuntimeError(
            f"{name}: first differing byte {first}; actual {actual[first:first+8].hex()}, "
            f"expected {expected[first:first+8].hex()}, lengths {len(actual)}/{len(expected)}"
        )


def run(argv, cwd, env, limit=30):
    # Only POSIX hosts in this portable harness; Windows uses the existing
    # exact Job Object receipt. Never signal a process group we did not start.
    with subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True) as proc:
        try:
            out, err = proc.communicate(timeout=limit)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.communicate()
            raise RuntimeError("owned command timed out: " + str(argv[1:3]))
        require(len(out) + len(err) <= 1 << 20, "unexpected oversized corpus output")
        return proc.returncode, out, err


def negative_cases():
    rows = []
    for hex_data, at in [("80", 0), ("61c080", 1), ("00e08080", 1),
                         ("61cc81eda080", 3), ("61f4908080", 1),
                         ("6162e2827880", 2), ("00f09f98", 1),
                         ("6161616161616161616161ff", 11)]:
        for mode, data in [("bytes", hex_data), ("view", "78" + hex_data)]:
            rows.append(([mode, data], f"bytes.as_string: invalid UTF-8 at byte {at}"))
    rows.extend([(["cut-tail"], "bytes.as_string: invalid UTF-8 at byte 3"),
                 (["cut-head"], "bytes.as_string: invalid UTF-8 at byte 0"),
                 (["negative-start"], "substr start and length must be non-negative"),
                 (["negative-length"], "substr start and length must be non-negative"),
                 (["past-end"], "substr start is out of bounds"),
                 (["past-bytes"], "out of bounds"),
                 (["reversed-view"], "out of bounds")])
    return rows


def make_wbc_suite(source, cases):
    # Preserve all body logic and execute the same parameterized entry using
    # test runner supplied values; no test-only implementation of text APIs.
    old = "fn main() {\n    const args = Os.Args();"
    require(source.count(old) == 1, "corpus entry seam changed")
    out = source.replace(old, "fn RunCorpus(args: List<string>) {")
    for i, (args, _) in enumerate([([], "")] + cases):
        out += "\n@Test\nfn Corpus%02d() { const args: List<string> = List.New();" % i
        for arg in args:
            out += " args.Push(" + json.dumps(arg) + ");"
        out += " RunCorpus(args); }\n"
    return out


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler", type=Path, required=True)
    p.add_argument("--compiler-sha256", required=True)
    args=p.parse_args()
    require(os.name == "posix", "use the existing Windows Job Object test on Windows")
    cli = args.compiler.resolve(strict=True)
    require(digest_file(cli) == args.compiler_sha256, "compiler SHA mismatch")
    golden = existing_golden()
    source_bytes = SOURCE.read_bytes()
    source = SOURCE.read_text()
    cases = negative_cases()
    with tempfile.TemporaryDirectory(prefix="wang-utf8-corpus-") as tmp:
        work=Path(tmp).resolve()
        (work/"Main.wang").write_bytes(source_bytes)
        env=os.environ.copy(); env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        env.pop("WANG_GIT_TRANSPORT", None)
        status,out,err=run([str(cli),"check","Main.wang"],work,env)
        require(status==0,f"strict corpus check: {err.decode(errors='replace')}")
        status,out,err=run([str(cli),"build","Main.wang","--no-plugins","-o","native"],work,env,60)
        require(status==0,f"native build: {err.decode(errors='replace')}")
        pack=json.loads((work/"native/wang.pack.json").read_text())
        require(pack["target"]=="bin-aot","expected native AOT package")
        exe=(work/"native"/pack["retention"]["image"]["file"]).resolve(strict=True)
        require(exe.parent==work/"native" and exe.is_file(),"invalid native image path")
        for backend, prefix in [("source VM",[str(cli),"run","Main.wang","--"]),("native",[str(exe)])]:
            code,out,err=run(prefix,work,env)
            require(code==0 and not err,f"{backend}: positive exit {code}, {err[:300]!r}")
            check_bytes(backend,out,golden)
            for inputs, message in cases:
                code,out,err=run(prefix+inputs,work,env)
                require(code==1 and not out and message in err.decode("utf-8"),
                        f"{backend} {inputs}: expected {message!r}; exit={code}, output={out[:100]!r}, error={err[:400]!r}")
            print(f"{backend}: exact positive and {len(cases)} rejection cases PASS",flush=True)
        (work/"Corpus.test.wang").write_text(make_wbc_suite(source,cases),encoding="utf-8")
        code,out,err=run([str(cli),"test","Corpus.test.wang","--strict","--wbc","--wbc-timeout-ms","5000","--result-json","-j","1"],work,env,90)
        require(code==1,f"WBC expected negative tests exit 1; got {code}, {err[:400]!r}")
        result=json.loads(out)
        require(result["format"]=="wang-tests-result/1" and result["counts"]["passed"]==1 and
                result["counts"]["failed"]==len(cases) and result["counts"]["unsupported"]==0,
                f"WBC exact executed case count mismatch: {result['counts']}")
        results=result["files"][0]["cases"]
        require(len(results)==len(cases)+1,"WBC case identity mismatch")
        for i,row in enumerate(results):
            name=f"Corpus{i:02d}"
            require(row["name"]==name,"unexpected WBC case: "+row["name"])
            if i==0:
                require(row["status"]=="pass","WBC positive failed")
                check_bytes("WBC",row["output"].encode("utf-8"),golden)
            else:
                message=cases[i-1][1]
                error=row["output"]+"\n"+json.dumps(row["diagnostics"],ensure_ascii=False)
                require(row["status"]=="fail" and message in error and "unexpected continuation" not in error,
                        f"WBC {name} expected {message!r}: {error[:600]}")
        print(f"WBC: exact positive and {len(cases)} rejection cases PASS",flush=True)
    require(digest_file(cli)==args.compiler_sha256,"compiler changed during proof")
    print(f"golden {len(golden)} bytes SHA-256 {digest(golden)}; corpus SHA-256 {digest(source_bytes)}")


if __name__=="__main__":
    main()
