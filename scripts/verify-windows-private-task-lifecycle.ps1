#requires -Version 7.4
param([switch]$ScopeEdges)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'The private Task lifecycle baseline requires Windows x64 MSVC.'
}
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$setupFile = Join-Path $root 'scripts/verify-main.ps1'
$tokens = $null
$errors = $null
$syntax = [Management.Automation.Language.Parser]::ParseFile($setupFile, [ref]$tokens, [ref]$errors)
if ($errors) { throw 'Cannot parse local MSVC setup.' }
$setup = $syntax.Find({
    param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Initialize-LocalTools'
}, $true)
if (!$setup) { throw 'Cannot find local MSVC setup.' }
. ([ScriptBlock]::Create($setup.Extent.Text))
Initialize-LocalTools

function Invoke-ProbeProcess {
    param([string]$Exe, [string[]]$Argv, [int]$TimeoutSeconds, [hashtable]$ExtraEnvironment = @{})
    $info = [Diagnostics.ProcessStartInfo]::new($Exe)
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    [void]$info.Environment.Remove('WANG_AOT_CC')
    [void]$info.Environment.Remove('WANG_AOT_MEMSTATS')
    foreach ($key in $ExtraEnvironment.Keys) { $info.Environment[$key] = $ExtraEnvironment[$key] }
    foreach ($arg in $Argv) { $info.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($info)
    try {
        $out = $process.StandardOutput.ReadToEndAsync()
        $err = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(1000 * $TimeoutSeconds)) {
            $process.Kill($true)
            throw "$Exe timed out after $TimeoutSeconds seconds: $($Argv -join ' ')"
        }
        $result = [pscustomobject]@{ Out = $out.GetAwaiter().GetResult(); Err = $err.GetAwaiter().GetResult() }
        if ($process.ExitCode -ne 0) { throw "$Exe exited $($process.ExitCode): $($result.Out)$($result.Err)" }
        $result
    } finally {
        if (!$process.HasExited) { $process.Kill($true) }
        $process.Dispose()
    }
}

