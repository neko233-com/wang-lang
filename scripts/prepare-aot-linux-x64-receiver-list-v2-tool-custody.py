#!/usr/bin/env python3
"""Private future maintainer-only receiver List ABI 2 custody handoff.

Importing or directly running this file does not acquire or execute tools.
Only an independently authorized direct-route supervisor may explicitly prepare
and then observe the private session below. The observation runs the exact
existing no-producer custody verifier; that
verifier itself acquires signed tools and performs a nonexecuted link probe.
This source inventory/custody handoff is NOT a signer, provider, or capability.
No standalone or production consumer is supplied.
"""
from __future__ import annotations

if __name__ == "__main__":
    raise SystemExit("private receiver-list V2 custody: no standalone execution; separate supervisor authorization required")

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import stat
import sys
import platform
import tempfile

FORMAT = "wang-native-receiver-list-v2-linux-x64-tool-reference/1"
TARGET = "x86_64-unknown-linux-musl"
HOST = "x86_64-unknown-linux-gnu"
REFERENCE_NAME = "native-receiver-list-v2-linux-x64-tool-reference.json"
REFERENCE_PIN = {"bytes":27398,"git":"e6fc19868f053abf528de3b39731fe03cabc50c5","sha256":"9a63cdb67a24badf10ad6c1f534790837661c5bf9a102a5530ae914a4530bad7"}
TARGET_POLICY_PIN = {"bytes":2123,"git":"15bcbbcf2464c5796eabf1d84c76b9e4bbeae03e","sha256":"dd802014dce6c94bcaa0d9120010698d0ae147835add4c5396bdc8c4458afa98"}
HISTORICAL_SHA256 = "da67d888f397d06ec92d136aa1a453dfbae4e133522267bd06ba5621a9f99bde"
SOURCE_PROFILE_NAME = "native-receiver-list-v2-linux-x64-source-profile.json"
SOURCE_PROFILE_PIN = {"bytes":7926,"git":"9f748a4af74226cf16797bbdfed22c6f6a1cc86f","sha256":"382295c26426b918fc806a3eae904ec4f3c7116f586bad9f425065ce356c839b"}
SOURCE_MATERIALIZER_PIN = {"bytes":13080,"git":"33f06a83ac123e29dec21d49e28470f85b39e932","sha256":"4b835cc8365a0260e81df0725f6bbf51690779d9aca35d96ac9fabb8f66d1cb0"}
CLOSURE_PIN = {"bytes":9688,"git":"2cdace4e26cbeee97850f68426d6017c4e4f37c1","sha256":"cbf72c14e6d2cf96a0e173018b924209f372e5b181a4abd9c1a54b9bb3f82444"}
HELPER = "scripts/maintainer-linux-http-stock-tool-custody.py"
HELPER_PINS = {
    HELPER: {"bytes":48199,"git":"d24384fcebd089dc2dc904f80f7b7d0427eb0ca2","sha256":"f528585ae7b1a1048b9e0edfe138b03338de8e38b00b4d8bb85da5fa73a5c3a6"},
    "scripts/maintainer-arm64-authenticated-base214.py": {"bytes":78673,"git":"75d234f9ca1185c58a25525fbd571d18d3a59596","sha256":"fe383d4c06d3d3be4e629a96c5fc7ed66990d2d4342dd954600bc2aa414d12ed"},
    "scripts/maintainer-arm64-authenticated-secure-archive.py": {"bytes":105090,"git":"841433f96d2d1b11f75e1fe4c43046e94d4a8a9d","sha256":"2ab54f9ef13f46037ec56e92900b0f7a298a752bbd74403ac29bc3d5f3311c26"},
    "scripts/maintainer-arm64-provenance-probe.py": {"bytes":18099,"git":"a96769326a475aef887ba858c75a4f7e10e0a814","sha256":"9baf0a3af1dc559eebff8356c33961e9f17088bbde2e257e195e7953f1b5a158"},
}
HISTORICAL_PIN_FIELDS = {
    "host_tools":"5cc4dd2375d4de67b42e8825f3289b17240a6ef59118efb1188eeec1c44b9210",
    "host_libraries":"593c11f018041bb7e07157ede516816fa40bddd09567a2b578e45465941fd00d",
    "runner_tool_custody":"c8ff2442fcec6962925fcfaf73939b00005d67353ad8bb8eb1dfe1c88c80e619",
}
HOST_FILES = {
    "bash":"/bin/bash", "sh":"/bin/sh", "python":"/usr/bin/python3",
    "dpkg":"/usr/bin/dpkg", "dpkg_deb":"/usr/bin/dpkg-deb", "dpkg_query":"/usr/bin/dpkg-query",
    "gpg":"/usr/bin/gpg", "gpgv":"/usr/bin/gpgv", "readelf":"/usr/bin/readelf",
    "strace":"/usr/bin/strace", "loader":"/lib64/ld-linux-x86-64.so.2",
}
TOOL_FILES = {
    "zig":"zig/zig", "rustc":"prefix/bin/rustc", "cargo":"prefix/bin/cargo",
    "lld":"prefix/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld",
    "minisign":"ubuntu-custody/minisign",
}
ARCHIVE_FILES = {"crt":"rcrt1.o","libc":"libc.a","compiler_rt":"libcompiler_rt.a","unwind":"libunwind.a"}
CURRENT_OBSERVATION_FIELDS = {
    "format","target","host","rust_authority","components","rust_full_tree",
    "zig_auth","zig_selected_tree","zig_full_tree","versions","host_tools",
    "runner_tool_custody","host_libraries","native_inputs","native_repeat",
    "executed_tools","link_argv_sha256","link_trace_identity","probe_sha256",
    "probe_elf","notice","executed_target","redistribution_authorized",
}


