#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$InputDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-f]{40}\z')][string]$ExpectedCommit,
    [string]$Destination='crates/wang-core/assets/wang_wasm.wasm'
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest

$commit=(& git --no-replace-objects rev-parse --verify HEAD | Out-String).Trim()
if($LASTEXITCODE -ne 0 -or $commit -cne $ExpectedCommit) {
    throw 'The checkout does not match the release Wasm source commit.'
}
$manifestFile=Get-Item -LiteralPath (Join-Path $InputDirectory 'wang-wasm-input.json') -Force
if($manifestFile.PSIsContainer -or $manifestFile.LinkType -or $manifestFile.Length -gt 4096) {
    throw 'Expected a bounded release Wasm input manifest.'
}
$manifest=Get-Content -LiteralPath $manifestFile.FullName -Raw | ConvertFrom-Json -AsHashtable
if($manifest.Count -ne 4 -or $manifest.format -cne 'wang.release-wasm-input/1' -or
    $manifest.source -cne $ExpectedCommit -or $manifest.sha256 -cnotmatch '\A[0-9a-f]{64}\z' -or
    $manifest.bytes -isnot [long] -or $manifest.bytes -lt 8 -or $manifest.bytes -gt 16MB) {
    throw 'The release Wasm input manifest is invalid.'
}
$artifact=Get-Item -LiteralPath (Join-Path $InputDirectory 'wang_wasm.wasm') -Force
if($artifact.PSIsContainer -or $artifact.LinkType -or $artifact.Length -ne $manifest.bytes) {
    throw 'The release Wasm input size differs from its manifest.'
}
$destinationPath=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$target=Get-Item -LiteralPath $destinationPath -Force -ErrorAction SilentlyContinue
if($target -and ($target.PSIsContainer -or $target.LinkType)) {
    throw 'The embedded runtime destination must be a regular file.'
}
$temporary="$destinationPath.$([guid]::NewGuid().ToString('N')).tmp"
try {
    [IO.File]::Copy($artifact.FullName,$temporary,$false)
    $sha=(Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash.ToLowerInvariant()
    if($sha -cne $manifest.sha256) {
        throw 'The release Wasm input hash differs from its manifest.'
    }
    $file=[IO.File]::OpenRead($temporary)
    try {
        $magic=[byte[]]::new(8)
        $file.ReadExactly($magic)
        if([Convert]::ToHexString($magic) -cne '0061736D01000000') {
            throw 'The input is not a WebAssembly version 1 module.'
        }
    } finally { $file.Dispose() }
    [IO.File]::Move($temporary,$destinationPath,$true)
} finally {
    [IO.File]::Delete($temporary)
}
Write-Output "Embedded Wasm runtime from $commit ($($manifest.sha256))"
