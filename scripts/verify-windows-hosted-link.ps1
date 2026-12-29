#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Wang, [switch]$HostedControl)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($HostedControl -and $env:CWANG -cne '1') { throw 'Optional hosted control requires explicit CWANG=1.' }
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Windows x64 is required.'
}
$wangExe = (Resolve-Path -LiteralPath $Wang).Path
$base = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$work = [IO.Directory]::CreateDirectory("$base/build/hosted-link/$([guid]::NewGuid().ToString('N'))").FullName

function Build([string]$Source, [string]$Destination, [bool]$ExpectSelfLink) {
    & $wangExe build $Source -o $Destination --no-plugins | Out-Host
    $pack = Get-Content -LiteralPath (Join-Path $Destination 'wang.pack.json') -Raw | ConvertFrom-Json -AsHashtable
    if ($pack.target -cne 'bin-aot' -or [bool]$pack.retention.pe_runtime -ne $ExpectSelfLink) {
        throw "Unexpected native link route: $Destination"
    }
}

function Run([string]$Exe, [string[]]$Arguments = @(), [switch]$ExpectUnsupported) {
    $si = [Diagnostics.ProcessStartInfo]::new($Exe)
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $si.WorkingDirectory = $work
    $si.RedirectStandardOutput = $true
    $si.RedirectStandardError = $true
    $si.StandardOutputEncoding = [Text.Encoding]::UTF8
    $si.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($arg in $Arguments) { $si.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($si)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(20000)) {
            $process.Kill()
            throw "Timed out during hosted runtime verification: $Exe"
        }
        if ($ExpectUnsupported) {
            if ($process.ExitCode -eq 0 -or $stderr.Result -cnotmatch 'hosted C runtime requires verified private stage') {
                throw "Expected explicit hosted-stage refusal, got $($process.ExitCode): $($stderr.Result)"
            }
        } elseif ($process.ExitCode -ne 0) {
            throw "Verification program exited $($process.ExitCode): $($stderr.Result)"
        }
        return @{
            out = $stdout.Result.Replace([string][char]13+[char]10,[string][char]10)
            err = $stderr.Result.Replace([string][char]13+[char]10,[string][char]10)
        }
    } finally {
        $process.Dispose()
    }
}

function Check([hashtable]$Got, [hashtable]$Want, [string]$Label) {
    if ($Got.out -cne $Want.out -or $Got.err -cne $Want.err) {
        throw "Output mismatch ($Label): $($Got.out) / $($Got.err)"
    }
}

$previous = $env:WANG_AOT_CC
$previousCwang = $env:CWANG
try {
    if (!$HostedControl) { $env:CWANG = '0' }
    $hello = "$base/examples/Hello.wang"
    $panic = "$base/crates/wang-cli/tests/support/FalliblePanic.wang"
    $wantHello = Run $wangExe @('run', $hello)
    $wantPanic = Run $wangExe @('run', $panic)
    if ($wantPanic.err -cne ("wang: task panic: scoped-ä-失败" + [char]10)) { throw 'Unexpected panic specimen diagnostic.' }

    $env:WANG_AOT_CC = '1'
    $hostHello = "$work/hosted-hello"
    $legacy = [IO.Directory]::CreateDirectory("$hostHello/.wang-aot").FullName
    $object = Join-Path $legacy 'runtime_old.obj'
    $receipt = "$object.sha256"
    $inert = [Text.Encoding]::ASCII.GetBytes('inert old hosted object')
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($inert)).ToLowerInvariant()
    [IO.File]::WriteAllBytes($object, $inert)
    [IO.File]::WriteAllText($receipt, $digest)
    if ($HostedControl) {
        $null = Run $wangExe @('build', $hello, '-o', $hostHello, '--no-plugins') -ExpectUnsupported
        if ((Test-Path -LiteralPath "$hostHello/Hello.exe") -or (Test-Path -LiteralPath "$hostHello/wang.pack.json")) {
            throw 'Hosted refusal produced an executable or pack.'
        }
    } else {
        Build $hello $hostHello $true
        Check (Run "$hostHello/Hello.exe") $wantHello 'CWANG=0 ignores hosted override'
    }
    if (@(Get-ChildItem -LiteralPath $legacy -Force).Count -ne 2 -or
        [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([IO.File]::ReadAllBytes($object))).ToLowerInvariant() -cne $digest -or
        [IO.File]::ReadAllText($receipt) -cne $digest) {
        throw 'Stock/hosted refusal touched old cache contents.'
    }

    $env:WANG_AOT_CC = $null
    $selfHello = "$work/self-linked-hello"
    Build $hello $selfHello $true
    if (Test-Path -LiteralPath "$selfHello/.wang-aot") { throw 'Default self-link invoked the hosted compiler.' }
    Check (Run "$selfHello/Hello.exe") $wantHello 'default self-linked hello'
    $selfPanic = "$work/self-linked-panic"
    Build $panic $selfPanic $true
    Check (Run "$selfPanic/FalliblePanic.exe") $wantPanic 'default self-linked fallible task'
    if ($HostedControl) { 'Optional CWANG=1 hosted diagnostic refused; legacy pair untouched. Separate from default stock evidence.' }
    else { 'CWANG=0 stock self-link ignored hosted override, legacy pair untouched; hello and fallible task parity passed.' }
} finally {
    $env:CWANG = $previousCwang
    $env:WANG_AOT_CC = $previous
}
