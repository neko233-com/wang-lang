#requires -Version 7.4
# Exercise the bundled native host, not the CLI's separate archive watcher.
[CmdletBinding(DefaultParameterSetName='Verify')]
param(
    [Parameter(Mandatory)][string]$Wang,
    [Parameter(Mandatory, ParameterSetName='Verify')][string]$Player,
    [Parameter(Mandatory, ParameterSetName='Pack')][string]$Source,
    [Parameter(Mandatory, ParameterSetName='Pack')][string]$Archive
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$cli = (Resolve-Path -LiteralPath $Wang).Path

function Write-PlayerArchive([string]$InputFile, [string]$Destination) {
    # A library does not export main. Use the same executable WBC payload
    # as the cold VM bundle and check its trailer before copying any bytes.
    $dir = [IO.Directory]::CreateDirectory("$([IO.Path]::GetDirectoryName($Destination))/bundle").FullName
    & $cli build-bin $InputFile --backend vm --no-plugins -o $dir | Out-Host
    $exeFiles = @(Get-ChildItem -LiteralPath $dir -Filter '*.exe' -File)
    if ($exeFiles.Count -ne 1) { throw 'Expected one executable VM bundle.' }
    $stream = [IO.File]::OpenRead($exeFiles[0].FullName)
    try {
        $trailer = $stream.Length - 24
        if ($trailer -lt 8) { throw 'Missing executable payload.' }
        $stream.Position = $trailer
        $end = [byte[]]::new(24)
        $stream.ReadExactly($end, 0, 24)
        $size = [BitConverter]::ToUInt64($end, 0)
        if ([Text.Encoding]::ASCII.GetString($end, 8, 7) -cne 'WANGBIN' -or
            $end[15] -ne 1 -or ($end[16..23] | Where-Object { $_ -ne 0 }) -or
            $size -lt 8 -or $size -gt $trailer -or $size -gt 16MB) {
            throw 'Invalid Wang executable trailer.'
        }
        $stream.Position = $trailer - [int64]$size
        $bytes = [byte[]]::new([int]$size)
        $stream.ReadExactly($bytes, 0, $bytes.Length)
        if ([Text.Encoding]::ASCII.GetString($bytes, 0, 8) -cne 'WANGWBC1') {
            throw 'Missing executable WBC image.'
        }
        [IO.File]::WriteAllBytes($Destination, $bytes)
    } finally {
        $stream.Dispose()
    }
}
if ($PSCmdlet.ParameterSetName -ceq 'Pack') {
    Write-PlayerArchive $Source ($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Archive))
    return
}
$exe = (Resolve-Path -LiteralPath $Player).Path
$work = [IO.Directory]::CreateDirectory("$PSScriptRoot/../build/hot-player/$([guid]::NewGuid().ToString('N'))").FullName
$hostTemp = [IO.Directory]::CreateDirectory("$work/host-temp").FullName
Push-Location -LiteralPath $work
try {
    $program = @'
hot var total: int = SEED;
var local: int = 0;
fn main() {
    while (true) {
        total += 1;
        local += 1;
        Io.Println("LABEL:{total}:{local}");
        FINISH
        Time.SleepMs(55);
    }
}
'@
    foreach ($version in 1..3) {
        $seed = if ($version -eq 1) { '100' } else { '900' }
        $finish = if ($version -eq 3) { 'if (local == 2) { return; }' } else { '' }
        [IO.File]::WriteAllText("$work/code.wang", $program.Replace('LABEL', "v$version").Replace('SEED', $seed).Replace('FINISH', $finish))
        Write-PlayerArchive "$work/code.wang" "$work/v$version.wanglib"
    }
    [IO.File]::WriteAllText("$work/code.wang", @'
hot var total: string = "incompatible";
fn main() { Io.Println("rejected code must not execute"); }
'@)
    Write-PlayerArchive "$work/code.wang" "$work/incompatible.wanglib"
    [IO.File]::WriteAllText("$work/code.wang", 'pub fn probe() { Io.Println("wrong target must not execute"); }')
    & $cli build-lib "$work/code.wang" --target android -o "$work/wrong-target.wanglib"

    $live = "$work/live.wanglib"
    [IO.File]::Copy("$work/v1.wanglib", $live)
    $shaV1 = (Get-FileHash -LiteralPath $live).Hash
    $shaV2 = (Get-FileHash -LiteralPath "$work/v2.wanglib").Hash
    $sizeV1 = (Get-Item -LiteralPath $live).Length
    if ($shaV1 -eq $shaV2 -or $sizeV1 -ne (Get-Item -LiteralPath "$work/v2.wanglib").Length) {
        throw 'Expected different archives with identical lengths.'
    }
    if (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $exe) 'wang_host.dll')) {
        throw 'Player proof requires a bundled host, not a sibling DLL.'
    }

    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $work
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['TMP'] = $hostTemp
    $start.Environment['TEMP'] = $hostTemp
    $start.Environment['WANG_PLUGIN'] = $live
    [void]$start.Environment.Remove('WANG_PLUGIN_ONCE')
    $child = [Diagnostics.Process]::Start($start)
    try {
        $pidObserved = $child.Id
        $counter = [pscustomobject]@{ label = ''; total = 100; local = 0 }
        $log = [Text.StringBuilder]::new()

        function Wait-PluginLog([string]$Fragment) {
            $until = [Diagnostics.Stopwatch]::StartNew()
            $buffer = [char[]]::new(256)
            # VM schema rejection has no trailing newline. Read text chunks so
            # we can prove rollback before offering a compatible recovery.
            while (!$log.ToString().Contains($Fragment, [StringComparison]::Ordinal)) {
                $remaining = [TimeSpan]::FromSeconds(10) - $until.Elapsed
                if ($remaining -le [TimeSpan]::Zero) { throw "Missing log '$Fragment': $log" }
                $count = $child.StandardError.ReadAsync($buffer, 0, $buffer.Length).WaitAsync($remaining).GetAwaiter().GetResult()
                if ($count -eq 0) { throw "Plugin exited waiting for log '$Fragment': $log" }
                [void]$log.Append($buffer, 0, $count)
            }
        }

        function Read-State([TimeSpan]$Timeout) {
            $line = $child.StandardOutput.ReadLineAsync().WaitAsync($Timeout).GetAwaiter().GetResult()
            if ($line -cnotmatch '^(v[123]):([0-9]+):([0-9]+)$') { throw "Unexpected player output: '$line'" }
            $label = $Matches[1]
            $total = [int]$Matches[2]
            $local = [int]$Matches[3]
            $expectedLocal = if ($label -ceq $counter.label) { $counter.local + 1 } else { 1 }
            if ($total -ne $counter.total + 1 -or $local -ne $expectedLocal) {
                throw "Player lost state on '$line' after $($counter.label):$($counter.total):$($counter.local)"
            }
            $counter.label = $label
            $counter.total = $total
            $counter.local = $local
            $line
        }

        function Wait-Version([string]$Version) {
            $until = [Diagnostics.Stopwatch]::StartNew()
            while ($until.Elapsed -lt [TimeSpan]::FromSeconds(10)) {
                $line = Read-State ([TimeSpan]::FromSeconds(10) - $until.Elapsed)
                if ($counter.label -ceq $Version) { return $line }
            }
            throw "Timed out waiting for $Version."
        }

        if ((Wait-Version v1) -cne 'v1:101:1') { throw 'Wrong initial player state.' }
        Wait-PluginLog '[wang-host] watching'
        $original = [IO.File]::GetLastWriteTimeUtc($live)
        [IO.File]::SetLastWriteTimeUtc($live, $original.AddMinutes(2))
        $preserved = [IO.File]::GetLastWriteTimeUtc($live)
        if ($preserved -eq $original -or (Get-FileHash -LiteralPath $live).Hash -cne $shaV1) {
            throw 'Touch did not change metadata only.'
        }
        for ($i = 0; $i -lt 12; $i++) {
            $unchanged = Wait-Version v1
        }

        [IO.File]::SetLastWriteTimeUtc("$work/v2.wanglib", $preserved)
        [IO.File]::Move("$work/v2.wanglib", $live, $true)
        if ([IO.File]::GetLastWriteTimeUtc($live) -ne $preserved -or
            (Get-Item -LiteralPath $live).Length -ne $sizeV1 -or (Get-FileHash -LiteralPath $live).Hash -cne $shaV2) {
            throw 'The changed image must have identical observed metadata.'
        }
        $applied = Wait-Version v2
        if (!$applied.EndsWith(':1')) { throw 'Did not observe v2 starting with migrated state.' }

        # A complete mobile library must be refused before it reaches the VM
        # mailbox. A rejected image must leave this same v2 process running.
        [IO.File]::Move("$work/wrong-target.wanglib", $live, $true)
        Wait-PluginLog '[wang-host] WBC reload rejected: archive target changed'
        for ($i = 0; $i -lt 8; $i++) { $targetPreserved = Wait-Version v2 }

        [IO.File]::Move("$work/incompatible.wanglib", $live, $true)
        Wait-PluginLog '[wang] WBC hot-swap rejected:'
        for ($i = 0; $i -lt 8; $i++) { $stillServing = Wait-Version v2 }

        [IO.File]::Move("$work/v3.wanglib", $live, $true)
        $recovered = Wait-Version v3
        if (!$recovered.EndsWith(':1') -or !(Wait-Version v3).EndsWith(':2')) { throw 'Wrong recovery state.' }
        $tail = $child.StandardOutput.ReadToEndAsync()
        $errors = $child.StandardError.ReadToEndAsync()
        if (!$child.WaitForExit(10000)) { throw 'Timed out waiting for the recovered host to finish.' }
        [void]$log.Append($errors.GetAwaiter().GetResult())
        $text = $log.ToString()
        if ($child.ExitCode -ne 0 -or $child.Id -ne $pidObserved -or $tail.GetAwaiter().GetResult() -or
            [regex]::Matches($text, '\[wang-host\] WBC reload rejected: archive target changed').Count -ne 1 -or
            [regex]::Matches($text, '\[wang-host\] queued replacement:').Count -ne 3 -or
            [regex]::Matches($text, '\[wang\] WBC hot-swap rejected:').Count -ne 1 -or $text -notmatch 'E_HOT_SCHEMA_INCOMPATIBLE' -or $text -match '\[wanglib\]') {
            throw "Unexpected native plugin publication: $text"
        }
        if (@(Get-ChildItem -LiteralPath $hostTemp -Force).Count -ne 0) {
            throw 'Player left an extracted DLL in the owned temporary directory.'
        }
        "Embedded player PID $pidObserved, unchanged $unchanged, replaced $applied, wrong target preserved $targetPreserved, incompatible schema preserved $stillServing, recovered $recovered, exit 0."
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }

    $start.Environment['WANG_PLUGIN_ONCE'] = '1'
    $once = [Diagnostics.Process]::Start($start)
    try {
        $out = $once.StandardOutput.ReadToEndAsync()
        $err = $once.StandardError.ReadToEndAsync()
        if (!$once.WaitForExit(10000) -or $once.ExitCode -ne 0 -or
            $out.GetAwaiter().GetResult() -cnotmatch '^v3:901:1\r?\nv3:902:2\r?\n$' -or
            $err.GetAwaiter().GetResult() -match 'watching|queued replacement|rejected') {
            throw 'Native one-shot plugin did not stay cold and unwatched.'
        }
        if (@(Get-ChildItem -LiteralPath $hostTemp -Force).Count -ne 0) { throw 'One-shot player left its extracted DLL behind.' }
        'Embedded player once: cold counters 901 -> 902; no watcher, exit 0.'
    } finally {
        if (!$once.HasExited) { $once.Kill(); $once.WaitForExit() }
        $once.Dispose()
    }
} finally {
    Pop-Location
}