class Refusal(Exception):
    pass


class CustodyRetained(Refusal):
    """Private supervisor must retire all owned descendants before cleanup."""
    def __init__(self, identity):
        super().__init__("custody-root-retained-retirement-proof-required")
        self.private_root_identity=identity


def need(value, label):
    if not value:
        raise Refusal(label)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("utf-8")


def pairs(rows):
    result = {}
    for key, value in rows:
        need(key not in result, "duplicate-json-key")
        result[key] = value
    return result


def bad_constant(_):
    raise Refusal("nonfinite-json-constant")


def parse(raw):
    return json.loads(raw.decode("utf-8", errors="strict"),
                      object_pairs_hook=pairs, parse_constant=bad_constant)


def stable_key(s):
    return (s.st_dev, s.st_ino, s.st_uid, s.st_mode, s.st_size, s.st_mtime_ns, s.st_ctime_ns)


def read_checked(path, limit, *, retain=False):
    need(path.is_absolute() and path.resolve(strict=True) == path, "redirected-file")
    before = path.lstat()
    need(stat.S_ISREG(before.st_mode) and 0 <= before.st_size <= limit, "file-extent")
    a = hashlib.sha256()
    g = hashlib.sha1(b"blob " + str(before.st_size).encode("ascii") + b"\0", usedforsecurity=False)
    blocks = []
    total = 0
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        need(stable_key(os.fstat(fd)) == stable_key(before), "opened-file-identity")
        while True:
            raw = os.read(fd, 1 << 20)
            if not raw:
                break
            total += len(raw)
            need(total <= before.st_size, "file-grown")
            a.update(raw)
            g.update(raw)
            if retain:
                blocks.append(raw)
        need(total == before.st_size and stable_key(os.fstat(fd)) == stable_key(before)
             and stable_key(path.lstat()) == stable_key(before), "file-changed")
    finally:
        os.close(fd)
    identity = {"bytes": total, "git": g.hexdigest(), "sha256": a.hexdigest()}
    return identity, b"".join(blocks) if retain else None


def pinned(path, pin, retain=False):
    row, raw = read_checked(path, pin["bytes"], retain=retain)
    need(row == {k: pin[k] for k in ("bytes","git","sha256")}, "source-pin")
    return raw


def file_row(path, row):
    got, _ = read_checked(path, row["bytes"])
    need({"bytes":got["bytes"],"sha256":got["sha256"]} == row, "tool-file-pin")


def owner_dir(path, key=None):
    if not path.is_absolute():
        return False
    s = path.lstat()
    return (path.is_absolute() and path.resolve(strict=True) == path
            and stat.S_ISDIR(s.st_mode) and s.st_uid == os.getuid()
            and stat.S_IMODE(s.st_mode) == 0o700
            and (key is None or (s.st_dev,s.st_ino) == key))


