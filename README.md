# Wang

**English** · [Simplified Chinese](README-cn.md) · [Traditional Chinese](docs/i18n/README-zh-Hant.md) · [Japanese](docs/i18n/README-ja.md) · [Korean](docs/i18n/README-ko.md) · [Spanish](docs/i18n/README-es.md) · [Brazilian Portuguese](docs/i18n/README-pt-BR.md) · [French](docs/i18n/README-fr.md) · [German](docs/i18n/README-de.md) · [Italian](docs/i18n/README-it.md) · [Russian](docs/i18n/README-ru.md) · [Indonesian](docs/i18n/README-id.md) · [Hindi](docs/i18n/README-hi.md) · [Arabic](docs/i18n/README-ar.md)

English and Simplified Chinese include the full reference. Other editions cover building, scripting, packages, tests, and deployment. Start with the [Wang 1.1.0 direct downloads and first run](#install) below; the [release index](https://github.com/neko233-com/wang-mig/releases) lists the available targets and version-specific evidence.

Wang is a game-first programming language for **clients, backends, and game engines**. Iterate in the interpreter, compile native binaries with Cranelift, and package reloadable business logic as `.wanglib` modules. WebAssembly is an optional `[experimental]` target.

- Website and downloads: [wang.neko233.com](https://wang.neko233.com)
- [Implementation policy](docs/implementation-policy.md): Rust powers the language, with static self-contained Linux binaries by default (musl is an internal implementation detail). Wang is used for built-in libraries, official external libraries, tools and applications. Rewriting the compiler or low-level runtime in Wang is not a requirement.
- Beginner tutorial: [wang.neko233.com/tutorial](https://wang.neko233.com/tutorial/)
- [Editor plugins and TypeScript API](editors/README.md): Rider / IntelliJ IDEA, VS Code, OpenIDEA and a browser library. Use `git submodule update --init --recursive` to fetch the pinned sources. Single-file navigation and local rename are partial; this is not a project-wide LSP.
- [Change log](CHANGELOG.md), [change & audit records](docs/change-records.md), and [OpenIDEA marketplace guide](docs/openidea-marketplace.md): released changes, compatibility notes, verification evidence, and clean-room plugin distribution. Agent-oriented CLI queries are indexed in [docs/agent-cli.md](docs/agent-cli.md).

> Language and toolchain source: **1.1.0**. Verified scoped **1.1.0** packages are available for all five desktop targets: Linux x64/ARM64, macOS ARM64, and Windows x64/ARM64 (four separate frozen sources); the global Latest remains **1.0.10**. See [Install](#install) for direct downloads. Five scoped packages are not a single same-source managed release. Remaining stability gaps are tracked in [PLAN.md](PLAN.md). The interpreter, native AOT, `.wanglib`, Git packages, annotations/reflection, interfaces, logging, TCP/UDP/WebSocket, JSON/YAML, containers, parallel tests, workspace projects, embedded C ABI, tasks, Docker scaffolding, `pprof`, and `analysis` are real and exercised. The Wasm bundle is an optional experimental target (`[experimental]`), not maintained as a primary path this cycle. Anything marked `[planned]`, `[partial]`, or `[blocked]` is not production-ready. Do not treat this README as a promise that every target is complete.

## Migrate to Wang 1.0.10

Use `const` for immutable bindings, including values computed at runtime. Use `var` for values you reassign. Use PascalCase for each dot-separated annotation segment. Start with an uppercase letter. Use only letters and digits, as in `@Version("1")`, `@Test` and `@Editor.Button`.

Run `wang refactor migrate-syntax Main.wang` to preview the changes on stdout. Review generated code and case-sensitive reflection keys in strings separately. After applying the changes to dependencies and callers, run `wang check Main.wang --ownership`, `wang test tests --strict` and `wang test tests --strict --native`. See the [migration example](docs/language-reference.md#源码迁移--source-migration).

## Why Wang exists

Game teams usually pay for the same feature twice:

- **C# + Unity** gives good iteration and tooling, but IL2CPP builds are slow, hot update requires a second runtime (Lua/HybridCLR/ILRuntime), and the AOT binary and the hot-update path are different worlds.
- **Go** gives small static binaries, fast builds, simple syntax, and excellent backend concurrency, but it has no first-class annotations/reflection metadata, no built-in hot module replacement, and no game-client/engine story.
- **Lua** gives hot update, but it is dynamically typed, slow without a JIT, and painful for large codebases.
- **Rust** gives control and performance, but iteration speed and gameplay-code ergonomics are not its priority.

Wang is an attempt to take the simple, readable shape of Go, add the metadata model people expect from Java/C#, and make **hot replacement, AOT, and interpretation the same language rather than three unrelated pipelines**; WebAssembly is an optional experimental output on top.

Choose `class` when callers should share an object and `struct` when they should receive a copy of a small numeric record. Neither needs a framework or a separate scripting language for hot updates.

**No historical compatibility.** Field declarations are terminated by `;` only; comma-separated field syntax is rejected. Type names use Go full names only — `int`, `int64`, `uint`, `byte`, `float64`, `string`, `bool`; short names like `i32` / `i64` / `f64` are rejected. The formatter command is `wang format` (there is no `fmt` subcommand).

## What Wang is for

### 1. Game clients

- Desktop native binaries with a small runtime. Mobile host packaging and device validation are separate milestones.
- Interpreter and `.wanglib` for development-time reload and business-layer patching.
- Java-style annotations on classes, fields, methods, and globals; reflection reads them at runtime for registration, serialization, UI binding, and tooling.
- UI/GPU code stays outside the language core. BlackEngine-Editor uses the standalone, all-Wang `wang-gui` library (Windows x64 native AOT verified).
- iOS/Android packaging targets and platform-compliance boundaries are first-class design constraints, not afterthoughts.

### 2. Game backend

- Long-running services with TCP, UDP, and WebSocket built in.
- JSON and YAML built in; structured logging with levels and size-based rolling files built in.
- Business modules can be shipped as `.wanglib`, unloaded, and replaced while the process keeps running; `hot var` preserves selected state across replacement.
- `wang pprof` and `wang analysis` expose function timing, live heap slots, stack, errors, and a line-oriented JSON endpoint that an agent or sidecar can poll.
- `server` packaging mode for services, `app` mode for desktop-style programs, `lib` mode for hot-updatable modules.

### 3. Engine and tooling ambition

The long-term goal is not “a scripting language attached to Unity”. It is a language that can describe engine objects, systems, serialization, and gameplay code without giving up fast iteration. That is a multi-year direction, not a 1.0 claim. The current repository deliberately keeps engine/window/GPU code out of `wang-core`.

## Design principles

1. **Small grammar, high readability.** Prefer one obvious way to write a declaration. Avoid C#-level ceremony.
2. **Make copying explicit in the type.** Classes carry identity and methods. Value structs have read-only fields. Both use `new T { ... }`; there are no `partial` declarations.
3. **Annotations can carry metadata.** `@Name(key = value)` can decorate classes, fields, methods, and globals; `Reflect.*` reads the metadata. Ordinary metadata does not generate code. The built-in `@Equals` and `@ToString(type = text|json)` are a separate opt-in static feature.
4. **Open Git dependencies, no private registry required.** A dependency is any Git repository reachable by the machine: public GitHub, internal GitLab, Gitea, or a local path. Tags, branches, and paths are supported.
5. **Multiple execution backends, one semantics.** The interpreter is the reference. AOT and Wasm must match it; differences are bugs, not “backend-specific behavior”.
6. **Explicit platform boundaries.** Unsupported language features fail the build. Native build failures never produce VM bundles. Use `build-bin --backend vm` explicitly when you want an interpreter bundle.
7. **Small binaries matter.** The release CLI has an 8 MiB budget. Game clients and backend sidecars should not pay for a browser-sized runtime.
8. **No hidden GC pauses.** The current runtime is reference counted only, with no tracing or cycle collector; reference cycles are a documented leak. The long-term direction is value types, ownership/borrowing, and arenas where possible.

## Wang Script

Run an expression, a UTF-8 file or a stream without creating a project or writing a main function. These examples use PowerShell 7:

```powershell
wang script -e '6 * 7'
'{"id":42}' | wang script --input -e 'Json.Order.Get(Json.Order.Parse(input), "id")'
wang script -e 'const who = args[0]; "Hello, {who}!"' -- Wang
wang script scripts/WangSourceReport.script.wang -- crates/wang-core/stdlib
' one ', ' two ' | wang script --each -e '"{lineNo}: {line.Trim()}"'
```

Use `wang script --check FILE` to check without running. A bare final expression echoes its value; add a semicolon to suppress output. Script syntax only applies to the entry file. The interpreter uses the normal host permissions, so only run trusted scripts. See [the script guide](docs/script.md).

## Execution and packaging model

| Form | Command | Runtime | Best for | Status |
|---|---|---|---|---|
| Interpreted source | `wang run app.wang` | `wang-core` VM | development, tools, hot reload | `[implemented]` |
| Script | `wang script -e CODE` / `wang script FILE` | `wang-core` VM | short programs and line-oriented pipelines | `[implemented]` |
| Watch mode | `wang run app.wang --watch` | VM reload at statement boundary | gameplay/backend iteration | `[implemented]` |
| Native AOT binary | `wang build app.wang --target native` or `wang build-bin app.wang --backend native` | Cranelift machine code + small C runtime | servers, tools, native apps | `[implemented: core subset]` |
| Self-contained VM bundle | `wang build-bin app.wang --backend vm` | Wang runtime with embedded `.wanglib` payload | programs that need the interpreter | `[implemented]` |
| Wasm bundle | `wang build app.wang --target wasm` | embedded Wasm runtime | browser playground, web experiments | `[experimental: optional, not maintained this cycle]` |
| Hot module archive | `wang build-lib app.wang` | WBC `wanglib/1` container (`WANGWBC1`, runtime `wbc/1`); `--format` selection removed | business hot replacement | `[implemented]` |
| AOT host + hot plugin | `WANG_PLUGIN=room.wanglib app.exe` | AOT binary with embedded `wang_host` | ship one AOT file, patch business modules; v1→v2 / v1→v3 migration matrix + capability gating | `[partial: whole-module swap only]` |

**Cranelift is the only native code generator.** `wang build --target native` compiles directly to an object file and links it with the runtime. `wang build-bin` also lets you select the packaging policy:

- `native` (default) — AOT only. Unsupported constructs and toolchain failures are errors, never VM fallback.
- `vm` — bundle the runtime and `.wanglib` directly, without native compilation.

Select `--backend native` when comparing output against the interpreter. The executable starts in native code; the optional plugin host loads `.wanglib` modules separately. See [native coverage](docs/aot-cranelift.md) and [host integration](docs/aot.md). Building an archive does not establish [mobile device support](docs/mobile-hot-update.md).

### Explicit SIMD and column storage

`int32x4` holds four signed 32-bit lanes in a 16-byte, 16-byte-aligned value. `Simd.Add`, `Simd.Sub`, and `Simd.Mul` wrap per lane. `Simd.Load` and `Simd.Store` accept unaligned byte offsets and check all 16 bytes before access. The built-in [soa](docs/soa.md) package stores columns in Wang `bytes` buffers. See [examples/Soa.wang](examples/Soa.wang) for a four-row update with a scalar tail.

### Hot plugins and maximum-performance builds

AOT binaries are pure native by default, without the appended plugin host.
`CWANG=0` is the default even when unset. The compiler-owned stock linker
does not discover or install an external C compiler/linker, SDK, Zig or
third-party runtime. Current ordinary targets are Win64 PE and experimental
Linux x64 static ELF / Apple arm64 Mach-O. Unsupported targets or shapes fail
closed. The appended native plugin host, arbitrary external C FFI and
unmode-keyed native generation/cache paths are not yet admitted in the
stock route; ordinary Wang WBC libraries remain independent.

```powershell
$env:CWANG = '0'
wang build-bin app.wang --backend native --target linux
wang targets --json
```

Every official Wang package, including TLS/HTTP2/HTTP3/QUIC and GUI, must
ultimately work in stock0 with a verified compiler-owned target provider,
not a user-supplied archive or toolchain. Current external official
transport archives are a temporary implementation gap. `CWANG=1` is only
for intentionally chosen external C ABI/dynamic FFI/non-official providers
or separate temporary maintainer controls; it cannot certify stock
acceptance. Win64 MSVC hosted diagnostics additionally require the
specific existing override and are currently fail-closed. See the
[CWANG stage and verification boundaries](docs/cwang.md). Historical
hosted bundle size measurements predate these stock providers and are not
current benchmarks.

### AOT + hot update: host runtime

The intended production shape is:

1. The engine or backend is compiled AOT for the platform.
2. Business code ships as `.wanglib` modules.
3. A host-owned module slot can unload the old module and install the new one without restarting the process.
4. `hot var` keeps explicitly selected state across replacement.
5. The same module format works in the interpreter and inside the AOT host.

Current desktop behavior: an AOT binary built by this CLI carries the matching `wang_host` runtime appended to its own file (`[host bytes][u64 length]["WANGHOST"]`), so the deliverable stays one executable. Set `WANG_PLUGIN=/path/to/module.wanglib`; the trailer is extracted and loaded on demand, installs the module in a VM, and watches the archive, replacing the whole module when it changes. Set `WANG_PLUGIN_ONCE=1` for a single run. The AOT executable still runs its compiled entry when `WANG_PLUGIN` is unset.

Migration and gating: module replacement supports a v1→v2 field-level migration and a v1→v3 major-version migration matrix; the swap runs under concurrency-safe bookkeeping. A long-running server was exercised through 297 hot-reload requests with zero failures and a stable process PID. Module capability gating reads the `[modules]` allow/deny/profiles rules in `wang.project.toml`: a package that depends on a banned module is rejected at load, and the old module keeps serving until a valid replacement installs.

Boundary: the embedded host still interprets the replaceable `.wanglib` module; only the host and engine are AOT. Per-function AST patching and active-frame-safe swap remain open. Android/iOS bridge sources are under `mobile/`; the app still packages and signs them. The compiler rejects interpreter-only standard-library calls in AOT instead of generating a binary that fails at runtime.

## Language surface

### Value structs and function contracts [partial]

Save this as `point.wang` to try the [compiler queries](#cli):

```wang
struct Vector3 {
    x: float32;
    y: float32;
    z: float32;
}

@Pure
@NoAlloc
fn twice(n: int32) -> int32 { return n + n; }

fn main() {
    const p = new Vector3 { x: 1.0, y: 2.0, z: 3.0 };
    var q = p;
    q = new Vector3 { x: 9.0, y: p.y, z: p.z };
    Io.Println(p.x);
    Io.Println(twice(3));
}
```

`p.x` stays 1.0. A struct has one to four `int32` or `float32` fields, initialized exactly once and copied on assignment, argument passing and return. Replace the whole value instead of writing a field. `Vector3` has size 12 and alignment 4; its internal register does not turn it into a 16-byte SIMD type. Structs cannot be nested, boxed, stored in containers or globals, or passed through FFI. Class layouts are opaque.

The checker follows ordinary function calls for `@Pure`, `@NoAlloc`, `@NoBlock`, `@NoPanic` and `@Deterministic`. It rejects an unproven contract. These are source-level checks on a limited subset, not runtime guarantees. See [function contracts](docs/effects.md) and [language foundations](docs/foundation.md).

### Other language features

- `fn`, `class`, fields, methods with implicit `self`, `new Class { ... }`.
- `interface` + `implements` + runtime dispatch, including cross-module interfaces.
- Java-style annotations on class/field/method/global; `reflect.type_of`, `kind`, `fields`, `annotations`, `has`, `get`, `field_type`, `field_annotations`, `field_get`.
- `const` / `var`, `if` / `else`, `while`, `for i in 0..n`, `break`, `continue`, `return`.
- `wang func f(args);` coroutines: native uses a growable M:N worker pool (initial size = available parallelism, grows up to 1024 when a coroutine blocks in `task.join`) with an isolated VM per task; wasm32 uses a single-threaded FIFO task queue drained at `time.sleep_ms`, `thread.yield_now()`, and exit. `go` is not a Wang keyword.
- `Channel<T>`, `Task`, and `CancellationToken` with Kotlin-style factories and methods: `channel.create/buffered/unlimited/rendezvous/select`, `send/trySend/receive/tryReceive/receiveOr/close`, `task.launch/launch_with/cancel/join/isDone/isCompleted/isCancelled`, `cancel.token/cancel/isCancelled/throwIfCancelled`. Cancellation is cooperative at statement, loop, and blocking-channel checkpoints.
- `thread.id`, `thread.available_parallelism`, and `thread.yield_now` for runtime/thread probing; wasm reports `0` / `1` / cooperative yield. There is no raw `thread.create`.
- UFCS extension methods: a free function whose first parameter accepts the receiver is callable as `value.method(...)`.
- LINQ-style `Where` / `Map` / `Any` / `All` / `Count` / `First` on arrays and lists, using named function references (anonymous lambdas are `[planned]`).
- `async fn` / `await` syntax with deterministic synchronous evaluation. A real state machine, scheduler, cancellation, and timeouts are `[planned]`.
- Built-in generic containers: `List<T>`, `Map<K, V>`, `Set<T>`, `Queue<T>`, plus zero-wrapper read-only views `ReadOnlyList<T>` / `ReadOnlyMap<K, V>` / `ReadOnlySet<T>`.
- `any` supports implicit upcasts and checked `as` downcasts for boxable types. Neither value structs nor `int32x4` can be boxed.
- Uppercase names are public, lowercase names are module-private; explicit `pub` remains an escape hatch. Fields are public; `readonly` prevents changes to a class field after construction.
- Built-in `stopwatch` package: chained start/stop/reset/restart, laps, seconds and float seconds.
- `as` casts, string interpolation, raw strings, arrays.
- Reference counting for acyclic values; no tracing GC and no cycle collector. Reference cycles are a documented leak pending the ownership/arena model.

Known language gaps:

- Plain free functions such as `fn identity<T>(value: T) -> T` infer concrete checked instances without erasure. Single-field readonly generic classes can infer exact instances from their constructor; unsupported class shapes fail instead of erasing. Some other function signatures still use erasure.
- Closures / first-class functions are `[planned]`.
- Integer enums and `match` have partial support. A full `Result`/`Option` error model is `[planned]`.
- Ownership checking is opt-in (`wang check --ownership`). A full borrowing model is `[planned]`; reference cycles are not collected.
- Go-style pointers (`*T`, `&value`, `*pointer`) are `[planned]`; shared mutable objects use class reference semantics today.
- No `partial` classes, by design.

## ByteMsg233 (opt-in)

The stock toolchain includes `wang bytemsg233 Game.bmsg.json`. The command validates the schema and prints ordinary Wang source to stdout without modifying the project. Save the successful output as a new `GameProtocol.wang` and import it where needed. Unrelated builds do not enable ByteMsg233. With a restrictive module policy, allow the local import alias (`protocol` for `import "GameProtocol.wang" as protocol;`) and `binary`, `Bytes`, `List`, and `Simd`. Add `Math` if any generated message uses `float32` or `float64`, including list elements or fields in nested records, and add `Map` if the schema uses maps. Allow any modules your application uses, such as `Io`, separately. The codec does not require network access. See the [stock CLI integration fixture](crates/wang-cli/tests/bytemsg233.rs) for an example.

The current slice supports `bool`, `int32`, `uint32`, `int64`, `uint64`, `float32`, `float64`, UTF-8 `string`, and opaque `bytes` across up to eight messages (128 fields total), including one level of scalar-only nested children. The decoder distinguishes an absent child from an explicitly encoded empty child; an empty/default child is omitted on encode. The decoder rejects duplicate occurrences of a singular nested-message field; recursive or deeper nesting is unsupported. Multi-message schemas require a distinct, nonzero `packetId` on every message and expose per-message APIs such as `Append_PlayerMove`. The original single-message API is unchanged. Enums use open `int32` values with generated constants: either ordinal or explicit integer schema values are supported, and unknown numeric values survive round-trips. The smallest declared number is the default, so an explicit zero is encoded when the declared default is nonzero. Regenerate files made with older Wang ByteMsg233 generators for schemas with nonzero enum defaults. Duplicate numeric aliases and ambiguous generated names are rejected. Count-prefixed maps support map<uint32,int32> and map<string,int32>. Numeric keys sort ascending; string keys sort by their raw UTF-8 bytes without normalization. String keys may be empty or contain NUL, and keys larger than 2048 bytes or invalid UTF-8 are rejected. For both kinds, the last value for a duplicate key wins, and a repeated map field replaces the prior map. A packet has a shared budget of 256 map pairs and list items, including entries in replaced fields on decode. Count-prefixed lists also support int64, uint64, UTF-8 string, and opaque bytes, preserving empty elements. The existing list types are `bool`, `int32`, and `uint32`. Lists also support float32, float64, and declared open enums. Float list elements preserve both zero signs and infinities; NaNs are rejected. Enum list elements preserve unknown int32 values and are never dropped or replaced by a default. Lists may also contain one level of scalar-only records (at most four fields per child). Each declared element keeps its position, including a zero-length default child; decoding creates separate records. Deeper or recursive records remain unsupported. The list format matches the upstream generated list, not Protobuf packed or unpacked repeated fields; a repeated list tag replaces the prior list with the last complete occurrence, including for lists of records. Scalar positive and negative zero are omitted on encode; infinities round-trip and NaNs are explicitly rejected rather than silently canonicalized. Unsupported shapes are rejected rather than approximated. Packets are bounded to 16 KiB; invalid UTF-8 is rejected for strings and preserved for bytes. Windows tests ran the generated code in the Wang VM against canonical vectors derived from the [pinned ByteMsg233 Go source](https://github.com/neko233-com/bytemsg233/tree/db7f9cf221cc10c3cad22632b0abbb1ba3451d0e). The same scalar vectors also passed a standalone Win64 AOT executable without VM fallback. For map<string,int32>, a separate offline Win64 test ran the pinned upstream Go generator and its generated codec: native Wang decoded a 22-byte packet from Go, and Go decoded and canonically re-encoded a different 17-byte packet produced by Wang. This does not cover the upstream Go schema CLI, the entire format, or other platforms.

## Annotations and reflection

Annotations are stored as metadata and read at runtime. They are intended for game-object registration, route tables, serialization hints, editor tooling, and backend handlers.

```wang
@Route("/player")
class Player {
    @Column("player_id")
    id: int64;

    @Json("display_name")
    name: string;
}

fn main() {
    Io.Println(Reflect.Get("Player", "Route", "value")); // /player
    Io.Println(Reflect.FieldType("Player", "id"));       // int64
}
```

`Reflect.Get(type, annotation, key)` accepts named keys and the Java-style `"value"` fallback for the first positional argument. Annotation names are case-sensitive. Each annotation name segment must use PascalCase (for example, `@Route` and `@Editor.Button`); keep conventional project entry files such as `src/main.wang` and `src/lib.wang`.

The initial static derives are supported only in local standalone Win64 MSVC server AOT (`wang build-bin . --backend native --mode server --no-plugins`). They generate ordinary `Equals` or `ToString` methods for concrete classes with direct `bool` or integer fields. An exact handwritten method wins; these derives do not redefine `==`. Class-level `@Default` generates a receiverless `Config.Default()` that creates a fresh object using supported scalar field defaults. A matching handwritten `static fn Default() -> Config` takes precedence. Field-level `@Default` migration is unchanged. VM, archives and client hot reload do not support these class derives.

On that same cold native route, `@DeriveText` can generate `ToString()` using a single explicit local Wang file. Pass `--derive-selector <absolute-path.wang> --derive-selector-sha256 <sha256>`. A selector such as `fn Select(isBool: bool) -> bool { return !isBool; }` omits Boolean fields. Only the checked Boolean expression subset is accepted, with no imports, host calls or runtime execution.

## Open Git packages

The stock Win64 toolchain exposes checked, stdout-only authoring for ordinary offline leaf bundles (`wang module export`) and planning-only frames (`wang module export-range`). Neither command approves, imports, selects, locks, or activates modules. `wang module plan-enable` and `build-bin --module-partition` are not stock commands/options pending positive production-shaped Windows tests; ordinary `build-bin --publish-new` remains available.

Wang does not require a central registry. A package is a Git repository plus a tag, branch, or path. Public GitHub, an internal Git server, or a local checkout are all valid.

```toml
[package]
name = "game_server"
version = "1.0.0"
entry = "src/main.wang"

[dependencies]
mathlib = { git = "https://github.com/example/mathlib", tag = "v0.2.0" }
internal = { git = "ssh://git@git.internal.example/game/shared.git", branch = "main" }
local = { path = "../shared" }
```

```powershell
wang get          # resolve transitively and write wang.lock
wang add mathlib --git https://github.com/example/mathlib --tag v0.2.0
```

`wang.lock` pins the resolved commit. The resolver is intentionally simple and transparent: no private server, no opaque registry protocol. “Absolute freedom” also means the user is responsible for trusting the repositories they import.

For standalone HTTP(S) packages without a Git executable, see [WangFetch](tools/wang-fetch/README.md). It installs a local path dependency and leaves the built-in `wang get` resolver unchanged.

## Standard library

The standard library is intentionally split by platform. See `docs/stdlib.md` for full signatures and edge cases.

| Namespace | What it provides | Native interpreter | Wasm | AOT |
|---|---|---|---|---|
| `io` | print, read line, flush | yes | yes | yes |
| `fs` | sandboxed file/directory; capability-token read/write/delete/traverse; atomic write; streaming; symlink no-follow by default | yes | error | yes |
| `os` | env, args, platform, clock, stdio, locale | yes | partial | yes |
| `json` / `yaml` | parse, serialize, path access | yes | yes | yes |
| `net` | TCP / UDP | yes | error | yes |
| `ws` | WebSocket client/server (`ws://`) | yes | error | `[unsupported]` |
| `reflect` | annotation/type metadata | yes | yes | yes |
| `log` | levels, JSON Lines, rolling file | yes | console only | yes |
| `uuid` | UUID v4 / v7 | yes | yes | yes |
| `crypto` | SHA-256/512, HMAC-SHA-256, PBKDF2-HMAC-SHA-256, Base64, Hex | yes | yes | `[partial]` |
| `compress` | gzip/zlib via Base64 | yes | yes | `[partial]` stored DEFLATE only; no fixed/dynamic Huffman decoding |
| `http` | HTTP client + blocking HTTP/1.1 server (`http://`) | yes | error | `[unsupported]` |
| `thread` | `id`, `available_parallelism`, `yield_now` | yes | yes (`0` / `1` / FIFO yield) | `[unsupported]` |

`Uuid.New()` and `Uuid.V7()` use the VM's process RNG or, in a self-linked Win64 program, system random bytes. Version 7 starts with Unix milliseconds. These IDs do not guarantee uniqueness or strict ordering. Do not use them for secrets, tokens or security-sensitive identifiers.

`std.fs` and `std.os` are builtin packages. File paths resolve against a sandbox root (process cwd or `WANG_SANDBOX`); traversal escapes (`..`, absolute paths, `\\?\` prefixes, UNC, symlink redirects) raise `SandboxViolation` before any syscall touches disk. The capability token splits read / write / delete / traverse; an operation without its capability fails explicitly. Writes go through same-directory temp file + rename (atomic on the target; a crash leaves the temp file behind and never corrupts the original). Streaming file I/O was exercised at an 8 MB sample. Symlinks use lstat semantics by default; `follow = true` resolves them only when requested. Cross-process file locks and the locale system API are `[partial]`; a host-provided VFS is `[planned]`.

### Test and mock

`wang test <dir>` recursively discovers `*.test.wang` files (skipping `target`, `build`, `build-*`, `dist`, `node_modules`, `.git`, `.worktrees`) and runs their `@Test`-annotated functions in parallel; passing a file keeps the historical single-file shape. `@Skip` excludes a test without failing the run. The assertion surface is `assert`, `assert_eq`, `assert_ne`, and `panic`. `mock.set/get/has/clear` provides a per-VM value registry; interface substitution covers behavioral doubles. Automatic mock generation is `[planned]` because it needs function values/closures.

`wang test --native` compiles and runs the same `*.test.wang` files with Cranelift. Files that cannot be lowered count as `unsupported`, never as passing tests or interpreter runs.

Add `--all` to `wang check`, `wang build`, or `wang test` to process every member of the surrounding `wang.project.toml` workspace; without it, the CLI treats the current directory as a single-package project. The manifest declares `[workspace] members`, `[modules] allow/deny/profiles` gating, and a `[build]` lifecycle with `before` / `after` / `on_fail` hooks (hook failures abort the operation; `on_fail` runs when the main operation fails). `wang new <path> --template plugin` scaffolds a plugin package with build hooks; `wang get --update` re-resolves dependencies and refreshes `wang.lock`, which pins the resolved commit.

The supported mock pattern is interface substitution: define a real class and a fake class against the same `interface`, then inject the fake in tests. `examples/Mock.test.wang` is executable today.

```wang
interface Greeter { fn greet(name: string) -> string; }

class FakeGreeter implements Greeter {
    fn greet(name: string) -> string { return "fake:{name}"; }
}

@Test
fn mock_replaces_dependency() {
    const greeter: Greeter = new FakeGreeter {};
    assert_eq(greeter.greet("wang"), "fake:wang");
}
```

### Logging

`log` is an official namespace, not a third-party package. It supports `trace/debug/info/warn/error`, structured fields, JSON Lines, and size-based rolling files. Native interpreter and AOT share the same file/console behavior; Wasm is console-only.

### HTTP and crypto boundaries

`http.get` / `http.post` currently return:

```json
{"status": 200, "headers": {"content-type": "text/plain"}, "body": "..."}
```

They are HTTP/1.1 clients over plain `http://`, with redirect following. `http.serve(port, "handler")` is a blocking HTTP/1.1 server: the named handler receives the raw request text and returns either a full response or a body that is wrapped in a 200 text response. These HTTP APIs require the interpreter; native TCP/UDP is not an HTTP or TLS implementation. Low-level routing helpers (`http.method/path/query/header/response`) are available; there is no route table, connection-pool tuning, streaming, or HTTP/2 yet. `crypto` covers composable primitives plus PBKDF2-HMAC-SHA-256 password derivation; Argon2/bcrypt adapters are `[planned]`. `compress` returns Base64 strings.

## Official libraries

Wang ships official capability in two forms.

**Built-in packages** are embedded in the compiler and VM. Import them with no
`wang.toml` dependency; the interpreter, native AOT, Wasm, and `.wanglib` all
use the same source.

| Package | Import | Purpose |
|---|---|---|
| [`bigint`](docs/bigint.md) | `import bigint;` | Signed arbitrary-precision integers and radix conversion in Wang `[partial: unverified]` |
| [`decimal`](docs/decimal.md) | `import decimal;` | Exact decimal arithmetic with explicit rounding, built on bigint `[partial: unverified]` |
| [`binary`](docs/binary.md) | `import binary;` | Checked endian fields, full-width uint64, ZigZag, unsigned varints and overlapping copies `[partial: unverified]` |
| [`framing`](docs/framing.md) | `import framing;` | Bounded incremental frames with three length prefixes `[partial: unverified]` |
| [`checksum`](docs/checksum.md) | `import checksum;` | CRC-32, CRC-32C and Adler-32 with ordered chunk combination `[partial: unverified]` |
| [`utf8`](docs/utf8.md) | `import utf8;` | Unicode scalar codec and incremental byte validation `[partial: unverified]` |
| [`uri`](docs/uri.md) | `import uri;` | HTTP references, escaping, ordered form pairs `[partial: unverified]` |
| [`csvstream`](docs/csvstream.md) | `import csvstream;` | Streaming delimited text, quoted records and limits `[partial: unverified]` |
| [`yamlconfig`](docs/yamlconfig.md) | `import yamlconfig;` | Single-document YAML configuration subset `[partial: unverified]` |
| [`flags`](docs/flags.md) | `import flags;` | CLI options, repeated arguments and help `[partial: unverified]` |
| [`heap`](docs/heap.md) | `import heap;` | Stable min and max priority queues `[partial: unverified]` |
| [`timer`](docs/timer.md) | `import timer;` | Explicit clock advancement, cancellation and periodic scheduling `[partial: unverified]` |
| `datetime` | `import datetime;` | Immutable Joda-Time-style date/time, formatting, parsing, fixed offsets, durations |
| `cron` | `import cron;` | Five-field cron parser and next-occurrence engine |
| `cli` | `import cli;` | ANSI/truecolor styling, tables, progress bars, spinners, cursor and hyperlink helpers |
| `stopwatch` | `import stopwatch;` | Monotonic millisecond stopwatch: chained start/stop/reset/restart, laps, seconds and float seconds |

See the [full catalog](docs/libraries.md) for `fs`, `io`, `os`, `sync`, `server` and backend limits. A shared source does not imply identical coverage. Wasm is experimental. Try the [inventory stream](examples/StockDelta.wang), [part checksums](examples/PartChecksum.wang) and [order links](examples/OrderLink.wang) without a network connection.

```wang
import datetime;
import cron;
import cli;
import stopwatch;

fn main() {
    const watch = stopwatch.start_new();
    const now = datetime.now();
    Io.Println(now.format("yyyy-MM-dd HH:mm:ss"));
    Io.Println(cron.next("*/15 * * * *", now.to_epoch_ms()));
    Io.Println(cli.bold("wang"));
    Io.Println(watch.elapsed_ms() >= 0);
}
```

**External libraries** are independent Git repositories, not submodules and not
vendored here; the parent tracks only the catalog and sync scripts.

| Library | Status | AOT | Purpose |
|---|---|---|---|
| [`wang-redis`](https://github.com/neko233-com/wang-redis) | implemented | yes | RESP2 client over TCP, offline RESP codec |
| [`wang-cache`](https://github.com/neko233-com/wang-cache) | implemented | yes | In-process TTL cache |
| [`wang-guava`](https://github.com/neko233-com/wang-guava) | implemented | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| [`wang-dborm`](https://github.com/neko233-com/wang-dborm) | partial | pool/builder yes; wire no | Connection pool, sessions, repository SQL builder; in-memory driver only |
| [`wang-mysql`](https://github.com/neko233-com/wang-mysql) | partial | Linux x86_64 VM/native | Local working tree: text queries, bound parameters, binary rows, transactions; no TLS or full SHA-2 authentication |

Each external library is consumed like a Go module, with a tag or a local path:

```toml
[dependencies]
redis = { git = "https://github.com/neko233-com/wang-redis", tag = "v0.1.0" }
```

```powershell
.\scripts\sync-libraries.ps1          # clone missing repositories
.\scripts\sync-libraries.ps1 -Pull    # fetch and fast-forward existing ones
wang task test-builtin                # builtin package tests
wang task test-libraries              # VM tests, require every catalog checkout
wang task native-libraries            # native tests, same checkout requirement
```

The catalog lives in `libraries/libraries.json` (27 entries); usage, status, and library
rules are in `docs/libraries.md`. "Implemented" means tests and both the
interpreter and AOT smoke pass, not that every planned feature in the library
README is present. A previous run covered four checkouts individually; 23 were missing, so the full catalog did not pass. It is not evidence for the current candidate.

`wang-otel` is the monitoring entry: counters, gauges, histograms, spans, and
OTLP-ish JSON serialization are present; OTLP/HTTP network export is `[partial]`.
`wang-bytemsg233` and `wang-qcp` are Wang-side subset implementations of Go
repositories that have no `wang.toml`; they are not upstream SDK ports.

Catalog tags are not proof of the contents of a local working tree. Some
repositories are local only. Use a path dependency for unpublished changes.
Consumers can pin a tag, a commit, or a local `path`. The
`libraries/wang-datetime`, `libraries/wang-cron` and `libraries/wang-cli`
directories are frozen historical mirrors; the built-in sources under
`crates/wang-core/stdlib/` are authoritative.

## Hot reload and module replacement

Two different mechanisms exist:

1. **Whole-program watch reload**: `wang run app.wang --watch` rebuilds on file change and installs the new program at a statement boundary. `hot var` globals survive.
2. **`.wanglib` module replacement**: `wang build-lib` writes the WBC `wanglib/1` container (`WANGWBC1`, runtime `wbc/1`). Loading with replacement semantics installs the new WBC generation, and `hot var` values survive.

```powershell
wang run app.wang --watch
wang build-lib examples/hotpatch -o build/hotpatch.wanglib
wang run build/hotpatch.wanglib
```

Design boundary: replacement is **whole-module**, not C# `partial`-style coexistence, and not yet per-function AST patching. If a module is replaced, old functions disappear. This is intentional: it keeps hot update understandable.

## Packaging modes

```powershell
wang build app.wang --mode server -o build/server
wang build app.wang --mode app    -o build/app
wang build app.wang --mode lib    -o build/app.wanglib
```

- `server`: default native build; uses the console subsystem on Windows.
- `app`: native Windows x64 MSVC builds use the GUI subsystem without opening a console. Wang still calls `main`; this does not provide a window or GPU host.
- `lib`: emits a `.wanglib` hot-update archive (default wanglib/1 WBC, `WANGWBC1`).

Every native/Wasm build writes `wang.pack.json`; `.wanglib` writes `<stem>.pack.json` with the package, mode, target, source files, and entry module.

## Observability

```powershell
wang pprof examples/Tour.wang --top 8
wang pprof examples/Tour.wang --json
wang analysis examples/Tour.wang --json
wang analysis app.wang --serve --addr 127.0.0.1:19999 --idle-timeout 60
```

- `wang pprof`: per-function inclusive wall time; interpreter-only; not CPU sampling.
- `wang analysis`: status, live heap slots, live function stack, profile, error details, and captured stdout; `--serve` exposes line-oriented JSON commands (`snapshot`, `heap`, `stack`, `profile`, `status`, `quit`).
- Heap counts are tracked container/object slots, not RSS or bytes.
- AOT/Wasm do not expose these endpoints yet.

## Performance

Release-build AOT (`--backend native --no-plugins`) vs Go on the same machine;
full tables and caveats are in `docs/benchmarks.md`.

- Recursion (fib(30), call density): on par with Go, 1.00×.
- Integer/float recurrence loop (1e8): 2.13× behind Go.
- Channel round trips (100k, one echo task): 1.48× of Go.
- Naive string concat + interpolation: 7.36× of Go; this is the weakest
  supported native path and the workload deliberately repeats whole-string
  copies (quadratic on both sides).
- The historical `[unsupported]` rows were not measured with AOT. They are not a current support matrix.
- AOT binary with plugins disabled is 0.14 MB against 1.59 MB for the Go
  counterpart (2.60 MB for the JSON-heavy Go binary).

## UI and GPU

The standalone [`wang-gui`](https://github.com/neko233-com/wang-gui) package implements controls, window events and GPU backends in Wang. BlackEngine pins it separately from the compiler. Use a GUI release that supports the same language syntax and verify its commit in `wang.lock`. Platform coverage is documented in the GUI repository.

The goal is a small, hackable official UI/GPU library in the spirit of MyGo: enough to build tools and game UI, without turning the language runtime into an engine.

## Embedding via C ABI

`crates/wang-embed` exposes a stable C ABI for hosting Wang inside an engine or
standalone host. Nine `wang_embed_*` functions are exported: `abi_version`,
`init`, `shutdown`, `eval`, `load_bytecode`, `call`, `register_host_fn`,
`hot_reload`, and `set_error_cb`; `abi_version = 1`. Multi-instance engines,
domain reload, and single-thread cooperative scheduling are covered by the
embed test suite (8/8). The shared `wang_embed.dll` measures 3.58 MB.

Boundary: container values crossing the C boundary and a real Unity WebGL
build remain `[blocked]` / `[planned]`; the bridge covers scalar, string, and
host-function callbacks today.

## Mobile: Android and iOS

`wang build-lib --target android|ios` writes platform metadata into the `.wanglib` header. Source bridges live in `mobile/android` (Kotlin + JNI C) and `mobile/ios` (Swift + bridging header) over the `wang-host` C ABI. The app must build them with NDK/Xcode, embed the VM, and implement module installation, signing, and rollback.

Platform compliance is a hard design constraint:

- **Android** allows dynamic code loading within platform/Play policy limits; the host must still handle signing, storage, and update integrity.
- **iOS** does not allow JIT and restricts downloaded executable code. Any `.wanglib` hot update must fit App Store rules for interpreted scripts and bundled/signed resources; this needs legal/product review per shipping model. Wang does not bypass platform policy.
- The safe default is to ship AOT code plus local, signed business modules; remote patch delivery must be evaluated against the target store's current rules.

## Website, distribution, cross-compilation

- Website: [wang.neko233.com](https://wang.neko233.com), static assets on Cloudflare Workers.
- Deployment uses the `cf` CLI only; `wrangler` is forbidden in this repository.
- Downloads auto-select GitHub direct or mirrors (`ghfast.top`, `gh-proxy.com`) and keep old versions selectable.
- Installers keep `versions/v<version>/` and a `current` link, with `--list` / `--use` / `--rollback` rollback; `wang update` updates, switches or rolls back a managed installation. Windows supports both PowerShell 7 (`pwsh`) and Windows PowerShell (`powershell`); `install.cmd` prefers `pwsh.exe` and falls back to `powershell.exe`.
- Linux release binaries are static and self-contained (`x86_64` and `aarch64`; musl is an implementation detail, not a user-facing variant); the five desktop target scope is Windows x64/ARM64, Linux x64/ARM64, and macOS ARM64. Scoped releases publish individually qualified targets without waiting for unrelated platforms. A complete managed release has its canonical checksum manifest; a scoped release uses target-specific checksums.
- Release assets are named `wang-<version>-<target>.msi` (Windows) or `.tar.gz` (Unix). Installers depend on this naming.

## Install

### First run with Wang 1.1.0

Download a verified, **target-scoped** desktop build. On Linux/macOS, check `uname -m`. On Windows, open Settings → System → About and check **System type**: use x64 for an x64-based PC and ARM64 for an ARM-based PC, regardless of shell emulation.

| Target | Direct package | Target checksums | Release notes / receipts |
|---|---|---|---|
| Linux x64 (`x86_64`) | [Download](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0/wang-1.1.0-x86_64-unknown-linux-musl.tar.gz) | [SHA256SUMS](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0/wang-1.1.0-x86_64-unknown-linux-musl.SHA256SUMS) | [Scope and evidence](https://github.com/neko233-com/wang-mig/releases/tag/v1.1.0) |
| Linux ARM64 (`aarch64`) | [Download](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0/wang-1.1.0-aarch64-unknown-linux-musl.tar.gz) | [SHA256SUMS](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0/wang-1.1.0-aarch64-unknown-linux-musl.SHA256SUMS) | [Scope and evidence](https://github.com/neko233-com/wang-mig/releases/tag/v1.1.0) |
| macOS Apple Silicon (`arm64`) | [Download](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0-macos-arm64/wang-1.1.0-aarch64-apple-darwin.tar.gz) | [SHA256SUMS](https://github.com/neko233-com/wang-mig/releases/download/v1.1.0-macos-arm64/wang-1.1.0-aarch64-apple-darwin.SHA256SUMS) | [Scope and evidence](https://github.com/neko233-com/wang-mig/releases/tag/v1.1.0-macos-arm64) |
| Windows x64 | [MSI](https://github.com/neko233-com/wang-lang/releases/download/v1.1.0-windows-x64/wang-1.1.0-x86_64-pc-windows-msvc.msi) | [SHA256SUMS](https://github.com/neko233-com/wang-lang/releases/download/v1.1.0-windows-x64/wang-1.1.0-x86_64-pc-windows-msvc.SHA256SUMS) | [Scope and evidence](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0-windows-x64) |
| Windows ARM64 | [MSI](https://github.com/neko233-com/wang-lang/releases/download/v1.1.0-windows-arm64/wang-1.1.0-aarch64-pc-windows-msvc.msi) | [SHA256SUMS](https://github.com/neko233-com/wang-lang/releases/download/v1.1.0-windows-arm64/wang-1.1.0-aarch64-pc-windows-msvc.SHA256SUMS) | [Scope and evidence](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0-windows-arm64) |

The Linux pair, macOS ARM64, Windows x64 and Windows ARM64 releases use four different frozen source commits. Their release notes identify the exact source, build receipt and qualification. Both Windows releases verified selected MSI-extracted CLI/host payloads and actual native execution on their target architecture; neither claims a normal MSI installation or full install/upgrade/rollback validation. The global GitHub Latest remains [1.0.10](https://github.com/neko233-com/wang-mig/releases/tag/v1.0.10); the ordinary installer/updater needs a complete canonical checksum manifest and is not the 1.1.0 scoped-install path. These target-scoped downloads do not imply a public website deployment.

In a new download directory, get your package, its target-specific checksum file and **every file listed in that checksum file** from the same release. The release page supplies the matching receipt and shared files. Do not execute bundled installer scripts for a scoped release.

**Windows MSI:** In PowerShell, compare the hash of your exact MSI with the entry for the same filename in its target-specific checksum file. Use the x64 or ARM64 command as appropriate; do not install if the hash differs.

```powershell
# Windows x64
Get-FileHash -Algorithm SHA256 .\wang-1.1.0-x86_64-pc-windows-msvc.msi
# Windows ARM64
Get-FileHash -Algorithm SHA256 .\wang-1.1.0-aarch64-pc-windows-msvc.msi
```

After verifying the downloaded files against the target sums, open the verified MSI manually. In a new terminal, run `wang --version` (expected `wang 1.1.0`). This is a first-use instruction, not evidence that the normal MSI installation was qualified.

**Linux/macOS archive:**

1. Keep the matching archive and target sums in your download directory.
2. Verify the hashes before extracting. Linux x64 is shown; substitute the exact archive and checksums for your target. On macOS use `shasum -a 256 -c "$sums"` instead of `sha256sum -c "$sums"`.

```sh
archive=wang-1.1.0-x86_64-unknown-linux-musl.tar.gz
sums=wang-1.1.0-x86_64-unknown-linux-musl.SHA256SUMS
sha256sum -c "$sums" &&
  mkdir wang-1.1.0 &&
  tar -xzf "$archive" -C wang-1.1.0 &&
  ./wang-1.1.0/wang version
```

The CLI should report `wang 1.1.0`. Keep the runtime sidecar alongside the extracted CLI if one is present.

3. Save this small source file as `Hello.wang` next to the extracted directory:

```wang
fn main() {
    Io.Println("Hello, Wang!");
}
```

Run it with `./wang-1.1.0/wang run Hello.wang` on Linux/macOS or `wang run Hello.wang` on Windows. Continue with the [beginner tutorial](https://wang.neko233.com/tutorial/) or [language reference](docs/language-reference.md). These first-run instructions are not additional platform-qualification receipts.

To build this checkout instead, see [Build from source](#build-from-source). For a local Windows MSI, see [the packaging guide](docs/install.md#3-msi-本地出包).

## Build from source

Requirements: Rust stable, a C toolchain for the runtime (MSVC on Windows, `cc` on Unix), and Node.js for optional Wasm smoke tests. Cross builds additionally need a target C compiler.

```powershell
cargo build
.\target\debug\wang.exe version
.\target\debug\wang.exe run examples\Hello.wang
.\target\debug\wang.exe run examples\Tour.wang
.\target\debug\wang.exe check examples\Hello.wang
.\target\debug\wang.exe test examples -j 8
.\target\debug\wang.exe format examples --check
```

Native AOT binary (Cranelift) and explicit VM bundle:

```powershell
.\target\debug\wang.exe build examples\Hello.wang --target native -o build
.\build\Hello.exe

# Maximum-performance gateway build: compile out the plugin bootstrap
.\target\debug\wang.exe build-bin --backend native examples\Hello.wang -o build\gateway --no-plugins

# Bundle the interpreter explicitly
.\target\debug\wang.exe build-bin examples\Tour.wang -o build\vm --backend vm
```

An ordinary standalone build on local Windows x64 MSVC can opt in to deterministic private COFF labels. Server mode keeps its console subsystem; app mode keeps its GUI subsystem:

~~~powershell
.\target\debug\wang.exe build-bin tests\fixtures\PrivateSymbolPublicParity.wang --mode server --backend native --no-plugins --private-symbols -o build\private-labels
.\target\debug\wang.exe build-bin tests\fixtures\PrivateSymbolGuiParity.wang --mode app --backend native --no-plugins --private-symbols -o build\private-labels-app
~~~

The option is off by default and only renames eligible non-public local functions. It is not encryption and does not change the public ABI or the program's startup. It requires the default self-linker and `--no-plugins`: no alternate linker or relocation override, build hooks, cross targets, VM bundles, watched or alternative runtime routes, pruning, incremental compilation, build sessions, or release publication. The opt-in writes basic pack metadata without a retention report or symbol map.

Run the same SIMD example in the interpreter and the native executable:

```powershell
.\target\debug\wang.exe run examples\Soa.wang
.\target\debug\wang.exe build-bin examples\Soa.wang --backend native --no-plugins -o build\simd
.\build\simd\soa.exe
```

Wasm (optional experimental target, not maintained this cycle):

```powershell
.\target\debug\wang.exe build examples\Tour.wang --target wasm -o build\wasm
node tests\wasm_smoke.mjs build\wasm
```

WebSocket two-process echo:

```powershell
# terminal A
.\target\debug\wang.exe run examples\WsEcho.wang
# terminal B
.\target\debug\wang.exe run examples\WsClient.wang
```

## CLI

Inspect the [example above](#value-structs-and-function-contracts-partial) without running its entry point. These queries target the current source tree; check [foundation status](docs/foundation.md) before relying on them in a released CLI.

```powershell
wang check point.wang --json
wang layout point.wang --type Vector3 --json
wang symbols point.wang --json
wang ir point.wang --json
wang capabilities --json
```

Use the type key, not the display name, to distinguish same-named declarations in different modules of one checked project. Neither type keys nor layout fingerprints are persistent schema IDs. `ir` shows a typed statement control-flow graph for inspection; it is not executable IR and does not replace Cranelift.

| Command | Purpose | Status |
|---|---|---|
| `wang run [PATH]` | interpreted execution; `-w/--watch` | `[implemented]` |
| `wang check [PATH]` | parse + type check | `[implemented]` |
| `wang format [PATH]` | conservative formatter; `--check` | `[implemented]` |
| `wang editor --offset N [--rename NAME]` | read source on stdin, locate a symbol or validate a local rename using UTF-16 offsets | `[partial]` |
| `wang build [PATH]` | `--target native\|wasm`, `--mode server\|app\|lib`, `--all` workspace members | `[implemented]` (wasm `[experimental]`) |
| `wang build-bin [PATH]` | Cranelift AOT binary; `--backend native\|vm`, `--no-plugins`, `--target <triple>` | `[implemented: core subset]` |
| `wang build-lib [PATH]` | `.wanglib` archive; `--target server\|android\|ios` | `[implemented]` |
| `wang pprof [PATH]` | function profile; `--json` | `[implemented]` |
| `wang analysis [PATH]` | heap/stack/profile/errors; `--serve` | `[implemented]` |
| `wang test [PATH] [FILTER]` | recursive `*.test.wang` discovery; `@Test` functions; `-j`, `--all`, `--native` (unsupported counted, no VM fallback) | `[implemented]` |
| `wang task [NAME]` | `wang.tasks.toml` runner | `[implemented]` |
| `wang new PATH` | scaffold a package; `--template default\|plugin`, `--lib` | `[implemented]` |
| `wang new PATH --template extension` | [Wang source extensions](docs/language-extensions.md) for typed methods; no runtime host required | pending verification |
| `wang get` / `wang add` | Git dependency resolution; `--update` re-resolves and refreshes `wang.lock` | `[implemented]` |
| `wang clean` | remove build/dist | `[implemented]` |
| `wang docker init/build/run` | container workflow | `[partial]` (`build/run` not tested on a Docker host) |
| `wang version` | version | `[implemented]` |

## Repository layout

```text
wang/
├── Cargo.toml                  # workspace: wang-core / wang-aot / wang-cli / wang-host / wang-wasm
├── wang.tasks.toml             # task runner definitions
├── .cargo/config.toml          # musl static linking baseline
├── crates/
│   ├── wang-core/
│   │   └── src/
│   │       ├── lexer.rs        # tokens, strings, annotations
│   │       ├── ast.rs          # AST + annotation metadata
│   │       ├── parser.rs       # parser (public contract)
│   │       ├── checker.rs      # type checker + reflection metadata
│   │       ├── interp.rs       # VM, reload, profiler/analysis hooks
│   │       ├── builtins.rs     # stdlib dispatch
│   │       ├── wanglib.rs      # .wanglib pack/open
│   │       ├── manifest.rs     # wang.toml / wang.lock / Git cache
│   │       ├── net.rs          # TCP/UDP/WebSocket
│   │       ├── logging.rs      # official logger
│   │       ├── profiler.rs     # pprof sampler
│   │       ├── analysis.rs     # runtime analysis sink
│   │       ├── formatter.rs    # wang format
│   │       ├── testing.rs      # parallel @Test runner
│   │       ├── tasks.rs        # wang.tasks.toml
│   │       └── wasm_bundle.rs  # Wasm web bundle
│   ├── wang-cli/src/main.rs    # CLI entry
│   ├── wang-aot/src/lib.rs     # Cranelift AOT backend (build-bin)
│   ├── wang-aot/src/runtime.c # native string/print/plugin runtime
│   ├── wang-aot/src/simd.rs   # int32x4 arithmetic and byte-buffer access
│   ├── wang-cli/src/bundle.rs  # VM bundle trailer + embedded payload
│   └── wang-wasm/src/lib.rs    # Wasm ABI exports
├── examples/                   # hello, tour, class, coroutine, mn, linq, thread, tests, async, gc, interface, logging, ws...
├── docs/                       # language reference, stdlib, AOT, Wasm, hot reload, packaging...
├── libraries/                  # catalog + independent official library repos (not submodules)
├── openspec/                   # capability specs + change proposals
├── site/                       # website, docs page, Wasm playground
├── scripts/                    # installers, site build/deploy, AOT verification
├── deploy/                     # Cloudflare Worker static-assets config
└── editors/                    # Rider / IDEA, VS Code, OpenIDEA and TypeScript
```

## Minimal example

```wang
@Version("1")
class Player {
    name: string;
    hp: int;
}

fn greet(p: Player) -> string {
    return "Player({p.name}, hp={p.hp})";
}

fn main() {
    const p = new Player { name: "Neko", hp: 100 };
    io.println(greet(p));

    const xs: List<int> = list.new();
    for i in 1..6 {
        xs.push(i * i);
    }
    io.println("list len={xs.len()}");

    const doc = json.parse(r#"{"name":"wang","stars":5}"#);
    io.println("json name={json.as_string(json.get(doc, "name"))}");
}
```

Known boundary: `for` currently supports `for i in 0..n` only; there is no for-each. Supported free functions (`fn identity<T>(value: T) -> T`) and one-field readonly generic classes infer concrete instances shared by the interpreter and AOT; general constraints are not open yet. Built-in containers are generic.

## Status and roadmap

See the [stability plan](PLAN.md) and [capability checklist](docs/roadmap.md). The version comes from the Cargo workspace, not a project's package version or a plugin ABI.

1. Restore reproducible builds, prevent formatter crashes, and reject incomplete test runs.
2. Close native coverage gaps by comparing output, errors, and state between the interpreter and Cranelift.
3. Verify memory use, concurrency, hot reload under load, host isolation, packaging, and rollback on supported platforms.

Language extensions and engine work are separate from the stability decision.

## Known limitations (do not ignore)

- The `1.1.0` source workspace contains the interpreter, AOT subset, embed ABI, and toolchain described here; it is not a production engine and several backend surfaces below are still `[planned]` / `[partial]`.
- Native network coverage is partial. Do not infer WebSocket or TLS support from interpreter results. Check the target-specific [AOT notes](docs/aot-cranelift.md) before deploying.
- Wasm has no networking and no parallel scheduling. `wang func` is a single-threaded FIFO task queue; `time.sleep_ms` is a cooperative yield point, not a real delay.
- `.wanglib` replacement is whole-module, not per-function. The AOT host interpreter is embedded in the executable by default; `--no-plugins` removes it.
- `app` packaging mode is still a console binary; no window/GPU host.
- Android/iOS bridge sources are provided under `mobile/`; the app still owns packaging, signing, and store review. Platform-tagged `.wanglib` is the hot-update unit.
- `wang docker build/run` is wired but not verified on a machine with Docker.
- Generic constraints, closures, enums, `Result`/`Option`, and ownership/borrowing are not implemented; basic generic classes and generic functions are erasure-based and work in interpreter/AOT.
- The formatter is conservative line-based normalization, not a full AST pretty-printer.

## Documentation

- `docs/language-reference.md` — syntax, types, statements, expressions.
- `docs/stdlib.md` — standard library signatures and examples.
- `docs/benchmarks.md` — Wang vs Go: AOT compute, coroutines, channels, memory and binary size.
- `docs/libraries.md` — official library catalog, dependency syntax, and boundaries.
- `docs/aot.md` — Cranelift and host integration boundaries.
- `docs/interface.md` — interfaces and dynamic dispatch.
- `docs/logging.md` — official logger.
- `docs/docker.md` — container workflow.
- `docs/mobile-hot-update.md` — Android/iOS `.wanglib` contract.
- `docs/packaging.md` — server/app/lib modes and `wang.pack.json`.
- `docs/pprof.md` — function profiling.
- `docs/analysis.md` — runtime analysis and NDJSON endpoint.
- `docs/wasm.md` — Wasm bundle and JS API.
- `docs/unity-webgl.md` — Unity WebGL single-thread VM integration.
- `docs/hot-reload.md` — watch reload and `.wanglib` replacement.
- `docs/cross-compilation.md` — five-target release matrix.
- `docs/self-check.md` — the latest deep self-check and known gaps.
- `openspec/project.md` — scope, constraints, capability map.
- `openspec/specs/<capability>/spec.md` — normative behavior.
- `openspec/specs/stdlib-platform/spec.md` — UUID/crypto/compress/http signatures and platform boundaries.
- `openspec/specs/aot-plugin-host/spec.md` — the AOT-host plugin contract (desktop runtime implemented; hardening planned).

## License

MIT, copyright (c) 2026 neko233-com. See `LICENSE`.

Repository: https://github.com/neko233-com/wang
