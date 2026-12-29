#requires -Version 7.4
param(
    [Parameter(Mandatory)][string]$Bundle,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{64}$')][string]$ExpectedCompilerSha256
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Actual Windows x64 host required'
}
$root = (Resolve-Path -LiteralPath $Bundle).Path
$manifest = Get-Content -LiteralPath (Join-Path $root 'simd-receipt.json') -Raw | ConvertFrom-Json
$names = @('SimdFloat32Canonical','SimdFloat32RawBits','SimdFloat32TailWindows','SimdInt32TailPackets','SimdLanePermutation')
if ($manifest.compilerSha256 -cne $ExpectedCompilerSha256 -or $manifest.cases.Count -ne $names.Count) {
    throw 'Unexpected compiler/source case receipt'
}
function CheckHash([string]$File, [string]$Expected) {
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant() -cne $Expected) {
        throw "Hash mismatch: $(Split-Path -Leaf $File)"
    }
}
foreach ($name in $names) {
    $matches = @($manifest.cases | Where-Object { $_.name -ceq $name })
    if ($matches.Count -ne 1) { throw "Unexpected fixture identity: $name" }
    $row = $matches[0]
    $exe = Join-Path $root "$name.exe"
    $expected = Join-Path $root "$name.expected"
    CheckHash $exe $row.exeSha256
    CheckHash $expected $row.stdoutSha256
    if ((Get-Item -LiteralPath $exe).Length -ne $row.exeBytes -or
        (Get-Item -LiteralPath $expected).Length -ne $row.stdoutBytes -or
        $row.exeBytes -gt 1048576 -or $row.stdoutBytes -gt 4096) { throw "Invalid fixture size: $name" }

    $p = [Diagnostics.Process]::new()
    $out = [IO.MemoryStream]::new()
    $err = [IO.MemoryStream]::new()
    try {
        $p.StartInfo.FileName = $exe
        $p.StartInfo.WorkingDirectory = $root
        $p.StartInfo.UseShellExecute = $false
        $p.StartInfo.CreateNoWindow = $true
        $p.StartInfo.RedirectStandardOutput = $true
        $p.StartInfo.RedirectStandardError = $true
        if (!$p.Start()) { throw "Could not start $name" }
        $copies = @($p.StandardOutput.BaseStream.CopyToAsync($out), $p.StandardError.BaseStream.CopyToAsync($err))
        if (!$p.WaitForExit(15000)) {
            $p.Kill($true)
            $null = $p.WaitForExit(2000)
            throw "Owned fixture timed out: $name"
        }
        if (![Threading.Tasks.Task]::WaitAll([Threading.Tasks.Task[]]$copies, 2000)) { throw "Capture did not finish: $name" }
        if ($p.ExitCode -ne 0 -or $err.Length) { throw "$name exit=$($p.ExitCode): $([Text.Encoding]::UTF8.GetString($err.ToArray()))" }
        $actual = $out.ToArray()
        $gold = [IO.File]::ReadAllBytes($expected)
        $common = [Math]::Min($actual.Length,$gold.Length)
        for ($i = 0; $i -lt $common; $i++) {
            if ($actual[$i] -ne $gold[$i]) { throw "$name first differing byte $i" }
        }
        if ($actual.Length -ne $gold.Length) { throw "$name first differing byte $common (length mismatch)" }
        Write-Output "SIMD_WIN $name PASS bytes=$($actual.Length) sha256=$($row.stdoutSha256)"
    } finally {
        $p.Dispose()
        $out.Dispose()
        $err.Dispose()
    }
}
Write-Output "SIMD_WIN exact $($names.Count)/$($names.Count) actual native PEs; compiler=$ExpectedCompilerSha256"
