#!/usr/bin/env python3
"""Maintainer-only signed MSYS2 ARM64 input custody; no compiler/link/PE execution."""
import hashlib
import json
import os
import pathlib
import re
import ssl
import stat
import subprocess
import sys
import tarfile
import urllib.error
import urllib.request

P = pathlib.Path
KEY_COMMIT = "d3ca882336e9c7ee6d2d81d03d732d5aa87406aa"
KEY_URL = "https://raw.githubusercontent.com/msys2/MSYS2-keyring/" + KEY_COMMIT + "/msys2.gpg"
KEY_BYTES = 40719
KEY_SHA = "812888b88f6424bab5718993eac7f7672dc20f2c31680da80ca5f604c8e998ef"
KEY_GIT = "9e93fa767ea51e942a2e8a5760c5fa5d29ac8d2f"
ROOTS = {
    "D55E7A6D7CE9BA1587C0ACACF40D263ECA25678A",
    "6E8FEAFF9644F54EED90EEA0790AE56A1D3CFDDC",
    "69985C5EB351011C78DF7F6D755B8182ACD22879",
}
PACKAGERS = {
    "87771331B3F1FF5263856A6D974C8BE49078F532",
    "5F944B027F7FE2091985AA2EFA11531AA0AA7F57",
}
SIGNER_PRIMARY = {p: p for p in PACKAGERS}
SIGNER_PRIMARY["4A6129F4E4B84AE46ED7F635628F528CF3053E04"] = "87771331B3F1FF5263856A6D974C8BE49078F532"
SERVER = "https://repo.msys2.org/mingw/clangarm64/"
PKGS = (
    ("crt", "mingw-w64-clang-aarch64-crt", "14.0.0.r861.g1ab7bf398-1",
     "00b00f9d648a7489830bf9d35392e248e1c6e8c3efd52ca146081b5f963f6133", 5000000,
     "52307924312/job/161770895673", "spdx:ZPL-2.1"),
    ("headers", "mingw-w64-clang-aarch64-headers", "14.0.0.r861.g1ab7bf398-1",
     "b606ff42edcf74181bc22e373f3850b4e80830ed2513c9acdd8f3e513cdfd161", 12000000,
     "52304930080/job/161760779221", "spdx:ZPL-2.1 AND LGPL-2.1-or-later"),
    ("compiler-rt", "mingw-w64-clang-aarch64-compiler-rt", "23.1.8-2",
     "09244fc516f19bde607f4c9a0da218cf27bbe12bc40ac498fbb5d54104d0dea5", 1000000,
     "52422038545/job/162160142682", "spdx:Apache-2.0 WITH LLVM-exception"),
)
# Exact public version recipes at the published build timestamps. Require the
# authenticated .BUILDINFO hash before treating raw license spelling as reviewed.
RECIPES = {
    "crt": {"ref": "7c985ce9bb1cfe1104d8d22294aa2b4ded02c19b",
            "path": "mingw-w64-crt/PKGBUILD", "git": "1040c463f6f70ba79ccce07779531b7efa131a61",
            "sha256": "8ad10d6461827113d4639b201220cff219c1ecb686ff8fcdeeeff4d7cb29d766"},
    "headers": {"ref": "7c985ce9bb1cfe1104d8d22294aa2b4ded02c19b",
                "path": "mingw-w64-headers/PKGBUILD", "git": "beab90e5f69894511a22fc20d8ee0b9f98d9c494",
                "sha256": "7b99946f35b36d7db64cb38dff7360946b3d0a7be93f5b8ed15fc4e68a20cc0b"},
    "compiler-rt": {"ref": "213a3972503cec3713ec5dc7fa4d8cf8e5c06f8b",
                    "path": "mingw-w64-llvm/PKGBUILD", "git": "79299381d93c68c8928fc4020de9c9cf46aa17ce",
                    "sha256": "34f1db4864e79af8798e385ae87955313537caf8ef39a0911bd126387d968147"},
}
MINGW_NOTICE_SHA = {
    "COPYING": "99a69660981156c21336fdb5661f89341b013c94e4bf9e1c7467b4745718397f",
    "COPYING.MinGW-w64.txt": "f38e6194bd3bfa1b654f118e5acefe0aead437bbe669eee43957ccc65a7127f1",
    "COPYING.MinGW-w64-runtime.txt": "1db8da07b436c68833c0673ffee3d9fcb2526047f3820b81661865dfedc79a1f",
}
NOTICE_EXPECTED = {
    "crt": {"clangarm64/share/licenses/crt/" + n: h for n, h in MINGW_NOTICE_SHA.items()},
    "headers": {**{"clangarm64/share/licenses/headers/" + n: h for n, h in MINGW_NOTICE_SHA.items()},
                "clangarm64/share/licenses/headers/ddk-readme.txt":
                    "8d8f9924e4ea5466932000bdb9a4104da1d8ca3e4c979bb8207225522ba63826"},
    "compiler-rt": {"clangarm64/share/licenses/compiler-rt/LICENSE":
                    "1a8f1058753f1ba890de984e48f0242a3a5c29a6a8f2ed9fd813f36985387e8d"},
}
CRT_CANDIDATES = {
    "crt2.o", "crtbegin.o", "crtend.o", "libmingw32.a", "libmingwex.a", "libucrt.a", "libucrtbase.a",
    "libmoldname.a", "libkernel32.a", "libadvapi32.a", "libntdll.a", "libshell32.a", "libuser32.a",
    "libws2_32.a", "libbcrypt.a", "libmsvcrt.a",
}
CRT_REQUIRED = {"clangarm64/lib/" + n for n in ("crt2.o", "libmingw32.a", "libws2_32.a")}
CRT_NOTICES = {"clangarm64/share/licenses/crt/" + n for n in (
    "COPYING", "COPYING.MinGW-w64-runtime.txt", "COPYING.MinGW-w64.txt")}
