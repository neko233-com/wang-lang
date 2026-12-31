#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet("arm64","x64")][string]$Architecture)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$version='1.0.11';$tag="v$version"
if($Architecture -ceq 'arm64'){
    $target='aarch64-pc-windows-msvc';$runtimeArch='aarch64';$goArch='arm64';$nativeName='windows-arm64'
    $machine=[UInt16]0xaa64;$runnerArch='ARM64';$dotnetArch='Arm64';$vsComponent='Microsoft.VisualStudio.Component.VC.Tools.ARM64'
}else{
    $target='x86_64-pc-windows-msvc';$runtimeArch='x86_64';$goArch='amd64';$nativeName='windows'
    $machine=[UInt16]0x8664;$runnerArch='X64';$dotnetArch='X64';$vsComponent='Microsoft.VisualStudio.Component.VC.Tools.x86.x64'
}
$machineHex='0x{0:x4}' -f $machine
if($env:RUNNER_ARCH -cne $runnerArch -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -cne $dotnetArch -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString() -cne $dotnetArch){throw 'Require exact real native runner architecture'}
if ($env:EXPECTED_STOCK_PROVIDER -cnotin @('in-tree-pe-experimental','in-tree-pe')) { throw 'Invalid exact provider expectation' }
foreach($v in @($env:WANG_GATE_COMMIT,$env:WANG_GATE_TREE,$env:WANG_GATE_PRIOR_COMMIT,$env:WANG_GATE_PRIOR_TREE,$env:WANG_GATE_HISTORICAL_COMMIT,$env:WANG_GATE_HISTORICAL_TREE)){if($v -cnotmatch '^[0-9a-f]{40}$'){throw 'Missing exact gate revision'}}
foreach($v in @($env:WANG_GATE_WORKFLOW_SHA256,$env:WANG_GATE_ACQUIRE_SHA256,$env:WANG_GATE_VERIFIER_SHA256)){if($v -cnotmatch '^[0-9a-f]{64}$'){throw 'Missing exact gate script digest'}}
if($env:GITHUB_REF -cne 'refs/heads/main' -or $env:WANG_GATE_COMMIT -cne $env:GATE_COMMIT -or $env:WANG_GATE_TREE -cne $env:GATE_TREE -or $env:WANG_GATE_COMMIT -cne $env:GITHUB_SHA -or $env:WANG_GATE_COMMIT -cne $env:GITHUB_WORKFLOW_SHA -or (Get-FileHash -LiteralPath $PSCommandPath -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:WANG_GATE_VERIFIER_SHA256 -or (& git hash-object --no-filters $PSCommandPath) -cne (& git rev-parse "$($env:WANG_GATE_COMMIT):scripts/verify-windows-final.ps1")){throw 'Gate verifier identity changed'}
$historicalGate='acccc9bf0e21e14aa20c92ddb7f2b2f787e2b4fb';$historicalTree='74768f1e9dd3b7ecb258fd9242e50d80e77f6959'
if($env:WANG_GATE_HISTORICAL_COMMIT -cne $historicalGate -or $env:WANG_GATE_HISTORICAL_TREE -cne $historicalTree -or $env:CANDIDATE_COMMIT -cne '4491d07a67493b749f6df4d2ac8d5968e13a9c49' -or $env:CANDIDATE_TREE -cne 'aba8acaa1ce650a5173fcc442d4eef744216a291' -or $env:WANG_GATE_ACQUIRE_SHA256 -cne 'd14ff9cf010ba0d7e48981eefe2467cc26d73c0b829c73a9d473508341c89502'){throw 'Unexpected historical product/gate pin'}
$priorGate='0c0feeda0ea086ae4da90d9909e5e4b0c8824176';$priorGateTree='d851984f774794cb39066f02c59be486cc0cebd0'
if($env:WANG_GATE_PRIOR_COMMIT -cne $priorGate -or $env:WANG_GATE_PRIOR_TREE -cne $priorGateTree){throw 'Unexpected prior gate pin'}
$gateParents=@((& git --no-replace-objects rev-list --parents -n 1 $historicalGate) -split '\s+')
$priorParents=@((& git --no-replace-objects rev-list --parents -n 1 $priorGate) -split '\s+')
if($gateParents.Count -ne 2 -or $gateParents[0] -cne $historicalGate -or $gateParents[1] -cne $priorGate -or $priorParents.Count -ne 2 -or $priorParents[0] -cne $priorGate -or $priorParents[1] -cne $env:CANDIDATE_COMMIT -or (& git rev-parse "$($env:WANG_GATE_COMMIT)^{tree}") -cne $env:WANG_GATE_TREE -or (& git rev-parse "$priorGate^{tree}") -cne $priorGateTree -or (& git rev-parse "$historicalGate^{tree}") -cne $historicalTree){throw 'Gate chain frozen product parent/tree changed'}
$gateFirstPaths=@('.github/workflows/linux-final.yml','.github/workflows/windows-arm64-final.yml','.github/workflows/windows-x64-final.yml','scripts/acquire-final-wasm-input.ps1','scripts/verify-linux-final.py','scripts/verify-windows-final.ps1')
$gatePaths=@('.github/workflows/windows-arm64-final.yml','.github/workflows/windows-x64-final.yml','scripts/verify-windows-final.ps1')
$firstExpected=@($gateFirstPaths|ForEach-Object {'M'+[char]9+$_}|Sort-Object)
$firstActual=@(& git diff --no-renames --name-status $env:CANDIDATE_COMMIT $priorGate|Sort-Object)
$gateExpected=@($gatePaths|ForEach-Object {'M'+[char]9+$_}|Sort-Object)
$gateActual=@(& git diff --no-renames --name-status $priorGate $historicalGate|Sort-Object)
if($firstActual.Count -ne $firstExpected.Count -or ($firstActual -join [Environment]::NewLine) -cne ($firstExpected -join [Environment]::NewLine) -or $gateActual.Count -ne $gateExpected.Count -or ($gateActual -join [Environment]::NewLine) -cne ($gateExpected -join [Environment]::NewLine)){throw 'Gate chain diff outside exact reviewed files'}
$repo=(Get-Location).Path
$wasmInput=Join-Path $env:RUNNER_TEMP 'wang-shared-final-wasm'
$wasmManifest=Get-Content -LiteralPath (Join-Path $wasmInput 'wang-wasm-input.json') -Raw|ConvertFrom-Json
$wasmCustody=Get-Content -LiteralPath (Join-Path $wasmInput 'wang-wasm-custody.json') -Raw|ConvertFrom-Json
$primaryReceipt=Join-Path $env:RUNNER_TEMP 'wang-mac-primary-complete.json'
$primaryQualified=[bool]$env:MAC_PRIMARY_RECEIPT_SHA256
if($primaryQualified){if((Get-FileHash -LiteralPath $primaryReceipt -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:MAC_PRIMARY_RECEIPT_SHA256){throw 'Mac primary completion receipt hash mismatch'}}
$producerReceipt=Join-Path $wasmInput 'wasm-producer.json'
$producerMeta=Get-Content -LiteralPath $producerReceipt -Raw|ConvertFrom-Json
$work=Join-Path $env:RUNNER_TEMP "wang-$Architecture-final-work"
$upload=Join-Path $env:RUNNER_TEMP "wang-$Architecture-final-upload"
$null=New-Item -ItemType Directory -Path $work,$upload
$logdir=Join-Path $upload 'receipts';$null=New-Item -ItemType Directory -Path $logdir
if($primaryQualified){Copy-Item -LiteralPath $primaryReceipt -Destination (Join-Path $logdir 'primary-complete.json')}
Copy-Item -LiteralPath $producerReceipt -Destination $logdir
$receipt=[ordered]@{format="wang-windows-$Architecture-candidate/1"; source_commit=$env:CANDIDATE_COMMIT;
    source_tree=$env:CANDIDATE_TREE; workflow_gate=[ordered]@{commit=$env:WANG_GATE_COMMIT;tree=$env:WANG_GATE_TREE;workflow_sha256=$env:WANG_GATE_WORKFLOW_SHA256;acquire_sha256=$env:WANG_GATE_ACQUIRE_SHA256;verifier_sha256=$env:WANG_GATE_VERIFIER_SHA256;historical_commit=$historicalGate;historical_tree=$historicalTree;acquire_source_commit=$historicalGate;historical_changed_paths=$gatePaths;prior_commit=$priorGate;prior_tree=$priorGateTree;prior_changed_paths=$gateFirstPaths}; mac_primary_receipt_sha256=$(if($primaryQualified){$env:MAC_PRIMARY_RECEIPT_SHA256}else{$null}); mac_primary_qualified=$primaryQualified; global_release_qualified=$false;
    candidate_version=$version; target=$target; cwang='0'; expected_stock_provider=$env:EXPECTED_STOCK_PROVIDER;
    candidate_only=($env:EXPECTED_STOCK_PROVIDER -ceq 'in-tree-pe-experimental'); runtime_tested=$false; package_tested=$false;
    release_published=$false; wasm_input=[ordered]@{mac_run_id=$env:MAC_WASM_RUN_ID;producer_job=$producerMeta;manifest_sha256=$env:MAC_WASM_MANIFEST_SHA256;
        runtime_sha256=$env:MAC_WASM_RUNTIME_SHA256;runtime_bytes=[long]$env:MAC_WASM_RUNTIME_BYTES;artifact_sha256=$env:MAC_WASM_ARTIFACT_SHA256;
        custody_sha256=(Get-FileHash -LiteralPath (Join-Path $wasmInput 'wang-wasm-custody.json') -Algorithm SHA256).Hash.ToLowerInvariant()};
    image_os=$env:ImageOS; image_version=$env:ImageVersion;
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
function Assert-NativePe([string]$Path) {
    $item=Get-Item -LiteralPath $Path
    if($item.PSIsContainer -or $item.LinkType){throw 'Invalid PE input'}
    $f=[IO.File]::OpenRead($item.FullName)
    try {$r=[IO.BinaryReader]::new($f);try{
        if($f.Length -lt 64 -or $r.ReadUInt16() -ne 0x5a4d){throw 'Invalid DOS header'}
        $f.Position=0x3c;$pe=$r.ReadUInt32();if($pe -gt $f.Length-6){throw 'Invalid PE offset'}
        $f.Position=$pe
        if($r.ReadUInt32() -ne 0x00004550 -or $r.ReadUInt16() -ne $machine){throw 'Not the exact native PE image'}
    }finally{$r.Dispose()}}finally{$f.Dispose()}
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WangFinalNative {
 [DllImport("kernel32.dll", SetLastError=true, ExactSpelling=true)]
 [return: MarshalAs(UnmanagedType.Bool)]
 public static extern bool IsWow64Process2(IntPtr process, out UInt16 processMachine, out UInt16 nativeMachine);
}
'@
# Only the exact owned short-lived child, never enumerate arbitrary processes.
function Probe-ActualIsa([string]$Label,[string]$Exe,[string[]]$Arguments) {
    Assert-NativePe $Exe
    $info=[Diagnostics.ProcessStartInfo]::new($Exe);$info.UseShellExecute=$false
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($a in $Arguments){$info.ArgumentList.Add($a)}
    $p=[Diagnostics.Process]::Start($info)
    try {
        $output=$p.StandardOutput.ReadToEndAsync();$errors=$p.StandardError.ReadToEndAsync()
        [UInt16]$pm=0xffff;[UInt16]$nm=0xffff
        if(![WangFinalNative]::IsWow64Process2($p.Handle,[ref]$pm,[ref]$nm)-or $pm -ne 0 -or $nm -ne $machine){throw 'Actual generated process is not exact native architecture'}
        if(!$p.WaitForExit(15000)){throw 'Owned native ISA probe timed out'}
        $text=$output.GetAwaiter().GetResult() -replace "`r`n","`n"
        if($p.ExitCode -ne 0 -or $text -cne "native-start`nnative-ok`n"){throw 'ISA probe output mismatch'}
        if($errors.GetAwaiter().GetResult()){throw 'ISA probe stderr nonempty'}
        $receipt.steps[$Label]=[ordered]@{exit=$p.ExitCode;process_machine='0x0000';native_machine=$machineHex;image_sha256=Digest $Exe;stdout='native-start / native-ok'}
    } finally {
        if(!$p.HasExited){$p.Kill();if(!$p.WaitForExit(5000)){throw 'Owned ISA probe did not retire'}}
        $p.Dispose()
    }
    Save-Receipt
}
# Verify raw provider inputs exactly before expensive Cargo work. Git status
# alone is inadequate: checkout filters may produce CRLF with a clean index.
function Assert-WindowsProviderSources {
    $roots=@('crates/wang-aot/assets','crates/wang-aot/src','crates/wang-h2-runtime','crates/wang-h3-runtime','crates/wang-secure-stock-runtime','crates/wang-tls-runtime','crates/wang-win-ed25519-runtime','scripts','LICENSE')
    $tracked=@(& git ls-tree -r $env:CANDIDATE_COMMIT -- @roots)
    if($tracked.Count -lt 1 -or $tracked.Count -gt 32768){throw 'Invalid tracked provider input inventory'}
    $objects=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    foreach($row in $tracked){
        if($row -cmatch '\A100(?:644|755) blob ([0-9a-f]{40})\t([A-Za-z0-9_./-]+)\z'){
            if(!$objects.TryAdd($Matches[2],$Matches[1])){throw 'Duplicate tracked provider input'}
        }
    }
    function ProviderFile([string]$Path,[long]$Max){
        if(!$objects.ContainsKey($Path) -or @($Path.Split('/')|Where-Object {$_ -in @('','.','..','.git')}).Count){throw "Unknown provider input: $Path"}
        $cursor=(Get-Location).Path;$parts=$Path.Split('/')
        for($i=0;$i -lt $parts.Count;$i++){
            $cursor=Join-Path $cursor $parts[$i];$item=Get-Item -LiteralPath $cursor -Force
            if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Linked provider input: $Path"}
            if($i -lt $parts.Count-1 -and $item -isnot [IO.DirectoryInfo]){throw "Invalid provider ancestor: $Path"}
        }
        if($item -isnot [IO.FileInfo] -or $item.Length -le 0 -or $item.Length -gt $Max){throw "Invalid provider input extent: $Path"}
        return $item.FullName
    }
    $stems=@('runtime-arm64-windows-base','runtime-arm64-windows-secure','runtime-x64-windows-d3d12','runtime-x64-windows-ed25519','runtime-x64-windows-secure')
    $cached=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $proof=[ordered]@{}
    foreach($stem in $stems){
        $manifest="crates/wang-aot/assets/$stem.sources";$receiptPath="crates/wang-aot/assets/$stem.release.json"
        $manifestFile=ProviderFile $manifest 1MB;$releaseFile=ProviderFile $receiptPath 1MB
        if((& git hash-object --no-filters $manifestFile) -cne $objects[$manifest] -or (& git hash-object --no-filters $releaseFile) -cne $objects[$receiptPath]){throw "Provider manifest/receipt checkout bytes differ: $stem"}
        $manifestSha=Digest $manifestFile;$release=Get-Content -LiteralPath $releaseFile -Raw|ConvertFrom-Json
        if($release.source_manifest_sha256 -cne $manifestSha){throw "Provider manifest receipt digest mismatch: $stem"}
        $lines=@(Get-Content -LiteralPath $manifestFile)
        if($lines.Count -lt 1 -or $lines.Count -gt 1024){throw "Provider source row count invalid: $stem"}
        $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach($line in $lines){
            if($line -cnotmatch '\A([0-9a-f]{64})  (LICENSE|crates/wang-aot/(?:src|assets)/[A-Za-z0-9_.-]+|crates/wang-(?:h2-runtime|h3-runtime|secure-stock-runtime|tls-runtime|win-ed25519-runtime)/(?:src/)?[A-Za-z0-9_.-]+|scripts/(?:build-aot-win64-secure-stock|build-aot-windows-arm64-base-stock|build-aot-windows-arm64-secure-stock|win-arm64-secure-pe|win64-secure-pe)\.py)\z'){throw "Invalid provider source row: $stem"}
            $sha=$Matches[1];$path=$Matches[2]
            if(!$seen.Add($path)){throw "Duplicate source row: $stem $path"}
            if(!$cached.ContainsKey($path)){$cached.Add($path,(Digest (ProviderFile $path 16MB)))}
            if($cached[$path] -cne $sha){throw "Provider raw checkout digest mismatch: $stem $path"}
        }
        $proof[$stem]=[ordered]@{manifest_sha256=$manifestSha;release_receipt_sha256=Digest $releaseFile;rows=$lines.Count}
    }
    return $proof
}
# Unique actual build source; do not invoke cargo test or build debug targets.
Assert-Candidate
$receipt.initial_free_bytes=Check-Disk 8GB
$vswhere=Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
$vs=@(& $vswhere -latest -products '*' -requires $vsComponent -format json | ConvertFrom-Json)
if($vs.Count -ne 1){throw 'Native MSVC installation missing'}
$dev=Join-Path $vs[0].installationPath 'Common7/Tools/VsDevCmd.bat'
$cmd=Join-Path $env:SystemRoot 'System32/cmd.exe'
$vars=& $cmd /d /s /c "`"$dev`" -no_logo -arch=$Architecture -host_arch=$Architecture && set"
if($LASTEXITCODE -ne 0){throw 'MSVC environment failed'}
foreach($line in $vars){if($line -match '^([A-Za-z_][A-Za-z0-9_() .-]*)=(.*)$'){Set-Item -Path "Env:$($Matches[1])" -Value $Matches[2]}}
foreach($tool in @('cl.exe','link.exe','lib.exe')){Assert-NativePe (Get-Command $tool -CommandType Application | Select-Object -First 1).Source}
$rustup=(Get-Command rustup -CommandType Application).Source
# Prefer the installed exact release; otherwise only the operator-approved
# official pinned native toolchain on this ephemeral hosted runner.
$toolchain="1.100.1-$target";$stable="stable-$target"
$installed=@(& $rustup toolchain list|ForEach-Object {($_ -split '\s+')[0]})
if($installed -ccontains $stable){
    $stableVersion=@(& $rustup run $stable rustc -vV)
    if($stableVersion -ccontains 'release: 1.100.1' -and
        $stableVersion -ccontains 'commit-hash: 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf' -and
        $stableVersion -ccontains "host: $target"){$toolchain=$stable}
}
if($installed -cnotcontains $toolchain){
    & $rustup toolchain install $toolchain --profile minimal --no-self-update
}
# Override repo rust-toolchain additional non-Windows targets: only native host.
$env:RUSTUP_TOOLCHAIN=$toolchain
$rust=@(& $rustup run $toolchain rustc -vV)
if($LASTEXITCODE -ne 0 -or $rust -cnotcontains "host: $target" -or $rust -cnotcontains 'release: 1.100.1' -or
    $rust -cnotcontains 'commit-hash: 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf' -or
    $wasmCustody.rustc_version -cne '1.100.1' -or @(& $rustup target list --installed --toolchain $toolchain) -cnotcontains $target){
    throw 'Native exact Rust release/commit/host/std differs from Mac Wasm custody'
}
$receipt.rustc=$rust;$receipt.visual_studio=$vs[0].installationVersion

$env:CWANG='0';$env:CARGO_INCREMENTAL='0';$env:CARGO_BUILD_JOBS='2';$env:CARGO_TARGET_DIR=Join-Path $work 'cargo'
$buildRepo=Join-Path $work 'build-source'
$null=New-Item -ItemType Directory -Path $buildRepo
& git -C $buildRepo init --quiet
& git -C $buildRepo config core.autocrlf false
& git -C $buildRepo config core.eol lf
& git -C $buildRepo fetch --depth=1 --no-tags $repo $env:CANDIDATE_COMMIT
& git -C $buildRepo checkout --detach FETCH_HEAD
Push-Location $buildRepo
try {
Assert-Candidate
$receipt.windows_provider_raw_sources=Assert-WindowsProviderSources;Save-Receipt
$wasmAsset='crates/wang-core/assets/wang_wasm.wasm'
$baseline=Digest $wasmAsset
& pwsh -NoProfile -File scripts/stage-release-wasm-input.ps1 -InputDirectory $wasmInput -ExpectedCommit $env:CANDIDATE_COMMIT
$expectedDiff=if($baseline -ceq $env:MAC_WASM_RUNTIME_SHA256){@()}else{@(" M $wasmAsset")}
function Assert-DerivedBuild {
    if((& git rev-parse HEAD) -cne $env:CANDIDATE_COMMIT -or (& git rev-parse 'HEAD^{tree}') -cne $env:CANDIDATE_TREE -or
        (@(& git status --porcelain=v1 --untracked-files=normal)-join "`n") -cne ($expectedDiff-join "`n") -or
        (Digest $wasmAsset) -cne $env:MAC_WASM_RUNTIME_SHA256){throw 'Derived build checkout identity changed outside exact Wasm asset'}
}
Assert-DerivedBuild
$receipt.wasm_input.baseline_sha256=$baseline;$receipt.wasm_input.staged_status_before=(@(& git status --porcelain=v1 --untracked-files=normal)-join "`n")
$nativeLockSha=Digest 'Cargo.lock'
Run-Checked 'cargo-fetch-exact' $rustup @('run',$toolchain,'cargo','fetch','--locked')>$null
if((Digest 'Cargo.lock') -cne $nativeLockSha){throw 'Locked native dependency fetch changed Cargo.lock'}
$receipt.postfetch_free_bytes=Check-Disk 8GB;Save-Receipt
$env:CARGO_NET_OFFLINE='true'
$metaRaw=Run-Checked 'locked-workspace-meta' $rustup @('run',$toolchain,'cargo','metadata','--locked','--offline','--no-deps','--format-version','1')
$meta=$metaRaw|ConvertFrom-Json
if(($meta.packages | Where-Object name -ceq 'wang-cli').version -cne $version){throw 'Workspace version mismatch'}
$buildLog=Join-Path $logdir 'cargo-release.log'
$receipt.build_args=@('cargo','build','--locked','--offline','--release','-p','wang-cli','-p','wang-host','--target',$target,'-j2')
$PSNativeCommandUseErrorActionPreference=$false
$cargoArgs=@($receipt.build_args)
& $rustup run $toolchain @cargoArgs 2>&1 | Tee-Object -FilePath $buildLog
$exit=$LASTEXITCODE;$PSNativeCommandUseErrorActionPreference=$true
$receipt.build_exit=$exit;$receipt.build_log_sha256=Digest $buildLog;Save-Receipt
if($exit -ne 0){throw 'Native release build failed'}
Assert-DerivedBuild
$payload=Join-Path $work 'payload';$null=New-Item -ItemType Directory $payload
# Cargo's release-root output may be a normal hardlink to its own deps
# artifact. Admit it only here as owned input, never as an installed payload;
# copy to a distinct fresh regular file then use the unchanged strict PE gate.
$receipt.cargo_payload_inputs=[ordered]@{}
$targetRoot=Join-Path $env:CARGO_TARGET_DIR "$target/release"
$ownedRoot=Get-Item -LiteralPath $env:CARGO_TARGET_DIR -Force
if($ownedRoot.FullName -cne [IO.Path]::GetFullPath((Join-Path $work 'cargo')) -or !$ownedRoot.PSIsContainer -or ($ownedRoot.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Exact owned Cargo target root required'}
foreach($leaf in @('wang.exe','wang_host.dll')){
    $from=Join-Path $targetRoot $leaf
    $item=Get-Item -LiteralPath $from -Force
    $receipt.cargo_payload_inputs[$leaf]=[ordered]@{link_type=$item.LinkType;attributes=$item.Attributes.ToString();bytes=$item.Length}
    Save-Receipt
    Write-Host "Cargo payload $leaf LinkType=$($item.LinkType) Attributes=$($item.Attributes) bytes=$($item.Length)"
    if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or ($item.LinkType -and $item.LinkType -cne 'HardLink') -or $item.FullName -cne [IO.Path]::GetFullPath($from) -or $item.Length -le 0){throw 'Invalid owned Cargo payload input'}
    $dir=$item.Directory
    while($dir.FullName -cne $ownedRoot.FullName){
        if($dir -isnot [IO.DirectoryInfo] -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -or !$dir.Parent){throw 'Nonordinary Cargo payload ancestor'}
        $dir=$dir.Parent
    }
    $before=Digest $from;$dest=Join-Path $payload $leaf
    [IO.File]::Copy($from,$dest,$false)
    Assert-NativePe $dest
    if((Digest $from) -cne $before -or (Digest $dest) -cne $before){throw 'Exact fresh payload copy mismatch'}
    $receipt.cargo_payload_inputs[$leaf].sha256=$before;Save-Receipt
}
$cli=Join-Path $payload 'wang.exe';$receipt.compiler_sha256=Digest $cli;$receipt.host_sha256=Digest (Join-Path $payload 'wang_host.dll')
# The released protected native Embed SDK is AMD64 only (ABI2 / 31
# exact symbols). Reuse this run's locked release target before cleanup.
$receipt.embed_sdk_tested=$false
if($Architecture -ceq 'x64'){
    $receipt.sdk_prebuild_free_bytes=Check-Disk 4GB;Save-Receipt
    $fixture=Join-Path $work 'signed-sdk-fixture';$inputs=Join-Path $work 'signed-sdk-inputs'
    $null=New-Item -ItemType Directory -Path $fixture,$inputs
    $env:WANG_EMBED_SIGNED_FIXTURE_DIR=$fixture
    try {
        $sdkTest=Run-Checked 'embed-signed-rust' $rustup @('run',$toolchain,'cargo','test','--locked','--offline','--release','-p','wang-embed','--features','publisher-archives','--test','signed_update','--target',$target,'-j2','--','--test-threads=1')
        if(@($sdkTest -split "`r?`n"|Where-Object {$_ -cmatch '^test result: ok\. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'}).Count -ne 1){throw 'Protected Embed signed Rust cases incomplete'}
    } finally {Remove-Item Env:WANG_EMBED_SIGNED_FIXTURE_DIR}
    Run-Checked 'embed-sdk-static' $rustup @('run',$toolchain,'cargo','rustc','--color','never','--locked','--offline','--release','--lib','-p','wang-embed','--features','publisher-archives','--target',$target,'-j2','--','--print=native-static-libs')>$null
    $logs=@(Get-Content -LiteralPath (Join-Path $logdir 'embed-sdk-static.out');Get-Content -LiteralPath (Join-Path $logdir 'embed-sdk-static.err'))
    $notes=@($logs | Select-String '^note: native-static-libs:\s+(.+)$')
    if($notes.Count -lt 1){throw 'Missing Rust static SDK dependencies'}
    $libs=foreach($token in ($notes[-1].Matches[0].Groups[1].Value.Trim() -split '\s+')){
        if($token -match '^[-/]defaultlib:(msvcrt|libcmt)(?:\.lib)?$'){$Matches[1]+'.lib'}
        elseif($token -match '^[a-z0-9_]+\.lib$'){$token}
        else{throw 'Unknown static SDK library requirement'}
    }
    $build=Join-Path $env:CARGO_TARGET_DIR "$target/release"
    Copy-Item -LiteralPath 'examples/embed/wang_embed.h','LICENSE' -Destination $inputs
    $header=Get-Content -LiteralPath (Join-Path $inputs 'wang_embed.h') -Raw
    $source=[regex]::Replace($header,'/\*[\s\S]*?\*/|//[^\r\n]*',' ')
    $exports=@([regex]::Matches($source,'\b(wang_embed_[a-z0-9_]+)\s*\(')|ForEach-Object {$_.Groups[1].Value})
    if($exports.Count -ne 31 -or @($exports|Sort-Object -Unique).Count -ne 31){throw 'Unexpected exact signed Embed ABI declarations'}
    $def=Join-Path $fixture 'wang_embed.def'
    @('LIBRARY wang_embed.dll','EXPORTS')+$exports|Set-Content -LiteralPath $def -Encoding ascii
    $vc=Join-Path $env:VCToolsInstallDir 'bin/Hostx64/x64'
    foreach($name in @('link.exe','cl.exe','dumpbin.exe')){Assert-NativePe (Join-Path $vc $name)}
    $linkArgs=@('/nologo','/dll','/machine:x64','/opt:ref','/opt:icf','/dynamicbase','/nxcompat',"/def:$def","/out:$fixture/wang_embed.dll","/implib:$fixture/wang_embed.dll.lib","$build/wang_embed.lib")+$libs
    Run-Checked 'embed-sdk-link' (Join-Path $vc 'link.exe') -Arguments $linkArgs > $null
    Copy-Item -LiteralPath "$fixture/wang_embed.dll","$fixture/wang_embed.dll.lib" -Destination $inputs
    Assert-NativePe (Join-Path $inputs 'wang_embed.dll')
    Run-Checked 'embed-sdk-exports' (Join-Path $vc 'dumpbin.exe') @('/nologo','/exports',"$inputs/wang_embed.dll")>$null
    $client=Join-Path $inputs 'signed-abi.exe';$state=Join-Path $fixture 'state';$null=New-Item -ItemType Directory $state
    Run-Checked 'embed-sdk-c-client-build' (Join-Path $vc 'cl.exe') @('/nologo','/std:c11','/UNDEBUG','/MD',"/I$inputs","/Fo$fixture/client.obj","/Fe$client",'crates/wang-embed/tests/signed_update_abi.c','/link',"$inputs/wang_embed.dll.lib")>$null
    Assert-NativePe $client
    $proof=Run-Checked 'embed-sdk-native-signed-abi' $client @("$fixture/player-base.wanglib","$fixture/player-candidate.signed-wbc","$fixture/player-incompatible.signed-wbc","$fixture/player-test.public",$state)
    if($proof.TrimEnd("`r","`n") -cne 'wang-embed signed C ABI activated with a pinned Session'){throw 'Native signed ABI fixture failed'}
    Remove-Item -LiteralPath $client
    $hashes=[ordered]@{}
    foreach($file in Get-ChildItem -LiteralPath $inputs -File|Sort-Object Name){$hashes[$file.Name]=(Get-FileHash -LiteralPath $file.FullName).Hash}
    $pins=Join-Path $work 'embed-sdk-input-pins.json'
    [ordered]@{format='wang-embed-sdk-inputs/1';source=$env:CANDIDATE_COMMIT;version=$version;target=$target;abi_version=2;sha256=$hashes}|ConvertTo-Json -Depth 4 -Compress|Set-Content -LiteralPath $pins -Encoding utf8NoBOM
    Run-Checked 'embed-sdk-package' (Get-Command pwsh).Source @('-NoProfile','-File','scripts/package-windows-embed-sdk.ps1','-InputDir',$inputs,'-ApprovedInputs',$pins,'-ApprovedInputsSha256',(Get-FileHash -LiteralPath $pins).Hash,'-OutputDir',$upload)>$null
    $sdk=Join-Path $upload "wang-embed-sdk-$version-$target.zip"
    $receipt.embed_sdk_sha256=Digest $sdk;$receipt.embed_sdk_abi=2;$receipt.embed_sdk_exports=31;$receipt.embed_sdk_input_pins_sha256=Digest $pins;$receipt.embed_sdk_tested=$true
    Copy-Item -LiteralPath $pins -Destination (Join-Path $logdir 'embed-sdk-input-pins.json')
    Save-Receipt
}
# Exact reviewed platform integration, distinct from Mac portable cohort.
# CLI/host and SDK payload already copied before optional feature build.
$scope=Join-Path $buildRepo "scripts/release-primary/PlatformTestScope.json"
$helper=Join-Path $buildRepo "scripts/release-primary/PlatformTestScope.py"
$python=(Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
$lane="windows-$Architecture"
$scopeOutput=Run-Checked "platform-integration-scope" $python @("-I","-B",$helper,$scope,(Join-Path $logdir "locked-workspace-meta.out"),$lane)
$selected=@($scopeOutput -split "\r?\n"|Where-Object {$_}|ForEach-Object {$_|ConvertFrom-Json})
$expectedCount=if($Architecture -ceq "x64"){78}else{9}
if($selected.Count -ne $expectedCount -or @($selected.path|Sort-Object -Unique).Count -ne $expectedCount){throw "Platform integration scope differs from reviewed exact inventory"}
$receipt.platform_integration=[ordered]@{lane=$lane;scope_sha256=Digest $scope;helper_sha256=Digest $helper;planned=$expectedCount;executed=0;tests_passed=0;rows=@()};Save-Receipt
$selected=@($selected|Sort-Object @{Expression={@($_.features).Count}},package,target)
foreach($row in $selected){
    if($row.lane -cne $lane -or $row.package -cnotmatch "^[A-Za-z0-9_-]+$" -or $row.target -cnotmatch "^[A-Za-z0-9_-]+$"){throw "Invalid reviewed platform target"}
    $features=@($row.features)
    if($features.Count -gt 0 -and ($features.Count -ne 1 -or $features[0] -cne "win64-stock-deadline-native" -or $Architecture -cne "x64" -or $row.package -cne "wang-cli" -or $row.target -cne "stock_native_deadline")){throw "Unexpected selected feature gate"}
    $null=Check-Disk 2GB
    $label="platform-$($row.package)-$($row.target)"
    $args=@("run",$toolchain,"cargo","test","--locked","--offline","--release","--target",$target,"-p",$row.package,"--test",$row.target,"-j2","--message-format=json-render-diagnostics")
    if($features.Count){$args+=@("--features",$features[0])}
    $args+=@("--","--test-threads=1")
    $raw=Run-Checked $label $rustup $args
    $pattern="^test result: ok\. ([1-9][0-9]*) passed; 0 failed; ([0-9]+) ignored; ([0-9]+) measured; 0 filtered out;"
    $summary=@($raw -split "\r?\n"|Where-Object {$_ -cmatch $pattern})
    if($summary.Count -ne 1){throw "Missing positive exact libtest summary for $label"}
    $null=$summary[0] -cmatch $pattern
    $passed=[int]$Matches[1];$ignored=[int]$Matches[2];$measured=[int]$Matches[3]
    $artifacts=@($raw -split "\r?\n"|Where-Object {$_.StartsWith("{")}|ForEach-Object {$_|ConvertFrom-Json}|Where-Object {$_.reason -ceq "compiler-artifact" -and $_.profile.test -eq $true -and $_.target.name -ceq $row.target -and ($_.target.kind -join ",") -ceq "test" -and $_.executable}|ForEach-Object executable|Sort-Object -Unique)
    if($artifacts.Count -ne 1){throw "Selected platform test artifact not unique"}
    $owned=Get-Item -LiteralPath $artifacts[0]
    $targetRoot=Join-Path $env:CARGO_TARGET_DIR "$target/release"
    $namePattern="^"+[regex]::Escape($row.target)+"-[0-9a-f]{16}\.exe$"
    $relative=[IO.Path]::GetRelativePath($targetRoot,$owned.Directory.FullName)
    $packagePattern=[regex]::Escape($row.package)
    $exactOwnedOut=$relative -cmatch ("^build[\\/]"+$packagePattern+"(?:[\\/]|-)[0-9a-f]{16}[\\/]out$")
    if($owned.PSIsContainer -or $owned.LinkType -or $owned.Name -cnotmatch $namePattern -or ($relative -cne "deps" -and !$exactOwnedOut)){throw "Refuse non-owned platform test artifact cleanup"}
    # All path ancestors below this job-owned Cargo root must be ordinary
    # non-reparse directories; exact artifact basename and PE ISA still checked.
    $base=Get-Item -LiteralPath $env:CARGO_TARGET_DIR
    if(!$base.PSIsContainer -or ($base.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid owned Cargo target root"}
    $dir=$owned.Directory
    while($dir.FullName -cne $base.FullName){
        if($dir -isnot [IO.DirectoryInfo] -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -or !$dir.Parent){throw "Non-ordinary test artifact ancestor"}
        $dir=$dir.Parent
    }
    Assert-NativePe $owned.FullName
    $receipt.platform_integration.rows+=@([ordered]@{package=$row.package;target=$row.target;source_sha256=$row.sha256;features=$features;passed=$passed;ignored=$ignored;measured=$measured;artifact_sha256=Digest $owned.FullName;args=$args})
    $receipt.platform_integration.executed++;$receipt.platform_integration.tests_passed+=$passed;Save-Receipt
    Remove-Item -LiteralPath $owned.FullName
}
if($receipt.platform_integration.executed -ne $expectedCount){throw "Missing assigned platform test harness receipts"}
Assert-DerivedBuild
$receipt.wasm_input.staged_status_after=(@(& git status --porcelain=v1 --untracked-files=normal)-join "`n");Save-Receipt
} finally {Pop-Location}
Assert-Candidate
# Both isolated build source and Cargo target are owned by this job. Keep
# output and raw receipts, never remove the pristine test checkout.
if($buildRepo -cne (Join-Path $work 'build-source') -or (Get-Item -LiteralPath $buildRepo).LinkType){throw 'Refuse cleanup of non-owned build source'}
Remove-Item -LiteralPath $buildRepo -Recurse -Force
# Only our disposable target, after exact payload custody, no global cache cleanup.
if ($env:CARGO_TARGET_DIR -cne (Join-Path $work 'cargo') -or (Get-Item -LiteralPath $env:CARGO_TARGET_DIR).LinkType) {throw 'Refuse cleanup of non-owned Cargo target'}
Remove-Item -LiteralPath $env:CARGO_TARGET_DIR -Recurse -Force
$receipt.postbuild_free_bytes=Check-Disk 2GB;Save-Receipt
$python=(Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
if(!$python){throw 'Independent TLS fixture Python unavailable'}
# Independent standard-library Go peer; no outside dependencies or network.
$go=(Get-Command go.exe -CommandType Application | Select-Object -First 1).Source
if(!$go){throw 'Preinstalled independent H2 Go peer compiler unavailable'}
$env:GOTOOLCHAIN='local';$env:GOOS='windows';$env:GOARCH=$goArch;$env:CGO_ENABLED='0';$env:GOPROXY='off';$env:GOSUMDB='off'
$env:GOCACHE=Join-Path $work 'go-cache';$env:GOPATH=Join-Path $work 'go-path'
$goPeer=Join-Path $work 'h2-peer.exe'
$receipt.go_version=Run-Checked 'h2-peer-go-version' $go @('version')
Run-Checked 'h2-peer-build' $go @('build','-trimpath','-o',$goPeer,'crates/wang-h2-tls-runtime/tests/peer_gate.go') >$null
Assert-NativePe $goPeer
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
    $native=@($targets.native|Where-Object name -ceq $nativeName)
    if($native.Count -ne 1 -or $native[0].cwang -cne '0' -or $native[0].toolchain -cne $env:EXPECTED_STOCK_PROVIDER){throw 'Native stock0 provider does not match exact candidate expectation'}
    $receipt.actual_stock_provider=$native[0].toolchain;Save-Receipt
    $probe=Join-Path $work 'NativeProbe.wang'
    @"
fn main(){
    const platform=Runtime.Platform();
    AssertEq(Json.AsString(Json.Get(platform,"os")),"windows");
    AssertEq(Json.AsString(Json.Get(platform,"arch")),"$runtimeArch");
    AssertEq(Json.AsString(Json.Get(platform,"target")),"$target");
    AssertEq(Json.AsI64(Json.Get(platform,"pointer_bits")),64);
    const cpu=Runtime.Cpu();
    AssertEq(Json.AsString(Json.Get(cpu,"arch")),"$runtimeArch");
    AssertEq(Json.AsString(Json.Get(cpu,"simd_baseline")),"vector-baseline+runtime-dispatch");
    Io.Println("native-start");Time.SleepMs(1200);Io.Println("native-ok");
}
"@ | Set-Content -LiteralPath $probe -Encoding utf8NoBOM
    Probe-ActualIsa 'cli-process-isa' $cli @('run',$probe)
    $probeOut=Join-Path $work 'probe-out'
    Run-Checked 'probe-native-build' $cli @('build-bin',$probe,'--backend','native','--target',$nativeName,'--no-plugins','-o',$probeOut)>$null
    if((Get-Content -LiteralPath (Join-Path $probeOut 'wang.pack.json') -Raw|ConvertFrom-Json).target -cne 'bin-aot'){throw 'Native pack identity'}
    Probe-ActualIsa 'generated-process-isa' (Join-Path $probeOut 'NativeProbe.exe') @()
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
    $receipt.secure_sandbox='owned runner work root';Save-Receipt
    function Run-SecurePeer([string]$Label,[string]$Exe,[string[]]$Arguments) {
        $savedSandbox=$env:WANG_SANDBOX
        try{$env:WANG_SANDBOX=$work;return (Run-Checked $Label $Exe $Arguments)}
        finally{$env:WANG_SANDBOX=$savedSandbox}
    }
    # Independent synthetic TLS peer: exact checked Wang raw-facade fixture;
    # no external service or trust-store mutation. Native cert generation
    # uses .NET only; existing Python peer gate verifies all six modes.
    $tlsOut=Join-Path $work 'tls-native'
    Run-Checked 'tls-native-build' $cli @('build-bin','tests/fixtures/TlsRawFacadeGate.wang','--backend','native','--target',$nativeName,'--no-plugins','-o',$tlsOut)>$null
    $tlsExe=Join-Path $tlsOut 'TlsRawFacadeGate.exe';Assert-NativePe $tlsExe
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
        Run-SecurePeer 'tls-native-peer' $python @('-I','-B','-c',$py,$peer,$tlsExe,$certDir)>$null
        $peerOut=Get-Content -LiteralPath (Join-Path $logdir 'tls-native-peer.out')
        $expectedPeer=@('good: accepted=1 authenticated_application=65537 bytes','name: accepted=1 authenticated_application=0 bytes','ca: accepted=1 authenticated_application=0 bytes','truncated: accepted=1 authenticated_application=65537 bytes','deadline: accepted=1 authenticated_application=0 bytes','preflight: accepted=0 authenticated_application=0 bytes')
        if(($peerOut -join "`n") -cne ($expectedPeer -join "`n")){throw 'TLS peer receipt incomplete'}
        # Independent Go stdlib TLS ALPN H2 peer verifies both Wang roles,
        # multiplex/256KiB/trailer/reset and four zero-app negative controls.
        $h2Out=Join-Path $work 'h2-native'
        Run-Checked 'h2-native-build' $cli @('build-bin','crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang','--backend','native','--target',$nativeName,'--no-plugins','-o',$h2Out)>$null
        $h2Exe=Join-Path $h2Out 'H2TlsNativeProbe.exe';Assert-NativePe $h2Exe
        $h2Text=Run-SecurePeer 'h2-native-peer' $goPeer @($h2Exe,$certDir)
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
        Run-Checked 'h3-native-build' $cli @('build-bin','crates/wang-aot/tests/fixtures/H3NativeProbe.wang','--backend','native','--target',$nativeName,'--no-plugins','-o',$h3Out)>$null
        $h3Exe=Join-Path $h3Out 'H3NativeProbe.exe';Assert-NativePe $h3Exe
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
        $serverProcess=$null;$clientProcess=$null;$savedSandbox=$env:WANG_SANDBOX
        try {
            $env:WANG_SANDBOX=$work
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
            try{try{Stop-OwnedH3 $clientProcess}finally{Stop-OwnedH3 $serverProcess}}finally{$env:WANG_SANDBOX=$savedSandbox}
        }
    } finally {$key.Dispose();$ca.cert.Dispose();$ca.key.Dispose();$bad.cert.Dispose();$bad.key.Dispose();Remove-Item -LiteralPath $certDir -Recurse -Force}
    $receipt.runtime_tested=$true;Save-Receipt
} finally {$env:PATH=$oldPath;$env:HOME=$oldHome;$env:WANG_HOME=$oldWangHome}
# Maintainer-only MSI tool exact version, isolated tool-path, never global.
$wixDir=Join-Path $work 'wix';$null=New-Item -ItemType Directory $wixDir
$env:NUGET_PACKAGES=Join-Path $work 'nuget';$env:DOTNET_CLI_HOME=Join-Path $work 'dotnet-home'
& dotnet tool install --tool-path $wixDir wix --version 5.0.2
$wix=Join-Path $wixDir 'wix.exe'
$preflight=& pwsh -NoProfile -File scripts/build-msi.ps1 -Arch $Architecture -Version $version -SourceDir $payload -PreflightOnly | ConvertFrom-Json
if($preflight.target -cne $target -or $preflight.version -cne $version){throw 'MSI preflight identity mismatch'}
$receipt.msi_preflight=$preflight
& pwsh -NoProfile -File scripts/build-msi.ps1 -Arch $Architecture -Version $version -SourceDir $payload -WixPath $wix -OutDir $upload
$msiName="wang-$version-$target.msi";$msi=Join-Path $upload $msiName;$receipt.msi_sha256=Digest $msi
Set-Content -LiteralPath (Join-Path $upload 'SHA256SUMS') -Value "$($receipt.msi_sha256)  $msiName" -Encoding ascii
# Exact earlier published asset, independent trusted hash supplied by operator.
$releaseRoot=Join-Path $work 'offline-releases';$old=Join-Path $releaseRoot $env:PREVIOUS_TAG;$current=Join-Path $releaseRoot $tag
$null=New-Item -ItemType Directory -Path $old,$current
$oldName="wang-$($env:PREVIOUS_TAG.Substring(1))-$target.msi"
$base="https://github.com/neko233-com/wang-lang/releases/download/$($env:PREVIOUS_TAG)"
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
    $installed=Join-Path $prefix 'current/wang.exe';Assert-NativePe $installed;Assert-NativePe $installedHost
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
