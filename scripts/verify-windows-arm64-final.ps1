#requires -Version 7.4
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$version='1.0.11';$tag="v$version";$target='aarch64-pc-windows-msvc'
if ($env:EXPECTED_STOCK_PROVIDER -cnotin @('in-tree-pe-experimental','in-tree-pe')) { throw 'Invalid exact provider expectation' }
$repo=(Get-Location).Path
$work=Join-Path $env:RUNNER_TEMP 'wang-arm64-final-work'
$upload=Join-Path $env:RUNNER_TEMP 'wang-arm64-final-upload'
$null=New-Item -ItemType Directory -Path $work,$upload
$logdir=Join-Path $upload 'receipts';$null=New-Item -ItemType Directory -Path $logdir
$receipt=[ordered]@{format='wang-windows-arm64-candidate/1'; source_commit=$env:CANDIDATE_COMMIT;
    source_tree=$env:CANDIDATE_TREE; mac_primary_receipt_sha256=$env:MAC_PRIMARY_RECEIPT_SHA256;
    candidate_version=$version; target=$target; cwang='0'; expected_stock_provider=$env:EXPECTED_STOCK_PROVIDER;
    candidate_only=($env:EXPECTED_STOCK_PROVIDER -ceq 'in-tree-pe-experimental'); runtime_tested=$false; package_tested=$false;
    release_published=$false; image_os=$env:ImageOS; image_version=$env:ImageVersion;
    os=[Runtime.InteropServices.RuntimeInformation]::OSDescription; runner=$env:RUNNER_ARCH; steps=[ordered]@{}}