def beneath(path, root):
    need(path != root and path.is_relative_to(root) and path.resolve(strict=True) == path, "owned-relative-path")
    need(path.lstat().st_uid == os.getuid(), "owned-file-user")
    return path


def verify_source(repo, isolated):
    need(owner_dir(isolated) and isolated.name.startswith("wang-receiver-list-v2-source-"), "stage1-root-owner")
    need(sorted(x.name for x in isolated.iterdir()) == ["SOURCE_CLOSURE.json","src"]
         and owner_dir(isolated/"src"), "stage1-root-set")
    closure = parse(pinned(isolated/"SOURCE_CLOSURE.json", CLOSURE_PIN, True))
    profile = parse(pinned(repo/"scripts"/SOURCE_PROFILE_NAME, SOURCE_PROFILE_PIN, True))
    pinned(repo/"scripts"/"prepare-aot-linux-x64-receiver-list-v2-source.py", SOURCE_MATERIALIZER_PIN)
    need(closure["target"] == TARGET and closure["private_runtime_abi"] == 2
         and closure["activation"] == "disabled" and closure["not_a_provider"] is True
         and closure["provider_artifacts"] == 0 and closure["source_bytes"] == 881021
         and closure["profile_sha256"] == SOURCE_PROFILE_PIN["sha256"], "stage1-scope")
    entries = closure["source_entries"]
    expected = profile["baseline_inputs"]
    need(len(entries) == len(expected) == 31, "stage1-count")
    need([r["destination"] for r in entries] == ["src/"+r["name"] for r in expected]
         and sorted(x.name for x in (isolated/"src").iterdir()) == [r["name"] for r in expected], "stage1-names")
    pinned(repo/profile["baseline_source_manifest"]["path"], profile["baseline_source_manifest"])
    source_root = repo/profile["source_root"]
    for a,b in zip(expected,entries):
        name = a["name"]
        pinned(source_root/name, a)
        original = profile["isolated_override"]["source"] if name == "ownership_runtime.inc" else name
        chosen = profile["isolated_override"] if name == "ownership_runtime.inc" else a
        need(b["origin"] == profile["source_root"]+"/"+original
             and all(b[k] == chosen[k] for k in ("bytes","git","sha256")), "stage1-origin")
        pinned(beneath(isolated/b["destination"], isolated), chosen)
    pinned(source_root/profile["isolated_override"]["source"], profile["isolated_override"])
    return closure


def verify_reference(repo):
    raw = pinned(repo/"scripts"/REFERENCE_NAME,REFERENCE_PIN,True)
    policy=parse(pinned(repo/"scripts"/"package-1.1.1"/"TargetPolicy.json",TARGET_POLICY_PIN,True))
    need(policy["approved"] is False and policy["provider_closure"] is None
         and policy["targets"][TARGET]["asset_pins"] is None,"target-policy-disabled")
    asset_root=repo/"crates"/"wang-aot"/"assets"
    need(asset_root.resolve(strict=True)==asset_root and not any("receiver-list-v2" in q.name for q in asset_root.iterdir()),"no-v2-provider-asset")
    p = parse(raw)
    need(p["format"] == FORMAT and p["target"] == TARGET and p["host"] == HOST
         and p["private_runtime_abi"] == 2 and p["activation"] == "disabled"
         and p["not_a_provider"] is True and p["redistribution_authorized"] is False
         and p["historical_receipt_sha256"] == HISTORICAL_SHA256, "historical-reference-scope")
    need({row["path"]:{k:row[k] for k in ("bytes","git","sha256")} for row in p["helper_sources"]} == HELPER_PINS,
         "helper-source-set")
    for k,h in HISTORICAL_PIN_FIELDS.items():
        need(sha(canonical(p[k])) == h, "historical-reference-field")
    need(set(p["host_tools"]) == set(HOST_FILES)|set(TOOL_FILES), "historical-tool-role-set")
    for path,pin in HELPER_PINS.items():
        pinned(repo/path,pin)
    return p


