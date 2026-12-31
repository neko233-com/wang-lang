#requires -Version 7.4
$ErrorActionPreference='Stop';$PSNativeCommandUseErrorActionPreference=$true
if($env:GITHUB_REPOSITORY -cne 'neko233-com/wang-lang'){throw 'Require exact public Wang repository'}
if($env:MAC_WASM_RUN_ID -cnotmatch '^[1-9][0-9]{0,15}$' -or $env:MAC_WASM_RUNTIME_BYTES -cnotmatch '^[1-9][0-9]{0,7}$' -or
    [long]$env:MAC_WASM_RUNTIME_BYTES -lt 8 -or [long]$env:MAC_WASM_RUNTIME_BYTES -gt 16MB){throw 'Invalid exact Mac Wasm input identity'}
if($env:MAC_PRIMARY_RECEIPT_SHA256 -and $env:MAC_PRIMARY_RECEIPT_SHA256 -cnotmatch "^[0-9a-f]{64}$"){throw "Invalid optional complete primary SHA"}
foreach($hash in @($env:MAC_WASM_MANIFEST_SHA256,$env:MAC_WASM_RUNTIME_SHA256,$env:MAC_WASM_ARTIFACT_SHA256)){
    if($hash -cnotmatch '^[0-9a-f]{64}$'){throw 'Invalid exact Mac Wasm digest'}
}
function Hash([string]$Path){(Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()}
if((Hash $PSCommandPath) -cne $env:WANG_GATE_ACQUIRE_SHA256 -or (& git hash-object --no-filters $PSCommandPath) -cne (& git rev-parse "$($env:WANG_GATE_COMMIT):scripts/acquire-final-wasm-input.ps1")){throw 'Gate acquisition script identity changed'}
$repo='neko233-com/wang-lang'
$run=& gh api "repos/$repo/actions/runs/$($env:MAC_WASM_RUN_ID)"|ConvertFrom-Json
if($run.id.ToString() -cne $env:MAC_WASM_RUN_ID -or !((($run.status -cin @('queued','in_progress')) -and $null -eq $run.conclusion) -or ($run.status -ceq 'completed' -and $run.conclusion -cin @('success','failure'))) -or $run.head_branch -cne 'main' -or
    $run.event -cne 'workflow_dispatch' -or $run.head_sha -cne $env:CANDIDATE_COMMIT -or $run.path -cne '.github/workflows/final-primary.yml' -or
    $run.head_repository.full_name -cne $repo){throw 'Mac primary run is not exact successful candidate workflow'}
if($run.run_attempt -lt 1){throw 'Invalid exact run attempt'}
$jobs=& gh api "repos/$repo/actions/runs/$($env:MAC_WASM_RUN_ID)/attempts/$($run.run_attempt)/jobs?per_page=100"|ConvertFrom-Json
if($jobs.total_count -gt 100 -or @($jobs.jobs).Count -ne $jobs.total_count){throw 'Unexpected exact attempt jobs'}
$producer=@($jobs.jobs|Where-Object name -ceq 'wasm')
if($producer.Count -ne 1 -or $producer[0].id -lt 1 -or $producer[0].run_id.ToString() -cne $env:MAC_WASM_RUN_ID -or $producer[0].head_sha -cne $env:CANDIDATE_COMMIT -or $producer[0].status -cne 'completed' -or $producer[0].conclusion -cne 'success'){throw 'Exact same-source Wasm producer not successful'}
$expectedName="wang-final-wasm-input-$($env:CANDIDATE_COMMIT)"
$list=& gh api "repos/$repo/actions/runs/$($env:MAC_WASM_RUN_ID)/artifacts?per_page=100"|ConvertFrom-Json
if($list.total_count -gt 100){throw 'Unexpected Mac artifact inventory'}
$matches=@($list.artifacts|Where-Object name -ceq $expectedName)
if($matches.Count -ne 1 -or $matches[0].expired -ne $false -or $matches[0].size_in_bytes -lt 8 -or
    $matches[0].size_in_bytes -gt 18MB -or $matches[0].digest -cne "sha256:$($env:MAC_WASM_ARTIFACT_SHA256)"){throw 'Mac Wasm artifact custody mismatch'}
$inputDir=Join-Path $env:RUNNER_TEMP 'wang-shared-final-wasm'
$zip=Join-Path $env:RUNNER_TEMP 'wang-shared-final-wasm.zip'
if((Test-Path -LiteralPath $zip)-or (Test-Path -LiteralPath $inputDir)){throw 'Unexpected prior Wasm input'}
# GitHub API follows signed redirect using runner's read-only token. PS7.4+
# preserves native binary stdout; exact ZIP SHA is verified before extraction.
& gh api "repos/$repo/actions/artifacts/$($matches[0].id)/zip" > $zip
if((Get-Item -LiteralPath $zip).Length -gt 18MB -or (Hash $zip) -cne $env:MAC_WASM_ARTIFACT_SHA256){throw 'Downloaded Wasm ZIP differs from exact artifact'}
$null=New-Item -ItemType Directory -Path $inputDir
$archive=[IO.Compression.ZipFile]::OpenRead($zip)
try {
    $limits=@{'wang_wasm.wasm'=[long]$env:MAC_WASM_RUNTIME_BYTES;'wang-wasm-input.json'=4096;'wang-wasm-custody.json'=8192}
    $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    if($archive.Entries.Count -ne $limits.Count){throw 'Mac Wasm ZIP inventory mismatch'}
    foreach($entry in $archive.Entries){
        $name=$entry.FullName
        if($name -cnotin $limits.Keys -or !$seen.Add($name) -or $entry.Length -lt 1 -or $entry.Length -gt $limits[$name] -or
            (($entry.ExternalAttributes -shr 16)-band 0xf000) -eq 0xa000){throw 'Unexpected Mac Wasm archive member'}
        $src=$entry.Open();$dst=[IO.File]::Open((Join-Path $inputDir $name),[IO.FileMode]::CreateNew)
        try{$src.CopyTo($dst);if($dst.Length -ne $entry.Length){throw 'Mac Wasm member size mismatch'}}finally{$dst.Dispose();$src.Dispose()}
    }
}finally{$archive.Dispose()}
$manifestFile=Join-Path $inputDir 'wang-wasm-input.json';$asset=Join-Path $inputDir 'wang_wasm.wasm'
$manifest=Get-Content -LiteralPath $manifestFile -Raw|ConvertFrom-Json -AsHashtable
if($manifest.Count -ne 4 -or $manifest.format -cne 'wang.release-wasm-input/1' -or $manifest.source -cne $env:CANDIDATE_COMMIT -or
    $manifest.sha256 -cne $env:MAC_WASM_RUNTIME_SHA256 -or $manifest.bytes -ne [long]$env:MAC_WASM_RUNTIME_BYTES -or
    (Hash $manifestFile) -cne $env:MAC_WASM_MANIFEST_SHA256 -or (Hash $asset) -cne $env:MAC_WASM_RUNTIME_SHA256 -or
    (Get-Item -LiteralPath $asset).Length -ne [long]$env:MAC_WASM_RUNTIME_BYTES){throw 'Exact Mac Wasm manifest/bytes mismatch'}
$custody=Get-Content -LiteralPath (Join-Path $inputDir 'wang-wasm-custody.json') -Raw|ConvertFrom-Json
if($custody.format -cne 'wang-final-wasm-custody/1' -or $custody.source_commit -cne $env:CANDIDATE_COMMIT -or $custody.source_tree -cne $env:CANDIDATE_TREE -or
    $custody.run_id.ToString() -cne $env:MAC_WASM_RUN_ID -or $custody.run_attempt -ne $run.run_attempt -or $custody.manifest_sha256 -cne $env:MAC_WASM_MANIFEST_SHA256 -or
    $custody.runtime_sha256 -cne $env:MAC_WASM_RUNTIME_SHA256 -or $custody.runtime_bytes -ne [long]$env:MAC_WASM_RUNTIME_BYTES -or
    $custody.host_os -cne 'Linux' -or $custody.host_arch -cne 'aarch64' -or $custody.rustc_version -cne '1.100.1'){throw 'Mac Wasm source/host custody mismatch'}
Remove-Item -LiteralPath $zip

# Optional proof only; absence does not imply Mac/global qualification.
$producerMeta=Join-Path $inputDir 'wasm-producer.json'
[ordered]@{run_id=$env:MAC_WASM_RUN_ID;run_attempt=$run.run_attempt;job_id=$producer[0].id;job_conclusion='success';primary_status=$run.status;primary_conclusion=$run.conclusion}|ConvertTo-Json -Compress|Set-Content -LiteralPath $producerMeta -Encoding utf8NoBOM
if(!$env:MAC_PRIMARY_RECEIPT_SHA256){return}
if($run.status -cne 'completed' -or $run.conclusion -cne 'success'){throw 'Supplied primary receipt requires completed successful run'}
# Exact successful primary-complete receipt from the same run, independently
# pinned by the release operator. No full evidence tarball replay/download.
$receiptName="wang-final-mac-primary-receipt-$($env:CANDIDATE_COMMIT)"
$receipts=@($list.artifacts|Where-Object name -ceq $receiptName)
if($receipts.Count -ne 1 -or $receipts[0].expired -ne $false -or $receipts[0].size_in_bytes -lt 8 -or
    $receipts[0].size_in_bytes -gt 32768 -or $receipts[0].digest -cnotmatch '^sha256:[0-9a-f]{64}$'){throw 'Mac primary completion artifact missing or invalid'}
$receiptZip=Join-Path $env:RUNNER_TEMP 'wang-mac-primary-complete.zip'
$receiptFile=Join-Path $env:RUNNER_TEMP 'wang-mac-primary-complete.json'
if((Test-Path -LiteralPath $receiptZip)-or (Test-Path -LiteralPath $receiptFile)){throw 'Unexpected previous primary completion artifact'}
& gh api "repos/$repo/actions/artifacts/$($receipts[0].id)/zip" > $receiptZip
if((Get-Item -LiteralPath $receiptZip).Length -gt 32768 -or "sha256:$(Hash $receiptZip)" -cne $receipts[0].digest){throw 'Downloaded primary completion ZIP differs from metadata'}
$archive=[IO.Compression.ZipFile]::OpenRead($receiptZip)
try {
    if($archive.Entries.Count -ne 1){throw 'Primary completion ZIP inventory mismatch'}
    $entry=$archive.Entries[0]
    if($entry.FullName -cne 'primary-complete.json' -or $entry.Length -lt 1 -or $entry.Length -gt 8192 -or
        (($entry.ExternalAttributes -shr 16)-band 0xf000) -eq 0xa000){throw 'Unexpected primary completion archive member'}
    $src=$entry.Open();$dst=[IO.File]::Open($receiptFile,[IO.FileMode]::CreateNew)
    try{$src.CopyTo($dst);if($dst.Length -ne $entry.Length){throw 'Primary completion size mismatch'}}finally{$dst.Dispose();$src.Dispose()}
}finally{$archive.Dispose()}
if((Hash $receiptFile) -cne $env:MAC_PRIMARY_RECEIPT_SHA256){throw 'Primary completion exact receipt digest mismatch'}
$primary=Get-Content -LiteralPath $receiptFile -Raw|ConvertFrom-Json -AsHashtable
if($primary.Count -ne 8 -or $primary.format -cne 'wang-final-mac-primary/1' -or $primary.source_commit -cne $env:CANDIDATE_COMMIT -or
    $primary.source_tree -cne $env:CANDIDATE_TREE -or $primary.run_id -cne $env:MAC_WASM_RUN_ID -or
    $primary.run_attempt.ToString() -cne $run.run_attempt.ToString() -or $primary.evidence_sha256 -cnotmatch '^[0-9a-f]{64}$' -or
    ($primary.required_jobs -join ',') -cne 'wasm,runtime,rust' -or $primary.qualification -cne 'all hosted primary jobs exited zero; raw receipts independently reviewable'){throw 'Primary completion receipt source/run/qualification mismatch'}
Remove-Item -LiteralPath $receiptZip