function Save-Receipt { $receipt | ConvertTo-Json -Depth 15 | Set-Content -LiteralPath (Join-Path $upload 'qualification.json') -Encoding utf8NoBOM }
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Assert-Candidate {
    if ((& git rev-parse HEAD) -cne $env:CANDIDATE_COMMIT -or (& git rev-parse 'HEAD^{tree}') -cne $env:CANDIDATE_TREE -or (& git status --porcelain)) {throw 'Source changed'}
}
function Check-Disk([long]$Minimum) {
    $drive=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($work))
    if ($drive.DriveFormat -cne 'NTFS') {throw "Final install/test needs NTFS owned volume, got $($drive.DriveFormat)"}
    if ($drive.AvailableFreeSpace -lt $Minimum) {throw "Available disk below bounded gate minimum: $($drive.AvailableFreeSpace)"}
    return $drive.AvailableFreeSpace
}
# Raw, small representative CLI receipts; Cargo build log retained separately.
function Run-Checked([string]$Label,[string]$Exe,[string[]]$Arguments,[int]$Expected=0) {
    $so=Join-Path $logdir "$Label.out";$se=Join-Path $logdir "$Label.err"
    $old=$PSNativeCommandUseErrorActionPreference;$PSNativeCommandUseErrorActionPreference=$false
    try { & $Exe @Arguments 1> $so 2> $se; $exit=$LASTEXITCODE } finally {$PSNativeCommandUseErrorActionPreference=$old}
    $receipt.steps[$Label]=[ordered]@{exit=$exit; stdout_sha256=Digest $so; stderr_sha256=Digest $se}
    Save-Receipt
    if($exit -ne $Expected){throw "$Label failed: exit $exit (expected $Expected)"}
    return (Get-Content -LiteralPath $so -Raw)
}
function Assert-Arm64Pe([string]$Path) {
    $item=Get-Item -LiteralPath $Path
    if($item.PSIsContainer -or $item.LinkType){throw 'Invalid PE input'}
    $f=[IO.File]::OpenRead($item.FullName)
    try {$r=[IO.BinaryReader]::new($f);try{
        if($f.Length -lt 64 -or $r.ReadUInt16() -ne 0x5a4d){throw 'Invalid DOS header'}
        $f.Position=0x3c;$pe=$r.ReadUInt32();if($pe -gt $f.Length-6){throw 'Invalid PE offset'}
        $f.Position=$pe
        if($r.ReadUInt32() -ne 0x00004550 -or $r.ReadUInt16() -ne 0xaa64){throw 'Not an ARM64 PE image'}
    }finally{$r.Dispose()}}finally{$f.Dispose()}
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WangFinalArm64 {
 [DllImport("kernel32.dll", SetLastError=true, ExactSpelling=true)]
 [return: MarshalAs(UnmanagedType.Bool)]
 public static extern bool IsWow64Process2(IntPtr process, out UInt16 processMachine, out UInt16 nativeMachine);
}
'@
# Only the exact owned short-lived child, never enumerate arbitrary processes.
function Probe-ActualIsa([string]$Label,[string]$Exe,[string[]]$Arguments) {
    Assert-Arm64Pe $Exe
    $info=[Diagnostics.ProcessStartInfo]::new($Exe);$info.UseShellExecute=$false
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($a in $Arguments){$info.ArgumentList.Add($a)}
    $p=[Diagnostics.Process]::Start($info)
    try {
        $output=$p.StandardOutput.ReadToEndAsync();$errors=$p.StandardError.ReadToEndAsync()
        [UInt16]$pm=0xffff;[UInt16]$nm=0xffff
        if(![WangFinalArm64]::IsWow64Process2($p.Handle,[ref]$pm,[ref]$nm)-or $pm -ne 0 -or $nm -ne 0xaa64){throw 'Actual generated process is not native ARM64'}
        if(!$p.WaitForExit(15000)){throw 'Owned native ISA probe timed out'}
        $text=$output.GetAwaiter().GetResult() -replace "`r`n","`n"
        if($p.ExitCode -ne 0 -or $text -cne "arm64-start`narm64-ok`n"){throw 'ISA probe output mismatch'}
        if($errors.GetAwaiter().GetResult()){throw 'ISA probe stderr nonempty'}
        $receipt.steps[$Label]=[ordered]@{exit=$p.ExitCode;process_machine='0x0000';native_machine='0xaa64';image_sha256=Digest $Exe;stdout='arm64-start / arm64-ok'}
    } finally {
        if(!$p.HasExited){$p.Kill();if(!$p.WaitForExit(5000)){throw 'Owned ISA probe did not retire'}}
        $p.Dispose()
    }
    Save-Receipt
}
# Unique actual build source; do not invoke cargo test or build debug targets.
Assert-Candidate
$receipt.initial_free_bytes=Check-Disk 8GB
$vswhere=Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
$vs=@(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.ARM64 -format json | ConvertFrom-Json)
if($vs.Count -ne 1){throw 'Native ARM64 MSVC installation missing'}
$dev=Join-Path $vs[0].installationPath 'Common7/Tools/VsDevCmd.bat'
$cmd=Join-Path $env:SystemRoot 'System32/cmd.exe'
$vars=& $cmd /d /s /c "`"$dev`" -no_logo -arch=arm64 -host_arch=arm64 && set"
if($LASTEXITCODE -ne 0){throw 'MSVC environment failed'}
foreach($line in $vars){if($line -match '^([A-Za-z_][A-Za-z0-9_() .-]*)=(.*)$'){Set-Item -Path "Env:$($Matches[1])" -Value $Matches[2]}}
foreach($tool in @('cl.exe','link.exe','lib.exe')){Assert-Arm64Pe (Get-Command $tool -CommandType Application | Select-Object -First 1).Source}
$rustup=(Get-Command rustup -CommandType Application).Source
$toolchain='stable-aarch64-pc-windows-msvc'
if(!(@(& $rustup toolchain list | Where-Object {$_ -like "$toolchain*" }).Count)){throw 'Preinstalled native ARM64 Rust toolchain missing'}
# Override repo rust-toolchain additional non-Windows targets: only native host.
$env:RUSTUP_TOOLCHAIN=$toolchain
$rust=& $rustup run $toolchain rustc -vV
if($LASTEXITCODE -ne 0 -or $rust -cnotcontains 'host: aarch64-pc-windows-msvc'){throw 'Rust host must be native ARM64'}
$receipt.rustc=$rust;$receipt.visual_studio=$vs[0].installationVersion
$env:CWANG='0';$env:CARGO_INCREMENTAL='0';$env:CARGO_BUILD_JOBS='2';$env:CARGO_TARGET_DIR=Join-Path $work 'cargo'
$meta=& $rustup run $toolchain cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if(($meta.packages | Where-Object name -ceq 'wang-cli').version -cne $version){throw 'Workspace version mismatch'}
$buildLog=Join-Path $logdir 'cargo-release.log'
$receipt.build_args=@('cargo','build','--locked','--release','-p','wang-cli','-p','wang-host','--target',$target,'-j2')
$PSNativeCommandUseErrorActionPreference=$false
$cargoArgs=@($receipt.build_args)
& $rustup run $toolchain @cargoArgs 2>&1 | Tee-Object -FilePath $buildLog
$exit=$LASTEXITCODE;$PSNativeCommandUseErrorActionPreference=$true
$receipt.build_exit=$exit;$receipt.build_log_sha256=Digest $buildLog;Save-Receipt
if($exit -ne 0){throw 'ARM64 release build failed'}
Assert-Candidate
$payload=Join-Path $work 'payload';$null=New-Item -ItemType Directory $payload
foreach($leaf in @('wang.exe','wang_host.dll')){
    $from=Join-Path $env:CARGO_TARGET_DIR "$target/release/$leaf";Assert-Arm64Pe $from
    Copy-Item -LiteralPath $from -Destination $payload
    if((Digest $from) -cne (Digest (Join-Path $payload $leaf))){throw 'Payload copy mismatch'}
}
$cli=Join-Path $payload 'wang.exe';$receipt.compiler_sha256=Digest $cli;$receipt.host_sha256=Digest (Join-Path $payload 'wang_host.dll')
# Only our disposable target, after exact payload custody, no global cache cleanup.
if ($env:CARGO_TARGET_DIR -cne (Join-Path $work 'cargo') -or (Get-Item -LiteralPath $env:CARGO_TARGET_DIR).LinkType) {throw 'Refuse cleanup of non-owned Cargo target'}
Remove-Item -LiteralPath $env:CARGO_TARGET_DIR -Recurse -Force
$receipt.postbuild_free_bytes=Check-Disk 2GB;Save-Receipt
$python=(Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
if(!$python){throw 'Independent TLS fixture Python unavailable'}
# Independent standard-library Go peer; no outside dependencies or network.
$go=(Get-Command go.exe -CommandType Application | Select-Object -First 1).Source
if(!$go){throw 'Preinstalled independent H2 Go peer compiler unavailable'}
$env:GOTOOLCHAIN='local';$env:GOOS='windows';$env:GOARCH='arm64';$env:CGO_ENABLED='0';$env:GOPROXY='off';$env:GOSUMDB='off'
$env:GOCACHE=Join-Path $work 'go-cache';$env:GOPATH=Join-Path $work 'go-path'
$goPeer=Join-Path $work 'h2-peer.exe'
$receipt.go_version=Run-Checked 'h2-peer-go-version' $go @('version')
Run-Checked 'h2-peer-build' $go @('build','-trimpath','-o',$goPeer,'crates/wang-h2-tls-runtime/tests/peer_gate.go') >$null
Assert-Arm64Pe $goPeer
$receipt.h2_peer_sha256=Digest $goPeer;Save-Receipt
# Only owned Go build cache, already pinned independent peer copied out.
if(Test-Path -LiteralPath $env:GOCACHE){
    if($env:GOCACHE -cne (Join-Path $work 'go-cache') -or (Get-Item -LiteralPath $env:GOCACHE).LinkType){throw 'Unexpected Go cache'}
    Remove-Item -LiteralPath $env:GOCACHE -Recurse -Force
}
$empty=Join-Path $work 'empty-tools';$home=Join-Path $work 'stock-home';$null=New-Item -ItemType Directory $empty,$home
$oldPath=$env:PATH;$oldHome=$env:HOME;$oldWangHome=$env:WANG_HOME
try {
    $env:PATH=$empty;$env:HOME=$home;$env:WANG_HOME=Join-Path $home 'wang'
    foreach($n in @('CC','CXX','WANG_AOT_CC','WANG_WBC_FALLBACK','WANG_AOT_SDK','WANG_AOT_LINKER')){Remove-Item "Env:$n" -ErrorAction SilentlyContinue}
    if((Run-Checked 'compiler-version' $cli @('version')).Trim() -cne "wang $version"){throw 'Compiler version mismatch'}
    $targets=Run-Checked 'actual-targets' $cli @('targets','--json') | ConvertFrom-Json
    $native=@($targets.native|Where-Object name -ceq 'windows-arm64')
    if($native.Count -ne 1 -or $native[0].cwang -cne '0' -or $native[0].toolchain -cne $env:EXPECTED_STOCK_PROVIDER){throw 'ARM64 stock0 provider does not match exact candidate expectation'}
    $receipt.actual_stock_provider=$native[0].toolchain;Save-Receipt
    $probe=Join-Path $work 'Arm64Probe.wang'
    @'
fn main(){
    const platform=Runtime.Platform();
    AssertEq(Json.AsString(Json.Get(platform,"os")),"windows");
    AssertEq(Json.AsString(Json.Get(platform,"arch")),"aarch64");
    AssertEq(Json.AsString(Json.Get(platform,"target")),"aarch64-pc-windows-msvc");
    AssertEq(Json.AsI64(Json.Get(platform,"pointer_bits")),64);
    const cpu=Runtime.Cpu();
    AssertEq(Json.AsString(Json.Get(cpu,"arch")),"aarch64");
    AssertEq(Json.AsString(Json.Get(cpu,"simd_baseline")),"vector-baseline+runtime-dispatch");
    Io.Println("arm64-start");Time.SleepMs(1200);Io.Println("arm64-ok");
}
'@ | Set-Content -LiteralPath $probe -Encoding utf8NoBOM
    Probe-ActualIsa 'cli-process-isa' $cli @('run',$probe)
    $probeOut=Join-Path $work 'probe-out'
    Run-Checked 'probe-native-build' $cli @('build-bin',$probe,'--backend','native','--target','windows-arm64','--no-plugins','-o',$probeOut)>$null
    if((Get-Content -LiteralPath (Join-Path $probeOut 'wang.pack.json') -Raw|ConvertFrom-Json).target -cne 'bin-aot'){throw 'Native pack identity'}
    Probe-ActualIsa 'generated-process-isa' (Join-Path $probeOut 'Arm64Probe.exe') @()
    # Bounded representative exact current checked cases, not another full
    # primary Mac suite. Source/WBC JSON and native aggregate authoritative.
    foreach($leaf in @('tests/F2ArrayElementInference.test.wang','tests/F2VoidValueSlots.test.wang','tests/NativeFs.test.wang','tests/NativeLog.test.wang','tests/Ed25519Verify.test.wang')){
        $stem=[IO.Path]::GetFileNameWithoutExtension($leaf)
        foreach($mode in @('source','wbc')){
            $testArgs=@('test',$leaf,'--strict','--result-json','-j1')
            if($mode -eq 'wbc'){$testArgs+=@('--wbc','--wbc-timeout-ms','10000')}
            $doc=Run-Checked "$stem-$mode" $cli $testArgs | ConvertFrom-Json
            if(!$doc.ok -or $doc.counts.passed -le 0 -or $doc.counts.failed -ne 0 -or $doc.counts.unsupported -ne 0 -or $doc.counts.files -ne 1){throw "$stem $mode strict cases not green"}
        }
        $nativeText=Run-Checked "$stem-native" $cli @('test',$leaf,'--native','--strict','-v','-j1','--native-timeout-ms','30000')
        if(@($nativeText -split "`r?`n"|Where-Object {$_ -cmatch '^native: [1-9][0-9]* passed, 0 failed, 0 unsupported, 1 file\(s\)$'}).Count -ne 1){throw "$stem native aggregate incomplete"}
    }
    # Independent synthetic TLS peer: exact checked Wang raw-facade fixture;
    # no external service or trust-store mutation. Native cert generation
    # uses .NET only; existing Python peer gate verifies all six modes.
    $tlsOut=Join-Path $work 'tls-native'
    Run-Checked 'tls-native-build' $cli @('build-bin','tests/fixtures/TlsRawFacadeGate.wang','--backend','native','--target','windows-arm64','--no-plugins','-o',$tlsOut)>$null
    $tlsExe=Join-Path $tlsOut 'TlsRawFacadeGate.exe';Assert-Arm64Pe $tlsExe
    $certDir=Join-Path $work 'tls-certs';$null=New-Item -ItemType Directory $certDir
    function New-ProbeCa([string]$Name,[string]$Leaf) {
        $k=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
        $rq=[Security.Cryptography.X509Certificates.CertificateRequest]::new("CN=$Name",$k,[Security.Cryptography.HashAlgorithmName]::SHA256)
        $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($true,$false,0,$true))
        $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::KeyCertSign -bor [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::CrlSign,$true))
        $now=[DateTimeOffset]::UtcNow;$cert=$rq.CreateSelfSigned($now.AddMinutes(-5),$now.AddHours(1))
        [IO.File]::WriteAllBytes((Join-Path $certDir "$Leaf.der"),$cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
        return @{key=$k;cert=$cert}
    }
    $ca=New-ProbeCa 'Local Domain CA' 'ca';$bad=New-ProbeCa 'Independent Untrusted CA' 'bad'
    $key=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
    try {
        $rq=[Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=localhost',$key,[Security.Cryptography.HashAlgorithmName]::SHA256)
        $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false,$false,0,$true))
        $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,$true))
        $oids=[Security.Cryptography.OidCollection]::new();$null=$oids.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.1'))
        $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($oids,$false))
        $san=[Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new();$san.AddDnsName('localhost');$san.AddIpAddress([Net.IPAddress]::Loopback);$rq.CertificateExtensions.Add($san.Build())
        $now=[DateTimeOffset]::UtcNow;$server=$rq.Create($ca.cert,$now.AddMinutes(-2),$now.AddMinutes(30),[byte[]]@(1))
        try {
            [IO.File]::WriteAllBytes((Join-Path $certDir 'server.der'),$server.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
            [IO.File]::WriteAllBytes((Join-Path $certDir 'server-key.der'),$key.ExportPkcs8PrivateKey())
            Copy-Item -LiteralPath (Join-Path $certDir 'bad.der') -Destination (Join-Path $certDir 'untrusted.der')
            [IO.File]::WriteAllText((Join-Path $certDir 'server.pem'),$server.ExportCertificatePem())
            [IO.File]::WriteAllText((Join-Path $certDir 'server.key'),$key.ExportPkcs8PrivateKeyPem())
        } finally {$server.Dispose()}
        $py=@'
import pathlib,runpy,sys
p,b,certs=map(pathlib.Path,sys.argv[1:])
peer=runpy.run_path(str(p))
for mode in ("good","name","ca","truncated","deadline","preflight"):
    peer["gate"](certs,b,mode)
'@
        $peer=Join-Path $repo 'tests/fixtures/TlsRawFacadePeer.py'
        Run-Checked 'tls-native-peer' $python @('-I','-B','-c',$py,$peer,$tlsExe,$certDir)>$null
        $peerOut=Get-Content -LiteralPath (Join-Path $logdir 'tls-native-peer.out')
        $expectedPeer=@('good: accepted=1 authenticated_application=65537 bytes','name: accepted=1 authenticated_application=0 bytes','ca: accepted=1 authenticated_application=0 bytes','truncated: accepted=1 authenticated_application=65537 bytes','deadline: accepted=1 authenticated_application=0 bytes','preflight: accepted=0 authenticated_application=0 bytes')
        if(($peerOut -join "`n") -cne ($expectedPeer -join "`n")){throw 'TLS peer receipt incomplete'}
        # Independent Go stdlib TLS ALPN H2 peer verifies both Wang roles,
        # multiplex/256KiB/trailer/reset and four zero-app negative controls.
        $h2Out=Join-Path $work 'h2-native'
        Run-Checked 'h2-native-build' $cli @('build-bin','crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang','--backend','native','--target','windows-arm64','--no-plugins','-o',$h2Out)>$null
        $h2Exe=Join-Path $h2Out 'H2TlsNativeProbe.exe';Assert-Arm64Pe $h2Exe
        $h2Text=Run-Checked 'h2-native-peer' $goPeer @($h2Exe,$certDir)
        $h2Expected=@(
            'Independent Go TLS ALPN H2 client: one TCP connection, concurrent held+fast streams, exact 256KiB each way, trailers, reset isolation, graceful GOAWAY',
            'Independent Go TLS ALPN H2 origin: client adapter multiplexed two streams on same TCP, exact 256KiB each way and trailers',
            'TLS ALPN H2 negative client: wrong CA/name/HTTP1 ALPN/missing ALPN rejected with zero application bytes'
        )
        $h2Lines=@($h2Text -split "`r?`n")
        foreach($line in $h2Expected){if(@($h2Lines|Where-Object {$_ -ceq $line}).Count -ne 1){throw 'H2 peer receipt incomplete'}}
        # Separate native Wang processes, actual UDP QUIC/H3, same mature
        # implementation (not independent H3 implementation interoperability).
        $h3Out=Join-Path $work 'h3-native'
        Run-Checked 'h3-native-build' $cli @('build-bin','crates/wang-aot/tests/fixtures/H3NativeProbe.wang','--backend','native','--target','windows-arm64','--no-plugins','-o',$h3Out)>$null
        $h3Exe=Join-Path $h3Out 'H3NativeProbe.exe';Assert-Arm64Pe $h3Exe
        function Start-H3([string[]]$Arguments){
            $info=[Diagnostics.ProcessStartInfo]::new($h3Exe);$info.UseShellExecute=$false
            $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
            foreach($a in $Arguments){$info.ArgumentList.Add($a)}
            return [Diagnostics.Process]::Start($info)
        }
        function Stop-OwnedH3($Process){
            if($null -eq $Process){return}
            try{if(!$Process.HasExited){$Process.Kill();if(!$Process.WaitForExit(5000)){throw 'Owned H3 process did not retire'}}}
            finally{$Process.Dispose()}
        }
        $serverProcess=$null;$clientProcess=$null
        try {
            $serverProcess=Start-H3 @('server',(Join-Path $certDir 'server.der'),(Join-Path $certDir 'server-key.der'))
            $serverErr=$serverProcess.StandardError.ReadToEndAsync()
            $ready=$serverProcess.StandardOutput.ReadLineAsync()
            if(!$ready.Wait(5000)){throw 'H3 native ready timeout'}
            $readyLine=$ready.GetAwaiter().GetResult()
            if($readyLine -cnotmatch '^ready 127\.0\.0\.1:([1-9][0-9]{0,4})$' -or [int]$Matches[1] -gt 65535){throw 'H3 native readiness invalid'}
            $address=$readyLine.Substring(6)
            $serverRest=$serverProcess.StandardOutput.ReadToEndAsync()
            $clientProcess=Start-H3 @('client',$address,(Join-Path $certDir 'ca.der'),'localhost')
            $clientOut=$clientProcess.StandardOutput.ReadToEndAsync();$clientErr=$clientProcess.StandardError.ReadToEndAsync()
            if(!$clientProcess.WaitForExit(20000)-or !$serverProcess.WaitForExit(20000)){throw 'H3 owned pair timeout'}
            $serverText=$serverRest.GetAwaiter().GetResult();$clientText=$clientOut.GetAwaiter().GetResult()
            $raw=@{
                'h3-server.out'="$readyLine`n$serverText";'h3-server.err'=$serverErr.GetAwaiter().GetResult()
                'h3-client.out'=$clientText;'h3-client.err'=$clientErr.GetAwaiter().GetResult()
            }
            foreach($keyName in $raw.Keys){[IO.File]::WriteAllText((Join-Path $logdir $keyName),$raw[$keyName])}
            foreach($label in @('h3-server','h3-client')){
                $code=if($label -eq 'h3-server'){$serverProcess.ExitCode}else{$clientProcess.ExitCode}
                $receipt.steps[$label]=[ordered]@{exit=$code;image_sha256=Digest $h3Exe;stdout_sha256=Digest (Join-Path $logdir "$label.out");stderr_sha256=Digest (Join-Path $logdir "$label.err")}
            }
            Save-Receipt
            if($serverProcess.ExitCode -ne 0 -or $clientProcess.ExitCode -ne 0 -or $raw['h3-server.err'] -or $raw['h3-client.err'] -or
                $serverText.Trim() -cne 'Wang native H3 server 256KiB, held/fast, trailers, cancel and after PASS' -or
                $clientText.Trim() -cne 'Wang native H3 client 256KiB, fast while held, trailers, cancel and after PASS'){throw 'H3 native same-stack receipt incomplete'}
        } finally {
            try{Stop-OwnedH3 $clientProcess}finally{Stop-OwnedH3 $serverProcess}
        }
    } finally {$key.Dispose();$ca.cert.Dispose();$ca.key.Dispose();$bad.cert.Dispose();$bad.key.Dispose();Remove-Item -LiteralPath $certDir -Recurse -Force}
    $receipt.runtime_tested=$true;Save-Receipt
} finally {$env:PATH=$oldPath;$env:HOME=$oldHome;$env:WANG_HOME=$oldWangHome}
# Maintainer-only MSI tool exact version, isolated tool-path, never global.
$wixDir=Join-Path $work 'wix';$null=New-Item -ItemType Directory $wixDir
$env:NUGET_PACKAGES=Join-Path $work 'nuget';$env:DOTNET_CLI_HOME=Join-Path $work 'dotnet-home'
& dotnet tool install --tool-path $wixDir wix --version 5.0.2
$wix=Join-Path $wixDir 'wix.exe'
$preflight=& pwsh -NoProfile -File scripts/build-msi.ps1 -Arch arm64 -Version $version -SourceDir $payload -PreflightOnly | ConvertFrom-Json
if($preflight.target -cne $target -or $preflight.version -cne $version){throw 'MSI preflight identity mismatch'}
$receipt.msi_preflight=$preflight
& pwsh -NoProfile -File scripts/build-msi.ps1 -Arch arm64 -Version $version -SourceDir $payload -WixPath $wix -OutDir $upload
$msiName="wang-$version-$target.msi";$msi=Join-Path $upload $msiName;$receipt.msi_sha256=Digest $msi
Set-Content -LiteralPath (Join-Path $upload 'SHA256SUMS') -Value "$($receipt.msi_sha256)  $msiName" -Encoding ascii
# Exact earlier published asset, independent trusted hash supplied by operator.
$releaseRoot=Join-Path $work 'offline-releases';$old=Join-Path $releaseRoot $env:PREVIOUS_TAG;$current=Join-Path $releaseRoot $tag
$null=New-Item -ItemType Directory -Path $old,$current
$oldName="wang-$($env:PREVIOUS_TAG.Substring(1))-$target.msi"
$base="https://github.com/neko233-com/wang-mig/releases/download/$($env:PREVIOUS_TAG)"
$curl=Join-Path $env:SystemRoot 'System32/curl.exe'
& $curl --proto '=https' --proto-redir '=https' --location --fail --silent --show-error --max-time 90 --max-filesize 268435456 -o (Join-Path $old $oldName) "$base/$oldName"
& $curl --proto '=https' --proto-redir '=https' --location --fail --silent --show-error --max-time 30 --max-filesize 1048576 -o (Join-Path $old 'SHA256SUMS') "$base/SHA256SUMS"
if((Digest (Join-Path $old $oldName)) -cne $env:PREVIOUS_MSI_SHA256 -or (Digest (Join-Path $old 'SHA256SUMS')) -cne $env:PREVIOUS_SUMS_SHA256 -or @((Get-Content -LiteralPath (Join-Path $old 'SHA256SUMS'))|Where-Object {$_ -ceq "$($env:PREVIOUS_MSI_SHA256)  $oldName"}).Count -ne 1){throw 'Previous stable official asset hash mismatch'}
Copy-Item -LiteralPath $msi,(Join-Path $upload 'SHA256SUMS') -Destination $current
# Official CLI installer performs MSI administrative extraction and an
# NTFS generation switch. This is not /i product registration.
$receipt.install_scope='msiexec-administrative-extraction-and-cli-generation-switch'
$prefix=Join-Path $work 'install-prefix'
$installedHost=Join-Path $prefix 'current/wang_host.dll'
foreach($v in @($env:PREVIOUS_TAG,$tag)){
    Run-Checked "install-$v" (Get-Command pwsh).Source @('-NoProfile','-File','scripts/install.ps1','-Prefix',$prefix,'-OfflineReleaseRoot',$releaseRoot,'-Version',$v)>$null
    $installed=Join-Path $prefix 'current/wang.exe';Assert-Arm64Pe $installed;Assert-Arm64Pe $installedHost
    if((& $installed version) -cne "wang $($v.Substring(1))"){throw "Installed version mismatch $v"}
    if($v -ceq $env:PREVIOUS_TAG){
        $receipt.previous_installed_cli_sha256=Digest $installed
        $receipt.previous_installed_host_sha256=Digest $installedHost
        Save-Receipt
    }
}
$installed=Join-Path $prefix 'current/wang.exe'
if((Digest $installed) -cne $receipt.compiler_sha256 -or (Digest (Join-Path $prefix 'current/wang_host.dll')) -cne $receipt.host_sha256){throw 'Installed package payload hash mismatch'}
if((& $installed run examples/Hello.wang) -cne 'hello wang, total = 10'){throw 'Installed Hello mismatch'}
$frame=& $installed run examples/MatchSnapshot.wang
if($LASTEXITCODE -ne 0 -or $frame.Count -ne 7 -or $frame[0] -cne 'frame 42 leader 7' -or $frame[-1] -cne 'frame 47 rejected too many players'){throw 'Installed deterministic replay mismatch'}
Run-Checked 'rollback' (Get-Command pwsh).Source @('-NoProfile','-File','scripts/install.ps1','-Prefix',$prefix,'-Rollback',$env:PREVIOUS_TAG)>$null
if((& $installed version) -cne "wang $($env:PREVIOUS_TAG.Substring(1))" -or
    (Digest $installed) -cne $receipt.previous_installed_cli_sha256 -or
    (Digest $installedHost) -cne $receipt.previous_installed_host_sha256){throw 'Rollback payload mismatch'}
$receipt.rollback_cli_sha256=Digest $installed
$receipt.rollback_host_sha256=Digest $installedHost
Run-Checked 'restore' (Get-Command pwsh).Source @('-NoProfile','-File','scripts/install.ps1','-Prefix',$prefix,'-Use',$tag)>$null
if((& $installed version) -cne "wang $version" -or (Digest $installed) -cne $receipt.compiler_sha256 -or
    (Digest $installedHost) -cne $receipt.host_sha256){throw 'Candidate restore payload mismatch'}
$receipt.restored_host_sha256=Digest $installedHost
$receipt.package_tested=$true;$receipt.installed_payload_sha256=Digest $installed
$receipt.previous_tag=$env:PREVIOUS_TAG;$receipt.previous_msi_sha256=$env:PREVIOUS_MSI_SHA256;$receipt.previous_sums_sha256=$env:PREVIOUS_SUMS_SHA256
$receipt.final_free_bytes=Check-Disk 0
Assert-Candidate;Save-Receipt
Set-Content -LiteralPath (Join-Path $upload 'qualification.sha256') -Value ((Digest (Join-Path $upload 'qualification.json'))+'  qualification.json') -Encoding ascii
# No gh release create/edit/upload, no public release publication.