def trusted_resolution(path):
    # Validate each symlink hop, including an intermediate target's ancestry.
    # Do not certify a path just because its final basename resolves safely.
    need(path.is_absolute(),"host-absolute-path")
    current=Path("/")
    base=current.lstat()
    need(base.st_uid==0 and stat.S_ISDIR(base.st_mode)
         and stat.S_IMODE(base.st_mode)&0o022==0,"host-root-ancestry")
    pending=list(path.parts[1:])
    links=0
    while pending:
        name=pending.pop(0)
        if name in ("","."):
            continue
        if name=="..":
            current=current.parent
            continue
        q=current/name
        s=q.lstat()
        need(s.st_uid==0,"host-ancestry-owner")
        if stat.S_ISLNK(s.st_mode):
            links+=1
            need(links<=16,"host-symlink-depth")
            target=Path(os.readlink(q))
            if target.is_absolute():
                current=Path("/")
                pending=list(target.parts[1:])+pending
            else:
                pending=list(target.parts)+pending
            continue
        need(stat.S_IMODE(s.st_mode)&0o022==0,"host-ancestry-writable")
        if pending:
            need(stat.S_ISDIR(s.st_mode),"host-ancestry-directory")
        current=q
    need(current==path.resolve(strict=True),"host-resolution-drift")
    return current


def system_file(path,row,allowed):
    real=trusted_resolution(path)
    need(any(real.is_relative_to(x) and real!=x for x in allowed),"host-file-path")
    file_row(real,row)
    need(trusted_resolution(path)==real,"host-resolution-post-drift")


def verify_host(ref):
    # The supervisor must have separately qualified its interpreter, loader
    # and host execution environment before loading this Python module.
    # Historical pins are exact reference bytes, never provider authority.
    need(sys.platform == "linux" and platform.machine() == "x86_64"
         and sys.version_info >= (3,12) and sys.flags.isolated and sys.flags.dont_write_bytecode
         and __debug__, "native-isolated-host")
    need(Path(sys.executable) == Path(HOST_FILES["python"]), "exact-supervisor-python")
    # These are additional refusal markers, not host or direct-route authority.
    # The reviewed supervisor must independently prove the actual official
    # runner and direct route BEFORE launch; do not remove proxy variables to
    # make this pass, and never use a managed Cloud/user machine fallback.
    runner={"GITHUB_ACTIONS":"true","RUNNER_OS":"Linux","RUNNER_ARCH":"X64",
            "RUNNER_ENVIRONMENT":"github-hosted","GITHUB_REPOSITORY":"neko233-com/wang-lang"}
    need(all(os.environ.get(k)==v for k,v in runner.items())
         and not any("proxy" in k.lower() for k in os.environ),"official-direct-runner-markers")
    need(set(os.environ) <= {"PATH","HOME","TMPDIR","LANG","LC_ALL","TZ","CWANG"}|set(runner)
         and os.environ.get("PATH") == "/usr/bin:/bin"
         and os.environ.get("LANG") == os.environ.get("LC_ALL") == "C"
         and os.environ.get("TZ") == "UTC" and os.environ.get("CWANG","0") == "0", "minimal-supervisor-environment")
    allowed = (Path("/usr/bin"),Path("/usr/lib/x86_64-linux-gnu"))
    for name,value in HOST_FILES.items():
        system_file(Path(value),ref["host_tools"][name]["file"],allowed)
    for name,row in ref["host_libraries"].items():
        path = Path(name)
        need(path.parent == Path("/usr/lib/x86_64-linux-gnu"), "historical-host-library-path")
        system_file(path,row,(path.parent,))
    # The verified prior mode used installed strace and one exact signed
    # Ubuntu minisign recovery. No installed/minisign fallback is admitted.
    mini = Path("/usr/bin/minisign")
    need(not mini.exists() and not mini.is_symlink(), "historical-minisign-mode")
    keyring = Path("/usr/share/keyrings/ubuntu-archive-keyring.gpg")
    system_file(keyring,ref["runner_tool_custody"]["signed-ubuntu-extraction"]["keyring"],(keyring.parent,))
    need(set(ref["runner_tool_custody"]) == {"strace","signed-ubuntu-extraction"}
         and set(ref["runner_tool_custody"]["signed-ubuntu-extraction"]["tools"]) == {"minisign"},
         "historical-verifier-custody-mode")


