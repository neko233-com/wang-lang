#Requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Commit = 'HEAD',
    [ValidateSet('Smoke','Stable')][string]$Scope = 'Stable',
    [ValidateRange(1,16)][int]$Jobs = 4,
    [string]$Context = 'kiri',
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
$root = (Resolve-Path "$PSScriptRoot/..").Path
$registryVolume='wang-kiri-ci-cargo-registry-v1'
$name='wang-kiri-ci-' + [guid]::NewGuid().ToString('n')
$id=$null
$result=$null
function Kiri { docker --context $Context @args }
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
    $stock = (git show "${sha}:crates/wang-aot/assets/runtime-x64-linux-musl.release.json" | Out-String) | ConvertFrom-Json
    $runner = git show "${sha}:scripts/kiri-ci/run.sh" | Out-String
    if (!$stock.kind -or $runner -cnotmatch 'Default Kiri gate requires explicit CWANG=0') {
        throw 'Candidate does not contain the explicit stock verification policy.'
    }
    if ($Scope -ceq 'Stable' -and $stock.kind -ceq 'fixed-et-exec-feasibility') {
        throw 'Experimental fixed-address stock ELF is not qualified for Stable; use Smoke only.'
    }
    $image = Kiri image inspect --format '{{.Id}}' $ImageId
    if ($image -cne $ImageId) { throw 'Expected exact cached maintainer image; do not build or pull it.' }
    if ((Kiri volume inspect --format '{{.Name}}' $registryVolume) -cne $registryVolume) {
        throw 'Offline compiler-build registry cache is unavailable; do not download during validation.'
    }
    $evidence = [IO.Directory]::CreateDirectory("$root/build/local-ci/kiri/$sha/$name").FullName
    $tar = "$evidence/source.tar"
    # Use the exact requested commit's tests; no working-tree/daemon mount.
    $repository = git rev-parse --show-toplevel
    git -C $repository archive --format=tar --output=$tar $sha
    $server = Kiri info --format '{{.OSType}}/{{.Architecture}} {{.ServerVersion}}'
    # Kiri may be an AArch64 Docker engine running linux/amd64 guests.
    # Record host and guest separately; the mechanism is not assumed.
    if ($server -cnotmatch '^linux/(x86_64|amd64|aarch64) ') { throw "Expected a Linux Docker engine: $server" }
    # A single-job check also limits the container itself on shared desktops.
    $limits = if ($Jobs -eq 1) { @('--cpus=1', '--memory=4g', '--memory-swap=4g', '--env=RUST_TEST_THREADS=1') } else { @() }
    $id = Kiri run -d --rm @limits --name $name --pull never --platform linux/amd64 --network none --env CWANG=0 --security-opt no-new-privileges --label "org.wang.local-ci=$name" --mount "type=volume,source=$registryVolume,target=/usr/local/cargo/registry" $image sleep ($TimeoutMinutes * 60)
    if ($id -cnotmatch '^[a-f0-9]{64}$') { throw 'Expected an isolated container ID.' }
    $containerArch = Kiri exec $id uname -sm
    if ($containerArch -cne 'Linux x86_64') { throw "Expected a Linux x86_64 container: $containerArch" }
    Kiri cp $tar "$($id):/candidate.tar"
    Kiri exec $id sh -ec 'mkdir -p /work /evidence; tar -xf /candidate.tar -C /work'
    # The existing compiler-build registry cache is offline; missing
    # dependencies fail closed and never trigger a download.
    $networkMode = Kiri inspect --format '{{.HostConfig.NetworkMode}}' $id
    if ($networkMode -cne 'none') { throw 'The test container still has an external network.' }
    Kiri exec -w /work $id sh /work/scripts/kiri-ci/run.sh $Jobs $Scope
    Kiri cp "$($id):/evidence/." $evidence
    $cases = if ($Scope -ceq 'Stable') { Check-CaseIdentities $evidence } else { $null }
    $result = [ordered]@{
        format='wang-local-ci/1'; commit=$sha; platform='linux-amd64-musl'
        image_id=$image; docker_engine=$server; guest_arch=$containerArch; cwang='0'; scope=$Scope; jobs=$Jobs; timeout_minutes=$TimeoutMinutes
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
