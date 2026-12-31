# Refresh static download catalogue; never derive default from release list order.
# An explicit, separately approved immutable Mac-only tag can be included for
# opt-in download. Current global release workflow supplies no scoped tags.
param([string[]]$ScopedMacTags = @())
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$repo = 'neko233-com/wang-lang'
$stable = '\Av(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z'
$mac = 'aarch64-apple-darwin.tar.gz'
$targets = @('x86_64-pc-windows-msvc.msi','aarch64-pc-windows-msvc.msi','x86_64-unknown-linux-musl.tar.gz','aarch64-unknown-linux-musl.tar.gz',$mac)
function Get-ReleaseApi([string]$route) {
    $raw = gh api "repos/$repo/releases$route" 2>$null
    if ($LASTEXITCODE -ne 0 -or !$raw) { throw "official release API failed: $route" }
    ConvertFrom-Json -InputObject ($raw -join "`n")
}
function ExactAsset($row, [string]$name) {
    $matches = @($row.assets | Where-Object { $_.name -ceq $name })
    if ($matches.Count -ne 1) { return $null }
    $a = $matches[0]
    if ($a.size -le 0 -or $a.browser_download_url -cne "https://github.com/$repo/releases/download/$($row.tag_name)/$name") { return $null }
    [pscustomobject]@{name=$name;size=$a.size;browser_download_url=$a.browser_download_url}
}
function ReleaseRecord($row,[string]$channel) {
    if ($null -eq $row -or $row.tag_name -cnotmatch $stable -or $row.draft -cne $false -or $row.prerelease -cne $false) { return $null }
    $version = $row.tag_name.Substring(1)
    $sums = ExactAsset $row 'SHA256SUMS'
    if (!$sums) { return $null }
    $assets = @($targets | ForEach-Object { ExactAsset $row "wang-$version-$_" } | Where-Object { $null -ne $_ })
    if ($channel -ceq 'global' -and $assets.Count -ne 5) { return $null }
    if ($channel -ceq 'macos-arm64') {
        if ($assets.Count -ne 1 -or $assets[0].name -cne "wang-$version-$mac") { return $null }
        foreach ($target in $targets) {
            if ($target -cne $mac -and @($row.assets | Where-Object { $_.name -ceq "wang-$version-$target" }).Count) { return $null }
        }
    }
    if ($channel -ceq 'history' -and !$assets.Count) { return $null }
    # List only exact supported platform downloads and same-tag checksum. This
    # is metadata validation, not release binary/checksum-content verification.
    [pscustomobject]@{tag_name=$row.tag_name;draft=$false;prerelease=$false;published_at=$row.published_at;assets=@($assets)+@($sums);channel=$channel}
}
Push-Location $root
try {
    $officialLatest = Get-ReleaseApi '/latest'
    $global = ReleaseRecord $officialLatest 'global'
    if (!$global) { throw 'official Latest is not a complete stable desktop release' }
    $releases = @(Get-ReleaseApi '?per_page=30')
    $out = @($global)
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $null = $seen.Add($global.tag_name)
    foreach ($tag in $ScopedMacTags) {
        if ($tag -cnotmatch $stable -or !$seen.Add($tag)) { throw 'invalid or duplicate explicit scoped tag' }
        $row = Get-ReleaseApi "/tags/$tag"
        if ($row.tag_name -cne $tag) { throw 'explicit scoped release identity mismatch' }
        $scoped = ReleaseRecord $row 'macos-arm64'
        if (!$scoped) { throw 'explicit scoped release is not a complete macOS ARM64-only record' }
        $out += $scoped
    }
    foreach ($r in $releases) {
        if ($r.tag_name -cnotmatch $stable -or $seen.Contains($r.tag_name)) { continue }
        # Never infer scope from a newer incomplete record. Historical exact
        # downloads remain explicit; they cannot become the global default.
        if ([version]($r.tag_name.Substring(1)) -ge [version]($global.tag_name.Substring(1))) { continue }
        $record = ReleaseRecord $r 'history'
        if ($record) { $null = $seen.Add($record.tag_name); $out += $record }
    }
    # Recheck default designation immediately before writing the snapshot.
    $rechecked = ReleaseRecord (Get-ReleaseApi '/latest') 'global'
    if (!$rechecked -or $rechecked.tag_name -cne $global.tag_name -or
        (ConvertTo-Json -InputObject $rechecked.assets -Depth 4 -Compress) -cne (ConvertTo-Json -InputObject $global.assets -Depth 4 -Compress)) { throw 'official Latest changed during sync' }
    $text = ConvertTo-Json -InputObject $out -Depth 6
    $target = Join-Path $root 'site/releases.json'
    $tmp = "$target.$([guid]::NewGuid().ToString('N')).tmp"
    try {
        [IO.File]::WriteAllText($tmp, $text + "`n", [Text.UTF8Encoding]::new($false))
        [IO.File]::Move($tmp,$target,$true)
    } finally { if ([IO.File]::Exists($tmp)) { [IO.File]::Delete($tmp) } }
    # Do not rewrite source-version documentation, Playground or app code to
    # the global download tag. Those describe the checked-out site source.
    Write-Host "[site] $($out.Count) release(s), global default $($global.tag_name), explicit scoped $($ScopedMacTags.Count)"
} catch {
    Write-Warning "release manifest not refreshed: $($_.Exception.Message)"
    exit 1
} finally { Pop-Location }
