# Refresh the static Release manifest from the official Wang repository.
# Requires an authenticated gh CLI. Keep the previous manifest if refresh fails.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $raw = gh api "repos/neko233-com/wang-mig/releases?per_page=30" 2>$null
    if ($LASTEXITCODE -ne 0 -or -not $raw) { throw "gh api failed" }
    $releases = $raw | ConvertFrom-Json
    $out = @()
    foreach ($r in $releases) {
        if ($r.draft -or $r.prerelease) { continue }
        $out += [pscustomobject]@{
            tag_name     = $r.tag_name
            draft        = $false
            prerelease   = $false
            published_at = $r.published_at
            assets       = @($r.assets | Where-Object {
                $_.name -notmatch '-apple-darwin\.' -or $_.name -match '-aarch64-apple-darwin\.'
            } | ForEach-Object {
                [pscustomobject]@{
                    name                 = $_.name
                    size                 = $_.size
                    browser_download_url = $_.browser_download_url
                }
            })
        }
    }
    if ($out.Count -eq 0) { throw "no published releases" }
    $latest = $out[0].tag_name
    if ($latest -notmatch '^v\d+\.\d+\.\d+$') { throw "Invalid latest release tag" }

    $version = $latest.Substring(1)
    $app = Join-Path $root "site\app.js"
    $appText = [IO.File]::ReadAllText($app)
    $appText = [regex]::Replace($appText, '(const FALLBACK_VERSION = ")v\d+\.\d+\.\d+(")', { param($m) $m.Groups[1].Value + $latest + $m.Groups[2].Value })
    [IO.File]::WriteAllText($app, $appText, [Text.UTF8Encoding]::new($false))

    foreach ($relative in "site\index.html", "site\docs\index.html", "site\tutorial\index.html", "site\highlight\index.html") {
        $page = Join-Path $root $relative
        $pageText = [IO.File]::ReadAllText($page)
        $pageText = [regex]::Replace($pageText, '(<a class="version-pill"[^>]*><span class="dot"></span> )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(LANGUAGE DOCUMENTATION · )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(System language for games · )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(This document describes Wang )\d+\.\d+\.\d+ (release\.)', { param($m) $m.Groups[1].Value + $version + " " + $m.Groups[2].Value })
        $pageText = [regex]::Replace($pageText, '(本页对应 Wang )\d+\.\d+\.\d+( 正式版。)', { param($m) $m.Groups[1].Value + $version + $m.Groups[2].Value })
        $pageText = [regex]::Replace($pageText, '(blob/v)\d+\.\d+\.\d+(/(?:CHANGELOG\.md|docs/platform-capabilities\.md))', { param($m) $m.Groups[1].Value + $version + $m.Groups[2].Value })
        $pageText = [regex]::Replace($pageText, '(查看 )\d+\.\d+\.\d+( 更新)', { param($m) $m.Groups[1].Value + $version + $m.Groups[2].Value })
        $pageText = [regex]::Replace($pageText, '(install\.cmd -Use )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(--version )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(--use )v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        $pageText = [regex]::Replace($pageText, '(<span>© 2026 neko233-com</span><span>wang\.neko233\.com</span><span>)v\d+\.\d+\.\d+', { param($m) $m.Groups[1].Value + $latest })
        [IO.File]::WriteAllText($page, $pageText, [Text.UTF8Encoding]::new($false))
    }

    $text = ConvertTo-Json -InputObject $out -Depth 6
    $target = Join-Path $root "site\releases.json"
    [IO.File]::WriteAllText($target, $text + "`n", [Text.UTF8Encoding]::new($false))
    Write-Host ("[site] releases.json: {0} release(s), latest {1}" -f $out.Count, $latest)
} catch {
    Write-Warning "release manifest not refreshed: $($_.Exception.Message)"
    exit 1
} finally {
    Pop-Location
}
