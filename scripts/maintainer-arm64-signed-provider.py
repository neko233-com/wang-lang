#!/usr/bin/env python3
"""Versioned signed-only structural candidate; base214 actual cross compile/link.
No PE execution, binary upload, asset promotion, or release authority.
Secure223 source and Rust archive custody require separately reviewed input authority."""
import collections, hashlib, importlib.util, json, lzma, os, pathlib, re
import selectors, signal, ssl, stat, struct, subprocess, sys, tarfile, time
import urllib.request

P = pathlib.Path
SOURCE_GIT = json.loads(r'''{"crates/wang-aot/src/bytes_runtime.inc":"305bf298a537ce396a83706dc201257e91178ea2","crates/wang-aot/src/clock_us.h":"79ea54a7b958294ceb439e058574fd6ab9b3046e","crates/wang-aot/src/compress_runtime.inc":"ab9f004007dca4186b1e03fd873e2e46850de165","crates/wang-aot/src/deadline_queue.inc":"2e6680fd57155a75392d3e8f99ad0a39b827a8a0","crates/wang-aot/src/deadline_runtime_fs.inc":"552de1eb427890611a3101cc53f74b7acc120008","crates/wang-aot/src/dense_list_runtime.inc":"e6b6de5e40320085a2d2773aa70753b619b65144","crates/wang-aot/src/held_byte_writer.inc":"a1374fff092432c00bc988f9eb1fb5cb927f5fb2","crates/wang-aot/src/json_parse.inc":"17ddc03c11110d445ba559335fe558bb5877c6b3","crates/wang-aot/src/local_io_fs.inc":"49a6fb00a151be63dc70bb965522ce50e5d7c012","crates/wang-aot/src/log_runtime.c":"4a09daf151b0290de2f16f8100a89def2cf1fb33","crates/wang-aot/src/mac_cooperating_writer.inc":"3ef825a33da20110836f1cf8ba9823f98b655670","crates/wang-aot/src/ordinary_worker_retire_fs.inc":"e35df847e0eb765ea5ea0b5ae7f6ad5d1ffc237f","crates/wang-aot/src/ownership_runtime.inc":"a1841be52ae982d7929f2bf7747d977b8b0dd013","crates/wang-aot/src/plugin_windows.inc":"68e8d9f78891625baf28e8a941ba71a040d965a3","crates/wang-aot/src/posix_exec.inc":"356d314cf5100e7dc18315ee90fd0521651a7666","crates/wang-aot/src/posix_fs.inc":"fbe922f3ce30561e1a7bfac0e96b68e33df445a5","crates/wang-aot/src/posix_net.inc":"9321cce7084ca93adfa89cfc868bce8ee3c3e0fe","crates/wang-aot/src/posix_net_registry.inc":"7373f38aec29028f0bcb98a7056a9ef3766406ce","crates/wang-aot/src/posix_os.inc":"3516862fa853760f6dee2c46ff9a9d94cb6f97d7","crates/wang-aot/src/posix_ready_owner.inc":"f7de9d9bbf3c9c7636e3f123a9d773b8d7126f64","crates/wang-aot/src/posix_server.inc":"7794d8689a8b8a19f3301216c9a0e3e4a131724e","crates/wang-aot/src/posix_sync.inc":"74f59a2ff02d14b334c9bfb096fed06dac57172a","crates/wang-aot/src/resume_worker_retire_fs.inc":"883051051738be4b4470b10dec6870bd49e34d3e","crates/wang-aot/src/runtime.c":"6fd6666e3dad2bdf929788f809b712001f3ef37c","crates/wang-aot/src/runtime_types.c":"7a303697b2d2c3e258c9a43342fc355ea20ff39a","crates/wang-aot/src/server_runtime.inc":"7edc54dc9e335786c14e2834afc081f0ee374b3a","crates/wang-aot/src/sha_stream.inc":"3e2251bbea9db3177237aac288b6759b6ee78d75","crates/wang-aot/src/sync_runtime.c":"fb1f0ed829e800e0cea43fb3d0d8f37ecd6dd3c8","crates/wang-aot/src/typed_deadline_custody_probe.inc":"1a876acdcced7540e50d520cf2f92775730a319c","crates/wang-aot/src/win_arm64_base_map.inc":"3d709314662d7c47e824a77e18668a0f4a0c14c5","crates/wang-aot/src/win_arm64_base_runtime.c":"36326a8b48ecbeaca3f1b6035aae9c63e646b47e","crates/wang-aot/src/win_arm64_base_slots.S":"10e1d761a650d8385a72c4a8bb24ddaf5fa790c7","crates/wang-aot/src/win_arm64_base_exports.txt":"9012d163782b76a3d7a452785bde1ad577c01ebb","crates/wang-aot/src/win_arm64_base_imports.txt":"dd667f90f5175c2955fd5a06eca543e09322fb94","LICENSE":"c48c8fd54fdf20d1a7fc203ea587300e6e0301f1"}''')
NATIVE_PIN = json.loads(r'''{"clangarm64/lib/crt2.o":{"bytes":4566,"native":{"kind":"AA64-coff","supported":true},"sha256":"7768874697681747bdb3a287d4e706d9b24bf66b1330bfd3bde9d21b44dce855"},"clangarm64/lib/crtbegin.o":{"bytes":628,"native":{"kind":"AA64-coff","supported":true},"sha256":"436a92bbedf5991ec75c5553a0cc654ab00dc336b508f9af3acbedeee1baa740"},"clangarm64/lib/crtend.o":{"bytes":628,"native":{"kind":"AA64-coff","supported":true},"sha256":"e5b5b86189e8a09f1d0078462c2132a10ccff8b1642b3500e1b8892ed990239f"},"clangarm64/lib/libmingw32.a":{"bytes":50462,"native":{"kind":"ar","member_digest":"bf4e982bd03121759dc174fcd145bebd67ec6c7015c5f48076de1f50eb143f9d","members":{"AA64-coff":32},"specials":[{"bytes":1322,"name":"/","sha256":"7dc8662a5d31d19e6f5720e53d8f2b01b7655ae5d9b8f6a23473e2cdb1b26b98"},{"bytes":1336,"name":"/","sha256":"3c99fbfc24b60d89172456460c4af0a9921c4efc58ef35c43a35b170b5c1e8b9"},{"bytes":1138,"name":"//","sha256":"eff2163667ca780d055c0194c10eb80ca57621497cf10e5cacdae26927f84ad0"}],"supported":true},"sha256":"b0b93c663bb1254fbe6e533072f7537dbc0c9a155611235269a8c90d434d680b"},"clangarm64/lib/libmingwex.a":{"bytes":474522,"native":{"kind":"ar","member_digest":"6cddafa444b05c8019f6c28682abf5bc43464f58002f3ee6e6f3a398790ea48e","members":{"AA64-coff":269},"specials":[{"bytes":7460,"name":"/","sha256":"cad85a1c170c82ecb6abf02bd0a8c316e72766dd245289e417112ef18a98c4e7"},{"bytes":7616,"name":"/","sha256":"0d305a7fc95f9193aef766d686e81d6a13021975d52e8eed114615cce2d7a501"},{"bytes":9078,"name":"//","sha256":"a0ceeac848b7351e5dc7f2f805abc37c0e5bd68e9567d2f61188d916434b4ebe"}],"supported":true},"sha256":"1a4bb27e3a5f4cc051f3d916cc50dde5bdfa68d361fb5ced006ecb9e3d9eb21e"},"clangarm64/lib/libmoldname.a":{"bytes":930,"native":{"kind":"ar","member_digest":"a0e0e553fd1600db64cc7f544256646db6c24df9947862cf4bc938e49ad3f253","members":{"AA64-coff":1},"specials":[{"bytes":4,"name":"/","sha256":"df3f619804a92fdb4057192dc43dd748ea778adc52bc498ce80524c014b81119"},{"bytes":12,"name":"/","sha256":"ee96a2e629f688c3fb2c7f70fc302a502da2927f93b0fba9b8d916b71b4e46da"},{"bytes":38,"name":"//","sha256":"c3264ee81ed7734deeac1af530cebe71b897d5e34d09138858153593a770f232"}],"supported":true},"sha256":"f427b6cd3f0ab59fbf4d51ef46bc93e59be95b884bd172792f836c5665855092"},"clangarm64/lib/libucrt.a":{"bytes":683618,"native":{"kind":"ar","member_digest":"d6d6effce5a36517c8e8fa441b23db10f73d8d35e642eab863317f730d963d42","members":{"AA64-coff":486,"AA64-short-import":2394},"specials":[{"bytes":99870,"name":"/","sha256":"e8ca419f655956d5d98a393c9bf91d90107e34b5a6d1477a8078a0daf712444b"},{"bytes":100842,"name":"/","sha256":"9ea0ba80bb55ca80f7537bca2cda2ff2d0ba26d4a0404e838e50f52c4b3ded74"},{"bytes":3216,"name":"//","sha256":"e4da093524298a1cd3935d02486976622ac5c621501d57f48e5cdda4a898ebae"}],"supported":true},"sha256":"6a37eeb2c072095a40935ba87ad2ad68bd20d0fc09fae9e821dffa74b13f00de"},"clangarm64/lib/libkernel32.a":{"bytes":424736,"native":{"kind":"ar","member_digest":"c8bed62c42149521baa4b2f7156be9d5e324494204870c7c4d5d141b37c1114a","members":{"AA64-coff":68,"AA64-short-import":1654},"specials":[{"bytes":92714,"name":"/","sha256":"d52ffe92ed9d21d836a1266ccf0db64a33cfb0478ffe992071c575f3ab55deb2"},{"bytes":92896,"name":"/","sha256":"5519429d67d7ea6a2da60286d31c95ef9b557b4adee29637a5c98941f99bdc22"},{"bytes":2276,"name":"//","sha256":"dd5531523a9e223337e655631d14c79590398967e66b59a667ce66a7cb57c542"}],"supported":true},"sha256":"9e95741b00a8a009476d37efdbe8d00a6e10b1417a08ecab6eb7fc9df5b58fd9"},"clangarm64/lib/libws2_32.a":{"bytes":83350,"native":{"kind":"ar","member_digest":"ad71c4a29c52e645c26de366fb1932f6d37f5c15409b933e65ecb409c82372e6","members":{"AA64-coff":38,"AA64-short-import":197},"specials":[{"bytes":10854,"name":"/","sha256":"2e12d2b6c6aae68aec2d3177e114ba6c54d0ac9b048041fe00103a389a6bfaf7"},{"bytes":10932,"name":"/","sha256":"0d6679ed1e4bf28488dc1929a8e69db906aed784ffff0d0d936e23a9a607f00d"},{"bytes":1492,"name":"//","sha256":"8e245c3aa6dd309582bd042b0a9aaece84e69fea2f89b30fbbc8b4e05c2a3186"}],"supported":true},"sha256":"5e69ecdcd0aab6b7ea0d3da1e80dede4ad44674105db255bfc902681cd7547b7"},"clangarm64/lib/clang/23/lib/windows/libclang_rt.builtins-aarch64.a":{"bytes":272042,"native":{"kind":"ar","member_digest":"86835df3be2b4bb8a86313ff734e8979e50858a1946c7de0531a6ba4e9a9c335","members":{"AA64-coff":290},"specials":[{"bytes":7198,"name":"/","sha256":"8f2fe7eba9d2cb79919c4a6db2077ba7ab7dfa073e6a1257afc6b383b0880ea3"},{"bytes":7676,"name":"/","sha256":"a2b8905fca25a9cebea667d6f46b9d18d829d1d0eafd487f158f7e018505d51d"},{"bytes":4698,"name":"//","sha256":"6dd4f0dbd04780327d8340583c051fe9b4a3a41b963644930967c42db80250f1"}],"supported":true},"sha256":"e5c91a91e4970a5e43729c40131191e286c7a8ce6783bfcb589843ad87320481"}}''')
CUSTODY_FILES = json.loads(r'''{"CustodyInspection.json":"432931dccf691be496efe3af6b8b6479cd57f9121e46b29072167b9fe095dbe5","Keyring.json":"fc9c31d153ab038b1acea6958d594027557b412f097baa37e2e6527ed5bd2723","compiler-rt-auth.json":"95099c6b6de416f3282347e1dafe0e30a7286443778180d1ad9c87e3797c895a","compiler-rt-observed.json":"e21848abfa77456f495efb6f8b9e5f29eb0eed5434347f1f371f66d7ca2689fe","compiler-rt.json":"8ec4d2d18d4c09e857ac60741151a3d300a9b1a162ab577aa2a29946bb09345f","crt-auth.json":"b37dada3e56b8b2c202512c1e41ca4c2d7777b7dbd1a46c7fbaa12f88435b823","crt-observed.json":"f00dbb5414eee59e7ed2654fcb929da884ca8dbefd2e7f6cd1589b760880b6d9","crt.json":"b2921ecaa83119f7a98280f063dc6dde3d88d413aa8faa4be817e50cea6c28c3","headers-auth.json":"f35b2c38d5caf4dfc62f247cf3be3fcf67292d9cac39e7bc346b34ba75f95425","headers-observed.json":"887f6f6f717d0f0605cacadb9465b24586c77dc0af8bb45b88c8581aba835f28","headers.json":"6c41e2203dd0aa83bb3abacb1d27fa0a8f705d0428702d75903a9213387edd2f"}''')

RENDERER = "scripts/build-aot-windows-arm64-base-stock.py"
SIGNED_PE = "scripts/maintainer-arm64-signed-profile-pe.py"
CUSTODY = "scripts/maintainer-arm64-msys2-input-custody.py"
R4 = "scripts/maintainer-arm64-provenance-probe.py"
EXTRA_GUARDS = {
    SIGNED_PE: "10575231221f9a27032482568c1dc389bac04ad4",
    "scripts/maintainer-arm64-authenticated-base214.py": "75d234f9ca1185c58a25525fbd571d18d3a59596",
    ".github/workflows/arm64-maintainer-authenticated-base214.yml": "8507ad6e695ee1b441b0cf15a109d834be6ab9ee",
    RENDERER: "50e7c95a294b2ade921d23387b64758db7b1d447",
    CUSTODY: "faa7142c20f8c83441c177cb17fee1180af9bcb6",
    ".github/workflows/arm64-maintainer-msys2-input-custody.yml": "926ad1b2d5abc0bf9730ca08611d4f98a1c72727",
    R4: "a96769326a475aef887ba858c75a4f7e10e0a814",
    ".github/workflows/arm64-maintainer-provenance-probe.yml": "032178ee80a2f192fe6306c69f6374264ec2d4b1",
    ".gitattributes": "a2063f23a3aca42ad9d319eaa9b6c689169fbc71",
}
SOURCE_DIR = "crates/wang-aot/src/"
UNITS = ("win_arm64_base_runtime.c", "win_arm64_base_slots.S", "runtime_types.c",
         "sync_runtime.c", "log_runtime.c")
EXPORTS = SOURCE_DIR + "win_arm64_base_exports.txt"
MAP = SOURCE_DIR + "win_arm64_base_map.inc"
IMPORTS = SOURCE_DIR + "win_arm64_base_imports.txt"
NEW_NAMES = {"wang_channel_send", "wang_task_failure_pending",
             "wang_task_record_panic", "wang_task_spawn_fallible"}
