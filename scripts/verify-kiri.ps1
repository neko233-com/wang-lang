#Requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Commit = 'HEAD',
    [ValidateSet('Smoke','Stable')][string]$Scope = 'Stable',
    [ValidateRange(1,16)][int]$Jobs = 4,
    [string]$Context = 'kiri',
    [ValidateSet('amd64','arm64')][string]$Architecture = 'amd64',
    [string]$ImageId = $env:WANG_KIRI_STOCK_IMAGE,
    [ValidateRange(1,480)][int]$TimeoutMinutes = 120
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($ImageId -cnotmatch '^sha256:[a-f0-9]{64}$') {
    throw 'Stock validation requires an exact already-local maintainer image: -ImageId sha256:... or WANG_KIRI_STOCK_IMAGE. No download or image build.'
}
# ValidateSet accepts lower case from the CLI. The shell and case manifest
# checks share the same case-sensitive scope name.
$Scope = if ($Scope -ieq 'Stable') { 'Stable' } else { 'Smoke' }
$Architecture = if ($Architecture -ieq 'arm64') { 'arm64' } else { 'amd64' }
if ($Context -cne 'kiri') { throw 'Only the direct Kiri backend is admitted; no Docker context fallback.' }
$kiriCommand = (Get-Command kiri -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
if (!$kiriCommand) { throw 'The direct Kiri CLI is required.' }
$expectedGuest = if ($Architecture -ceq 'arm64') { 'Linux aarch64' } else { 'Linux x86_64' }
$expectedHost = if ($Architecture -ceq 'arm64') { 'aarch64-linux' } else { 'x86_64-linux' }
$triple = if ($Architecture -ceq 'arm64') { 'aarch64-unknown-linux-musl' } else { 'x86_64-unknown-linux-musl' }
$runtimeName = if ($Architecture -ceq 'arm64') { 'runtime-arm64-linux-musl' } else { 'runtime-x64-linux-musl' }
$runtimeReceipt = "crates/wang-aot/assets/$runtimeName.release.json"
$root = (Resolve-Path "$PSScriptRoot/..").Path
$registryVolume='wang-kiri-ci-cargo-registry-v1'
$name='wang-kiri-ci-' + [guid]::NewGuid().ToString('n')
$id=$null
$result=$null
function Kiri { & $kiriCommand @args }
function New-Ids { return ,([Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)) }

function Check-CaseIdentities([string]$Evidence) {
    $list = Get-Content -LiteralPath "$Evidence/discover.out" -Raw -Encoding utf8 | ConvertFrom-Json
    if ($list.format -cne 'wang-tests/1' -or !$list.ok -or !$list.runnable) {
        throw 'Expected successful, nonempty Wang discovery.'
    }
    $expected = New-Ids
    $skipped = New-Ids
    foreach ($row in $list.tests) {
        if ($row.skip_reason) { $dest = $skipped } else { $dest = $expected }
        if (!$dest.Add("$($row.file)::$($row.function)")) { throw 'Duplicate case in discovery.' }
    }
    if ($expected.Count -ne $list.runnable -or $skipped.Count -ne $list.skipped) {
        throw 'Discovery reported inconsistent case counts.'
    }
    foreach ($mode in @('vm-serial', 'vm-parallel', 'native')) {
        $actual = New-Ids
        $actualSkips = New-Ids
        $file = ''
        foreach ($line in [IO.File]::ReadLines("$Evidence/$mode.out")) {
            if ($line -cmatch '^== (.+) ==$') {
                $file = $Matches[1] -creplace '^(/work/|\./)', ''
                continue
            }
            if ($mode -ceq 'native' -and $line -cmatch '^test ([^:\s]+) \.\.\. ok$') {
                if (!$file -or !$actual.Add("$($file)::$($Matches[1])")) {
                    throw "Missing file or duplicate test in $mode."
                }
            } elseif ($mode -cne 'native' -and $line -cmatch '^test (.+\.test\.wang)::([^:\s]+) \.\.\. (ok \(\d+ ms\)|skipped)$') {
                $relative = $Matches[1] -creplace '^(/work/|\./)', ''
                if ($Matches[3] -ceq 'skipped') { $dest = $actualSkips } else { $dest = $actual }
                if ($relative -cne $file -or !$dest.Add("$($relative)::$($Matches[2])")) {
                    throw "Test outside its file or duplicate in $mode."
                }
            }
        }
        if (!$actual.SetEquals($expected) -or ($mode -cne 'native' -and !$actualSkips.SetEquals($skipped))) {
            $missing = @($expected.Where({!$actual.Contains($_)}, 'First', 5)) -join ', '
            $extra = @($actual.Where({!$expected.Contains($_)}, 'First', 5)) -join ', '
            throw "$mode differs from discovery: $($actual.Count)/$($expected.Count), missing [$missing], extra [$extra]."
        }
        $actual | Sort-Object -CaseSensitive | Set-Content -LiteralPath "$Evidence/$mode.ids" -Encoding utf8
    }
    return [ordered]@{ passed_per_backend = $expected.Count; vm_expected_skipped = $skipped.Count; matched = $true }
}

Push-Location $root
try {
    $sha = git rev-parse --verify "$Commit^{commit}"
    if ($sha -cnotmatch '^[a-f0-9]{40}$') { throw 'Expected a single resolved git commit.' }
    # Historical candidates must not be allowed to ignore CWANG=0.
    $tree = git rev-parse "${sha}^{tree}"
    $receiptBlob = git rev-parse "${sha}:$runtimeReceipt"
    if ($tree -cnotmatch '^[a-f0-9]{40}$' -or $receiptBlob -cnotmatch '^[a-f0-9]{40}$') { throw 'Exact source tree and runtime receipt blob required.' }
    $stock = (git show "${sha}:$runtimeReceipt" | Out-String) | ConvertFrom-Json
    $runner = git show "${sha}:scripts/kiri-ci/run.sh" | Out-String
    if ($stock.format -cne 'wang-stock-linux-release/1' -or $stock.target -cne $triple -or
        !$stock.kind -or $stock.asset_sha256 -cnotmatch '^[a-f0-9]{64}$' -or
        $stock.asset_bytes -lt 64 -or $stock.asset_bytes -gt 4MB -or
        $runner -cnotmatch 'Default Kiri gate requires explicit CWANG=0' -or
        $runner -cnotmatch 'Kiri architecture argument must be amd64 or arm64') {
        throw 'Candidate lacks the exact architecture-aware stock verification policy/receipt; historical gates are not relabelled.'
    }
    if ($Scope -ceq 'Stable' -and $stock.kind -ceq 'fixed-et-exec-feasibility') {
        throw 'Experimental fixed-address stock ELF is not qualified for Stable; use Smoke only.'
    }
    # Direct Kiri identity; do not trust a Docker context name or fall back to another daemon.
    $engine = (Kiri engine status --json | Out-String) | ConvertFrom-Json
    if ($engine.version -cnotmatch '^\d+\.\d+\.\d+([-.][A-Za-z0-9.-]+)?$' -or
        $engine.api_version -cnotmatch '^\d+\.\d+$' -or
        $engine.socket -cnotmatch '[/\\]\.kiri[/\\]run[/\\]docker\.sock$' -or
        $engine.stopped -ne $false -or $engine.state -cnotin @('running','asleep')) {
        throw 'Expected a real available Kiri engine with its own socket.'
    }
    $imageInfo = Kiri image inspect --format '{{.Id}} {{.Os}}/{{.Architecture}}' $ImageId
    if ($imageInfo -cne "$ImageId linux/$Architecture") {
        throw 'Expected exact already-local Linux maintainer image for the selected architecture; do not build or pull it.'
    }
    $image = $ImageId
    if ((Kiri volume inspect --format '{{.Name}}' $registryVolume) -cne $registryVolume) {
        throw 'Offline compiler-build registry cache is unavailable; do not download during validation.'
    }
    $evidence = [IO.Directory]::CreateDirectory("$root/build/local-ci/kiri/$sha/$name").FullName
    $tar = "$evidence/source.tar"
    # Use the exact requested commit's tests; no working-tree/daemon mount.
    $repository = git rev-parse --show-toplevel
    git -C $repository archive --format=tar --output=$tar $sha
    $server = Kiri info --format '{{.OSType}}/{{.Architecture}} {{.ServerVersion}}'
    # Kiri may run an amd64 guest on an ARM64 engine. Record separately.
    if ($server -cnotmatch '^linux/(x86_64|amd64|aarch64|arm64) ') { throw "Expected a Linux Kiri engine: $server" }
    # A single-job check also limits the container itself on shared desktops.
    $limits = if ($Jobs -eq 1) { @('--cpus=1', '--memory=4g', '--memory-swap=4g', '--env=RUST_TEST_THREADS=1') } else { @() }
    $id = Kiri run -d --rm @limits --name $name --pull never --platform "linux/$Architecture" --network none --env CWANG=0 --env RUSTUP_AUTO_INSTALL=0 --security-opt no-new-privileges --label "org.wang.local-ci=$name" --mount "type=volume,source=$registryVolume,target=/usr/local/cargo/registry" $image sleep ($TimeoutMinutes * 60)
    if ($id -cnotmatch '^[a-f0-9]{64}$') { throw 'Expected an isolated container ID.' }
    $networkMode = Kiri inspect --format '{{.HostConfig.NetworkMode}}' $id
    if ($networkMode -cne 'none') { throw 'The test container still has an external network.' }
    $containerArch = Kiri exec $id uname -sm
    if ($containerArch -cne $expectedGuest) { throw "Expected the selected Linux guest $expectedGuest, got: $containerArch" }
    Kiri cp $tar "$($id):/candidate.tar"
    Kiri exec $id sh -ec 'mkdir -p /work /evidence; tar -xf /candidate.tar -C /work'
    # Existing registry cache is offline. Exact selected image/guest/asset/toolchain must match.
    Kiri exec -w /work $id sh /work/scripts/kiri-ci/run.sh $Jobs $Scope $Architecture $stock.asset_sha256 $stock.asset_bytes
    Kiri cp "$($id):/evidence/." $evidence
    $provider = Get-Content -LiteralPath "$evidence/stock-provider.out" -Raw -Encoding utf8 | ConvertFrom-Json
    $targetRow = @($provider.native | Where-Object { $_.triple -ceq $triple })
    if ($provider.format -cne 'wang-targets/1' -or $provider.host -cne $expectedHost -or
        $targetRow.Count -ne 1 -or $targetRow[0].cwang -cne '0' -or
        $targetRow[0].toolchain -cnotin @('in-tree-elf','in-tree-elf-experimental') -or
        ($Scope -ceq 'Stable' -and $targetRow[0].toolchain -cne 'in-tree-elf')) {
        throw 'Actual selected stock provider differs from the verified target or scope.'
    }
    $rust = @(Get-Content -LiteralPath "$evidence/rustc-version.out" -Encoding utf8)
    $cargoVersion = Get-Content -LiteralPath "$evidence/cargo-version.out" -Raw -Encoding utf8
    $actualGuest = (Get-Content -LiteralPath "$evidence/guest-arch.out" -Raw -Encoding utf8).Trim()
    $actualAsset = (Get-Content -LiteralPath "$evidence/runtime-asset.sha256" -Raw -Encoding utf8).Split(' ')[0]
    $actualAssetBytes = (Get-Content -LiteralPath "$evidence/runtime-asset.bytes" -Raw -Encoding utf8).Trim()
    if ($actualGuest -cne $expectedGuest -or $rust -cnotcontains "host: $triple" -or
        @($rust | Where-Object { $_ -cmatch '^rustc 1\.100\.1 ' }).Count -ne 1 -or
        $cargoVersion.Trim() -cnotmatch '^cargo [0-9]+\.[0-9]+\.[0-9]+ ' -or
        $actualAsset -cne $stock.asset_sha256 -or $actualAssetBytes -cne [string]$stock.asset_bytes) {
        throw 'Actual guest, Rust toolchain or runtime asset evidence differs from preflight.'
    }
    $cases = if ($Scope -ceq 'Stable') { Check-CaseIdentities $evidence } else { $null }
    $result = [ordered]@{
        format='wang-local-ci/2'; commit=$sha; tree=$tree; platform="linux-$Architecture-musl"
        image_id=$image; image_platform="linux/$Architecture"; backend='kiri-direct-cli'; kiri_version=$engine.version; kiri_api_version=$engine.api_version
        kiri_engine=$server; guest_arch=$containerArch; rust_target=$triple; rust_version='1.100.1'; cargo_version=$cargoVersion.Trim(); runtime_receipt_blob=$receiptBlob; runtime_asset_sha256=$stock.asset_sha256; runtime_asset_bytes=$stock.asset_bytes
        stock_provider=$targetRow[0].toolchain; cwang='0'; scope=$Scope; jobs=$Jobs; timeout_minutes=$TimeoutMinutes
        external_network_during_build_and_tests=$false; external_network_during_tests=$false; cases=$cases
        completed_utc=[DateTime]::UtcNow.ToString('o')
    }
    $result | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$evidence/result.json" -Encoding utf8
    Write-Host "Kiri $Scope gate passed: $sha ($evidence)"
} finally {
    if ($id -cmatch '^[a-f0-9]{64}$') {
        try {
            $owner = Kiri inspect --format '{{index .Config.Labels "org.wang.local-ci"}}' $id
            if ($owner -ceq $name) {
                try {
                    if (!$result) { Kiri cp "$($id):/evidence/." $evidence }
                } finally {
                    Kiri stop -t 2 $id | Out-Null
                }
            }
        } catch { Write-Warning ("Unable to collect or stop local CI container {0}: {1}" -f $name, $_) }
    }
    Pop-Location
}
