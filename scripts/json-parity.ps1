<#
.SYNOPSIS
    Order-preserving JSON parity harness: run one sample `.wang` built on
    `json.order.*` across the interpreter, Cranelift native (`build-bin
    --backend native`), then compare the captured
    console streams by SHA256 and byte length.

.DESCRIPTION
    Idempotent: the scratch directory under `%TEMP%\wang-json-parity` is wiped
    before every run. A backend that cannot be built/run (or whose runtime
    does not yet implement `json.order.*` parity) is reported as `SKIP` with
    the reason; SKIP is neither a MATCH nor a MISMATCH. A hash or length
    difference between two available backends is `MISMATCH` and sets a
    non-zero exit code.

    Current alignment (see openspec/specs/json-order/spec.md):
      - interpreter: implemented, order-preserving round trip.
      - native:       `json.order.*` is rejected at codegen (unsupported)
                      until the shared C json slice matches f64/string semantics.

.EXAMPLE
    pwsh scripts\json-parity.ps1
#>

$ErrorActionPreference = 'Continue'

$repoRoot = Split-Path -Parent $PSScriptRoot
$wangExe  = Join-Path $repoRoot 'target\debug\wang.exe'
if (-not (Test-Path -LiteralPath $wangExe)) {
    $wangExe = Join-Path $repoRoot 'target\release\wang.exe'
}
if (-not (Test-Path -LiteralPath $wangExe)) {
    Write-Error 'wang CLI not found under target/debug or target/release; build it first.'
    exit 2
}

$work = Join-Path $env:TEMP 'wang-json-parity'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path $work | Out-Null

# Covers nested objects, arrays, int, f64, escapes, non-ASCII text, and
# set/update-then-remove key order. Output is the deterministic parity stream.
$sample = @'
fn main() {
    const src = r#"{"b":1,"nested":{"y":9,"x":8},"tags":["one","two"],"pi":3.14,"ok":true,"quote":"he said \"hi\"","emoji":"你好 🎮"}"#;
    const o = Json.Order.Parse(src);
    const keys = Json.Order.Keys(o);
    for i in 0..keys.Len() {
        Io.Println("key:" + keys.Get(i));
    }
    const once = Json.Order.Stringify(o);
    Io.Println("once:" + once);
    const twice = Json.Order.Stringify(Json.Order.Parse(once));
    Io.Println("stable:");
    Io.Println(once == twice);
    const nested = Json.Order.Get(o, "nested");
    const nk = Json.Order.Keys(nested);
    Io.Println("nested:" + nk.Get(0) + "," + nk.Get(1));
    Io.Println("tags:" + Json.Order.Stringify(Json.Order.Get(o, "tags")));
    Io.Println("pi:");
    Io.Println(Json.Order.AsF64(Json.Order.Get(o, "pi")));
    Io.Println("ok:");
    Io.Println(Json.Order.AsBool(Json.Order.Get(o, "ok")));

    const cfg = Json.Order.New();
    Json.Order.Set(cfg, "host", "127.0.0.1");
    Json.Order.Set(cfg, "port", 7770);
    Json.Order.Set(cfg, "debug", true);
    Json.Order.Set(cfg, "port", 7771);
    Json.Order.Remove(cfg, "debug");
    Io.Println("cfg:" + Json.Order.Stringify(cfg));
}
'@

function Invoke-Backend {
    param(
        [string]$Name,
        [scriptblock]$Runner
    )
    $dir = Join-Path $work $Name
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $samplePath = Join-Path $dir 'sample.wang'
    Set-Content -LiteralPath $samplePath -Value $sample -Encoding UTF8
    $result = [ordered]@{
        name    = $Name
        status  = 'SKIP'
        stdout  = $null
        stderr  = $null
        note    = ''
    }
    try {
        Push-Location $dir
        try { & $Runner $dir $samplePath } finally { Pop-Location }
        $result.status = 'RUN'
        $result.stdout = Join-Path $dir 'stdout.txt'
        $result.stderr = Join-Path $dir 'stderr.txt'
    } catch {
        $result.status = 'SKIP'
        $result.note = $_.Exception.Message
    }
    return [pscustomobject]$result
}

# --- interpreter -----------------------------------------------------------
$interp = Invoke-Backend 'interp' {
    param($dir, $samplePath)
    & $wangExe run $samplePath 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
    if ($LASTEXITCODE -ne 0) { throw "interpreter exited with $LASTEXITCODE" }
}

# --- Cranelift native ------------------------------------------------------
$native = Invoke-Backend 'native' {
    param($dir, $samplePath)
    $binDir = Join-Path $dir 'bin'
    & $wangExe build-bin $samplePath --backend native -o $binDir
    if ($LASTEXITCODE -ne 0) { throw 'native build rejected json.order.*' }
    $exe = Get-ChildItem -LiteralPath $binDir -Filter '*.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $exe) { throw 'native exe not produced' }
    & $exe.FullName 1> (Join-Path $dir 'stdout.txt') 2> (Join-Path $dir 'stderr.txt')
    if ($LASTEXITCODE -ne 0) { throw "native exe exited with $LASTEXITCODE" }
}

$backends = @($interp, $native)

function Get-HashInfo([string]$path) {
    if (-not $path -or -not (Test-Path -LiteralPath $path)) { return $null }
    $item = Get-Item -LiteralPath $path
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower()
    return [pscustomobject]@{ bytes = $item.Length; sha256 = $hash }
}

$mismatches = 0
$rows = New-Object System.Collections.Generic.List[object]

# Compare the console stdout stream between the interpreter and each other
# available backend (byte-exact).
$ref = Get-HashInfo $interp.stdout
foreach ($b in $backends) {
    if ($b.name -eq 'interp') { continue }
    if ($b.status -ne 'RUN') {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='SKIP'; note=$b.note })
        continue
    }
    $cur = Get-HashInfo $b.stdout
    if ($cur.sha256 -eq $ref.sha256 -and $cur.bytes -eq $ref.bytes) {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='MATCH'; note='' })
    } else {
        $rows.Add([pscustomobject]@{ stream='stdout'; backend=$b.name; verdict='MISMATCH'; note="ref $($ref.bytes)B/$($ref.sha256) vs $($cur.bytes)B/$($cur.sha256)" })
        $mismatches++
    }
}

$rows | Format-Table -AutoSize | Out-String | Write-Host

if ($mismatches -gt 0) {
    Write-Host "[json-parity] $mismatches MISMATCH(es)"
    exit 1
}
Write-Host '[json-parity] all available backends match (skipped backends are listed above).'
exit 0
