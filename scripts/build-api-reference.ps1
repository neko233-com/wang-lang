#Requires -Version 7.4
[CmdletBinding()]
param(
    [string]$Wang,
    [string]$Inventory,
    [string]$Package,
    [string]$Metadata = 'docs/api/Metadata.json',
    [string]$Output = 'site/docs/api',
    [switch]$Check,
    [switch]$Audit,
    [switch]$Preview
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (!$Wang) {
        $Wang = Join-Path $root $(if ($IsWindows) {'target/debug/wang.exe'} else {'target/debug/wang'})
    }
    $cli = (Resolve-Path -LiteralPath $Wang).Path
    if ($Audit -and ($Check -or $Preview)) { throw 'Choose -Audit separately' }
    if ($Inventory -and $Package) { throw 'Choose -Inventory or -Package, not both' }
    $mode = if ($Audit) {'audit'} elseif ($Check -and $Preview) {'check-preview'} elseif ($Preview) {'preview'} elseif ($Check) {'check'} else {'build'}
    if ($Inventory) {
        '' | & $cli script --input docs/api/Render.script.wang -- $Inventory $Metadata $Output $mode
    } else {
        $selector = if ($Package) { @('--package', $Package) } else { @() }
        & $cli api-reference --json @selector | & $cli script --input docs/api/Render.script.wang -- '-' $Metadata $Output $mode
    }
} finally {
    Pop-Location
}