Push-Location -LiteralPath $root
try {
    $base = [IO.Directory]::CreateDirectory((Join-Path $root ('build/task-lifecycle/' + [guid]::NewGuid().ToString('N')))).FullName
    $runtime = Join-Path $root 'crates/wang-aot/assets/runtime-fs-x64-windows.obj'
    $runtimeHash = (Get-FileHash -LiteralPath $runtime).Hash
    pwsh -NoProfile -File scripts/build-aot-runtime.ps1
    if ((Get-FileHash -LiteralPath $runtime).Hash -cne $runtimeHash) {
        throw 'Building the test dependencies changed the ordinary runtime COFF.'
    }
    $cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
    $buildCli = Invoke-ProbeProcess $cargo @('build', '-p', 'wang-cli', '--bin', 'wang', '--offline') 180
    if ($buildCli.Out) { $buildCli.Out.TrimEnd() }
    $target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $root 'target' }
    $wang = Join-Path $target 'debug/wang.exe'
    $nl = [string][char]10
    # Both inputs use the private linker's established lowercase scratch source and object names.
    $source = Join-Path $base 'ordinary_task_lifecycle.wang'
    $sourceFixture = Join-Path $root 'crates/wang-core/tests/fixtures/OrdinaryTaskLifecycle.wang'
    $expected = "task-lifecycle-held${nl}task-lifecycle-return${nl}"
    $diagnostic = ''
    if ($ScopeEdges) {
        $sourceFixture = Join-Path $root 'crates/wang-core/tests/fixtures/OrdinaryTaskScopeEdges.wang'
        $expected = "task-scope-held${nl}task-scope-leaf-finished${nl}task-scope-return${nl}"
        $diagnostic = "wang: task panic: task-scope-edge-failure${nl}"
    }
    [IO.File]::Copy($sourceFixture, $source, $false)
    $vm = Invoke-ProbeProcess $wang @('run', $source) 15
    if ($vm.Out -cne $expected -or $vm.Err -cne $diagnostic) {
        throw "Invalid ordinary source VM output: $($vm.Out)$($vm.Err)"
    }

    $ordinary = Join-Path $base 'ordinary'
    $compiled = Invoke-ProbeProcess $wang @('build', $source, '--no-plugins', '-o', $ordinary) 30
    $manifest = Get-Content -LiteralPath (Join-Path $ordinary 'wang.pack.json') -Raw | ConvertFrom-Json
    if ($manifest.target -ne 'bin-aot' -or !$manifest.retention.pe_runtime) {
        throw "The ordinary build was not a self-linked PE: $($compiled.Out)$($compiled.Err)"
    }
    $native = Invoke-ProbeProcess (Join-Path $ordinary 'ordinary_task_lifecycle.exe') @() 15
    if ($native.Out -cne $expected -or $native.Err -cne $diagnostic) {
        throw "Invalid default PE output: $($native.Out)$($native.Err)"
    }

    $ordinaryObject = Join-Path $ordinary 'ordinary_task_lifecycle.obj'
    $codeHash = (Get-FileHash -LiteralPath $ordinaryObject).Hash
    $fixture = Join-Path $root 'crates/wang-aot/tests/fixtures/private_task_lifecycle_runtime.c'
    $asm = Join-Path $root 'crates/wang-aot/src/chkstk.asm'
    $probeObject = Join-Path $base 'private_task_lifecycle_runtime.obj'
    $stack = Join-Path $base 'private_task_lifecycle_chkstk.obj'
    cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /std:c11 /TC /c $fixture "/Fo$probeObject"
    ml64.exe /nologo /c "/Fo$stack" $asm

    $vmProbe = Invoke-ProbeProcess $cargo @('test', '-p', 'wang-core', '--lib', 'private_ordinary_task_lifecycle_vm_baseline', '--offline', '--', '--ignored') 180
    if (!$vmProbe.Out.Contains('1 passed')) { throw "VM private test not run: $($vmProbe.Out)$($vmProbe.Err)" }
    $linked = Invoke-ProbeProcess $cargo @('test', '-p', 'wang-aot', '--lib', 'self_link_private_task_lifecycle_probe', '--offline', '--', '--ignored') 180 @{
        WANG_PRIVATE_TASK_LIFECYCLE_DIR = $base
    }
    if (!$linked.Out.Contains('1 passed')) { throw "PE private link test not run: $($linked.Out)$($linked.Err)" }
    if ((Get-FileHash -LiteralPath $ordinaryObject).Hash -cne $codeHash) {
        throw 'The observed PE must use the same generated Wang COFF as the default PE.'
    }
    $probe = Invoke-ProbeProcess (Join-Path $base 'private_task_lifecycle.exe') @() 15
    $metrics = "task-lifecycle/1 held pending=1 running=1 terminal=0${nl}task-lifecycle/1 last-alias=1${nl}task-lifecycle/1 drained pending=0 running=0 terminal=0${nl}"
    if ($ScopeEdges) {
        $metrics = "task-scope/1 held live=2 terminal=0${nl}task-scope/1 leaf-finished live=1 terminal=0${nl}${diagnostic}task-scope/1 drained live=0 terminal=0${nl}"
    }
    if ($probe.Out -cne $expected -or $probe.Err -cne $metrics) {
        throw "Invalid observed PE stdout or private metrics: $($probe.Out)$($probe.Err)"
    }
    if ((Get-FileHash -LiteralPath $runtime).Hash -cne $runtimeHash) { throw 'The ordinary COFF changed.' }
    if (!$ScopeEdges) {
        $stress = Join-Path $base 'scoped.wang'
        [IO.File]::Copy((Join-Path $root 'crates/wang-aot/tests/fixtures/ScopedChannelTask.wang'), $stress, $false)
        $sourceRun = Invoke-ProbeProcess $wang @('run', $stress) 30
        $release = Join-Path $base 'scoped'
        $null = Invoke-ProbeProcess $wang @('build', $stress, '--no-plugins', '-o', $release) 45
        $observed = Invoke-ProbeProcess (Join-Path $release 'scoped.exe') @() 30 @{ WANG_AOT_MEMSTATS='1' }
        # Numeric Io.Println itself keeps its formatting pair. Charge it
        # separately instead of treating its allocations as task/channel debt.
        $controlSource = Join-Path $base 'formatting.wang'
        [IO.File]::Copy((Join-Path $root 'crates/wang-aot/tests/fixtures/ScopedChannelTaskOutput.wang'), $controlSource, $false)
        $controlDir = Join-Path $base 'formatting'
        $null = Invoke-ProbeProcess $wang @('build', $controlSource, '--no-plugins', '-o', $controlDir) 45
        $control = Invoke-ProbeProcess (Join-Path $controlDir 'formatting.exe') @() 30 @{ WANG_AOT_MEMSTATS='1' }
        $counter = '\Awang-memstats alloc_n=(\d+) alloc_bytes=(\d+) free_n=(\d+) free_bytes=(\d+) cur_bytes=(\d+) peak_bytes=(\d+)\r?\n\z'
        if ($control.Out -cne $sourceRun.Out -or $control.Err -cnotmatch $counter) { throw 'Missing output control.' }
        $baseCount = [long]$Matches[1] - [long]$Matches[3]
        $baseBytes = [long]$Matches[2] - [long]$Matches[4]
        if ($baseBytes -ne [long]$Matches[5] -or $baseBytes -gt 4096) { throw 'Unbounded output control.' }
        if ($sourceRun.Out -cne "37${nl}" -or $sourceRun.Err -or
            $observed.Out -cne $sourceRun.Out -or $observed.Err -cnotmatch $counter -or
            ([long]$Matches[1] - [long]$Matches[3]) -ne $baseCount -or
            ([long]$Matches[2] - [long]$Matches[4]) -ne $baseBytes -or
            [long]$Matches[5] -ne $baseBytes -or [long]$Matches[6] -gt 1048576) {
            throw "Unbounded local handles or divergent native result: $($observed.Out)$($observed.Err)"
        }
        $hostProbe = Join-Path $base 'hosted-retirement.exe'
        $hostObject = Join-Path $base 'hosted-retirement.obj'
        $hostSource = Join-Path $root 'crates/wang-aot/tests/fixtures/hosted_channel_task_retire.c'
        $null = Invoke-ProbeProcess (Get-Command cl.exe).Source @('/nologo','/O2','/Gy','/Gw','/std:c11',
            '/TC',$hostSource,"/Fo$hostObject","/Fe$hostProbe",'/link','/OPT:REF','Ws2_32.lib') 45
        $hostResult = Invoke-ProbeProcess $hostProbe @() 45
        if ($hostResult.Out.Trim() -cne 'hosted-channel-task-retire-ok' -or $hostResult.Err) {
            throw 'Hosted queue and task observer retirement failed.'
        }
    }
    "Ordinary source VM and default PE: identical stdout and successful exit. Private VM and PE snapshots:"
    $metrics.TrimEnd()
    "Same generated Wang object SHA-256: $codeHash"
} finally {
    Pop-Location
}
