#Requires -Version 7.4
[CmdletBinding()]
param([string]$Wang, [switch]$Check)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (!$Wang) { $Wang = Join-Path $root $(if ($IsWindows) {'target/debug/wang.exe'} else {'target/debug/wang'}) }
    $compiler = (Resolve-Path -LiteralPath $Wang).Path
    $catalog = (Get-Content -Raw libraries/libraries.json | ConvertFrom-Json -AsHashtable).builtin_packages
    $profiles = Get-Content -Raw .agents/skills/wang/references/BuiltinProfiles.json | ConvertFrom-Json -AsHashtable
    $inventory = (& $compiler api-reference --json | Out-String) | ConvertFrom-Json -AsHashtable
    $names = @($catalog | ForEach-Object { $_.name } | Sort-Object)
    $compilerNames = @($inventory.packages | Sort-Object)
    if (($names -join '|') -cne ($compilerNames -join '|') -or ($names -join '|') -cne (($profiles.Keys | Sort-Object) -join '|')) {
        throw 'Builtin catalog, compiler and skill profile package names differ'
    }
    $ids = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    foreach ($entry in $inventory.entries) { [void]$ids.Add($entry.id) }
    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add('# Builtin Wang package guide')
    $lines.Add('')
    $lines.Add('Generated from libraries/libraries.json and reviewed BuiltinProfiles.json; API example IDs checked against wang api-reference. This is discovery guidance, not release/platform proof; read current package contract/source.')
    $lines.Add('')
    $lines.Add('For exact signatures run wang api-reference --json --package NAME. Source and direct tests are actual files; run affected files only during implementation.')
    $lines.Add('')
    $lines.Add('| Package / verified API anchor | Choose / constraints | Source | Direct tests | Contract |')
    $lines.Add('|---|---|---|---|---|')
    foreach ($name in $names) {
        $row = @($catalog | Where-Object { $_.name -ceq $name })[0]
        $p = $profiles[$name]
        $api = $p[0]
        if (!$api.StartsWith($name + '::', [System.StringComparison]::Ordinal) -or !$ids.Contains($api)) { throw "Unverified API anchor: $api" }
        if ($p.Count -ne 3) { throw "Profile must declare exact API, hint and contract path: $name" }
        $doc = [string]$p[2]
        if ($doc -cnotmatch '^docs/[a-z0-9][a-z0-9-]*\.md$') { throw "Invalid exact contract path: $doc" }
        foreach ($file in @($row.source, $row.tests, $doc)) {
            if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing source/test/contract for $($name): $file" }
        }
        $src = [IO.Path]::GetFileName($row.source)
        $test = [IO.Path]::GetFileName($row.tests)
        $title = [IO.Path]::GetFileName($doc)
        $quote = [char]96
        $hint = [string]$p[1]
        if ($hint.Contains('|') -or $hint.Contains([char]10)) { throw "Unescaped profile text: $name" }
        $lines.Add("| $quote$name$quote $quote$api$quote | $hint | [$src](../../../../$($row.source)) | [$test](../../../../$($row.tests)) | [$title](../../../../$doc) |")
    }
    $output = '.agents/skills/wang/references/Builtins.md'
    $content = ($lines -join [char]10) + [char]10
    if ($Check) {
        if (!(Test-Path -LiteralPath $output -PathType Leaf) -or (Get-Content -Raw -LiteralPath $output) -cne $content) {
            throw 'Builtin skill guide is stale; regenerate using verified compiler'
        }
    } else {
        [IO.File]::WriteAllText((Join-Path $root $output), $content, [Text.UTF8Encoding]::new($false))
    }
    Write-Output "Builtin skill guide: $($names.Count) compiler-verified packages; Check=$Check"
} finally {
    Pop-Location
}