def verify_cache_prefix(repo,parent,prefix,key=None):
    # -B prevents writes, not reads of preexisting valid pyc. The external
    # supervisor must create this unique empty prefix BEFORE Python startup
    # and launch with -I -B -X pycache_prefix=<absolute empty owner directory>.
    # No modification to sys.pycache_prefix or sys.path is allowed here.
    need(sys.flags.isolated and sys.flags.dont_write_bytecode and sys.dont_write_bytecode
         and __debug__ and sys.pycache_prefix is not None
         and sys._xoptions.get("pycache_prefix")==str(prefix)
         and Path(sys.pycache_prefix)==prefix,"isolated-startup-pycache-prefix")
    need(owner_dir(prefix,key) and prefix.is_relative_to(parent) and prefix!=parent
         and not prefix.is_relative_to(repo) and not list(prefix.iterdir()),"empty-owned-pycache-prefix")
    for path in (Path(os.path.abspath(__file__)),*(repo/p for p in HELPER_PINS)):
        need(path.is_absolute() and path.resolve(strict=True)==path,"cache-source-path")
        cached=Path(importlib.util.cache_from_source(str(path)))
        need(cached.is_absolute() and cached.is_relative_to(prefix) and not cached.exists()
             and not cached.is_symlink(),"no-source-bytecode-cache-route")


def load_exact_helper(repo):
    # This is called only by the explicit future session; import of this
    # wrapper never imports the acquisition helper.
    path=repo/HELPER
    pinned(path,HELPER_PINS[HELPER])
    spec=importlib.util.spec_from_file_location("wang_private_receiver_list_v2_custody",path)
    need(spec is not None and spec.loader is not None, "exact-helper-module")
    module=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    pinned(path,HELPER_PINS[HELPER])
    need(module.TARGET == TARGET and module.HOST == HOST
         and module.R7_RECEIPT_SHA == HISTORICAL_SHA256
         and all(module.R7_CANONICAL_PINS[k] == v for k,v in HISTORICAL_PIN_FIELDS.items()), "helper-scope")
    return module


def verify_fresh_observation_shape(result):
    # The historical receipt has no native_repeat; it must refuse here, even
    # when its canonical host metadata hashes match the historical references.
    need(type(result) is dict and set(result) == CURRENT_OBSERVATION_FIELDS
         and result["format"] == "wang-http-linux-x64-tool-custody-observation/1"
         and result["target"] == TARGET and result["host"] == HOST
         and result["executed_target"] is False and result["redistribution_authorized"] is False
         and type(result["native_repeat"]) is dict, "fresh-observation-shape")