HEADER_CANDIDATES = {
    "windows.h", "winsock2.h", "ws2tcpip.h", "stdlib.h", "stdint.h", "stdio.h", "stddef.h",
    "string.h", "time.h", "math.h", "_mingw.h", "sys/types.h",
}
HEADER_REQUIRED = {"clangarm64/include/" + n for n in ("windows.h", "winsock2.h", "ws2tcpip.h")}
BUILTINS = "clangarm64/lib/clang/23/lib/windows/libclang_rt.builtins-aarch64.a"
BUILTINS_NOTICE = "clangarm64/share/licenses/compiler-rt/LICENSE"
MAX_DL = 20_000_000
MAX_EXPANDED = 160_000_000
MAX_STREAM = 180_000_000
MAX_FILE = 32_000_000
MAX_METADATA = 262144
MAX_MEMBERS = 5000

def need(ok, reason):
    if not ok:
        raise RuntimeError(reason)

def sha(b):
    return hashlib.sha256(b).hexdigest()

def record(path):
    need(path.is_file() and not path.is_symlink(), "regular file required")
    b = path.read_bytes()
    return {"bytes": len(b), "sha256": sha(b)}

def write_json(path, o):
    b = (json.dumps(o, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n").encode()
    need(len(b) <= MAX_METADATA, "compact metadata bound")
    with path.open("xb") as f:
        f.write(b)

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise RuntimeError("redirect denied")

def fetch(url, destination, cap, budget):
    need(url == KEY_URL or url.startswith(SERVER), "unapproved acquisition URL")
    need(0 < cap <= MAX_DL - budget[0], "download budget preflight")
    need(not destination.exists() and not destination.is_symlink(), "new acquisition path required")
    opener = urllib.request.build_opener(NoRedirect(), urllib.request.ProxyHandler({}),
                                         urllib.request.HTTPSHandler(context=ssl.create_default_context()))
    req = urllib.request.Request(url, headers={"User-Agent": "Wang-maintainer-input-custody/1"})
    with opener.open(req, timeout=90) as response, destination.open("xb") as f:
        need(response.status == 200 and response.geturl() == url, "unapproved response")
        raw_length = response.headers.get("Content-Length")
        if raw_length is not None:
            need(raw_length.isdigit() and 0 < int(raw_length) <= cap, "declared download size")
        size = 0
        while True:
            data = response.read(1 << 20)
            if not data:
                break
            size += len(data)
            budget[0] += len(data)
            need(size <= cap and budget[0] <= MAX_DL, "download byte cap")
            f.write(data)
        need(size > 0 and (raw_length is None or int(raw_length) == size), "incomplete download")
    return record(destination)

def gpg_env(work, home):
    return {"PATH": "/usr/bin:/bin", "HOME": str(work), "GNUPGHOME": str(home),
            "LANG": "C", "LC_ALL": "C"}

def checked_run(args, env, timeout=30, input_bytes=None):
    p = subprocess.run(list(map(str, args)), input=input_bytes, capture_output=True, env=env, timeout=timeout)
    need(len(p.stdout) <= (1 << 20) and len(p.stderr) <= (1 << 20), "tool transcript cap")
    if p.returncode:
        raise RuntimeError("tool failed: " + p.stderr.decode("utf-8", "replace")[:512])
    return p.stdout

def gpg_authority(work, key):
    home = work / "gnupg"
    home.mkdir(mode=0o700)
    env = gpg_env(work, home)
    args = ["/usr/bin/gpg", "--no-options", "--homedir", str(home), "--batch", "--no-autostart",
            "--no-auto-check-trustdb", "--no-auto-key-retrieve"]
    binary = checked_run(args + ["--dearmor"], env, input_bytes=key.read_bytes())
    need(0 < len(binary) <= 65536, "dearmored keyring cap")
    k = work / "reviewed-keyring.gpg"
    with k.open("xb") as f:
        f.write(binary)
    args += ["--no-default-keyring", "--keyring", str(k)]
    def gpg(extra):
        return checked_run(args + extra, env).decode("utf-8", "strict")
    # The package trust policy is explicit cryptographic certification; no ownertrust changes.
    def certifications(fp):
        lines = gpg(["--with-colons", "--check-sigs", fp]).splitlines()
        pubs = []
        active_uid = False
        current = set()
        certs = []
        first_fpr = None
        for line in lines:
            s = line.split(":")
            if s[0] == "pub":
                pubs.append(s[1])
            elif s[0] == "fpr" and first_fpr is None:
                first_fpr = s[9]
            elif s[0] == "uid":
                if active_uid:
                    certs.append(current)
                active_uid = s[1] not in {"r", "e", "d", "i"}
                current = set()
            elif s[0] == "sub":
                if active_uid:
                    certs.append(current)
                active_uid = False
            elif active_uid and s[0] == "sig" and len(s) > 12 and s[1] == "!" and s[10].startswith(("10", "11", "12", "13")):
                current.add(s[12])
        if active_uid:
            certs.append(current)
        need(len(pubs) == 1 and pubs[0] not in {"r", "e", "d", "i"} and first_fpr == fp, "inactive/mismatched packager")
        need(any(ROOTS <= c for c in certs), "three published main-key certifications missing")
        return sorted(ROOTS)
    # Verify the published full root keys are present and active, regardless of key short IDs.
    for fp in sorted(ROOTS):
        rows = [x.split(":") for x in gpg(["--with-colons", "--list-keys", fp]).splitlines()]
        pubs = [s for s in rows if s[0] == "pub"]
        fprs = [s[9] for s in rows if s[0] == "fpr"]
        need(len(pubs) == 1 and pubs[0][1] not in {"r", "e", "d", "i"} and fprs and fprs[0] == fp,
             "published master key unavailable or inactive")
    certified = {fp: certifications(fp) for fp in sorted(PACKAGERS)}
    return gpg, {"roots": sorted(ROOTS), "packager_certifications": certified,
                 "dearmored_keyring_sha256": sha(binary),
                 "trust": "three published full master fingerprints, explicit valid certifications; no system trust import"}

def verify_package(gpg, archive, signature):
    raw = gpg(["--status-fd", "1", "--verify", str(signature), str(archive)])
    lines = raw.splitlines()
    valid = [l.split() for l in lines if l.startswith("[GNUPG:] VALIDSIG ")]
    good = [l for l in lines if l.startswith("[GNUPG:] GOODSIG ")]
    forbidden = ("BADSIG", "ERRSIG", "REVKEYSIG", "EXPKEYSIG", "EXPSIG", "KEYEXPIRED",
                 "SIGEXPIRED", "NO_PUBKEY", "KEYREVOKED")
    need(len(valid) == len(good) == 1 and not any(l.startswith("[GNUPG:] " + x) for l in lines for x in forbidden),
         "missing valid detached signature or revoked/expired key/signature")
    sig = valid[0]
    need(len(sig) == 12 and SIGNER_PRIMARY.get(sig[2]) == sig[-1] and sig[-1] in PACKAGERS,
         "signer/subkey not one of active certified packagers")
    need(sig[9] in {"8", "9", "10"} and sig[10] == "00", "unsupported signature/hash class")
    return {"signing_fingerprint": sig[2], "primary_fingerprint": sig[-1],
            "date": sig[3], "timestamp": sig[4], "expiry": sig[5], "hash_algorithm": sig[9],
            "signature_class": sig[10]}

def object_role(b):
    if len(b) >= 20 and b[:2] == bytes.fromhex("64aa") and int.from_bytes(b[2:4], "little") > 0:
        return "AA64-coff"
    if len(b) >= 20 and b[:4] == bytes.fromhex("0000ffff") and b[6:8] == bytes.fromhex("64aa"):
        version = int.from_bytes(b[4:6], "little")
        if version == 0 and int.from_bytes(b[12:16], "little") <= len(b) - 20:
            return "AA64-short-import"
        if version == 2 and len(b) >= 56:
            return "AA64-bigobj"
    return "unsupported"

def native(b):
    if not b.startswith(b"!<arch>\n"):
        return {"kind": object_role(b), "supported": object_role(b) != "unsupported"}
    pos = 8
    count = 0
    regular = {}
    specials = []
    content = hashlib.sha256()
    while pos < len(b):
        need(count < 20000 and pos + 60 <= len(b), "archive member cap")
        header = b[pos:pos+60]
        name = header[:16].rstrip(b" ")
        size = header[48:58].strip()
        need(header[58:60] == bytes((96, 10)) and size.isdigit(), "malformed archive header")
        size = int(size)
        start = pos + 60
        end = start + size
        need(end <= len(b), "archive extent")
        body = b[start:end]
        if name in (b"/", b"//"):
            specials.append({"name": name.decode("ascii"), "bytes": size, "sha256": sha(body)})
        else:
            need(not name.startswith(b"#1/") and (not name.startswith(b"/") or name[1:].isdigit()),
                 "unreviewed archive name format")
            role = object_role(body)
            regular[role] = regular.get(role, 0) + 1
            content.update(("%d:%d:%d:%s:" % (count, start, size, role)).encode() + bytes.fromhex(sha(body)))
        pos = end + (size & 1)
        count += 1
    need(pos == len(b) and count > 0 and len(specials) <= 8, "archive final extent/special bound")
    return {"kind": "ar", "members": regular, "member_digest": content.hexdigest(), "specials": specials,
            "supported": bool(regular) and "unsupported" not in regular}

def selected(role, path):
    if path in {".PKGINFO", ".BUILDINFO", ".MTREE"} or path.startswith("clangarm64/share/licenses/"):
        return True
    if role == "crt":
        return path in {"clangarm64/lib/" + p for p in CRT_CANDIDATES}
    if role == "headers":
        return path in {"clangarm64/include/" + p for p in HEADER_CANDIDATES}
    return path == BUILTINS

def prepare_metadata(data):
    need(len(data) <= MAX_METADATA, "package metadata limit")
    rows = {}
    for line in data.decode("utf-8", "strict").splitlines():
        if " = " in line:
            k, v = line.split(" = ", 1)
            if k in {"pkgname", "pkgbase", "pkgver", "arch", "license", "pkgbuild_sha256sum",
                     "builddate", "packager", "buildtool", "buildtoolver", "format"}:
                need(len(v) <= 512, "metadata field bound")
                rows.setdefault(k, []).append(v)
    return rows

class BoundedStream:
    def __init__(self, stream, global_count):
        self.stream = stream
        self.count = global_count

    def read(self, n):
        need(0 <= n <= (1 << 20), "tar stream read request cap")
        b = self.stream.read(n)
        self.count[0] += len(b)
        need(self.count[0] <= MAX_STREAM, "tar stream byte cap")
        return b

def inventory(role, archive, expanded, streamed, env):
    seen = set()
    tree = []
    candidates = {}
    count = 0
    size_sum = 0
    z = subprocess.Popen(["/usr/bin/zstd", "-q", "-dc", str(archive)], stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, env=env)
    try:
        source = BoundedStream(z.stdout, streamed)
        with tarfile.open(fileobj=source, mode="r|") as t:
            for m in t:
                count += 1
                need(count <= MAX_MEMBERS, "package member limit")
                name = m.name
                while name.startswith("./"):
                    name = name[2:]
                name = name.rstrip("/")
                parts = P(name).parts
                need(name and not P(name).is_absolute() and ".." not in parts and "\\" not in name
                     and "\0" not in name and str(P(name)) == name and name not in seen and len(name) <= 1024, "package path refusal")
                seen.add(name)
                if m.isdir():
                    tree.append([name, "dir"])
                    continue
                # Inventory only; no extraction. Alias/special entries deliberately refused.
                need(m.isfile() and 0 <= m.size <= MAX_FILE, "nonregular or oversized package input")
                size_sum += m.size
                expanded[0] += m.size
                need(expanded[0] <= MAX_EXPANDED, "package expanded bytes cap")
                f = t.extractfile(m)
                need(f is not None, "regular package member unavailable")
                h = hashlib.sha256()
                wanted = selected(role, name)
                held = bytearray() if wanted else None
                n = 0
                while True:
                    data = f.read(1 << 20)
                    if not data:
                        break
                    n += len(data)
                    h.update(data)
                    if wanted:
                        held.extend(data)
                need(n == m.size, "truncated package member")
                digest = h.hexdigest()
                tree.append([name, "file", n, digest])
                if wanted:
                    v = {"bytes": n, "sha256": digest}
                    if name.endswith((".a", ".o")):
                        v["native"] = native(bytes(held))
                    if name in (".PKGINFO", ".BUILDINFO"):
                        v["metadata"] = prepare_metadata(bytes(held))
                    candidates[name] = v
        # Consume only bounded zero tar padding before requiring successful decompression.
        padding = 0
        while True:
            tail = source.read(65536)
            if not tail:
                break
            padding += len(tail)
            need(padding <= (1 << 20) and not any(tail), "unexpected trailing tar input")
        z.stdout.close()
        trailing = z.stderr.read(4096)
        need(z.wait(timeout=15) == 0, "zstd failed: " + trailing.decode("utf-8", "replace")[:256])
    finally:
        if z.poll() is None:
            z.kill()
            z.wait(timeout=5)
        z.stdout.close()
        z.stderr.close()
    need(len(candidates) <= 128 and {".PKGINFO", ".BUILDINFO", ".MTREE"} <= set(candidates), "package metadata missing")
    required = {"crt": CRT_REQUIRED | CRT_NOTICES, "headers": HEADER_REQUIRED,
                "compiler-rt": {BUILTINS, BUILTINS_NOTICE}}[role]
    need(required <= set(candidates), "required candidate bytes or notice files absent")
    for name in required:
        need(candidates[name]["bytes"] > 0 and (not name.endswith((".a", ".o")) or candidates[name]["native"]["supported"]),
             "required candidate input not verified AA64")
    need(any(p.startswith("clangarm64/share/licenses/") for p in candidates), "package notice paths missing")
    return {"member_count": count, "regular_expanded_bytes": size_sum,
            "sorted_all_entry_map_sha256": sha(json.dumps(sorted(tree), separators=(",", ":"), ensure_ascii=True).encode()),
            "candidate_entries_not_linked": candidates}

def owned_root(root, evidence):
    need(root.is_absolute() and evidence.is_absolute() and root.is_dir()
         and not root.is_symlink() and evidence == root / "evidence" and evidence.is_dir()
         and not evidence.is_symlink(), "owned root/evidence structure")
    temp = P(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    run_id = os.environ["GITHUB_RUN_ID"]
    attempt = os.environ["GITHUB_RUN_ATTEMPT"]
    candidate = os.environ["CANDIDATE"]
    need(re.fullmatch("[0-9]+", run_id) and re.fullmatch("[0-9]+", attempt)
         and re.fullmatch("[0-9a-f]{40}", candidate), "invalid run identity")
    need(root.resolve(strict=True) == root == temp / ("wang-arm64-msys2-custody-" + run_id + "-" + attempt)
         and evidence.resolve(strict=True) == evidence, "owned runner path identity")
    owner = root / "OWNER"
    need(owner.is_file() and not owner.is_symlink() and owner.read_bytes() == (run_id + ":" + attempt + ":" + candidate + "\n").encode(), "owner marker")

def main(root, evidence):
    need(sys.version_info >= (3, 12), "Python 3.12 required")
    owned_root(root, evidence)
    work = root / "scratch"
    work.mkdir(mode=0o700)
    budget = [0]
    expanded = [0]
    streamed = [0]
    key = work / "msys2.gpg"
    k = fetch(KEY_URL, key, 65536, budget)
    b = key.read_bytes()
    need(k == {"bytes": KEY_BYTES, "sha256": KEY_SHA}
         and hashlib.sha1(b"blob " + str(len(b)).encode() + bytes((0,)) + b).hexdigest() == KEY_GIT,
         "pinned keyring bytes mismatch")
    gpg, keys = gpg_authority(work, key)
    write_json(evidence / "Keyring.json", {"origin": KEY_URL, "source_commit": KEY_COMMIT,
               "git_blob": KEY_GIT, "published_roots": "https://www.msys2.org/dev/keyring/", "raw": k, **keys})
    rows = []
    for role, name, version, expected, cap, build, raw_license in PKGS:
        filename = name + "-" + version + "-any.pkg.tar.zst"
        archive = work / filename
        sig = work / (filename + ".sig")
        a = fetch(SERVER + filename, archive, cap, budget)
        s = fetch(SERVER + sig.name, sig, 8192, budget)
        need(a["sha256"] == expected, "pinned package SHA mismatch: " + role)
        signature = verify_package(gpg, archive, sig)
        auth = {"role": role, "package": filename, "url": SERVER + filename,
                "package_raw": a, "detached_signature_raw": s, "valid_signature": signature,
                "scope": "cryptographically authenticated package bytes only; inventory/license gates not yet passed"}
        write_json(evidence / (role + "-auth.json"), auth)
        inv = inventory(role, archive, expanded, streamed, gpg_env(work, work / "gnupg"))
        pkg = inv["candidate_entries_not_linked"][".PKGINFO"]["metadata"]
        buildinfo = inv["candidate_entries_not_linked"][".BUILDINFO"]["metadata"]
        recipe = buildinfo.get("pkgbuild_sha256sum", [])
        actual_licenses = pkg.get("license", [])
        observed_notices = {p: inv["candidate_entries_not_linked"].get(p) for p in NOTICE_EXPECTED[role]}
        observed = {"role": role, "package": filename, "url": SERVER + filename,
                    "official_index": "https://packages.msys2.org/packages/" + name,
                    "official_build": "https://github.com/msys2/msys2-autobuild/actions/runs/" + build,
                    "package_raw": a, "detached_signature_raw": s, "valid_signature": signature,
                    "pinned_public_recipe": RECIPES[role],
                    "expected_raw_license_single_expression": raw_license,
                    "observed_raw_license_rows": actual_licenses,
                    "observed_signed_recipe_hash_rows": recipe,
                    "expected_source_notice_hashes": NOTICE_EXPECTED[role],
                    "observed_notice_hashes": observed_notices,
                    "scope": "signed byte inventory observation before descriptor/recipe/license/notice gates; not provider or redistribution proof",
                    **inv}
        # Retain exact signed observed metadata even on subsequent refusal; never archive bytes.
        write_json(evidence / (role + "-observed.json"), observed)
        need(pkg.get("pkgname") == [name] and pkg.get("pkgver") == [version] and pkg.get("arch") == ["any"],
             "signed package descriptor mismatch: " + role)
        need(recipe == [RECIPES[role]["sha256"]], "signed recipe identity mismatch: " + role)
        # MSYS2 documents one spdx: expression; multiple prefixed rows mean OR, not AND.
        # Do not strip prefixes, reorder terms, accept alternative spellings, or merge rows.
        need(actual_licenses == [raw_license], "signed package raw license differs from exact source recipe: " + role)
        need(all(observed_notices[p] is not None and observed_notices[p]["sha256"] == h
                 for p, h in NOTICE_EXPECTED[role].items()), "signed notice raw bytes differ from exact source: " + role)
        row = {"role": role, "package": filename, "package_raw": a, "valid_signature": signature,
               "observation_metadata_sha256": record(evidence / (role + "-observed.json"))["sha256"],
               "scope": "authenticated upstream package raw bytes, exact recipe and raw license metadata, candidate bytes and notice hashes only",
               "authenticated_recipe_sha256_not_reproduced": recipe[0], "declared_raw_license": raw_license,
               "verified_source_notice_hashes": NOTICE_EXPECTED[role],
               "license_scope": "exact source notices and declared SPDX expression verified; selected compiled-code redistribution obligations still require separate review"}
        write_json(evidence / (role + ".json"), row)
        rows.append({"role": role, "package_raw": a, "signature": signature,
                     "inventory_metadata_sha256": record(evidence / (role + ".json"))["sha256"]})
    write_json(evidence / "CustodyInspection.json", {
        "format": "wang-win-arm64-msys2-authenticated-input-custody/1",
        "scope": "signed upstream package bytes and candidate entries only; no extraction to executable graph, no link, no PE execution, no provider release or upstream rebuild claim",
        "keyring_raw": k, "rows": rows, "downloaded_bytes": budget[0], "expanded_regular_bytes": expanded[0], "decompressed_stream_bytes": streamed[0],
        "actual_tests": 0, "compiled": 0, "linked": 0, "executed": 0, "redistribution_authorized": False,
    })
    print("Custody metadata only; three exact signatures and inventories verified")

if __name__ == "__main__":
    need(len(sys.argv) == 3, "usage: script <owned-run-root> <owned-evidence-dir>")
    root, evidence = map(P, sys.argv[1:])
    try:
        main(root, evidence)
    except Exception as ex:
        try:
            owned_root(root, evidence)
        except Exception:
            pass
        else:
            write_json(evidence / "Failure.json", {"scope": "incomplete custody only; no provider/redistribution proof",
                       "error": str(ex)[:1024]})
        raise