NEW_EXPORT_SHA = "a100dc7a71ea975aa3d226e931f9a006a73ab4b348dc08a83f0059c0277ef8e7"
NEW_MAP_SHA = "d51db9356f554271e5d3764c426a2ce7cd20af0ec86d6c7d5b5e6c0f5b7da715"
NEW_EXPORT_GIT = "534034c3c2da7823f529d7b1f2a92e6748a19f38"
NEW_MAP_GIT = "b35b04ed222681523266bf555dd553de053f5dc0"
RUST_MANIFEST = "https://static.rust-lang.org/dist/channel-rust-1.97.0.toml"
RUST_KEY = "https://static.rust-lang.org/rust-key.gpg.ascii"
RUST_FP = "108F66205EAEB0AAA8DD5E1C85AB96E6FA1BE5FE"
RUST_URL = "https://static.rust-lang.org/dist/2026-07-09/rustc-1.97.0-x86_64-unknown-linux-gnu.tar.xz"
RUST_SHA = "0a8787303c88b018af61b5c53a0c7024d516d175e623eeab35a35eab11dbcad0"
RUST_STEM = "rustc-1.97.0-x86_64-unknown-linux-gnu"
RUST_LLD = "rustc/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
RUST_METADATA = {
    RUST_MANIFEST: ("Manifest.toml", 845916, "3804d2666f7c12ce64205baa69b6be52f910b45b158091013264beb7aa1de7f5"),
    RUST_MANIFEST + ".sha256": ("Manifest.sha256", 91, "4938d048060b3d0a9b7cef3a669b58afb0490e5b9586a1e52894297ac255fcce"),
    RUST_MANIFEST + ".asc": ("Manifest.asc", 801, "8b20487d482b80295e2ff92ef13d5e1883345b9294783fc3e2db76b4fd02eae5"),
    RUST_KEY: ("RustKey.asc", 5326, "e54b09a439647e006b4831eec9785cbaaf3e07ab371c3a6ee6a68e1bdb9fbc6b"),
}
ZIG_STEM = "zig-x86_64-linux-0.14.1"
ZIG_URL = "https://ziglang.org/download/0.14.1/" + ZIG_STEM + ".tar.xz"
ZIG_SHA = "24aeeec8af16c381934a6cd7d95c807a8cb2cf7df9fa40d359aa884195c4716c"
ZIG_BYTES = 49086504
MAX_LOG = 4 * 1024 * 1024
MAX_JSON = 512 * 1024
MAX_PE = 32 * 1024 * 1024
MAX_OBJ = 16 * 1024 * 1024
# The exact frozen assembly intentionally contains four file-backed 4MiB
# reserves; its own bounded COFF overhead is separate from all other inputs.
MAX_SLOT_OBJ = MAX_OBJ + 1024 * 1024
SLOT_UNIT = "win_arm64_base_slots.S"
SLOT_BYTES = 4 * 1024 * 1024
MAX_ARCHIVE_BYTES = 200 * 1024 * 1024
MAX_TOOL_EXPANDED = 900 * 1024 * 1024
MAX_TOOL_FILE = 256 * 1024 * 1024
MAX_MSY_BYTES = 160_000_000
MAX_MSY_STREAM = 180_000_000
HOST_LIB = {"libc.so.6", "libm.so.6", "libdl.so.2", "libpthread.so.0",
            "librt.so.1", "libgcc_s.so.1", "libstdc++.so.6",
            "libz.so.1", "libzstd.so.1", "libtinfo.so.6",
            "libatomic.so.1", "ld-linux-x86-64.so.2",
            "libxml2.so.2", "libffi.so.8", "liblzma.so.5", "libicuuc.so.74",
            "libicudata.so.74"}
HOST_DIR = P("/usr/lib/x86_64-linux-gnu")
LOADER = P("/lib64/ld-linux-x86-64.so.2")
LLVM_NAME = re.compile(r"libLLVM(?:[-.][A-Za-z0-9_.+-]+)?\.so(?:\.[A-Za-z0-9_.+-]+)?\Z")
LINK = (
    "clangarm64/lib/crt2.o", "clangarm64/lib/crtbegin.o", *("OBJ:" + u for u in UNITS),
    "clangarm64/lib/libmingw32.a", "clangarm64/lib/libmingwex.a",
    "clangarm64/lib/libmoldname.a", "clangarm64/lib/libucrt.a",
    "clangarm64/lib/libkernel32.a", "clangarm64/lib/libws2_32.a",
    "clangarm64/lib/clang/23/lib/windows/libclang_rt.builtins-aarch64.a",
    "clangarm64/lib/crtend.o",
)
LINK_FLAGS = (
    "-lldmingw", "-ERRORLIMIT:0", "-NOLOGO", "-MLLVM:-float-abi=hard",
    "-STACK:16777216", "-BASE:5368709120", "-BUILD-ID:NO", "-MACHINE:ARM64",
    "-ALTERNATENAME:__image_base__=__ImageBase", "/nodefaultlib", "/opt:ref",
    "/dynamicbase", "/nxcompat", "/subsystem:console", "/entry:mainCRTStartup",
    "/timestamp:0", "/include:_tls_used",
)

def need(cond, why):
    if not cond:
        raise RuntimeError(why)

def sha(b):
    return hashlib.sha256(b).hexdigest()

def git(b):
    return hashlib.sha1(b"blob " + str(len(b)).encode() + b"\0" + b).hexdigest()

def digest(p, cap=MAX_TOOL_FILE):
    need(p.is_file() and not p.is_symlink() and 0 < p.stat().st_size <= cap,
         "nonregular/oversize file " + str(p))
    h = hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return {"bytes": p.stat().st_size, "sha256": h.hexdigest()}

def raw(p, cap):
    digest(p, cap)
    return p.read_bytes()