def verify_fresh_observation(root, helper, ref):
    evidence=root/"evidence"
    need(owner_dir(evidence) and sorted(x.name for x in evidence.iterdir()) ==
         ["NativeRepeat.json","ToolCustody.json"], "no-producer-evidence-set")
    for forbidden in ("provider-output","private-runtime.elf","cargo-cache","cargo-home","ToolAuthority.json","authority-records"):
        q=root/forbidden
        need(not q.exists() and not q.is_symlink(), "no-producer-state")
    raw = read_checked(beneath(evidence/"ToolCustody.json",root),1<<20,retain=True)[1]
    result=parse(raw)
    verify_fresh_observation_shape(result)
    # Deliberately call the exact unchanged current verifier, not a surrogate
    # and not a caller-provided digest, before inspecting the selected bytes.
    helper.verify_prior_receipt(result)
    need(all(sha(canonical(result[k])) == v for k,v in HISTORICAL_PIN_FIELDS.items()), "fresh-host-reference")
    repeat_file = read_checked(beneath(evidence/"NativeRepeat.json",root),1<<20,retain=True)[1]
    need(parse(repeat_file) == result["native_repeat"], "fresh-repeat-evidence")
    tools=root/"tools"
    need(owner_dir(tools) and helper.full_tree(tools/"prefix") == result["rust_full_tree"]
         and helper.full_tree(tools/"zig") == result["zig_full_tree"], "fresh-tool-resource-tree")
    selected_tools={}
    for role,rel in TOOL_FILES.items():
        path=beneath(tools/rel,tools)
        file_row(path,result["host_tools"][role]["file"])
        selected_tools[role]={"relative_path":"tools/"+rel,**result["host_tools"][role]["file"]}
    selected_archives={}
    rows=result["native_inputs"]
    need(set(rows) == set(ARCHIVE_FILES), "fresh-archive-role-set")
    for role,name in ARCHIVE_FILES.items():
        row=rows[role];rel=row["owned_cache_path"]
        need(row["name"] == name and re.fullmatch(r"global/o/[0-9a-f]{32}/"+re.escape(name),rel) is not None, "fresh-archive-path")
        path=beneath(tools/rel,tools)
        file_row(path,row["file"])
        need(helper.arch(path,role=="crt") == row["archive_members"], "fresh-archive-members")
        if role=="compiler_rt":
            archive=read_checked(path,row["file"]["bytes"],retain=True)[1]
            meta,_=helper.compiler_rt_sections(archive)
            gnu=helper.gnu_member_custody(archive,meta,path)
            second=result["native_repeat"]["original"][1]
            need(meta == second["compiler_rt"] and gnu == second["gnu_name_proof"], "fresh-compiler-rt-selected-raw")
        file_row(path,row["file"])
        selected_archives[role]={"relative_path":"tools/"+rel,**row["file"],"archive_members":row["archive_members"]}
    need(result["native_repeat"]["selected_inputs"] == rows, "fresh-selected-archive-custody")
    verify_host(ref)
    return {
        "format":"wang-native-receiver-list-v2-linux-x64-tool-custody-handoff/1",
        "target":TARGET,"host":HOST,"private_runtime_abi":2,
        "activation":"disabled","not_a_provider":True,"redistribution_authorized":False,
        "provider_artifacts":0,"executed_target":False,
        "source_closure_sha256":CLOSURE_PIN["sha256"],"source_profile_sha256":SOURCE_PROFILE_PIN["sha256"],
        "historical_reference_sha256":REFERENCE_PIN["sha256"],"historical_receipt_sha256":HISTORICAL_SHA256,
        "fresh_custody_sha256":sha(raw),"fresh_repeat_sha256":sha(repeat_file),
        "helper_source_pins":HELPER_PINS,
        "rust_resource_tree_sha256":result["rust_full_tree"]["map_sha256"],
        "zig_resource_tree_sha256":result["zig_full_tree"]["map_sha256"],
        "selected_tools":selected_tools,"selected_archives":selected_archives,
        "scope":"Fresh same-session authenticated tool custody only. Not a signer, provider, release, or production selector.",
    }


