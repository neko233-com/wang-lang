# Runs only a reviewed prebuilt Win64 probe; no compiler installation, desktop
# input, user checkout or external path changes. All named fixtures are owned.
param([Parameter(Mandatory)][string]$Probe, [Parameter(Mandatory)][string]$ExpectedSha256)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Windows native proof only' }
$exe = (Resolve-Path -LiteralPath $Probe).Path
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $ExpectedSha256) { throw 'probe hash mismatch' }
# Read held ordinary fixture file identity without filesystem scans/admin.
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class WangRenameIdentityProbe {
    [StructLayout(LayoutKind.Sequential)] private struct Info {
        public uint Attr, CLo, CHi, ALo, AHi, WLo, WHi, Volume, SizeHi, SizeLo, Links, IdHi, IdLo;
    }
    [DllImport("kernel32.dll", SetLastError=true)] private static extern bool GetFileInformationByHandle(SafeFileHandle h, out Info info);
    public static string Id(string path) {
        using (var f=File.OpenRead(path)) {
            Info i;if(!GetFileInformationByHandle(f.SafeFileHandle,out i)) throw new IOException("cannot inspect fixture identity");
            return i.Volume.ToString("x8")+":"+i.IdHi.ToString("x8")+i.IdLo.ToString("x8");
        }
    }
}
'@
$root = Join-Path ([IO.Path]::GetTempPath()) ('wang-rename-probe-' + [Guid]::NewGuid().ToString('N'))
$area = Join-Path $root 'area'; $outside = Join-Path $root 'outside'
[IO.Directory]::CreateDirectory($area) > $null; [IO.Directory]::CreateDirectory($outside) > $null
$root = (Resolve-Path -LiteralPath $root).Path
$area = Join-Path $root 'area'; $outside = Join-Path $root 'outside'; $junction = Join-Path $area 'redirect'
$script:serial = 0
function Put([string]$name, [string]$value) { [IO.File]::WriteAllText((Join-Path $area $name), $value) }
function Read([string]$name) { [IO.File]::ReadAllText((Join-Path $area $name)) }
function Need([bool]$ok,[string]$why) { if (-not $ok) { throw $why } }
function StartProbe([string]$from,[string]$to,[string]$grant) {
    $script:serial++; $stdout=Join-Path $root ('o'+$script:serial);$stderr=Join-Path $root ('e'+$script:serial)
    # All fixture arguments below are fixed, no spaces, no shell expansion.
    $proc=Start-Process -FilePath $exe -ArgumentList @($from,$to,$grant) -WorkingDirectory $area -Environment @{ WANG_SANDBOX = $area } -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
    return @{ process=$proc; stdout=$stdout; stderr=$stderr }
}
function FinishProbe($run) {
    $proc=$run.process
    try {
        if (-not $proc.WaitForExit(10000)) { $proc.Kill(); $proc.WaitForExit(); throw 'owned probe timeout' }
        Need ($proc.ExitCode -eq 0) ('probe exit '+$proc.ExitCode+': '+[IO.File]::ReadAllText($run.stderr))
        return [IO.File]::ReadAllText($run.stdout).Trim()
    } finally { $proc.Dispose() }
}
function InvokeProbe([string]$from,[string]$to,[string]$grant='grant') { return FinishProbe (StartProbe $from $to $grant) }
try {
    Put 'source' 'old'; Put 'occupied' 'other'; $originalIdentity=[WangRenameIdentityProbe]::Id((Join-Path $area 'source'))
    Need ((InvokeProbe 'source' 'dest' 'deny') -eq 'PermissionDenied') 'delete capability was not required'
    $blocked=InvokeProbe 'source' 'occupied'; Need ($blocked -eq 'AlreadyExists') ('occupied destination: '+$blocked)
    Need ((Read 'source') -eq 'old' -and (Read 'occupied') -eq 'other') 'blocked rename changed bytes'
    $same=InvokeProbe 'source' 'source'; Need ($same -eq 'AlreadyExists') ('same name: '+$same)
    $moved=InvokeProbe 'source' 'dest'; Need ($moved -eq 'renamed') ('same-parent move: '+$moved)
    Need (-not [IO.File]::Exists((Join-Path $area 'source')) -and (Read 'dest') -eq 'old') 'same-parent bytes not transferred'
    Need ([WangRenameIdentityProbe]::Id((Join-Path $area 'dest')) -eq $originalIdentity) 'same-parent file identity changed'
    [IO.Directory]::CreateDirectory((Join-Path $area 'nested')) > $null
    # The process cwd is the sandbox root, not this held source parent. A
    # simple native leaf must stay in nested/ rather than escaping to cwd.
    Put 'nested/subsource' 'nested-bytes'; $subIdentity=[WangRenameIdentityProbe]::Id((Join-Path $area 'nested/subsource'))
    $sub=InvokeProbe 'nested/subsource' 'nested/subtarget'; Need ($sub -eq 'renamed') ('nested same-parent: '+$sub)
    Need ((Read 'nested/subtarget') -eq 'nested-bytes' -and [WangRenameIdentityProbe]::Id((Join-Path $area 'nested/subtarget')) -eq $subIdentity -and -not [IO.File]::Exists((Join-Path $area 'subtarget'))) 'rename redirected into process cwd'
    $cross=InvokeProbe 'dest' 'nested/new'; Need ($cross -eq 'Unsupported') ('cross-parent refusal: '+$cross)
    Need (-not [IO.File]::Exists((Join-Path $area 'nested/new')) -and (Read 'dest') -eq 'old') 'cross-parent refusal changed bytes'
    Need ([WangRenameIdentityProbe]::Id((Join-Path $area 'dest')) -eq $originalIdentity) 'cross-parent file identity changed'
    $hard=Join-Path $area 'hard'; New-Item -ItemType HardLink -Path $hard -Target (Join-Path $area 'dest') > $null
    $blocked=InvokeProbe 'dest' 'another'; Need ($blocked -ne 'renamed') 'multi-link source moved'
    Need ((Read 'dest') -eq 'old' -and (Read 'hard') -eq 'old') 'multi-link refusal changed bytes'
    $blocked=InvokeProbe 'nested' 'dir-move'; Need ($blocked -ne 'renamed') 'directory moved'
    [IO.File]::WriteAllText((Join-Path $outside 'outside-file'),'do-not-touch')
    New-Item -ItemType Junction -Path $junction -Target $outside > $null
    Put 'keep' 'inside'; $sourceRedirect=InvokeProbe 'redirect/outside-file' 'escape'; $targetRedirect=InvokeProbe 'keep' 'redirect/new'
    Need ($sourceRedirect -ne 'renamed' -and $targetRedirect -ne 'renamed') 'junction path admitted'
    Need ([IO.File]::ReadAllText((Join-Path $outside 'outside-file')) -eq 'do-not-touch' -and (Read 'keep') -eq 'inside' -and -not [IO.File]::Exists((Join-Path $outside 'new'))) 'junction refusal changed outside fixtures'
    Put 'first' 'first-bytes'; Put 'second' 'second-bytes'
    $one=StartProbe 'first' 'winner' 'grant';$two=StartProbe 'second' 'winner' 'grant'
    try { $r1=FinishProbe $one } finally { $r2=FinishProbe $two }
    Need (($r1 -eq 'renamed' -and $r2 -eq 'AlreadyExists') -or ($r2 -eq 'renamed' -and $r1 -eq 'AlreadyExists')) ('race results: '+$r1+','+$r2)
    if($r1 -eq 'renamed') { Need ((Read 'winner') -eq 'first-bytes' -and (Read 'second') -eq 'second-bytes') 'race winner/loser bytes wrong' }
    else { Need ((Read 'winner') -eq 'second-bytes' -and (Read 'first') -eq 'first-bytes') 'race winner/loser bytes wrong' }
    Put 'same-source' 'single-source-bytes'; $singleIdentity=[WangRenameIdentityProbe]::Id((Join-Path $area 'same-source'))
    $one=StartProbe 'same-source' 'left' 'grant';$two=StartProbe 'same-source' 'right' 'grant'
    try { $r1=FinishProbe $one } finally { $r2=FinishProbe $two }
    Need (($r1 -eq 'renamed' -and $r2 -ne 'renamed') -or ($r2 -eq 'renamed' -and $r1 -ne 'renamed')) ('source race results: '+$r1+','+$r2)
    $winner=if($r1 -eq 'renamed'){'left'}else{'right'};$loser=if($r1 -eq 'renamed'){'right'}else{'left'}
    Need ((Read $winner) -eq 'single-source-bytes' -and [WangRenameIdentityProbe]::Id((Join-Path $area $winner)) -eq $singleIdentity -and -not [IO.File]::Exists((Join-Path $area $loser))) 'source race identity changed or duplicate'
    Write-Output 'exclusive-rename-native-ok capability occupied same-parent nested-cwd-isolation cross-parent-refusal hardlink directory junction source-target two-races'
} finally {
    if ([IO.Directory]::Exists($junction)) { [IO.Directory]::Delete($junction) }
    if ((Resolve-Path -LiteralPath $root).Path -eq $root -and (Split-Path -Leaf $root) -like 'wang-rename-probe-*') { Remove-Item -LiteralPath $root -Recurse -Force }
}