def emit(p, obj):
    b = (json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n").encode()
    need(len(b) <= MAX_JSON and not p.exists(), "metadata output bound")
    with p.open("xb") as f:
        f.write(b)

def child_env(root):
    return {"PATH": "/usr/bin:/bin", "HOME": str(root / "home"),
            "TMPDIR": str(root / "tmp"), "LC_ALL": "C", "LANG": "C", "TZ": "UTC",
            "SOURCE_DATE_EPOCH": "0", "ZIG_LOCAL_CACHE_DIR": str(root / "local"),
            "ZIG_GLOBAL_CACHE_DIR": str(root / "global")}
def fresh(p):
    need(not p.exists() and not p.is_symlink(), "new owned path required")
    p.mkdir(mode=0o700)
    for name in ("home", "tmp", "local", "global"):
        (p / name).mkdir(mode=0o700)

def run(argv, cwd, env, log, seconds=90, input_bytes=None):
    need(not log.exists() and P(argv[0]).is_absolute(), "exact absolute tool and new log")
    limit = time.monotonic() + seconds
    args = list(map(str, argv))
    p = subprocess.Popen(args, cwd=cwd, env=env, stdin=subprocess.PIPE if input_bytes is not None else subprocess.DEVNULL,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    total = 0
    try:
        if input_bytes is not None:
            p.stdin.write(input_bytes)
            p.stdin.close()
        with log.open("xb") as out, selectors.DefaultSelector() as sel:
            sel.register(p.stdout, selectors.EVENT_READ)
            while True:
                left = limit - time.monotonic()
                need(left > 0 and sel.select(left), "tool deadline: " + log.name)
                b = os.read(p.stdout.fileno(), 65536)
                if not b:
                    break
                total += len(b)
                need(total <= MAX_LOG, "bounded transcript: " + log.name)
                out.write(b)
        rc = p.wait(timeout=max(1, int(limit - time.monotonic())))
        data = log.read_bytes()
        if rc:
            raise RuntimeError("tool failed " + log.name + " exit=" + str(rc) + ": " +
                               data[-1800:].decode("utf-8", "replace"))
        return data
    finally:
        if p.poll() is None:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait(timeout=5)
        p.stdout.close()

def module(repo, name, rel):
    path = repo / rel
    need(git(raw(path, 512 * 1024)) == EXTRA_GUARDS[rel], "reviewed tool preimage")
    spec = importlib.util.spec_from_file_location(name, path)
    need(spec is not None and spec.loader is not None, "module loader")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m

def source(repo):
    out = {p: raw(repo / p, MAX_OBJ) for p in SOURCE_GIT}
    need(all(git(b) == SOURCE_GIT[p] for p, b in out.items()), "source Git preimage")
    need(all(git(raw(repo / p, MAX_OBJ)) == h for p, h in EXTRA_GUARDS.items()), "historical guard drift")
    found, todo = set(), list(UNITS)
    while todo:
        n = todo.pop()
        if n in found:
            continue
        found.add(n)
        need(SOURCE_DIR + n in out, "unreviewed quoted include")
        todo += re.findall(r'^\s*#\s*include\s*"([^"\n]+)"', out[SOURCE_DIR+n].decode("utf-8"), re.M)
    need({SOURCE_DIR+n for n in found} == set(out) - {EXPORTS, IMPORTS, "LICENSE"} and len(found) == 32,
         "exact quoted source closure")
    old_names = out[EXPORTS].decode("ascii").splitlines()
    need(len(old_names) == 210 and len(set(old_names)) == 210 and old_names == sorted(old_names)
         and not set(old_names) & NEW_NAMES and out[EXPORTS] == ("\n".join(old_names)+"\n").encode(),
         "old base export proof")
    need(out[MAP]==(".quad 210\n"+"".join(".quad "+n+"\n" for n in old_names)).encode("ascii"),"old base map exact order")
    names = sorted(set(old_names) | NEW_NAMES)
    export = ("\n".join(names) + "\n").encode("ascii")
    m = (".quad " + str(len(names)) + "\n" + "".join(".quad "+n+"\n" for n in names)).encode("ascii")
    need(len(names) == 214 and len(export) == 3622 and sha(export) == NEW_EXPORT_SHA and git(export) == NEW_EXPORT_GIT
         and len(m) == 4916 and sha(m) == NEW_MAP_SHA and git(m) == NEW_MAP_GIT, "exact base214 candidate maps")
    prior = out[IMPORTS].decode("ascii").splitlines()
    need(len(prior) == 140 and prior == sorted(set(prior)), "old import list count/order")
    out[EXPORTS] = export
    out[MAP] = m
    return out, names, prior

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise RuntimeError("redirect denied")

def fetch(url, path, cap, expected, exact=None):
    need(url in set(RUST_METADATA) | {RUST_URL, ZIG_URL} and not path.exists(), "exact tool URL")
    opener = urllib.request.build_opener(NoRedirect(), urllib.request.ProxyHandler({}),
                                         urllib.request.HTTPSHandler(context=ssl.create_default_context()))
    n = 0
    h = hashlib.sha256()
    deadline = time.monotonic() + 180
    with opener.open(urllib.request.Request(url, headers={"User-Agent": "Wang-base214-diagnostic/1"}), timeout=45) as r, path.open("xb") as f:
        need(r.status == 200 and r.geturl() == url, "tool response authority")
        declared = r.headers.get("Content-Length")
        if declared is not None:
            need(declared.isdigit() and 0 < int(declared) <= cap, "tool declared size")
        while True:
            need(time.monotonic() < deadline, "tool download deadline")
            b = r.read(1 << 20)
            if not b:
                break
            n += len(b)
            need(n <= cap, "tool download cap")
            h.update(b)
            f.write(b)
    need(n > 0 and (declared is None or int(declared) == n) and (exact is None or n == exact)
         and h.hexdigest() == expected, "tool download exact digest/extent")
    return {"bytes": n, "sha256": h.hexdigest()}

def rust_authority(t):
    import tomllib
    env = child_env(t)
    metadata = {}
    for url, (name, n, h) in RUST_METADATA.items():
        metadata[name] = fetch(url, t/name, n, h, n)
    need((t/"Manifest.sha256").read_text().split()[0] == metadata["Manifest.toml"]["sha256"], "manifest official checksum")
    key = raw(t/"RustKey.asc", 5326)
    need(git(key) == "93e2282c7ad3cdab6812a51118103ceb85c29e5c", "independent historical Rustup key bytes")
    home = t/"gnupg"
    home.mkdir(mode=0o700)
    gp = ["/usr/bin/gpg", "--no-options", "--batch", "--no-autostart", "--homedir", str(home),
          "--no-default-keyring", "--no-auto-key-retrieve", "--no-auto-check-trustdb"]
    # Use a separate exact owned keyring; never import keys or change system trust.
    ring = t/"RustKey.gpg"
    run(gp+["--output", str(ring), "--dearmor", str(t/"RustKey.asc")], t, env, t/"rust-key.log", 30)
    need(digest(ring,3860) == {"bytes":3860,"sha256":"97e694f136f8c106e8f94fdadf593d2fc10de3ff3f558536c41469aa5be7f635"},
         "exact dearmored Rust key")
    trace = run(gp+["--keyring", str(ring), "--status-fd", "1", "--verify",
                    str(t/"Manifest.asc"), str(t/"Manifest.toml")], t, env, t/"rust-sign.log", 30).decode("utf-8")
    status = [l.split() for l in trace.splitlines() if l.startswith("[GNUPG:] VALIDSIG ")]
    need(status == [["[GNUPG:]","VALIDSIG",RUST_FP,"2026-07-09","1783598755","0","4","0","1","10","00",RUST_FP]]
         and len([l for l in trace.splitlines() if l.startswith("[GNUPG:] GOODSIG ")]) == 1
         and not any(k in trace for k in ("[GNUPG:] BADSIG ","[GNUPG:] ERRSIG ","[GNUPG:] REVKEYSIG ",
                                          "[GNUPG:] EXPKEYSIG ","[GNUPG:] EXPSIG ","[GNUPG:] KEYEXPIRED ",
                                          "[GNUPG:] NO_PUBKEY ")), "Rust detached signature exact primary")
    m = tomllib.loads((t/"Manifest.toml").read_text())
    target = m["pkg"]["rustc"]["target"]["x86_64-unknown-linux-gnu"]
    need(m["manifest-version"]=="2" and m["date"]=="2026-07-09"
         and m["pkg"]["rustc"]["version"]=="1.97.0 (2d8144b78 2026-07-07)"
         and target["available"] is True and target["xz_url"]==RUST_URL and target["xz_hash"]==RUST_SHA,
         "signed rustc component row")
    return {"metadata": metadata, "signer":status[0], "component":target,
            "historical_key_git":"93e2282c7ad3cdab6812a51118103ceb85c29e5c"}

def clean_name(s):
    while s.startswith("./"):
        s = s[2:]
    s = s.rstrip("/")
    need(s and not s.startswith("/") and "\\" not in s and "\0" not in s
         and len(s)<=1024 and all(part not in ("", ".", "..") for part in s.split("/")),
         "archive path refused")
    return s

class Bound:
    def __init__(self, f, cap):
        self.f, self.cap, self.n = f, cap, 0
    def read(self, n):
        need(0 <= n <= 1<<20, "archive stream read cap")
        b = self.f.read(n)
        self.n += len(b)
        need(self.n <= self.cap, "archive stream total cap")
        return b

def consume(f, m, dest, cap):
    need(0 <= m.size <= cap, "archive member size")
    member = f.extractfile(m)
    need(member is not None, "regular member absent")
    h = hashlib.sha256()
    n = 0
    if dest:
        dest.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    out = dest.open("xb") if dest else None
    try:
        while True:
            b = member.read(1<<20)
            if not b:
                break
            n += len(b)
            need(n<=m.size, "archive member extent")
            h.update(b)
            if out:
                out.write(b)
    finally:
        if out:
            out.close()
        member.close()
    need(n==m.size, "truncated archive member")
    return {"bytes":n,"sha256":h.hexdigest()}

def trailing(stream):
    n=0
    while True:
        b=stream.read(65536)
        if not b:
            break
        n+=len(b)
        need(n<=1<<20 and not any(b), "archive extra data")

def tool_unpack(archive, dest, stem, role, r4, expansion_cap):
    need(0<expansion_cap<=MAX_TOOL_EXPANDED,"combined tool expansion cap preflight")
    dest.mkdir(mode=0o700)
    seen, rows, aliases, extracted = set(), [], {}, {}
    size = 0
    with lzma.open(archive, "rb") as x:
        stream = Bound(x, expansion_cap + 32*1024*1024)
        with tarfile.open(fileobj=stream, mode="r|") as f:
            for m in f:
                name=clean_name(m.name)
                need(name not in seen and len(seen)<30000, "tool archive duplicate/member count")
                seen.add(name)
                need(name==stem or name.startswith(stem+"/"), "tool archive root")
                if name==stem:
                    need(m.isdir(), "tool root directory")
                    continue
                rel=name[len(stem)+1:]
                selected = (rel in {"zig","LICENSE"} or rel.startswith("lib/")) if role=="zig" else (
                    rel==RUST_LLD or (rel.startswith("rustc/lib/") and len(P(rel).parts)==3 and LLVM_NAME.fullmatch(P(rel).name)) )
                if m.isdir():
                    rows.append([rel,"dir"])
                    continue
                if m.issym() and role=="rust" and selected and len(P(rel).parts)==3 and LLVM_NAME.fullmatch(P(rel).name):
                    # Only a same-directory signed LLVM SONAME alias, never a path escape.
                    target=m.linkname
                    need(LLVM_NAME.fullmatch(target) and target!=P(rel).name, "unsupported LLVM alias")
                    aliases[rel]="rustc/lib/"+target
                    rows.append([rel,"alias",target])
                    continue
                need(m.isfile(), "unreviewed tool archive alias or special")
                size+=m.size
                need(size<=expansion_cap, "tool archive expanded cap")
                item=consume(f,m,dest/rel if selected else None,MAX_TOOL_FILE)
                rows.append([rel,"file",item["bytes"],item["sha256"]])
                if selected:
                    extracted[rel]=item
        trailing(stream)
    if role=="zig":
        need({"zig","LICENSE","lib/std/std.zig"}<=set(extracted) and any(p.startswith("lib/include/") for p in extracted),
             "missing Zig exact executable/resource roots")
        for rel,g in r4.SOURCE_BLOBS.items():
            need(rel in extracted and git(raw(dest/rel,MAX_OBJ))==g, "historic Zig source/notice byte pin")
        tool=dest/"zig"
    else:
        need(RUST_LLD in extracted, "signed rust-lld missing")
        for rel,target in aliases.items():
            need(target in extracted, "LLVM alias target is not signed regular member")
            (dest/rel).symlink_to(P(target).name)
        tool=dest/RUST_LLD
    tool.chmod(0o700)
    return {"all_member_map":sha(json.dumps(sorted(rows),separators=(",",":"),ensure_ascii=True).encode()),
            "member_count":len(seen),"expanded_regular_bytes":size,"selected_count":len(extracted),
            "selected_map":sha(json.dumps(extracted,sort_keys=True,separators=(",",":")).encode()),
            "aliases":aliases,"tool":digest(tool)}

def tool_tree_identity(root, receipt):
    rows={}
    aliases={}
    for p in sorted(root.rglob("*")):
        rel=str(p.relative_to(root))
        if p.is_symlink():
            target=os.readlink(p)
            need(rel in receipt["aliases"] and receipt["aliases"][rel]==str((P(rel).parent/target)),
                 "tool alias drift")
            aliases[rel]=receipt["aliases"][rel]
        elif p.is_file():
            n=p.stat().st_size
            need(0<=n<=MAX_TOOL_FILE,"tool selected tree file bound")
            h=hashlib.sha256()
            with p.open("rb") as f:
                for b in iter(lambda:f.read(1<<20),b""):h.update(b)
            rows[rel]={"bytes":n,"sha256":h.hexdigest()}
        else:need(p.is_dir(),"tool selected tree special file")
    need(aliases==receipt["aliases"] and len(rows)==receipt["selected_count"]
         and sha(json.dumps(rows,sort_keys=True,separators=(",",":")).encode())==receipt["selected_map"],
         "immutable selected author tool tree")

def readelf(path, t, env, label):
    data=run(["/usr/bin/readelf","-W","-l","-d",str(path)],t,env,t/(label+".elf.log"),15).decode("utf-8")
    interp=re.findall(r"\[Requesting program interpreter: ([^\]]+)\]",data)
    needed=re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]",data)
    return {"interpreter":interp,"needed":needed,
            "rpaths":re.findall(r"\((?:RPATH|RUNPATH)\).*?\[([^\]]+)\]",data)}

def tool_launch(tool, auth_root, rustlib, t, label):
    env=child_env(t)
    desc=readelf(tool,t,env,label)
    if not desc["interpreter"]:
        need(not desc["needed"] and not desc["rpaths"], "nonstatic tool without loader")
        return [str(tool)], {"elf":desc,"tool":digest(tool),"dependencies":{}}
    need(desc["interpreter"]==[str(LOADER)], "exact Linux x64 ELF interpreter")
    loader=LOADER.resolve(strict=True)
    need(loader.is_relative_to(HOST_DIR) and loader.name=="ld-linux-x86-64.so.2", "loader actual host path")
    argv=[str(loader),"--inhibit-cache"]
    if rustlib:
        argv+=["--library-path",str(rustlib)]
    listing_raw=run(argv+["--list",str(tool)],t,env,t/(label+".loader.log"),15)
    # Preserve the exact bounded loader listing before parsing/identity refusal.
    # This is disposable trusted-runner metadata, not a tool or vendor payload.
    need(label in {"rust-lld","zig","rust-lld-repeat","zig-repeat"} and
         0<len(listing_raw)<=16384 and all(x in (9,10,13) or 32<=x<=126 for x in listing_raw),
         "loader listing metadata bound/encoding")
    emit(t.parent/"evidence"/("Loader-"+label+".json"),{
         "scope":"observed host loader listing before identity admission; no tool launch or provider proof",
         "label":label,"bytes":len(listing_raw),"sha256":sha(listing_raw),"raw_hex":listing_raw.hex()})
    listing=listing_raw.decode("ascii").splitlines()
    resolved={}
    virtual=[]
    for line in listing:
        line=line.strip()
        if re.fullmatch(r"linux-vdso\.so\.1 \(0x[0-9a-f]+\)",line):
            virtual.append("linux-vdso.so.1")
            continue
        m=re.fullmatch(r"(\S+) => (/\S+) \(0x[0-9a-f]+\)",line)
        if m:
            name,path=m.groups()
            # glibc can report the exact interpreter as an absolute arrow key.
            # Only this pinned alias may canonicalize to the admitted loader name.
            if "/" in name:
                need(name==str(LOADER) and P(path).resolve(strict=True)==loader,
                     "unreviewed absolute host loader dependency")
                name=loader.name
        else:
            m=re.fullmatch(r"(/\S+) \(0x[0-9a-f]+\)",line)
            need(m is not None, "unresolved host loader dependency")
            path=m[1]
            name=P(path).name
        need(name not in resolved and "/" not in name, "duplicate host needed name")
        real=P(path).resolve(strict=True)
        if llvm := (LLVM_NAME.fullmatch(name) is not None):
            need(rustlib and real.parent==rustlib and LLVM_NAME.fullmatch(real.name) and real.is_relative_to(auth_root),
                 "LLVM runtime outside signed component")
        else:
            need(name in HOST_LIB and real.parent==HOST_DIR, "unreviewed system loader dependency")
        resolved[name]={"path":path,"real":str(real),"raw":digest(real)}
    need(len(virtual)<=1 and len(resolved)<=32, "loader entry bounds")
    # Inspect DT_NEEDED closure for every actual loader mapping, no missing transitive names.
    for i,(name,row) in enumerate(sorted(resolved.items())):
        row["elf"]=readelf(P(row["real"]),t,env,label+"-dep-"+str(i))
    def reviewed_rpaths(d, real, allowed):
        for group in d["rpaths"]:
            for entry in group.split(":"):
                need(entry.startswith("$ORIGIN") or entry.startswith("${ORIGIN}") or entry.startswith("/"), "unknown loader search substitution")
                expanded=entry.replace("${ORIGIN}",str(real.parent)).replace("$ORIGIN",str(real.parent))
                need("$" not in expanded and P(expanded).is_absolute() and P(expanded).resolve().is_relative_to(allowed), "loader search path escapes authority")
    reviewed_rpaths(desc,tool,auth_root)
    for row in resolved.values():
        p=P(row["real"]);reviewed_rpaths(row["elf"],p,auth_root if p.is_relative_to(auth_root) else HOST_DIR)
    names=set(resolved)
    need(set(desc["needed"])<=names and all(set(r["elf"]["needed"])<=names for r in resolved.values()),
         "incomplete measured DT_NEEDED closure")
    return argv+[str(tool)], {"elf":desc,"tool":digest(tool),"loader":digest(loader),
              "dependencies":resolved,"virtual_kernel_mapping":virtual}

def package_unpack(c, role, archive, root, observed, env):
    z=subprocess.Popen(["/usr/bin/zstd","-q","-dc",str(archive)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                       env=env,start_new_session=True)
    seen, tree, nbytes, saved=set(),[],0,{}
    try:
        stream=Bound(z.stdout,MAX_MSY_STREAM)
        with tarfile.open(fileobj=stream,mode="r|") as f:
            for m in f:
                name=clean_name(m.name)
                need(name not in seen and len(seen)<5000,"package member duplicate/count")
                seen.add(name)
                if m.isdir():
                    tree.append([name,"dir"])
                    continue
                need(m.isfile(),"package nonregular member")
                nbytes+=m.size
                need(nbytes<=MAX_MSY_BYTES,"package expanded cap")
                wanted=(name in NATIVE_PIN or name in c.NOTICE_EXPECTED[role] or
                        role=="headers" and name.startswith("clangarm64/include/"))
                item=consume(f,m,root/name if wanted else None,32_000_000)
                tree.append([name,"file",item["bytes"],item["sha256"]])
                if wanted:saved[name]=item
        trailing(stream)
        z.stdout.close()
        err=z.stderr.read(4096)
        need(z.wait(timeout=15)==0,"zstd package failure "+err.decode("utf-8","replace")[:256])
    finally:
        if z.poll() is None:
            os.killpg(z.pid,signal.SIGKILL)
            z.wait(timeout=5)
        z.stdout.close()
        z.stderr.close()
    got=sha(json.dumps(sorted(tree),separators=(",",":"),ensure_ascii=True).encode())
    need(got==observed["sorted_all_entry_map_sha256"] and len(seen)==observed["member_count"]
         and nbytes==observed["regular_expanded_bytes"],"signed package raw tree drift")
    for n,pin in NATIVE_PIN.items():
        if n in saved:
            rb=raw(root/n,32_000_000)
            need(saved[n]=={k:pin[k] for k in ("bytes","sha256")} and c.native(rb)==pin["native"],"selected AA64 input raw/native drift")
    for n,h in c.NOTICE_EXPECTED[role].items():
        need(n in saved and saved[n]["sha256"]==h,"selected notice drift")
    if role=="headers":
        need(root.joinpath("clangarm64/include/windows.h").is_file(),"signed header root")
    return {"map":got,"selected":saved}

def make_tokens(data):
    # Make dependency line; preserve bytes separately; only escaped single characters and continuations.
    s=data.decode("utf-8","strict").replace("\\\r\n","").replace("\\\n","")
    need("$" not in s and "\0" not in s and s.count(":")==1,"unreviewed depfile syntax")
    left,right=s.split(":",1)
    def tokens(text):
        out=[];b=[];i=0
        while i<len(text):
            ch=text[i];i+=1
            if ch=="\\":
                need(i<len(text),"dangling dependency escape")
                b.append(text[i]);i+=1
            elif ch.isspace():
                if b:out.append("".join(b));b=[]
            else:b.append(ch)
        if b:out.append("".join(b))
        return out
    return tokens(left),tokens(right)

def dependency_graph(path,obj,root,source_root,resource,headers):
    b=raw(path,MAX_LOG)
    targets,items=make_tokens(b)
    need(len(targets)==1 and (root/P(targets[0])).resolve()==obj and 0<len(items)<=2048,"depfile target/count")
    kinds={"source":source_root,"resource":resource,"headers":headers}
    out=[]
    for f in items:
        p=P(f)
        if not p.is_absolute():p=root/p
        real=p.resolve(strict=True)
        match=[(k,x) for k,x in kinds.items() if real.is_relative_to(x)]
        need(len(match)==1 and not p.is_symlink(),"unexpected compiler dependency: "+str(p))
        k,base=match[0]
        out.append({"class":k,"path":str(real.relative_to(base)),"raw":digest(real,MAX_OBJ)})
    need(len({(r["class"],r["path"]) for r in out})==len(out),"duplicate compiler dependency")
    return {"depfile_raw":digest(path,MAX_LOG),"rows":out}

def verify_search(trace, roots, is_c):
    text=trace.decode("utf-8","replace")
    lines=text.splitlines();active=False;actual=[]
    for line in lines:
        if line.startswith('#include "') or line.startswith("#include <"):
            active=True
            continue
        if active and line=="End of search list.":
            active=False
            continue
        if active and line.startswith(" "):
            value=line.strip()
            need(value in roots,"unexpected compiler include search: "+value)
            actual.append(value)
    need(not active and (not is_c or set(actual)==set(roots)),"unmeasured compiler include search")
    return actual

# Zig 0.14.1 adds bundled libc include roots independently of -nostdinc.
# Compile only against our explicit source/resource/signed MSYS2 roots.
# Keep the exact MinGW UCRT and Windows-minimum macros Zig previously added.
def compiler_include_flags(root,sr,resource,hdr):
    return ["cc","-target","aarch64-windows-gnu","-g0","-nostdinc","-nostdlib",
            "-D__MSVCRT_VERSION__=0xE00","-D_WIN32_WINNT=0x0a00",
            "-I",str(sr),"-isystem",str(resource),"-isystem",str(hdr),
            "-ffile-prefix-map="+str(root)+"=/wang/build"]

C_FLAGS = ("-O2","-std=c11","-ffreestanding","-fno-builtin","-fno-stack-protector",
           "-ffunction-sections","-fdata-sections","-DWANG_FREESTANDING",
           "-Werror=implicit-function-declaration","-fms-extensions")

PROBE_SOURCE = (b"#if !defined(__MSVCRT_VERSION__) || __MSVCRT_VERSION__ != 0xE00\n"
                b"#error unexpected UCRT macro\n#endif\n"
                b"#if !defined(_WIN32_WINNT) || _WIN32_WINNT != 0x0a00\n"
                b"#error unexpected Windows minimum macro\n#endif\n"
                b"WANG_AUTHENTICATED_ZIG_INCLUDE_PROBE_OK\n")

def compiler_include_probe(t,ziglaunch,resource,evidence):
    # Independent scratch/caches; this synthetic preprocessor-only probe never
    # reads signed or vendor header contents and never emits an object.
    p=t/"compiler-include-probe";fresh(p)
    sr=p/"src";sr.mkdir(mode=0o700)
    hdr=p/"headers";hdr.mkdir(mode=0o700)
    src=sr/"include-probe.c";src.write_bytes(PROBE_SOURCE)
    search=[str(sr),str(resource),str(hdr)]
    argv=ziglaunch+compiler_include_flags(p,sr,resource,hdr)+list(C_FLAGS)+["-v","-E",str(src)]
    log=p/"include-probe.log"
    try:
        trace=run(argv,p,child_env(p),log,20)
    finally:
        if log.is_file():
            b=raw(log,65536)
            need(all(x in (9,10,13) or 32<=x<=126 for x in b),"compiler include probe metadata encoding")
            emit(evidence/"CompilerIncludeProbe.json",{
                "scope":"synthetic preprocessor-only include and macro observation; no provider output",
                "source_sha256":sha(PROBE_SOURCE),"argv":argv,"bytes":len(b),"sha256":sha(b),"raw_hex":b.hex()})
    need(verify_search(trace,search,True)==search,"compiler include probe search order")
    need(trace.decode("ascii").splitlines().count("WANG_AUTHENTICATED_ZIG_INCLUDE_PROBE_OK")==1,
         "compiler include probe macro marker")

def coff_symbols(b,role):
    if role=="AA64-short-import":
        need(len(b)>=20 and b[:4]==b"\0\0\xff\xff" and b[6:8]==b"\x64\xaa","short import identity")
        need(len(b)==20+int.from_bytes(b[12:16],"little"),"short import payload extent")
        parts=b[20:].split(b"\0")
        need(len(parts)>=3 and parts[-1]==b"" and parts[0] and parts[1],"short import names")
        sym,dll=parts[:2]
        flags=int.from_bytes(b[18:20],"little")
        need(flags&~0x1f==0 and flags&3<=2,"short import reserved/type flags")
        typ=(flags>>2)&7
        ext=sym
        if typ==0:raise RuntimeError("ordinal short import not supported")
        if typ in (2,3) and ext[:1] in (b"?",b"@",b"_"):ext=ext[1:]
        if typ==3:ext=ext.split(b"@",1)[0]
        if typ==4:
            need(len(parts)==4 and parts[2],"import exportas")
            ext=parts[2]
        need(typ in (1,2,3,4),"short import name type")
        if typ in (1,2,3):need(len(parts)==3,"unexpected short import name fields")
        defined={sym.decode("ascii"),("__imp_"+sym.decode("ascii"))}
        return defined,defined,dll.decode("ascii")+"!"+ext.decode("ascii")
    need(role=="AA64-coff" and len(b)>=20 and b[:2]==b"\x64\xaa","native COFF object required")
    symoff, count=struct.unpack_from("<II",b,8)
    if count==0:return set(),set(),None
    need(count<100000 and 20<=symoff<=len(b)-18*count-4,"COFF symbol table bounds")
    stringoff=symoff+18*count
    strings=struct.unpack_from("<I",b,stringoff)[0]
    need(4<=strings<=len(b)-stringoff,"COFF string table extent")
    out=set();external=set();i=0
    while i<count:
        off=symoff+i*18
        name=b[off:off+8]
        if name[:4]==b"\0"*4:
            k=struct.unpack_from("<I",name,4)[0]
            need(4<=k<strings,"COFF symbol string offset")
            end=b.find(b"\0",stringoff+k,stringoff+strings)
            need(end>=0,"COFF unterminated name")
            name=b[stringoff+k:end]
        else:name=name.split(b"\0",1)[0]
        section=struct.unpack_from("<h",b,off+12)[0]
        aux=b[off+17]
        need(i+aux<count,"COFF auxiliary extent")
        if section>0 and name:
            text=name.decode("utf-8","strict")
            out.add(text)
            if b[off+16]==2:external.add(text)
        i+=1+aux
    return out,external,None

def members(c,b):
    need(b.startswith(b"!<arch>\n"),"native archive only")
    rows=[];pos=8;idx=0;long=b""
    while pos<len(b):
        need(idx<20000 and pos+60<=len(b),"archive member bound")
        h=b[pos:pos+60];n=h[:16].rstrip(b" ");size=h[48:58].strip()
        need(h[58:60]==b"\x60\n" and size.isdigit(),"archive header")
        size=int(size);start=pos+60;end=start+size
        need(end<=len(b),"archive member extent")
        body=b[start:end]
        if n==b"//":long=body
        elif n!=b"/":
            if n.startswith(b"/"):
                need(n[1:].isdigit() and int(n[1:])<len(long),"long archive name index")
                k=int(n[1:]);tail=long[k:]
                ends=[tail.find(x) for x in (b"\x00",b"/\n") if tail.find(x)>=0]
                need(ends,"unterminated long archive name")
                name=tail[:min(ends)].decode("utf-8","strict")
            else:name=n.rstrip(b"/").decode("utf-8","strict")
            full_name=name
            need(0<len(full_name.encode("utf-8"))<=4096 and "\0" not in full_name,"archive full member name bound")
            name=P(full_name).name  # LLD reports the basename; identity retains the full raw name/header.
            need(name and re.fullmatch(r"[A-Za-z0-9_.$+@~-]+",name),"unreviewed archive member name")
            kind=c.object_role(body)
            syms,external,imp=coff_symbols(body,kind)
            rows.append({"name":name,"full_name":full_name,"raw_header_hex":h.hex(),
                         "index":idx,"offset":start,"bytes":size,"sha256":sha(body),
                         "kind":kind,"symbols":syms,"external_symbols":external,"import":imp})
        pos=end+(size&1);idx+=1
    need(pos==len(b) and rows,"archive final extent")
    return rows

def selected_trace_observation(log, ordinal, evidence, label="SelectedTrace"):
    need(label in ("SelectedTrace","ShadowTrace"),"exact selection trace evidence role")
    # Actual exact selection metadata only; retain raw line bytes via ASCII text
    # including their EOL. Never publish unrelated diagnostics, PE, or archives.
    need(0<len(log)<=MAX_LOG,"bounded raw link transcript")
    rows=[];count=0;size=0;line_count=0;valid=True
    for line_count,raw_line in enumerate(log.splitlines(keepends=True),1):
        if not raw_line.startswith((b"rust-lld: Reading ",b"rust-lld: Loaded ")):continue
        count+=1;size+=len(raw_line)
        payload=raw_line.rstrip(b"\r\n")
        if (not 0<len(payload)<=1024 or any(not 32<=x<=126 for x in payload)
            or raw_line[len(payload):] not in (b"",b"\n",b"\r\n") or count>1024 or size>65536):
            valid=False
        if valid:rows.append({"line":line_count,"raw_ascii":raw_line.decode("ascii")})
    row={"scope":"bounded actual authenticated linker selection trace; no PE execution or archive bytes",
         "ordinal":ordinal,"raw_log":{"bytes":len(log),"sha256":sha(log)},"line_count":line_count,
         "selection_count":count,"selection_bytes":size,"complete":valid,"rows":rows if valid else None}
    emit(evidence/(label+str(ordinal)+".json"),row)
    need(valid,"selected trace metadata exceeds exact bounded encoding or capacity")

def exact_lld_lines(log):
    # Authenticated argv0 rust-lld, LLVM COFF Driver/ErrorHandler logName.
    # Non-selection informational prose is not a member authority.
    need(0<len(log)<=MAX_LOG,"bounded raw link transcript")
    for line in log.decode("utf-8","strict").splitlines():
        if line.startswith("rust-lld: "):
            msg=line[10:]
            if msg.startswith(("Reading ","Loaded ")):
                need(all(32<=ord(x)<=126 for x in line) and len(line)<=1024,
                     "selection trace line bounds")
                yield line,msg
        elif re.match(r"^(?:[^:\s]+: )?(?:Reading|Loaded) ",line):
            raise RuntimeError("unreviewed linker selection prefix")

def coff_tls_sections(b):
    # Only actual native COFF inputs; resolve long section names from exact
    # COFF string-table bytes, not a guessed basename or output PE alignment.
    need(len(b)>=20,"TLS input COFF header")
    machine,nsec,_,symoff,nsyms,optional,_=struct.unpack_from("<HHIIIHH",b)
    need(machine==0xaa64 and 0<nsec<=4096 and optional==0 and 20+40*nsec<=len(b),
         "TLS input exact AA64 COFF shape")
    end=20+40*nsec;strings=None
    if symoff:
        pos=symoff+18*nsyms
        need(symoff>=end and pos+4<=len(b),"TLS COFF symbol table range")
        n=struct.unpack_from("<I",b,pos)[0]
        need(n>=4 and pos+n<=len(b),"TLS COFF string table extent")
        strings=b[pos:pos+n]
    out=[]
    for i in range(nsec):
        at=20+40*i;name=b[at:at+8].rstrip(b"\x00")
        if name.startswith(b"/"):
            need(strings is not None and name[1:].isdigit(),"TLS COFF long section name")
            n=int(name[1:]);need(4<=n<len(strings),"TLS COFF name offset")
            k=strings.find(b"\x00",n);need(n<k<=min(len(strings),n+1024),"TLS COFF name extent")
            name=strings[n:k]
        if not name.startswith(b".tls"):continue
        need(re.fullmatch(rb"\.tls(?:\$[A-Za-z0-9_.]+)?",name) is not None,"unreviewed TLS input section")
        flags=struct.unpack_from("<I",b,at+36)[0];code=(flags>>20)&15
        need(1<=code<=14,"explicit TLS input section alignment")
        size,ptr=struct.unpack_from("<II",b,at+16)
        need(0<size<=1024*1024 and ptr>=end and ptr+size<=len(b),"TLS input section raw bounds")
        out.append({"index":i+1,"name":name.decode("ascii"),"alignment":1<<(code-1),"flags":flags,
                    "bytes":size,"sha256":sha(b[ptr:ptr+size])})
    return out

def loaded_cause(line):
    m=re.fullmatch(r"Loaded ([^()]+)\(([^()]+)\) for (\S+)",line)
    if m:return m.groups()
    # LLVM COFF Symbols.cpp maybeDemangleSymbol renders __imp_ as this
    # dllimport prefix. Admit ONLY the exact actually observed signed CRT
    # member/reason, reconstructed to its native external symbol for pick().
    if line=="Loaded libucrt.a(libarm64_libucrt_extra_a-__initenv.o) for __declspec(dllimport) __initenv":
        return ("libucrt.a","libarm64_libucrt_extra_a-__initenv.o","__imp___initenv")
    return None

ALIAS_ARCHIVE="libucrt.a"
ALIAS_MEMBER="api-ms-win-crt-runtime-l1-1-0.dll"
ALIAS_SYMBOL="_XcptFilter"
ALIAS_TARGET="_seh_filter_exe"
ALIAS_IMPORT=ALIAS_MEMBER+"!"+ALIAS_TARGET

def exact_weak_alias_probe(b):
    """Decode only the actual signed alias candidate class, not general weak defs.
    Compare member bytes to the exact official generator shape; never synthesize
    a link input. Return bounded observed roles even when the shape is rejected."""
    if not (20<=len(b)<=4096 and b[:2]==b"\x64\xaa" and b"_XcptFilter\x00" in b):
        return None
    machine,nsec,stamp,symoff,count,optional,flags=struct.unpack_from("<HHIIIHH",b)
    report={"header":[machine,nsec,stamp,symoff,count,optional,flags],"section":None,
            "target":None,"alias":None,"aux":None,"exact_generator":False}
    if nsec!=1 or symoff!=60 or count!=5 or len(b)<154:return report
    section=struct.unpack_from("<8sIIIIIIHHI",b,20)
    report["section"]={"name_hex":section[0].hex(),"fields":list(section[1:])}
    st=symoff+18*count;n=struct.unpack_from("<I",b,st)[0]
    if n<4 or st+n!=len(b):return report
    def symbol(i):
        p=symoff+i*18;name=b[p:p+8]
        if name[:4]!=bytes(4):return None
        k=struct.unpack_from("<I",name,4)[0]
        if not 4<=k<n:return None
        end=b.find(b"\x00",st+k,st+n)
        if end<0:return None
        try:value=b[st+k:end].decode("ascii")
        except UnicodeError:return None
        v,sec,typ,storage,aux=struct.unpack_from("<IhHBB",b,p+8)
        return {"index":i,"name":value,"name_offset":k,"value":v,"section":sec,"type":typ,"storage":storage,"aux_count":aux}
    target=symbol(2);alias=symbol(3);report["target"]=target;report["alias"]=alias
    tag,search=struct.unpack_from("<II",b,symoff+4*18)
    report["aux"]={"tag_index":tag,"search":search,"reserved_hex":b[symoff+4*18+8:symoff+5*18].hex()}
    if target is None or alias is None:return report
    # LLVM COFFImportFile.cpp createWeakExternal exactly five records, one
    # empty LNK_INFO|LNK_REMOVE .drectve section, no code or storage.
    aliasname=alias["name"];targetname=target["name"]
    if (aliasname,targetname) not in ((ALIAS_SYMBOL,ALIAS_TARGET),("__imp_"+ALIAS_SYMBOL,"__imp_"+ALIAS_TARGET)):return report
    targetraw=targetname.encode("ascii")+b"\x00";aliasraw=aliasname.encode("ascii")+b"\x00"
    def sym(name,v,sec,typ,storage,aux):return struct.pack("<8sIhHBB",name,v,sec,typ,storage,aux)
    expected=struct.pack("<HHIIIHH",0xaa64,1,0,60,5,0,0)
    expected+=struct.pack("<8sIIIIIIHHI",b".drectve",0,0,0,0,0,0,0,0,0xA00)
    expected+=sym(b"@comp.id",0,-1,0,3,0)+sym(b"@feat.00",0,-1,0,3,0)
    expected+=sym(struct.pack("<II",0,4),0,0,0,2,0)
    expected+=sym(struct.pack("<II",0,4+len(targetraw)),0,0,0,105,1)
    expected+=struct.pack("<II10s",2,3,bytes(10))
    expected+=struct.pack("<I",4+len(targetraw)+len(aliasraw))+targetraw+aliasraw
    report["exact_generator"]=b==expected
    return report

def signed_short_import_header(b):
    syms,external,imp=coff_symbols(b,"AA64-short-import")
    sig1,sig2,version,machine,stamp,n,hint,flags=struct.unpack_from("<HHHHIIHH",b)
    text=b[20:].split(b"\x00")
    return {"signature":[sig1,sig2],"version":version,"machine":machine,"timestamp":stamp,
            "payload_bytes":n,"hint_or_ordinal":hint,"type":flags&3,"name_type":(flags>>2)&7,
            "symbol":text[0].decode("ascii"),"dll":text[1].decode("ascii"),
            "export_as":text[2].decode("ascii") if len(text)==4 else None,"named_import":imp}

def exact_terminal_iat(pe, named):
    r,n=pe.dir(1);slots=[]
    for q in range(pe.off(r,n),pe.off(r,n)+n,20):
        ilt,stamp,fw,d,iat=struct.unpack_from("<IIIII",pe.b,q)
        if not any((ilt,stamp,fw,d,iat)):break
        dll=pe.name(d)
        for k in range(513):
            v=struct.unpack_from("<Q",pe.b,pe.off(ilt+8*k,8))[0]
            need(v==struct.unpack_from("<Q",pe.b,pe.off(iat+8*k,8))[0],"alias terminal IAT/ILT mismatch")
            if not v:break
            if dll+"!"+pe.name(v+2)==named:slots.append(iat+8*k)
        else:raise RuntimeError("alias terminal IAT count")
    dr,dn=pe.dir(12)
    need(len(slots)==1 and dr<=slots[0] and slots[0]+8<=dr+dn,"alias terminal exact named IAT slot")
    return slots[0]

def attribution(c, paths, log, mapfile, pe_imports, units, pe, report, discarded=None):
    catalog={};archive_bytes={}
    for p in paths:
        if p.suffix==".a":
            need(p.name not in catalog,"archive basename collision")
            data=raw(p,32_000_000);archive_bytes[p.name]=data
            catalog[p.name]=members(c,data)
    def member_body(ar,row):
        b=archive_bytes[ar][row["offset"]:row["offset"]+row["bytes"]]
        need(len(b)==row["bytes"] and sha(b)==row["sha256"],"selected raw archive member drift")
        return b
    def identity(ar,row):
        return {"archive":ar,**{k:v for k,v in row.items() if k not in ("symbols","external_symbols")}}
    weak=[]
    for row in catalog.get(ALIAS_ARCHIVE,[]):
        if row["name"]==ALIAS_MEMBER and row["kind"]=="AA64-coff":
            probe=exact_weak_alias_probe(member_body(ALIAS_ARCHIVE,row))
            if probe is not None:weak.append((row,probe))
    report["weak_candidate_count"]=len(weak)
    report["weak_candidates"]=[{"member":identity(ALIAS_ARCHIVE,row),"probe":probe} for row,probe in weak] if len(weak)<=16 else None
    need(len(weak)<=16,"observed signed weak alias candidate bound")
    read=collections.Counter();direct=collections.Counter();reading_sequence=[];loaded=[];map_rows=[]
    names={p.name for p in paths}|{p.name for p in units}
    for raw_line,line in exact_lld_lines(log):
        m=re.fullmatch(r"Reading (\S+)",line)
        if m:
            ident=m[1]
            q=re.fullmatch(r"([^()]+)\(([^()]+)\)",ident)
            if q:
                ar,member=q.groups()
                need(ar in catalog and any(r["name"]==member for r in catalog[ar]),"unreviewed link member")
                read[(ar,member)]+=1
                reading_sequence.append([ar,member])
            else:
                need(ident in names or ident in {str(p) for p in paths+units},
                     "unreviewed link input path: "+ident)
                direct[P(ident).name]+=1
            continue
        cause=loaded_cause(line)
        if cause is not None:
            loaded.append(cause)
        elif line.startswith(("Reading ","Loaded ")):
            raise RuntimeError("unsupported linker selection trace")
    need(direct==collections.Counter({n:1 for n in names}),"incomplete or duplicate exact direct linker input reads")
    report["loaded_count"]=len(loaded)
    candidates=[];valid=len(loaded)<=128
    for ar,member,sym in loaded:
        rows=[r for r in catalog.get(ar,[]) if r["name"]==member and sym in r["external_symbols"]]
        item={"cause":[ar,member,sym],"count":len(rows),"candidates":[identity(ar,r) for r in rows] if len(rows)<=16 else None}
        if len(rows)>16:valid=False
        if valid:
            candidates.append(item)
            if len(json.dumps(candidates,separators=(",",":")).encode())>65536:valid=False
    report["loaded_candidates"]=candidates if valid else None
    need(valid,"bounded all Loaded member candidate metadata")
    stems={P(n).stem:n for n in catalog};alias_map=[];map_records=[];map_count=0;map_bytes=0;map_valid=True
    for lineno,line in enumerate(raw(mapfile,MAX_OBJ).decode("utf-8").splitlines(),1):
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m:
            owner=m[3]
            if ":" in owner:
                archive,member=owner.split(":",1)
                need(archive in stems,"unexpected archive map owner")
                map_rows.append((stems[archive],member,m[1]))
                map_count+=1;map_bytes+=len(line.encode("utf-8"))
                if map_count>1024 or map_bytes>65536 or len(line)>1024 or any(ord(c)!=9 and not 32<=ord(c)<=126 for c in line):map_valid=False
                if map_valid:map_records.append({"line":lineno,"raw":line})
            else:
                need(owner in names or owner in ("<absolute>","<linker-defined>","<common>"),"unexpected map object owner")
            if m[1] in (ALIAS_SYMBOL,ALIAS_TARGET,"__imp_"+ALIAS_TARGET,"__imp_"+ALIAS_SYMBOL):
                alias_map.append({"symbol":m[1],"va":int(m[2],16),"owner":owner,"line":lineno})
    report["map_archive_count"]=map_count;report["map_archive_bytes"]=map_bytes
    report["map_archive_rows"]=map_records if map_valid else None
    report["alias_map"]=alias_map if len(alias_map)<=8 else None
    need(map_valid and len(alias_map)<=8,"bounded exact archive map observation")
    selected={}
    def pick(ar,member,sym,kind=None):
        need(ar in catalog,"unknown link archive")
        rows=[r for r in catalog[ar] if r["name"]==member and sym in r["external_symbols" if kind else "symbols"] and (kind is None or r["kind"]==kind)]
        if len(rows)!=1:
            report["failed_pick"]={"cause":[ar,member,sym],"kind":kind,"count":len(rows),
                                   "candidates":[identity(ar,r) for r in rows] if len(rows)<=16 else None}
        need(len(rows)==1,"ambiguous or absent archive member for symbol "+ar+"("+member+") "+sym)
        row=rows[0];key=(ar,row["index"]);selected[key]=row
        return row
    need(len(loaded)==len(set(loaded)),"duplicate linker Loaded cause")
    loaded_members=set();alias_row=None
    for ar,member,sym in loaded:
        if (ar,member,sym)==(ALIAS_ARCHIVE,ALIAS_MEMBER,ALIAS_SYMBOL):
            matches=[(r,p) for r,p in weak if p["alias"] is not None and p["alias"]["name"]==ALIAS_SYMBOL]
            strong=[r for r in catalog[ar] if r["name"]==member and sym in r["external_symbols"]]
            need(not strong and len(matches)==1 and matches[0][1]["exact_generator"] and matches[0][1]["target"]["name"]==ALIAS_TARGET,
                 "actual signed exact weak alias member proof absent or ambiguous")
            row=matches[0][0];alias_row=row;selected[(ar,row["index"])]=row
        else:
            row=pick(ar,member,sym,"AA64-coff")
        key=(ar,row["index"])
        need(key not in loaded_members,"duplicate linker Loaded native member")
        loaded_members.add(key)
    # Map rows carry the resolved target owner for an alias, not independent code.
    # Only the one source-proven selected exact weak alias may reconcile that map.
    for ar,member,sym in map_rows:
        if alias_row is not None and (ar,member,sym)==(ALIAS_ARCHIVE,ALIAS_MEMBER,ALIAS_SYMBOL):continue
        pre=[r for (a,i),r in selected.items() if a==ar and r["name"]==member and sym in r["symbols"]]
        if pre:
            need(len(pre)==1,"archive map native ambiguity")
        else:
            row=pick(ar,member,sym,"AA64-short-import")
            need(row["import"] in pe_imports,"map-only signed short import absent from named PE imports")
    if alias_row is not None:
        targets=[r for (ar,i),r in selected.items() if ar==ALIAS_ARCHIVE and r["name"]==ALIAS_MEMBER and r["kind"]=="AA64-short-import" and r["import"]==ALIAS_IMPORT]
        need(len(targets)==1 and ALIAS_IMPORT in pe_imports,"actual unique named short import alias terminal")
        terminal=targets[0];header=signed_short_import_header(member_body(ALIAS_ARCHIVE,terminal))
        report["alias_binding"]={"weak_member":identity(ALIAS_ARCHIVE,alias_row),"terminal_member":identity(ALIAS_ARCHIVE,terminal),"terminal_header":header}
        need(header["type"]==0 and header["name_type"]==1 and header["symbol"]==ALIAS_TARGET and header["dll"]==ALIAS_MEMBER and header["export_as"] is None,
             "alias terminal exact CODE named short import header")
        m={x["symbol"]:x for x in alias_map}
        need(len(m)==len(alias_map) and "__imp_"+ALIAS_SYMBOL not in m and all(x["owner"]=="libucrt:"+ALIAS_MEMBER for x in alias_map),
             "alias map owner/duplicate or unproved import alias variant")
        slot=exact_terminal_iat(pe,ALIAS_IMPORT)
        need("__imp_"+ALIAS_TARGET in m and m["__imp_"+ALIAS_TARGET]["va"]==pe.base+slot,
             "alias target named IAT map slot")
        for name in (ALIAS_SYMBOL,ALIAS_TARGET):
            if name in m:
                r=m[name]["va"]-pe.base
                _,vs,va,_,_,ch=pe.sec[".text"]
                need(r%4==0 and va<=r<va+vs and ch&0xe0000000==0x60000000,"alias mapped thunk RX extent")
        if ALIAS_SYMBOL in m and ALIAS_TARGET in m:
            need(m[ALIAS_SYMBOL]["va"]==m[ALIAS_TARGET]["va"],"alias/target thunk VA mismatch")
        report["alias_binding"]["iat_rva"]=slot
    measured=collections.Counter((ar,r["name"]) for (ar,i),r in selected.items())
    if measured!=read:
        report["reading_mismatch"]={"missing":[[ar,m,n] for (ar,m),n in sorted((read-measured).items())],
                                    "extra":[[ar,m,n] for (ar,m),n in sorted((measured-read).items())]}
    records=[identity(ar,row) for (ar,i),row in sorted(selected.items())]
    if discarded is None:
        need(read and measured==read,"linker Reading/member identities mismatch")
    else:
        # Normal link must match the shadow-selected live complement exactly;
        # six independently named dead-only members explain every extra read.
        need(records==discarded["normal_members"],"normal exact member set differs from shadow live complement")
        dead=discarded["discarded_members"]
        need(len(dead)==6 and all(x["member"]["archive"]=="libkernel32.a" and x["member"]["name"]=="KERNEL32.dll" for x in dead),
             "shadow evidence exact six discarded Kernel32 members")
        removed=collections.Counter((x["member"]["archive"],x["member"]["name"]) for x in dead)
        need(read and measured+removed==read and not measured-read and read-measured==removed,
             "normal Reading/member mismatch not exactly reconciled by diagnostic shadow")
        report["discarded_members"]=dead
    imp_rows=[r["import"] for r in selected.values() if r["import"]]
    imp=set(imp_rows)
    need(len(imp)==len(imp_rows),"ambiguous duplicate named import member ownership")
    need(imp<=set(pe_imports),"selected short import absent from linked PE")
    # For named PE import rows not represented by a short import, require later
    # exact member/source review; no unproven import authority is admitted.
    missing=sorted(set(pe_imports)-imp)
    tls_inputs=[]
    for (ar,i),row in sorted(selected.items()):
        if row["kind"]!="AA64-coff":continue
        body=member_body(ar,row)
        for x in coff_tls_sections(body):tls_inputs.append({"archive":ar,"member":row["name"],"member_index":i,"member_sha256":row["sha256"],"section":x})
    for p in sorted(set(paths)|set(units)):
        if p.suffix==".a":continue
        body=raw(p,MAX_SLOT_OBJ if p.name==SLOT_UNIT+".obj" else MAX_OBJ)
        for x in coff_tls_sections(body):tls_inputs.append({"archive":None,"member":p.name,"member_index":None,"member_sha256":sha(body),"section":x})
    need(len(tls_inputs)<=32,"selected TLS input section bound")
    return {"selected_members":records,"tls_inputs":tls_inputs,"direct_reads":dict(direct),"reading_sequence":reading_sequence,
            "reading_count":sum(read.values()),"loaded_reasons":[list(x) for x in loaded],
            "map_archive_rows":len(map_rows),"short_import_rows":sorted(imp),"unassigned_pe_imports":missing,
            "weak_alias_binding":report.get("alias_binding"),"discarded_members":[] if discarded is None else discarded["discarded_members"]}
def input_object_cap(path,root):
    if path==root/(SLOT_UNIT+".obj"):
        need(git(raw(root/"src"/SLOT_UNIT,MAX_OBJ))==SOURCE_GIT[SOURCE_DIR+SLOT_UNIT],
             "exact slot assembly source identity")
        return MAX_SLOT_OBJ
    return MAX_OBJ

def slot_object_contract(b):
    # Exact source reserve profile, ordinary AA64 COFF (not bigobj). No
    # arbitrary oversize object admission or inferred output normalization.
    need(MAX_OBJ<len(b)<=MAX_SLOT_OBJ and len(b)>=20,"slot object raw extent")
    machine,nsec,_,symoff,nsyms,optional,_=struct.unpack_from("<HHIIIHH",b)
    end=20+40*nsec
    need(machine==0xaa64 and 0<nsec<=32 and optional==0 and end<=len(b),
         "slot object exact AA64 COFF header")
    ranges=[(0,end)];found={}
    required={b".wangrx",b".wangro",b".wangrw",b".wangrel"}
    def region(start,size):
        if size:
            need(start>=end and start+size<=len(b),"slot object range extent")
            ranges.append((start,start+size))
    for i in range(nsec):
        at=20+40*i
        name=b[at:at+8].rstrip(b"\x00")
        size,ptr,rel,lines,nrel,nline,flags=struct.unpack_from("<IIIIHHI",b,at+16)
        region(ptr,size)
        region(rel,10*nrel)
        region(lines,6*nline)
        if name in required:
            need(name not in found and size==SLOT_BYTES and ptr>0 and
                 flags&0x60!=0 and flags&0x80==0,"slot exact initialized four-section contract")
            found[name]=size
    need(set(found)==required,"slot four exact sections missing")
    need(0<nsyms<=8192 and symoff>=end and symoff+18*nsyms+4<=len(b),
         "slot COFF symbol extent")
    strings=symoff+18*nsyms
    strsize=struct.unpack_from("<I",b,strings)[0]
    need(strsize>=4 and strings+strsize<=len(b),"slot COFF string extent")
    region(symoff,18*nsyms+strsize)
    ordered=sorted(ranges)
    need(all(a[1]<=b[0] for a,b in zip(ordered,ordered[1:])),"slot COFF overlapping file ranges")
    return {k.decode("ascii"):v for k,v in sorted(found.items())}

def unit_observation(path,cap):
    # Metadata only before object/depfile admission; never follow a symlink or
    # hash an oversize file. Missing/zero/wrong type are distinct observations.
    try:
        m=path.lstat()
    except FileNotFoundError:
        return {"kind":"absent","bytes":None,"sha256":None}
    kind="symlink" if stat.S_ISLNK(m.st_mode) else ("regular" if stat.S_ISREG(m.st_mode) else "other")
    h=digest(path,cap)["sha256"] if kind=="regular" and 0<m.st_size<=cap else None
    return {"kind":kind,"bytes":m.st_size,"sha256":h}

def unit_receipt(evidence,root,unit,ordinal,argv,obj,dep,log,cap):
    need(unit in UNITS and ordinal in (1,2),"compiler unit identity")
    row={"scope":"compiler unit command and file metadata only; no object or dependency bytes",
         "unit":unit,"ordinal":ordinal,"argv":argv,
         "object":unit_observation(obj,cap),"depfile":unit_observation(dep,MAX_LOG),
         "log":unit_observation(log,MAX_LOG),"slot_raw_sha256":None,"slot_raw_hex":None}
    if unit==SLOT_UNIT and row["log"]["kind"]=="regular" and 0<row["log"]["bytes"]<=65536:
        b=raw(log,65536)
        need(all(x in (9,10,13) or 32<=x<=126 for x in b),"slot compiler log metadata encoding")
        row["slot_raw_sha256"]=sha(b);row["slot_raw_hex"]=b.hex()
    emit(evidence/("CompilerUnit-"+str(ordinal)+"-"+unit+".json"),row)

def raw_pe_observation(b, ordinal, map_digest, log_digest):
    """Bounded metadata only; does not admit any directory or provider."""
    need(0 < len(b) <= MAX_PE and len(b) >= 64 and b[:2] == b"MZ", "observed PE DOS bounds")
    p = struct.unpack_from("<I", b, 60)[0]
    need(p <= len(b)-24 and b[p:p+4] == b"PE\0\0", "observed PE COFF bounds")
    machine, count, stamp, symptr, symcount, optsize, flags = struct.unpack_from("<HHIIIHH", b, p+4)
    o = p+24
    need(112 <= optsize <= len(b)-o and struct.unpack_from("<H", b, o)[0] == 0x20b,
         "observed PE32+ optional bounds")
    dirs = struct.unpack_from("<I", b, o+108)[0]
    need(dirs <= 16 and 112+8*dirs <= optsize and count <= 32 and
         o+optsize+40*count <= len(b), "observed PE table bounds")
    secs = []
    for i in range(count):
        q = o+optsize+40*i
        vs, va, size, ptr, reloc, line, nreloc, nline, ch = struct.unpack_from("<IIIIIIHHI", b, q+8)
        secs.append({"index":i,"name_hex":b[q:q+8].hex(),"virtual_size":vs,"rva":va,
                     "raw_size":size,"raw_offset":ptr,"raw_range_in_file":ptr+size<=len(b),
                     "reloc_pointer":reloc,"line_pointer":line,"reloc_count":nreloc,
                     "line_count":nline,"flags":ch})
    rows = []
    for i in range(dirs):
        r, n = struct.unpack_from("<II", b, o+112+8*i)
        matches = [x for x in secs if i != 4 and r>0 and n>0 and x["rva"]<=r and
                   r+n<=x["rva"]+x["raw_size"] and x["raw_range_in_file"]]
        rows.append({"index":i,"rva_or_certificate_offset":r,"size":n,"present":r>0 and n>0,
                     "raw_section_matches":[x["index"] for x in matches],
                     "raw_file_offsets":[x["raw_offset"]+r-x["rva"] for x in matches]})
    u32 = lambda q: struct.unpack_from("<I", b, o+q)[0]
    return {"scope":"raw PE metadata observed before historical admission; no provider proof",
            "ordinal":ordinal,"raw_pe":{"bytes":len(b),"sha256":sha(b)},
            "raw_map":map_digest,"raw_link_log":log_digest,
            "header":{"pe_offset":p,"machine":machine,"timestamp":stamp,"symbol_pointer":symptr,
                      "symbol_count":symcount,"optional_size":optsize,"coff_flags":flags,
                      "magic":0x20b,"entry_rva":u32(16),"image_base":struct.unpack_from("<Q",b,o+24)[0],
                      "section_alignment":u32(32),"file_alignment":u32(36),"image_size":u32(56),
                      "header_size":u32(60),"subsystem":struct.unpack_from("<H",b,o+68)[0],
                      "dll_flags":struct.unpack_from("<H",b,o+70)[0],
                      "section_count":count,"directory_count":dirs},
            "sections":secs,"directories":rows}

# R9 diagnostic only. Genuine signed CRT roots; no renderer admission change.
SECURITY_ROOTS = (
    ("clangarm64/lib/libmingw32.a", "_tls_used",
     ("_tls_used", "_tls_start", "_tls_end", "_tls_index", "__xl_a", "__xl_z")),
    ("clangarm64/lib/libmingwex.a", "_load_config_used", ("_load_config_used",)),
)
TLS_FIELDS = ("start", "end", "index", "callbacks", "zero_fill", "characteristics")
# IMAGE_LOAD_CONFIG_DIRECTORY64 from the exact pinned MinGW loadcfg.S, 312 bytes.
LOAD_FIELDS = (
    ("Size","I"),("TimeDateStamp","I"),("MajorVersion","H"),("MinorVersion","H"),
    ("GlobalFlagsClear","I"),("GlobalFlagsSet","I"),("CriticalSectionDefaultTimeout","I"),
    ("DeCommitFreeBlockThreshold","Q"),("DeCommitTotalFreeThreshold","Q"),("LockPrefixTable","Q"),
    ("MaximumAllocationSize","Q"),("VirtualMemoryThreshold","Q"),("ProcessAffinityMask","Q"),
    ("ProcessHeapFlags","I"),("CSDVersion","H"),("DependentLoadFlags","H"),
    ("EditList","Q"),("SecurityCookie","Q"),("SEHandlerTable","Q"),("SEHandlerCount","Q"),
    ("GuardCFCheckFunctionPointer","Q"),("GuardCFDispatchFunctionPointer","Q"),
    ("GuardCFFunctionTable","Q"),("GuardCFFunctionCount","Q"),("GuardFlags","I"),
    ("CodeIntegrityFlags","H"),("CodeIntegrityCatalog","H"),("CodeIntegrityCatalogOffset","I"),
    ("CodeIntegrityReserved","I"),("GuardAddressTakenIatEntryTable","Q"),
    ("GuardAddressTakenIatEntryCount","Q"),("GuardLongJumpTargetTable","Q"),
    ("GuardLongJumpTargetCount","Q"),("DynamicValueRelocTable","Q"),("CHPEMetadataPointer","Q"),
    ("GuardRFFailureRoutine","Q"),("GuardRFFailureRoutineFunctionPointer","Q"),
    ("DynamicValueRelocTableOffset","I"),("DynamicValueRelocTableSection","H"),("Reserved2","H"),
    ("GuardRFVerifyStackPointerFunctionPointer","Q"),("HotPatchTableOffset","I"),("Reserved3","I"),
    ("EnclaveConfigurationPointer","Q"),("VolatileMetadataPointer","Q"),
    ("GuardEHContinuationTable","Q"),("GuardEHContinuationCount","Q"),
    ("GuardXFGCheckFunctionPointer","Q"),("GuardXFGDispatchFunctionPointer","Q"),
    ("GuardXFGTableDispatchFunctionPointer","Q"),("CastGuardOsDeterminedFailureMode","Q"),
)
LOAD_POINTERS = {
    "LockPrefixTable","EditList","SecurityCookie","SEHandlerTable",
    "GuardCFCheckFunctionPointer","GuardCFDispatchFunctionPointer","GuardCFFunctionTable",
    "GuardAddressTakenIatEntryTable","GuardLongJumpTargetTable","DynamicValueRelocTable",
    "CHPEMetadataPointer","GuardRFFailureRoutine","GuardRFFailureRoutineFunctionPointer",
    "GuardRFVerifyStackPointerFunctionPointer","EnclaveConfigurationPointer","VolatileMetadataPointer",
    "GuardEHContinuationTable","GuardXFGCheckFunctionPointer","GuardXFGDispatchFunctionPointer",
    "GuardXFGTableDispatchFunctionPointer","CastGuardOsDeterminedFailureMode",
}

def signed_security_roots(c, root):
    out=[]
    for rel,symbol,required in SECURITY_ROOTS:
        data=raw(root/rel,32_000_000);pin=NATIVE_PIN[rel]
        need(len(data)==pin["bytes"] and sha(data)==pin["sha256"],"security root signed archive identity")
        rows=members(c,data)
        chosen=[r for r in rows if r["kind"]=="AA64-coff" and symbol in r["external_symbols"]]
        need(len(chosen)==1,"security root missing or ambiguous external definition: "+symbol)
        row=chosen[0]
        need(sum(r["name"]==row["name"] for r in rows)==1,"security root ambiguous member basename")
        need(set(required)<=row["external_symbols"],"security root missing required external leaf definitions")
        need(row["import"] is None,"security root must not be an import")
        body=data[row["offset"]:row["offset"]+row["bytes"]]
        need(sha(body)==row["sha256"],"signed CRT root member body drift")
        tls=coff_tls_sections(body)
        need((symbol=="_tls_used" and tls and all(x["alignment"]<=8 for x in tls)) or (symbol=="_load_config_used" and not tls),
             "exact signed root TLS alignment")
        out.append({"archive":rel,"archive_sha256":pin["sha256"],"root_symbol":symbol,
                    "external_definitions":list(required),"tls_sections":tls,
                    "member":{k:v for k,v in row.items() if k not in ("symbols","external_symbols","import")}})
    return out

def security_pe_observation(b, observed, roots, link_log, map_bytes, row):
    """Collect bounded structural facts prior to unchanged historical admission."""
    header=observed["header"];sections=observed["sections"];dirs=observed["directories"]
    base=header["image_base"];image=header["image_size"]
    need(header["machine"]==0xaa64 and header["directory_count"]==16 and header["dll_flags"]==0x8160 and base>0 and image>0,
         "security observation exact signed base AA64 PE and DLL flags")
    def location(r,n,raw_only=False):
        if not (type(r) is int and 0<=r<image and type(n) is int and 0<n<=image-r):
            return None
        a=[]
        for sec in sections:
            va=sec["rva"];vsize=max(sec["virtual_size"],sec["raw_size"])
            if va<=r and r+n<=va+vsize:
                fileoff=sec["raw_offset"]+r-va
                backed=r+n<=va+sec["raw_size"] and sec["raw_range_in_file"] and fileoff+n<=len(b)
                if not raw_only or backed:
                    a.append({"section":sec["index"],"rva":r,"file_offset":fileoff if backed else None,
                              "virtual_backed":r+n<=va+sec["virtual_size"],"raw_backed":backed,
                              "flags":sec["flags"],"slot":sec["name_hex"].startswith("2e77616e67")})
        return a[0] if len(a)==1 else None
    def ro(loc):return loc is not None and loc["virtual_backed"] and not loc["slot"] and loc["flags"]&0xe0000000==0x40000000
    def rw(loc):return loc is not None and loc["virtual_backed"] and not loc["slot"] and loc["flags"]&0xe0000000==0xc0000000
    def rx(loc):return loc is not None and loc["virtual_backed"] and not loc["slot"] and loc["flags"]&0xe0000000==0x60000000
    def named(loc,name):
        return loc is not None and sections[loc["section"]]["name_hex"]==name.encode("ascii").ljust(8,b"\x00").hex()
    def va_location(value,n=1):
        return location(value-base,n) if base<=value<base+image else None
    def raw_directory(index,size):
        d=dirs[index];r=d["rva_or_certificate_offset"]
        loc=location(r,d["size"],True)
        need(d["present"] and d["size"]==size and ro(loc) and named(loc,".rdata"),"security directory extent or exact immutable .rdata ownership: "+str(index))
        return r,loc,b[loc["file_offset"]:loc["file_offset"]+size]
    # Same strict DIR64 shape as historical renderer, without allowing new directories.
    d=dirs[5];rel=location(d["rva_or_certificate_offset"],d["size"],True)
    need(d["present"] and ro(rel) and named(rel,".reloc") and d["size"]<=1024*1024,"security DIR64 table extent")
    data=b[rel["file_offset"]:rel["file_offset"]+d["size"]]
    fixes=set();fix_rows=[];at=0
    while at<len(data):
        need(at+8<=len(data),"security relocation header")
        page,n=struct.unpack_from("<II",data,at)
        need(page%4096==0 and 8<=n<=len(data)-at and n%4==0,"security relocation block")
        for pos in range(at+8,at+n,2):
            v=struct.unpack_from("<H",data,pos)[0]
            if not v:continue
            r=page+(v&4095)
            target=location(r,8,True)
            need(v>>12==10 and r%8==0 and (v&4095)+8<=4096 and r not in fixes and target is not None and target["virtual_backed"],
                 "security DIR64 type, alignment, raw/virtual extent or duplicate")
            fixes.add(r)
            if len(fix_rows)<1024:
                fix_rows.append([r,d["rva_or_certificate_offset"]+pos,v])
        at+=n
    row["relocations"]={"count":len(fixes),"sha256":sha(data),
                        "rows":sorted(fix_rows) if len(fixes)<=1024 else None}
    need(len(fixes)<=1024,"security observed DIR64 rows exceed compact evidence cap")
    # Admit only exact named map rows and exact root-selection reason, no arbitrary log bytes.
    chosen={}
    for a in roots:
        ar=P(a["archive"]).name;member=a["member"]["name"]
        owner=P(ar).stem+":"+member
        for symbol in a["external_definitions"]:
            need(symbol not in chosen,"repeated security source symbol")
            chosen[symbol]=(ar,member,owner)
    maps={};loaded=[];selection_error=False
    for line in map_bytes.decode("utf-8","strict").splitlines():
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m and m[1] in chosen:
            ar,member,owner=chosen[m[1]]
            if m[1] in maps or m[3]!=owner:selection_error=True;continue
            maps[m[1]]={"archive":ar,"member":member,"va":int(m[2],16)}
    required_roots={a["root_symbol"] for a in roots}
    relevant=[]
    row["selection"]={"map":maps,"loaded_roots":[],"raw_relevant_lines":relevant}
    for raw_line in link_log.decode("utf-8","strict").splitlines():
        if any(a["member"]["name"] in raw_line or a["root_symbol"] in raw_line for a in roots):
            need(all(32<=ord(x)<=126 for x in raw_line) and len(raw_line)<=1024
                 and len(relevant)<64 and sum(len(x)+1 for x in relevant)+len(raw_line)+1<=8192,
                 "bounded security selection trace")
            relevant.append(raw_line)
    for raw_line,line in exact_lld_lines(link_log):
        m=re.fullmatch(r"Loaded ([^()]+)\(([^()]+)\) for (\S+)",line)
        if m and m[3] in required_roots:
            ar,member,_=chosen[m[3]]
            if m[1]!=ar or m[2]!=member or m[3] in loaded:selection_error=True;continue
            loaded.append(m[3])
    row["selection"]={"map":maps,"loaded_roots":sorted(loaded),"raw_relevant_lines":relevant}
    # LoadConfig exact current source layout observed, no future layout or CFG enablement claim.
    load_r,load_loc,load=raw_directory(10,312)
    load_fields={};offset=0
    for name,fmt in LOAD_FIELDS:
        v=struct.unpack_from("<"+fmt,load,offset)[0]
        item={"offset":offset,"value":v,"role":"va" if name in LOAD_POINTERS else "scalar"}
        if name in LOAD_POINTERS:
            item["dir64"]=load_r+offset in fixes
            item["location"]=va_location(v,1) if v else None
        load_fields[name]=item
        offset+=struct.calcsize("<"+fmt)
    row["load_config"]={"rva":load_r,"sha256":sha(load),"location":load_loc,"fields":load_fields,
                        "dll_guard_cf":bool(header["dll_flags"]&0x4000),"cfg_enforcement_claim":False}
    checkptr=load_fields["GuardCFCheckFunctionPointer"]["value"]
    if checkptr:
        loc=va_location(checkptr,8)
        if loc and loc["file_offset"] is not None:
            v=struct.unpack_from("<Q",b,loc["file_offset"])[0]
            row["load_config"]["guard_check_storage"]={"location":loc,"value":v,
                "dir64":checkptr-base in fixes,"target":va_location(v,4)}
    # Record exact TLS fields and scalar/VA roles; assert actual metadata, not an injected stub.
    tls_r,tls_loc,tls=raw_directory(9,40)
    tv=struct.unpack("<QQQQII",tls)
    tls_fields={k:{"value":v,"dir64":tls_r+o in fixes,"location":va_location(v,4 if k=="index" else 8)}
                for k,v,o in zip(TLS_FIELDS[:4],tv[:4],(0,8,16,24))}
    for k,v in zip(TLS_FIELDS[4:],tv[4:]):tls_fields[k]={"value":v}
    row["tls"]={"rva":tls_r,"sha256":sha(tls),"location":tls_loc,"fields":tls_fields,
                "callbacks":[],"callback_anchor":None,"index_initial":None,"template":None}
    start,end,index,callbacks,zero_fill,characteristics=tv
    slo=va_location(start,1);elo=va_location(end,1)
    # End is a source-defined sentinel address, allowed one-past reviewed template.
    same_end=bool(slo and (elo and elo["section"]==slo["section"] or
              end-base==sections[slo["section"]]["rva"]+max(sections[slo["section"]]["virtual_size"],sections[slo["section"]]["raw_size"])))
    if base<=start<end<=base+image and end-start<=1024*1024:
        template=location(start-base,end-start,True)
        if template and template["virtual_backed"] and not template["slot"]:
            at=template["file_offset"];row["tls"]["template"]={"bytes":end-start,"sha256":sha(b[at:at+end-start]),"location":template}
    indexloc=va_location(index,4);callbackloc=va_location(callbacks,8)
    if indexloc and indexloc["file_offset"] is not None:
        row["tls"]["index_initial"]=struct.unpack_from("<I",b,indexloc["file_offset"])[0]
    if ro(callbackloc) and callbacks%8==0:
        for k in range(64):
            slot=callbacks+8*k;loc=va_location(slot,8)
            if not ro(loc) or loc["section"]!=callbackloc["section"] or loc["file_offset"] is None:break
            v=struct.unpack_from("<Q",b,loc["file_offset"])[0]
            target=va_location(v,4) if v else None
            row["tls"]["callbacks"].append({"slot_va":slot,"value":v,"dir64":slot-base in fixes,"target":target})
            if not v:break
    need(not selection_error and set(maps)==set(chosen) and set(loaded)==required_roots,"security exact root and leaf map/selection incomplete or ambiguous")
    need(tls_r%8==0 and load_r%8==0 and maps["_tls_used"]["va"]==base+tls_r and maps["_load_config_used"]["va"]==base+load_r,
         "security directory root VA mismatch")
    need(all(tls_fields[k]["dir64"] for k in TLS_FIELDS[:4]) and
         maps["_tls_start"]["va"]==start and maps["_tls_end"]["va"]==end and maps["_tls_index"]["va"]==index and
         maps["__xl_a"]["va"]+8==callbacks,"TLS source pointers or relocations")
    need(slo is not None and slo["virtual_backed"] and not slo["slot"] and same_end and row["tls"]["template"] is not None and
         rw(indexloc) and index%4==0 and (row["tls"]["index_initial"]==0xffffffff if indexloc["file_offset"] is not None else False),
         "TLS template or real index storage")
    cb=row["tls"]["callbacks"]
    need(ro(callbackloc) and callbacks%8==0 and cb and cb[-1]["value"]==0 and
         cb[-1]["slot_va"]==maps["__xl_z"]["va"] and all(x["dir64"] and x["value"]%4==0 and rx(x["target"]) for x in cb[:-1]) and
         not cb[-1]["dir64"],"TLS callback terminator, executable targets or relocations")
    # LLD Writer.fixTlsAlignment changes only IMAGE_SCN_ALIGN_MASK to the
    # maximum selected .tls section alignment. Exact signed input proof follows
    # archive/member reconciliation; no arbitrary alignment or reserved bits.
    need(zero_fill==0 and characteristics==0x00400000,
         "exact signed TLS linker alignment or source zero-fill")
    need(offset==312 and load_fields["Size"]["value"]==312 and not row["load_config"]["dll_guard_cf"],
         "load-config exact size or unexpected GUARD_CF header bit")
    # This signed-only provider admits precisely the R9-observed source-derived
    # security field cohort, not a generic PE directory10 or CFG profile.
    need(start%8==0 and end-start==8 and rw(row["tls"]["template"]["location"])
         and named(row["tls"]["template"]["location"],".tls") and named(indexloc,".data") and named(callbackloc,".rdata")
         and row["tls"]["template"]["sha256"]==sha(bytes(8)) and len(cb)==1,
         "signed TLS exact template and zero terminator cohort")
    def intersection(r,n,allowed):
        return {x for x in fixes if x<r+n and r<x+8}==set(allowed)
    need(intersection(tls_r,40,[tls_r+o for o in (0,8,16,24)])
         and intersection(start-base,end-start,[]) and intersection(index-base,4,[])
         and intersection(callbacks-base,8,[]) and intersection(maps["__xl_a"]["va"]-base,8,[]),
         "TLS relocation intersects scalar, template, index or callback")
    leaf=va_location(maps["__xl_a"]["va"],8)
    if leaf is not None and leaf["raw_backed"]:
        raw_anchor=b[leaf["file_offset"]:leaf["file_offset"]+8]
        row["tls"]["callback_anchor"]={"location":leaf,"sha256":sha(raw_anchor)}
    need(ro(leaf) and named(leaf,".rdata") and leaf["raw_backed"] and row["tls"]["callback_anchor"]["sha256"]==sha(bytes(8)),
         "signed TLS zero callback start sentinel")
    expected_scalars={"Size":312,"GuardFlags":256}
    for k,v in load_fields.items():
        if k=="GuardCFCheckFunctionPointer":
            need(v["value"]>0 and v["dir64"] and ro(v["location"]) and named(v["location"],".rdata") and v["location"]["raw_backed"] and v["value"]%8==0,
                 "signed load-config exact guard check storage reference")
        else:
            need(v["value"]==expected_scalars.get(k,0) and (v["role"]!="va" or not v["dir64"]),
                 "unreviewed signed load-config field: "+k)
    g=row["load_config"].get("guard_check_storage")
    need(g is not None and g["dir64"] and ro(g["location"]) and named(g["location"],".rdata") and g["location"]["raw_backed"]
         and rx(g["target"]) and named(g["target"],".text") and g["target"]["raw_backed"] and g["value"]%4==0,
         "signed guard check storage or executable target")
    need(intersection(load_r,312,[load_r+112]) and intersection(checkptr-base,8,[checkptr-base])
         and intersection(g["value"]-base,4,[]),"load-config scalar/padding or target relocation intersection")
    # All other present metadata directories are source-derived read-only data,
    # with no DIR64 overlap at all (including an unaligned partial intersection).
    # No two of these extents or the eight security/dependent ranges may alias.
    other=[]
    for i in (1,3,5,12):
        d=dirs[i];r=d["rva_or_certificate_offset"];n=d["size"]
        loc=location(r,n,True)
        need(d["present"] and n>0 and ro(loc) and loc["raw_backed"] and named(loc,{1:".rdata",3:".pdata",5:".reloc",12:".rdata"}[i]),
             "signed other metadata directory extent/rights: "+str(i))
        need(intersection(r,n,[]),"DIR64 intersects non-security metadata directory: "+str(i))
        other.append((r,r+n))
    security=[(tls_r,tls_r+40),(load_r,load_r+312),(start-base,end-base),(index-base,index-base+4),
              (callbacks-base,callbacks-base+8),(maps["__xl_a"]["va"]-base,maps["__xl_a"]["va"]-base+8),
              (checkptr-base,checkptr-base+8),(g["value"]-base,g["value"]-base+4)]
    extents=sorted(other+security)
    need(all(a[1]<=z[0] for a,z in zip(extents,extents[1:])),
         "signed security or other directory metadata extents overlap")
    need(all(a+8<=z for a,z in zip(sorted(fixes),sorted(fixes)[1:])),"overlapping original DIR64 extents")
    row["complete"]=True

def selection_sequence(log):
    return [raw_line for raw_line,line in exact_lld_lines(log)]

def shadow_discarded_members(normal_imports, shadow_imports, selected, report, pe, library):
    # This is diagnostic-only reconciliation, never a new product import list.
    need(len(normal_imports)==149 and len(set(normal_imports))==149 and
         sha(("\n".join(sorted(normal_imports))+"\n").encode("ascii"))=="fd2984ecfcc64e8345012a4057174617f08c4fd95bb0f86c765071df0be14218",
         "normal named imports differ from exact R3-R5 observed cohort")
    extra=sorted(set(shadow_imports)-set(normal_imports))
    need(len(shadow_imports)==155 and len(set(shadow_imports))==155 and not set(normal_imports)-set(shadow_imports)
         and len(extra)==6 and all(x.startswith("KERNEL32.dll!") for x in extra),
         "diagnostic no-ref shadow does not have exactly six additional Kernel32 imports")
    need(not selected["unassigned_pe_imports"] and set(selected["short_import_rows"])==set(shadow_imports),
         "diagnostic shadow named import graph not fully assigned")
    all_members=selected["selected_members"]
    dead=[];keys=set()
    for named in extra:
        rr=[m for m in all_members if m["import"]==named]
        need(len(rr)==1,"diagnostic shadow extra import member not unique")
        m=rr[0];k=(m["archive"],m["index"])
        need(k not in keys and m["archive"]=="libkernel32.a" and m["name"]=="KERNEL32.dll" and m["kind"]=="AA64-short-import",
             "diagnostic shadow extra member outside exact signed Kernel32 archive")
        keys.add(k)
        body=library[m["offset"]:m["offset"]+m["bytes"]]
        need(len(body)==m["bytes"] and sha(body)==m["sha256"],"diagnostic shadow signed short import raw member drift")
        h=signed_short_import_header(body)
        need(h["machine"]==0xaa64 and h["signature"]==[0,65535] and h["name_type"]==1 and h["type"] in (0,1,2)
             and h["dll"]=="KERNEL32.dll" and h["symbol"]==named.split("!",1)[1] and h["export_as"] is None and h["named_import"]==named,
             "diagnostic shadow exact named Kernel32 short import header")
        # Independent exact named IAT location, bound to the actual map row.
        slot=exact_terminal_iat(pe,named)
        rows=[]
        for x in report["map_archive_rows"]:
            mm=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",x["raw"])
            if mm and mm[1]=="__imp_"+h["symbol"]:
                rows.append((x,int(mm[2],16),mm[3]))
        need(len(rows)==1 and rows[0][1]==pe.base+slot and rows[0][2]=="libkernel32:KERNEL32.dll",
             "diagnostic shadow exact additional IAT map slot")
        dead.append({"member":m,"header":h,"iat_rva":slot,"map_row":rows[0][0]})
    live=[m for m in all_members if (m["archive"],m["index"]) not in keys]
    need(len(all_members)-len(live)==6 and {m["import"] for m in live if m["import"]}==set(normal_imports),
         "diagnostic shadow live complement exact named import set")
    return {"normal_members":live,"discarded_members":dead}

class ShadowNamedPe:
    """Diagnostic-only AA64 named-import reader, never a product profile."""
    def __init__(self,b,observed):
        self.b=b;h=observed["header"];self.base=h["image_base"];self.image=h["image_size"]
        self.dirs=observed["directories"];self.sec={};raw_ranges=[];virtual=[]
        need(h["machine"]==0xaa64 and h["magic"]==0x20b and h["directory_count"]==16 and self.base>0 and self.image>0
             and 0<h["header_size"]<=len(b) and h["section_alignment"]==4096 and h["file_alignment"]==512,
             "diagnostic shadow AA64 named import header")
        for x in observed["sections"]:
            name=bytes.fromhex(x["name_hex"]).split(b"\x00",1)[0].decode("ascii")
            vs,va,n,off,ch=(x[k] for k in ("virtual_size","rva","raw_size","raw_offset","flags"))
            need(name and name not in self.sec and vs>0 and va>=h["header_size"] and va%4096==0 and va+max(vs,n)<=self.image
                 and ch&0xa0000000!=0xa0000000 and not x["reloc_count"] and not x["line_count"],
                 "diagnostic shadow named import section bounds")
            need((n==off==0) or (n>0 and off>=h["header_size"] and off%512==n%512==0 and x["raw_range_in_file"] and off+n<=len(b)),
                 "diagnostic shadow raw section bounds")
            if n:raw_ranges.append((off,off+n))
            virtual.append((va,va+max(vs,n)))
            self.sec[name]=(x["index"],vs,va,n,off,ch)
        for spans in (sorted(raw_ranges),sorted(virtual)):
            need(all(a[1]<=z[0] for a,z in zip(spans,spans[1:])),"diagnostic shadow overlapping sections")
        for i in (1,12):
            r,n=self.dir(i);need(r>0 and n>0,"diagnostic shadow named import/IAT missing");self.off(r,n)
    def dir(self,i):
        d=self.dirs[i]
        return d["rva_or_certificate_offset"],d["size"]
    def off(self,r,n):
        need(0<=r<self.image and 0<n<=self.image-r,"diagnostic shadow named RVA bounds")
        rows=[s for s in self.sec.values() if s[2]<=r and r+n<=s[2]+min(s[1],s[3])]
        need(len(rows)==1,"diagnostic shadow RVA outside unique raw/virtual section")
        return rows[0][4]+r-rows[0][2]
    def name(self,r):
        at=self.off(r,1)
        end=next(s[4]+min(s[1],s[3]) for s in self.sec.values() if s[4]<=at<s[4]+min(s[1],s[3]))
        z=self.b.find(b"\x00",at,end)
        need(0<z-at<=255,"diagnostic shadow named import string extent")
        return self.b[at:z].decode("ascii")

def one_shadow(c, renderer, root, env, rustlaunch, inputs, before, paths, units, normal_imports, trace, evidence):
    # Only a single first-pass diagnostic shadow link of exact same object and
    # archive files. LLVM COFF Driver.cpp changes doGC with noref; explicit
    # icf and incremental:no preserve the normal effective other settings.
    need(LINK_FLAGS.count("/opt:ref")==1 and not any(x.startswith("/incremental") for x in LINK_FLAGS),"exact normal linker optimization profile")
    flags=[("/opt:noref,icf" if x=="/opt:ref" else x) for x in LINK_FLAGS]+["/incremental:no"]
    exe=root/"shadow-noref.exe";mp=root/"shadow-noref.map";log=root/"shadow-noref.log"
    argv=rustlaunch+["-flavor","link",*flags,*map(str,inputs),"/out:"+str(exe),"/map:"+str(mp),"/verbose"]
    shadowtrace=run(argv,root,env,log,120)
    need(all(digest(P(p),input_object_cap(P(p),root))==v for p,v in before.items()),"shadow immutable normal link input drift")
    shadowpe=raw(exe,MAX_PE);shadowmap=digest(mp,MAX_OBJ);shadowlog=digest(log,MAX_LOG)
    observed=raw_pe_observation(shadowpe,1,shadowmap,shadowlog)
    emit(evidence/"ShadowLinkObserved1.json",{"scope":"diagnostic-only non-GC shadow linker metadata; never provider bytes",
         "ordinal":1,"argv":argv,"exact_link_inputs":before,"raw":observed})
    selected_trace_observation(shadowtrace,1,evidence,"ShadowTrace")
    need(selection_sequence(shadowtrace)==selection_sequence(trace),"diagnostic shadow ordered pre-GC Reading/Loaded sequence differs")
    sp=ShadowNamedPe(shadowpe,observed);si=sorted(renderer.imports(sp))
    rep={"scope":"bounded signed archive selection metadata; no archive or PE bytes and no import authority",
         "ordinal":1,"raw_pe":observed["raw_pe"],"raw_map":shadowmap,"raw_log":shadowlog,"failure":None}
    try:
        selected=attribution(c,paths,shadowtrace,mp,si,units,sp,rep)
        library=raw(root/"clangarm64/lib/libkernel32.a",32_000_000)
        proof=shadow_discarded_members(normal_imports,si,selected,rep,sp,library)
        proof["input_identity"]=before
        proof["selection_sequence_sha256"]=sha(json.dumps(selection_sequence(trace),separators=(",",":")).encode())
        proof["normal_imports_sha256"]=sha(("\n".join(normal_imports)+"\n").encode("ascii"))
        proof["shadow_imports"]=si
        proof["shadow_attribution_sha256"]=sha(json.dumps(selected,sort_keys=True,separators=(",",":")).encode())
        proof["shadow_raw"]=observed["raw_pe"]
        emit(evidence/"ShadowDiscardedProof1.json",{"scope":"one diagnostic-only shadow exact discarded-member proof; never provider bytes","proof":proof})
        return proof
    except Exception as ex:
        rep["failure"]=str(ex)[:2000]
        raise
    finally:
        emit(evidence/"ShadowArchiveAttributionObserved1.json",rep)

def compact_security_digests(row):
    # Raw/compact PE bytes are never changed. Retain the actual ordinal-tagged
    # metadata hash, and compare a second digest excluding only run ordinal.
    need(type(row.get("ordinal")) is int and row["ordinal"] in (1,2),"compact security exact repeat ordinal")
    full=sha(json.dumps(row,sort_keys=True,separators=(",",":")).encode())
    comparable=sha(json.dumps({k:v for k,v in row.items() if k!="ordinal"},sort_keys=True,separators=(",",":")).encode())
    return comparable,full

def one(c, renderer, signed, source_bytes, names, prior, packages, observed, root, tool, rustlaunch, ziglaunch, resource, evidence, ordinal, discarded):
    fresh(root)
    env=child_env(root)
    sr=root/"src";sr.mkdir(mode=0o700)
    for rel,b in source_bytes.items():
        if rel.startswith(SOURCE_DIR):
            (sr/P(rel).name).write_bytes(b)
    all_selected={}
    for role,archive in packages:
        receipt=package_unpack(c,role,archive,root,observed[role],env)
        all_selected.update(receipt["selected"])
    need(set(NATIVE_PIN)<=set(all_selected),"selected native file inventory incomplete")
    security_roots=signed_security_roots(c,root)
    emit(evidence/("SecurityRoots"+str(ordinal)+".json"),{"scope":"signed CRT root member identities only; no archive bytes or provider proof","ordinal":ordinal,"roots":security_roots})
    hdr=root/"clangarm64/include"
    search=[str(sr),str(resource),str(hdr)]
    objects=[];deps={};commands={}
    for unit in UNITS:
        obj=root/(unit+".obj");dep=root/(unit+".d")
        flags=compiler_include_flags(root,sr,resource,hdr)
        if unit.endswith(".S"):flags+=["-x","assembler-with-cpp"]
        else:
            flags+=C_FLAGS
            if unit=="runtime_types.c":flags+=["-include","stddef.h"]
        args=ziglaunch+flags+["-v","-MD","-MF",str(dep),"-c",str(sr/unit),"-o",str(obj)]
        log=root/(unit+".log")
        cap=input_object_cap(obj,root)
        try:
            trace=run(args,root,env,log,120)
        finally:
            unit_receipt(evidence,root,unit,ordinal,args,obj,dep,log,cap)
        object_bytes=raw(obj,cap)
        need(c.object_role(object_bytes)=="AA64-coff","compiled native AA64 source object")
        if unit==SLOT_UNIT:
            slot_object_contract(object_bytes)
        depinfo=dependency_graph(dep,obj,root,sr,resource,hdr)
        need(any(r["class"]=="source" and r["path"]==unit for r in depinfo["rows"]),"source dep absent")
        depinfo["search"]=verify_search(trace,search,not unit.endswith(".S"))
        deps[unit]=depinfo
        commands[unit]=args
        objects.append(obj)
    inputs=[root/(r[4:]+".obj") if r.startswith("OBJ:") else root/r for r in LINK]
    archives=[p for p in inputs if p not in objects]
    before={str(p):digest(p,input_object_cap(p,root)) for p in inputs}
    exe=root/"raw.exe";mp=root/"raw.map";linklog=root/"link.log"
    argv=rustlaunch+["-flavor","link",*LINK_FLAGS,*map(str,inputs),"/out:"+str(exe),"/map:"+str(mp),"/verbose"]
    trace=run(argv,root,env,linklog,120)
    need(all(digest(P(p),input_object_cap(P(p),root))==r for p,r in before.items()),"raw input drift during linking")
    rawpe=raw(exe,MAX_PE)
    observed_pe=raw_pe_observation(rawpe,ordinal,digest(mp,MAX_OBJ),digest(linklog,MAX_LOG))
    emit(evidence/("RawPeObserved"+str(ordinal)+".json"),observed_pe)
    selected_trace_observation(trace,ordinal,evidence)
    security={"scope":"observed signed CRT TLS and load-config metadata; no provider or CFG enforcement proof","ordinal":ordinal,
              "raw_pe":observed_pe["raw_pe"],"relocations":None,"selection":None,"tls":None,"load_config":None,"complete":False}
    try:
        security_pe_observation(rawpe,observed_pe,security_roots,trace,raw(mp,MAX_OBJ),security)
    finally:
        emit(evidence/("SecurityPeObserved"+str(ordinal)+".json"),security)
    # Historical renderer remains immutable. New parser admits only this signed
    # security profile after the exact signed-root/relocation observation gate.
    pe=signed.SignedPe(rawpe)
    need(pe.dir(6)==(0,0),"raw PE debug directory present")
    imports=sorted(renderer.imports(pe))
    need(0<len(imports)<=512,"named PE import count")
    mapped=renderer.bind_map(pe,names,mp)
    pdata=renderer.pdata(pe)
    # New signed-only compactor retains all six directories and every non-slot
    # byte/section rights/RVA; re-observe exact security semantics on compact.
    compact=signed.compact(rawpe,imports,names)
    compact_observed=raw_pe_observation(compact,ordinal,digest(mp,MAX_OBJ),digest(linklog,MAX_LOG))
    compact_security={"scope":security["scope"],"ordinal":ordinal,"raw_pe":compact_observed["raw_pe"],
                      "relocations":None,"selection":None,"tls":None,"load_config":None,"complete":False}
    security_pe_observation(compact,compact_observed,security_roots,trace,raw(mp,MAX_OBJ),compact_security)
    # File offsets naturally move after slot compaction. Compare independently
    # checked semantic facts, including every original relocation source/target.
    def semantic(x):
        if isinstance(x,dict):return {k:semantic(v) for k,v in x.items() if k not in ("file_offset","raw_pe")}
        if isinstance(x,list):return [semantic(v) for v in x]
        return x
    need(semantic(compact_security)==semantic(security),"signed security profile changed through compaction")
    compact_security_hash,compact_security_full_hash=compact_security_digests(compact_security)
    evidence_row={"scope":"base214 actual structural diagnostic only; no PE execution or release",
                  "ordinal":ordinal,"source_raw":{n:{"bytes":len(b),"sha256":sha(b)} for n,b in source_bytes.items()},
                  "commands":commands,"link_command":argv,"exact_link_inputs":before,
                  "selected_input_map_sha256":sha(json.dumps(all_selected,sort_keys=True,separators=(",",":")).encode()),
                  "selected_input_count":len(all_selected),"dependencies":deps,
                  "actual_objects":{o.name:digest(o,input_object_cap(o,root)) for o in objects},
                  "raw_pe":digest(exe,MAX_PE),"raw_map":digest(mp,MAX_OBJ),"raw_link_log":digest(linklog,MAX_LOG),
                  "compact_raw":{"bytes":len(compact),"sha256":sha(compact)},
                  "compact_security_sha256":compact_security_hash,
                  "compact_security_full_sha256":compact_security_full_hash,
                  "compact_security_equal":True,
                  "unwind_rows":pdata,"exports":len(mapped),"typed_map":mapped,
                  "observed_imports":imports,"historical_imports_equal":imports==prior,
                  "historical_missing":sorted(set(prior)-set(imports)),"historical_extra":sorted(set(imports)-set(prior))}
    # Preserve observed structural/import evidence before additional member custody gates.
    emit(evidence/("BaseObserved"+str(ordinal)+".json"),evidence_row)
    if ordinal==1:
        need(discarded is None,"shadow must run exactly once")
        discarded=one_shadow(c,renderer,root,env,rustlaunch,inputs,before,archives+objects,objects,imports,trace,evidence)
    else:
        need(ordinal==2 and discarded is not None and discarded["input_identity"]==before and
             discarded["selection_sequence_sha256"]==sha(json.dumps(selection_sequence(trace),separators=(",",":")).encode()) and
             discarded["normal_imports_sha256"]==sha(("\n".join(imports)+"\n").encode("ascii")),
             "independent normal rebuild cannot reuse unmatched diagnostic shadow proof")
    attr={"scope":"bounded signed archive selection metadata; no archive or PE bytes and no import authority",
          "ordinal":ordinal,"raw_pe":evidence_row["raw_pe"],"raw_map":evidence_row["raw_map"],
          "raw_log":evidence_row["raw_link_log"],"failure":None}
    try:
        evidence_row["member_attribution"]=attribution(c,archives+objects,trace,mp,imports,objects,pe,attr,discarded)
    except Exception as ex:
        attr["failure"]=str(ex)[:2000]
        raise
    finally:
        emit(evidence/("ArchiveAttributionObserved"+str(ordinal)+".json"),attr)
    ti=evidence_row["member_attribution"]["tls_inputs"]
    tls_root=security_roots[0];m=tls_root["member"]
    need(ti and max(x["section"]["alignment"] for x in ti)==8 and
         sorted([x["section"] for x in ti if x["archive"]==P(tls_root["archive"]).name and x["member_index"]==m["index"] and x["member_sha256"]==m["sha256"]],key=lambda x:x["index"])==tls_root["tls_sections"],
         "selected signed TLS input alignment not fully reconciled")
    emit(evidence/("BasePass"+str(ordinal)+".json"),evidence_row)
    return evidence_row,rawpe,raw(mp,MAX_OBJ),{o.name:raw(o,input_object_cap(o,root)) for o in objects},discarded

def main(repo,root,evidence):
    need(sys.version_info>=(3,12) and repo.is_absolute() and repo.resolve()==repo and P(__file__).resolve()==repo/"scripts/maintainer-arm64-signed-provider.py",
         "exact Python/repo identity")
    sys.dont_write_bytecode=True
    c=module(repo,"signed_inputs",CUSTODY)
    c.owned_root(root,evidence)
    renderer=module(repo,"historical_base_structure",RENDERER)
    signed=module(repo,"signed_only_pe_structure",SIGNED_PE)
    r4=module(repo,"historical_zig_provenance",R4)
    source_bytes,names,prior=source(repo)
    c.main(root,evidence)
    need(all(digest(evidence/n,MAX_JSON)["sha256"]==h for n,h in CUSTODY_FILES.items()),"prior signed custody receipt differs")
    packages=[];observed={}
    for role,name,version,expected,_,_,_ in c.PKGS:
        archive=root/"scratch"/(name+"-"+version+"-any.pkg.tar.zst")
        need(digest(archive,20_000_000)["sha256"]==expected,"signed input raw graph")
        packages.append((role,archive))
        observed[role]=json.loads((evidence/(role+"-observed.json")).read_text())
    t=root/"tools";fresh(t)
    authority=rust_authority(t)
    emit(evidence/"RustAuthority.json",authority)
    rustarchive=t/(RUST_STEM+".tar.xz");zigarchive=t/(ZIG_STEM+".tar.xz")
    rr=fetch(RUST_URL,rustarchive,MAX_ARCHIVE_BYTES,RUST_SHA)
    zz=fetch(ZIG_URL,zigarchive,ZIG_BYTES,ZIG_SHA,ZIG_BYTES)
    rustroot=t/"rust";zigroot=t/"zig"
    ri=tool_unpack(rustarchive,rustroot,RUST_STEM,"rust",r4,MAX_TOOL_EXPANDED)
    zi=tool_unpack(zigarchive,zigroot,ZIG_STEM,"zig",r4,min(MAX_TOOL_EXPANDED,(1<<30)-ri["expanded_regular_bytes"]))
    rusttool=rustroot/RUST_LLD;zigtool=zigroot/"zig"
    rustlib=rustroot/"rustc/lib";resource=zigroot/"lib/include"
    tool_tree_identity(rustroot,ri)
    tool_tree_identity(zigroot,zi)
    rustlaunch,rl=tool_launch(rusttool,rustroot,rustlib,t,"rust-lld")
    ziglaunch,zl=tool_launch(zigtool,zigroot,None,t,"zig")
    ver=run(ziglaunch+["version"],t,child_env(t),t/"zig.version",20).decode().strip()
    need(ver=="0.14.1","exact Zig version")
    lver=run(rustlaunch+["-flavor","link","--version"],t,child_env(t),t/"lld.version",20).decode().strip()
    need(re.search(r"\bLLD 22\.1\.6\b",lver,re.I) is not None,"Rust-linked LLD version")
    toolreceipt={"rust_archive":rr,"rust_members":ri,"rust_lld":rl,"rust_lld_version":lver,
                 "zig_archive":zz,"zig_members":zi,"zig":zl,"zig_version":ver,
                 "metadata_tools":{n:digest(P(n).resolve()) for n in ("/usr/bin/readelf","/usr/bin/gpg","/usr/bin/zstd")}}
    emit(evidence/"ToolInputs.json",toolreceipt)
    compiler_include_probe(t,ziglaunch,resource,evidence)
    passes=[];discarded=None
    for i in (1,2):
        active=root/"rebuild"
        result=one(c,renderer,signed,source_bytes,names,prior,packages,observed,active,t,rustlaunch,ziglaunch,resource,evidence,i,discarded)
        discarded=result[4]
        need(all(digest(p,20_000_000)["sha256"]==observed[r]["package_raw"]["sha256"] for r,p in packages),
             "authenticated package mutated")
        active.rename(root/("retained"+str(i)))
        passes.append(result)
    r1,pe1,map1,obj1,d1=passes[0];r2,pe2,map2,obj2,d2=passes[1]
    need(d1==d2 and len(d1["discarded_members"])==6,"one exact shadow evidence retained across both normal repeats")
    # No input/raw output rewriting. Retain both raw transcript hashes; compare
    # exact selection sequence instead of incidental linker log prose/order summaries.
    need(pe1==pe2 and map1==map2 and obj1==obj2,"independent raw PE/map/object inequality")
    need(r1["ordinal"]==1 and r2["ordinal"]==2 and r1["compact_security_full_sha256"]!=r2["compact_security_full_sha256"],
         "actual ordinal-tagged compact security receipts")
    a={k:v for k,v in r1.items() if k not in ("ordinal","raw_link_log","compact_security_full_sha256")}
    b={k:v for k,v in r2.items() if k not in ("ordinal","raw_link_log","compact_security_full_sha256")}
    need(a==b,"independent exact selected graph/metadata inequality")
    need(source(repo)[0]==source_bytes,"frozen source drift")
    need(digest(rustarchive,MAX_ARCHIVE_BYTES)==rr and digest(zigarchive,ZIG_BYTES)==zz and digest(rusttool)==ri["tool"]
         and digest(zigtool)==zi["tool"],"tool raw drift")
    # Re-measure actual loader resolution and every selected authenticated tool file.
    tool_tree_identity(rustroot,ri)
    tool_tree_identity(zigroot,zi)
    _,rl2=tool_launch(rusttool,rustroot,rustlib,t,"rust-lld-repeat")
    _,zl2=tool_launch(zigtool,zigroot,None,t,"zig-repeat")
    need(rl2==rl and zl2==zl,"host loader dependency graph drift")
    emit(evidence/"BaseRepeatObserved.json",{"scope":"exact signed structural raw repeat and compact metadata; no provider or redistribution authority",
         "repeat_raw_equal":True,"pass_sha256":[digest(evidence/("BasePass"+str(i)+".json"),MAX_JSON)["sha256"] for i in (1,2)],
         "raw_pe":r1["raw_pe"],"compact_raw":r1["compact_raw"],"compact_security_equal":True,
         "shadow_proof_sha256":digest(evidence/"ShadowDiscardedProof1.json",MAX_JSON)["sha256"],"actual_diagnostic_shadow_links":1,
         "import_delta":{"historical_equal":r1["historical_imports_equal"],"missing":r1["historical_missing"],"extra":r1["historical_extra"],
                         "unassigned":r1["member_attribution"]["unassigned_pe_imports"]}})
    need(not r1["member_attribution"]["unassigned_pe_imports"],"unassigned named import member identity")
    need(r1["historical_imports_equal"],"new raw named imports differ from exact historical authority; independent review required")
    emit(evidence/"Base214Inspection.json",{"format":"wang-win-arm64-signed-base214-structural/1",
         "scope":"authenticated upstream inputs, independent raw structural repeat only; no legal redistribution or native execution",
         "repeat_raw_equal":True,"pass_sha256":[digest(evidence/("BasePass"+str(i)+".json"),MAX_JSON)["sha256"] for i in (1,2)],
         "actual_compiled_source_objects":10,"actual_linked_raw_pe":2,"actual_tests":0,"actual_executed":0,
         "provider_release":False,"redistribution_authorized":False})
    print("Base214 independent authenticated structural diagnostic only; no PE execution or release")

if __name__=="__main__":
    need(len(sys.argv)==4,"usage: script <repo> <owned-root> <evidence>")
    repo,root,evidence=map(P,sys.argv[1:])
    try:
        main(repo,root,evidence)
    except Exception as ex:
        runid=os.environ.get("GITHUB_RUN_ID","");attempt=os.environ.get("GITHUB_RUN_ATTEMPT","");candidate=os.environ.get("CANDIDATE","")
        temporary=os.environ.get("RUNNER_TEMP","")
        safe=(temporary and re.fullmatch("[0-9]+",runid) and re.fullmatch("[0-9]+",attempt) and re.fullmatch("[0-9a-f]{40}",candidate)
            and root==P(temporary).resolve()/("wang-arm64-msys2-custody-"+runid+"-"+attempt) and root.is_dir() and not root.is_symlink()
            and evidence==root/"evidence" and evidence.is_dir() and not evidence.is_symlink() and (root/"OWNER").is_file()
            and not (root/"OWNER").is_symlink() and (root/"OWNER").read_bytes()==(runid+":"+attempt+":"+candidate+"\n").encode())
        if safe and not (evidence/"Failure.json").exists():
            emit(evidence/"Failure.json",{"scope":"incomplete structural diagnostic; no provider release or execution",
                 "error":str(ex)[:2000]})
        raise