class PrivateCustodySession:
    """Private same-process metadata session, not a provider/admission token.

    A separately authorized supervisor must verify the actual canonical
    public Ubuntu24 x64 runner and permitted direct network route before
    startup, then qualify the host interpreter/loader, and ensure no
    bytecode cache can be read. Never use managed Cloud, strip a proxy,
    or use alternate routes to make a refused environment pass.

    Prepare returns the private owned root identity BEFORE any helper call.
    The external supervisor must record it and own a process scope that
    includes all descendants even if they create separate sessions.
    This adapter never deletes any root: on any failure (including helper
    SystemExit, timeout, interruption or unknown retirement) retain it.
    Even after success, only the separately proven full process retirement
    and exact dev/inode/UID/path readback permits the external supervisor
    to remove it. No self-authored cleanup proof or caller boolean is accepted.
    """
    def __init__(self,isolated_source,scratch_parent):
        self_path=Path(os.path.abspath(__file__))
        need(self_path.resolve(strict=True)==self_path and self_path.parent.name=="scripts","wrapper-location")
        self.repo=self_path.parent.parent
        self.isolated=Path(isolated_source)
        self.parent=Path(scratch_parent)
        need(owner_dir(self.parent) and owner_dir(self.isolated) and self.parent!=self.repo
             and self.repo not in self.parent.parents and self.parent!=self.isolated
             and self.isolated not in self.parent.parents and self.repo not in self.isolated.parents,
             "exclusive-source-scratch-separation")
        env_dirs=[]
        for name in ("HOME","TMPDIR"):
            q=Path(os.environ.get(name,""))
            need(owner_dir(q) and q.is_relative_to(self.parent) and q!=self.parent
                 and q!=self.isolated and self.isolated not in q.parents,"owned-supervisor-directory")
            env_dirs.append(q)
        need(sys.pycache_prefix is not None,"supervisor-cache-prefix-required")
        self.cache=Path(sys.pycache_prefix)
        need(self.cache.is_absolute() and self.cache.is_relative_to(self.parent) and self.cache!=self.parent
             and self.cache not in env_dirs and self.cache!=self.isolated
             and self.isolated not in self.cache.parents
             and all(not self.cache.is_relative_to(q) and not q.is_relative_to(self.cache) for q in env_dirs),
             "cache-prefix-separation")
        self.pid=os.getpid()
        self.parent_key=self._key(self.parent)
        self.source_key=self._key(self.isolated)
        self.cache_key=self._key(self.cache)
        verify_cache_prefix(self.repo,self.parent,self.cache,self.cache_key)
        verify_source(self.repo,self.isolated)
        self.reference=verify_reference(self.repo)
        verify_host(self.reference)
        self._inputs()
        self.root=Path(tempfile.mkdtemp(prefix="wang-receiver-list-v2-tool-custody-",dir=self.parent))
        st=self.root.lstat()
        self.root_key=(st.st_dev,st.st_ino)
        self.root_uid=st.st_uid
        self.state="prepared"
        self.helper=None
        self.handoff_raw=None
        try:
            self._root()
            need(not list(self.root.iterdir()),"fresh-custody-root-empty")
        except BaseException:
            self.state="retained-failure"
            raise CustodyRetained(self.private_root_identity()) from None

    @staticmethod
    def _key(path):
        st=path.lstat()
        return (st.st_dev,st.st_ino)

    def private_root_identity(self):
        # Never print this path to public logs. The external supervisor must
        # register this record BEFORE observe() in case the process is killed.
        return {"path":str(self.root),"dev":self.root_key[0],"ino":self.root_key[1],
                "uid":self.root_uid,"cleanup":"external-full-retirement-proof-required"}

    def _inputs(self):
        need(os.getpid()==self.pid and owner_dir(self.parent,self.parent_key)
             and owner_dir(self.isolated,self.source_key),"same-session-input-root")
        verify_cache_prefix(self.repo,self.parent,self.cache,self.cache_key)
        verify_source(self.repo,self.isolated)
        need(verify_reference(self.repo)==self.reference,"same-session-reference")
        verify_host(self.reference)

    def _root(self):
        need(owner_dir(self.root,self.root_key) and self.root.parent==self.parent
             and self.root.name.startswith("wang-receiver-list-v2-tool-custody-"),"owned-fresh-root")

    def observe(self):
        need(self.state=="prepared","single-use-fresh-session")
        self.state="observing"
        try:
            self._inputs()
            self._root()
            need(not list(self.root.iterdir()),"fresh-custody-root-empty")
            self.helper=load_exact_helper(self.repo)
            verify_cache_prefix(self.repo,self.parent,self.cache,self.cache_key)
            # Only explicit future approved direct-route custody. This exact
            # no-producer branch acquires signed tools and link-only probes.
            # Never invoke the helper CLI or materialize_authority, HTTP
            # registry acquisition, or any provider producer.
            self.helper.main(self.repo,self.root,producer_git=None,source_sha=None)
            self._inputs()
            self._root()
            self.handoff_raw=canonical(verify_fresh_observation(self.root,self.helper,self.reference))
            verify_cache_prefix(self.repo,self.parent,self.cache,self.cache_key)
            self.state="observed"
            return self.handoff_raw
        except BaseException:
            self.state="retained-failure"
            # Do not assume descendant sessions have retired or remove files
            # from a possibly still-running process. External scope evidence
            # and exact root identity are required. Never expose raw error/path
            # in public output; supervisor may inspect private receipt.
            raise CustodyRetained(self.private_root_identity()) from None

    def reverify(self):
        need(self.state=="observed","fresh-session-not-observed")
        try:
            self._inputs()
            self._root()
            need(canonical(verify_fresh_observation(self.root,self.helper,self.reference))==self.handoff_raw,
                 "fresh-custody-handoff-drift")
            verify_cache_prefix(self.repo,self.parent,self.cache,self.cache_key)
            return self.handoff_raw
        except BaseException:
            self.state="retained-failure"
            raise CustodyRetained(self.private_root_identity()) from None

    # No automatic deletion, retirement claim, destructor, or context-manager
    # cleanup. The external independently reviewed supervisor owns cleanup
    # only after complete process-scope retirement proof.


def prepare_private_custody_session(isolated_source,scratch_parent):
    """Future supervisor entry, never called by default. No helper execution."""
    return PrivateCustodySession(isolated_source,scratch_parent)

