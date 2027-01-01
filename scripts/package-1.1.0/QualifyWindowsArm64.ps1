# Private candidate: package-only ARM64 actual qualification, never a compiler rebuild.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ManifestText,[Parameter(Mandatory)][string]$ExpectedWorkflow,[Parameter(Mandatory)][string]$ApprovedProviderAuthorityText,[Parameter(Mandatory)][string]$ApprovedProviderAuthorityGit,[switch]$ObserveGeneratedPe)
$ErrorActionPreference='Stop';$PSNativeCommandUseErrorActionPreference=$true
Set-StrictMode -Version Latest
$Repo='neko233-com/wang-lang';$RepoId=1485867597;$Target='aarch64-pc-windows-msvc'
function Need($ok,[string]$reason){if(!$ok){throw $reason}}
function Sha([byte[]]$b){[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($b)).ToLowerInvariant()}
function GitBlob([byte[]]$b){$prefix=[Text.Encoding]::ASCII.GetBytes(('blob '+$b.Length+[char]0));$all=[byte[]]::new($prefix.Length+$b.Length);[Array]::Copy($prefix,0,$all,0,$prefix.Length);[Array]::Copy($b,0,$all,$prefix.Length,$b.Length);return [Convert]::ToHexString([Security.Cryptography.SHA1]::HashData($all)).ToLowerInvariant()}
function Hex([byte[]]$b){[Convert]::ToHexString($b).ToLowerInvariant()}
function Decode([byte[]]$b){[Text.UTF8Encoding]::new($false,$true).GetString($b)}
function Distinct($element,[int]$depth=0){
 Need ($depth -le 32) 'JSON depth'
 if($element.ValueKind -eq [Text.Json.JsonValueKind]::Object){
  $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
  foreach($p in $element.EnumerateObject()){Need ($seen.Add($p.Name)) 'duplicate JSON key';Distinct $p.Value ($depth+1)}
 }elseif($element.ValueKind -eq [Text.Json.JsonValueKind]::Array){foreach($v in $element.EnumerateArray()){Distinct $v ($depth+1)}}
}
function Json([string]$text,[int]$cap=1048576){
 Need ([Text.Encoding]::UTF8.GetByteCount($text) -le $cap) 'JSON byte bound'
 $doc=[Text.Json.JsonDocument]::Parse($text);try{Distinct $doc.RootElement}finally{$doc.Dispose()}
 return ConvertFrom-Json -InputObject $text -AsHashtable -Depth 32
}
function Exact($map,[string[]]$keys){Need ($null -ne $map -and $map -is [Collections.IDictionary] -and $map.Count -eq $keys.Count) 'JSON schema';foreach($key in $keys){Need ($map.Keys -ccontains $key) ('missing JSON field '+$key)}}
function Oid($v){Need ($v -is [string] -and $v -cmatch '^[0-9a-f]{40}$') 'Git identity'}
function Digest($v){Need ($v -is [string] -and $v -cmatch '^[0-9a-f]{64}$') 'SHA256 identity'}
function IntRange($v,[long]$min,[long]$max){Need (($v -is [int] -or $v -is [long]) -and $v -ge $min -and $v -le $max) 'integer bound'}
function Pin($v,[bool]$git=$false,[long]$cap=536870912){
 if($git){Exact $v @('bytes','sha256','git');Oid $v.git}else{Exact $v @('bytes','sha256')}
 IntRange $v.bytes 1 $cap;Digest $v.sha256
}
function SafeRelative([string]$p){
 Need ($p.Length -gt 0 -and $p.Length -le 200 -and $p -cmatch '^[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*$' -and !(@($p.Split('/')|Where-Object {$_ -in @('.','..')}).Count)) 'unsafe source relative path'
}
function Info([string]$p,[long]$cap=536870912){
 $f=Get-Item -LiteralPath $p -Force;Need (!$f.PSIsContainer -and !($f.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $f.Length -gt 0 -and $f.Length -le $cap) 'bounded ordinary file'
 return [ordered]@{bytes=$f.Length;sha256=(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
}
function Same($a,$b){return $a.bytes -eq $b.bytes -and $a.sha256 -ceq $b.sha256}
function Pe([string]$path,[bool]$dll){
 $r=[IO.BinaryReader]::new([IO.File]::OpenRead($path));try{
  $s=$r.BaseStream;Need ($s.Length -ge 256 -and $r.ReadUInt16() -eq 0x5a4d) 'MZ';$s.Position=60;$p=$r.ReadUInt32();Need ($p -ge 64 -and $p -lt $s.Length-26) 'PE offset'
  $s.Position=$p;Need ($r.ReadUInt32() -eq 0x4550 -and $r.ReadUInt16() -eq 0xaa64) 'PE ARM64';$s.Position=$p+22;$flags=$r.ReadUInt16()
  Need (($flags -band 2) -ne 0 -and (($flags -band 0x2000) -ne 0) -eq $dll -and $r.ReadUInt16() -eq 0x20b) 'PE32+ role'
  return [ordered]@{machine='aa64';format='PE32+';dll=$dll;flags=$flags}
 }finally{$r.Dispose()}
}
# Bounded metadata-only PE observation; never emit raw code or file payload.
function ObservePeBytes([byte[]]$b,[string]$label,[byte[]]$notice){
 Need ($b.Length -ge 256 -and $b.Length -le 16777216) 'observed PE bounds'
 function Obs16([long]$o){Need ($o -ge 0 -and $o -le $b.Length-2) 'observed u16 extent';return [long][BitConverter]::ToUInt16($b,[int]$o)}
 function Obs32([long]$o){Need ($o -ge 0 -and $o -le $b.Length-4) 'observed u32 extent';return [long][BitConverter]::ToUInt32($b,[int]$o)}
 function Obs64([long]$o){Need ($o -ge 0 -and $o -le $b.Length-8) 'observed u64 extent';return [BitConverter]::ToUInt64($b,[int]$o)}
 function ObsAlign([long]$n,[long]$a){return [long](($n+$a-1) -band (-$a))}
 Need ((Obs16 0) -eq 0x5a4d) 'observed MZ';$p=Obs32 60
 Need ($p -ge 64 -and $p -le 4096 -and (Obs32 $p) -eq 0x4550) 'observed PE signature'
 $n=Obs16 ($p+6);$optLen=Obs16 ($p+20);$opt=$p+24
 Need ($n -ge 1 -and $n -le 32 -and $optLen -eq 240 -and (Obs16 $opt) -eq 0x20b) 'observed PE32+ extent'
 $table=$opt+$optLen;Need ($table+$n*40 -le $b.Length) 'observed section table extent'
 $sa=Obs32 ($opt+32);$fa=Obs32 ($opt+36);$image=Obs32 ($opt+56);$header=Obs32 ($opt+60);$entry=Obs32 ($opt+16)
 Need ($sa -ge 1 -and $sa -le 65536 -and ($sa -band ($sa-1)) -eq 0 -and $fa -ge 1 -and $fa -le 65536 -and ($fa -band ($fa-1)) -eq 0) 'observed alignments'
 Need ($header -ge $table+$n*40 -and $header -le $b.Length) 'observed header extent'
 $sections=@();[long]$rawEnd=$header;[long]$imageEnd=0
 for($i=0;$i -lt $n;$i++){
  $at=$table+40*$i;$name=[Text.Encoding]::ASCII.GetString($b,[int]$at,8).TrimEnd([char]0)
  Need ($name -cmatch '^[.A-Za-z0-9_]{1,8}$') 'observed section name'
  $v=Obs32 ($at+8);$a=Obs32 ($at+12);$len=Obs32 ($at+16);$raw=Obs32 ($at+20);$end=$a+(ObsAlign ([Math]::Max($v,$len)) $sa)
  $sections+=,[ordered]@{index=$i;name=$name;rva=$a;virtual_size=$v;raw_size=$len;raw_offset=$raw;characteristics=(Obs32 ($at+36));reloc_pointer=(Obs32 ($at+24));line_pointer=(Obs32 ($at+28));reloc_count=(Obs16 ($at+32));line_count=(Obs16 ($at+34));mapped_end=$end;raw_in_file=($len -eq 0 -or ($raw -ge $header -and $raw+$len -le $b.Length));rva_aligned=($a%$sa -eq 0);raw_aligned=($len -eq 0 -or ($raw%$fa -eq 0 -and $len%$fa -eq 0))}
  if($len -gt 0){$rawEnd=[Math]::Max($rawEnd,$raw+$len)};$imageEnd=[Math]::Max($imageEnd,$end)
 }
 $boundaries=@();for($i=1;$i -lt $sections.Count;$i++){$prev=$sections[$i-1];$next=$sections[$i];$boundaries+=,[ordered]@{previous=$prev.name;next=$next.name;expected_adjacent_rva=$prev.mapped_end;actual_next_rva=$next.rva;gap_bytes=$next.rva-$prev.mapped_end}}
 $dirs=@();$nd=Obs32 ($opt+108);Need ($nd -le 16) 'bounded observed directories'
 for($i=0;$i -lt $nd;$i++){
  $a=Obs32 ($opt+112+8*$i);$size=Obs32 ($opt+116+8*$i);$hits=@()
  if($a -ne 0 -and $size -ne 0){
   if($i -eq 4){if($a+$size -le $b.Length){$hits+=,[ordered]@{section='certificate-file-offset';raw_offset=$a}}}
   else{foreach($sec in $sections){if($a -ge $sec.rva -and $a+$size -le $sec.rva+$sec.raw_size -and $sec.raw_in_file){$hits+=,[ordered]@{section=$sec.name;raw_offset=$sec.raw_offset+$a-$sec.rva}}}}
  }
  $dirs+=,[ordered]@{index=$i;rva_or_file_offset=$a;size=$size;file_matches=$hits}
 }
 $relocs=@();$relocStatus='absent'
 if($nd -gt 5 -and $dirs[5].size -gt 0){
  $d=$dirs[5];$relocStatus='unmapped_or_out_of_bound'
  if($d.file_matches.Count -eq 1 -and $d.size -le 262144){
   [long]$at=$d.file_matches[0].raw_offset;[long]$end=$at+$d.size;$relocStatus='parsed'
   while($at -lt $end){
    if($end-$at -lt 8 -or $relocs.Count -ge 4096){$relocStatus='truncated_or_excess_blocks';break}
    $page=Obs32 $at;$len=Obs32 ($at+4)
    if($len -lt 8 -or $len%4 -ne 0 -or $at+$len -gt $end){$relocStatus='invalid_block_extent';break}
    $types=[ordered]@{};for($j=$at+8;$j -lt $at+$len;$j+=2){$word=Obs16 $j;$type=([string]($word -shr 12));if(!$types.Contains($type)){$types[$type]=0};$types[$type]++}
    $relocs+=,[ordered]@{page_rva=$page;block_size=$len;type_counts=$types};$at+=$len
   }
  }
 }
 $symPtr=Obs32 ($p+12);$symCount=Obs32 ($p+16);$strTable=$null
 if($symPtr -gt 0 -and $symCount -le 1048576){$strAt=$symPtr+$symCount*18;if($strAt -le $b.Length-4){$strTable=[ordered]@{offset=$strAt;size=(Obs32 $strAt);in_file=($strAt+(Obs32 $strAt) -le $b.Length)}}}
 $overlay=$null;if($rawEnd -le $b.Length){$ob=[byte[]]::new([int]($b.Length-$rawEnd));[Array]::Copy($b,[int]$rawEnd,$ob,0,$ob.Length);$overlay=[ordered]@{offset=$rawEnd;bytes=$ob.Length;sha256=(Sha $ob);equals_exact_normalized_notice=($ob.Length -eq $notice.Length -and (Sha $ob) -ceq (Sha $notice))}}
 return [ordered]@{label=$label;bytes=$b.Length;sha256=(Sha $b);header=[ordered]@{pe_offset=$p;machine=(Obs16 ($p+4));section_count=$n;timestamp=(Obs32 ($p+8));symbol_pointer=$symPtr;symbol_count=$symCount;string_table=$strTable;optional_size=$optLen;characteristics=(Obs16 ($p+22));magic=(Obs16 $opt);size_of_code=(Obs32 ($opt+4));size_initialized_data=(Obs32 ($opt+8));size_uninitialized_data=(Obs32 ($opt+12));entry_rva=$entry;base_of_code=(Obs32 ($opt+20));image_base=(Obs64 ($opt+24));section_alignment=$sa;file_alignment=$fa;size_of_image=$image;size_of_headers=$header;checksum=(Obs32 ($opt+64));subsystem=(Obs16 ($opt+68));dll_characteristics=(Obs16 ($opt+70));directory_count=$nd;calculated_mapped_end=$imageEnd;last_raw_end=$rawEnd};sections=$sections;boundaries=$boundaries;directories=$dirs;relocation_status=$relocStatus;relocation_blocks=$relocs;overlay=$overlay}
}
function Logical([byte[]]$raw){$s=Decode $raw;Need (!$s.Replace(([string][char]13+[char]10),[string][char]10).Contains([char]13)) 'bare CR output';return $s.Replace(([string][char]13+[char]10),[string][char]10)}
function Lines([string[]]$rows){return ($rows -join [char]10)+[char]10}
Oid $ExpectedWorkflow
Need ($PSVersionTable.PSVersion -ge [version]'7.4' -and $env:GITHUB_EVENT_NAME -ceq 'workflow_dispatch' -and $env:GITHUB_REPOSITORY -ceq $Repo -and $env:GITHUB_REPOSITORY_ID -ceq "$RepoId" -and $env:GITHUB_REF -ceq 'refs/heads/main' -and $env:GITHUB_SHA -ceq $ExpectedWorkflow -and $env:GITHUB_WORKFLOW_SHA -ceq $ExpectedWorkflow -and $env:RUNNER_OS -ceq 'Windows' -and $env:RUNNER_ARCH -ceq 'ARM64' -and [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString() -ceq 'Arm64') 'qualification authority/native runner'
$event=Json ([IO.File]::ReadAllText($env:GITHUB_EVENT_PATH))
Need ($event.repository.full_name -ceq $Repo -and $event.repository.id -eq $RepoId -and !$event.repository.private -and $event.repository.default_branch -ceq 'main') 'event repository identity'
$m=Json $ManifestText 32768
Exact $m @('format','repository_id','source_commit','source_tree','package_workflow_git','policy_git','provider_closure_sha256','freeze_sha256','package_run_id','package_run_attempt','aggregate_artifact_id','aggregate_bytes','aggregate_sha256','msi','payload','provider_base_receipt','provider_secure_receipt','fallible_positive','fallible_negative','fixtures')
Need ($m.format -ceq 'wang-win-arm64-qualification-input/1' -and $m.repository_id -eq $RepoId) 'input authority'
foreach($n in @('source_commit','source_tree','package_workflow_git','policy_git')){Oid $m[$n]}
foreach($n in @('provider_closure_sha256','freeze_sha256','aggregate_sha256')){Digest $m[$n]}
foreach($n in @('package_run_id','aggregate_artifact_id')){IntRange $m[$n] 1 9007199254740991}
IntRange $m.package_run_attempt 1 100;IntRange $m.aggregate_bytes 1 536870912
Pin $m.msi;Exact $m.payload @('wang.exe','wang_host.dll');Pin $m.payload['wang.exe'];Pin $m.payload['wang_host.dll']
foreach($n in @('provider_base_receipt','provider_secure_receipt','fallible_positive','fallible_negative')){
 $row=$m[$n]
 $keys=@('path','bytes','sha256','git')
 if($n -ceq 'fallible_positive'){$keys+=@('stdout_hex','stderr_hex')}
 if($n -ceq 'fallible_negative'){$keys+=@('exit','diagnostic')}
 Exact $row $keys;SafeRelative $row.path;Pin @{bytes=$row.bytes;sha256=$row.sha256;git=$row.git} $true 2097152
 if($n.StartsWith('provider_')){Need ($row.path -cmatch '^(scripts/package-1[.]1[.]0|crates/wang-aot)/.+[.]json$') 'provider receipt path'}
 else{
  Need ($row.path -ceq 'tests/FallibleCheckedStatements.test.wang') 'exact historical fallible source path'
  if($n -ceq 'fallible_positive'){Need ($row.git -ceq '80c7a4cedca5acfeda93d6ecb94b55fa38a550dd' -and $row.bytes -eq 2167 -and $row.sha256 -ceq 'd2e4f8b69dd76e456a5ac6c6644da04a40e56c8870b401e300f15f9424d56843' -and $row.stdout_hex -ceq '32310a706172656e7420636f6d706c657465640a' -and $row.stderr_hex -ceq '') 'exact historical positive witness pin'}
  else{Need ($row.git -ceq 'a01465e23b865486e837b35bb3f24e8f08dc9ce8' -and $row.bytes -eq 2266 -and $row.sha256 -ceq 'e6e85df1f6ff2ba5a85e1e72d68580a50a809d0b71fd9a7d7cc1c7e6b32507d2' -and $row.exit -eq 1 -and $row.diagnostic -ceq 'E_TASK_FAILURE_UNPROVEN') 'exact derived checked Arc negative pin'}
 }
}
Need ($m.provider_base_receipt.path -cne $m.provider_secure_receipt.path -and $m.fallible_positive.path -ceq $m.fallible_negative.path) 'distinct approved receipts and same exact historical fixture origin'
# Provider identities are not authorized by workflow-dispatch JSON. A separate
# root-reviewed file in the exact qualifier workflow commit must be inhabited
# only after signed BASE214/SECURE223 approval and the final package freeze.
Oid $ApprovedProviderAuthorityGit
[byte[]]$authorityBytes=[Text.Encoding]::UTF8.GetBytes($ApprovedProviderAuthorityText)
Need ((GitBlob $authorityBytes) -ceq $ApprovedProviderAuthorityGit) 'reviewed provider authority raw Git identity'
$authority=Json $ApprovedProviderAuthorityText 32768
Exact $authority @('format','repository_id','source_commit','source_tree','provider_closure_sha256','base','secure','abi_map','lowering','base_exports','base_imports','secure_exports','secure_imports')
Need ($authority.format -ceq 'wang-win-arm64-qualification-provider-authority/1' -and $authority.repository_id -eq $RepoId -and $authority.source_commit -ceq $m.source_commit -and $authority.source_tree -ceq $m.source_tree -and $authority.provider_closure_sha256 -ceq $m.provider_closure_sha256) 'independent provider authority source closure'
$baseReceiptKeys=@('format','scope','commit','prior_repeat','raw_pe','compact','imports','manifest','notice','memset_receipt','notice_receipt','base_pass','actual_normal_builds','actual_shadow_links','actual_tests','actual_executed','compact_custody_authorized')
$baseBindings=[ordered]@{compact='compact';imports='imports';manifest='manifest';notice='notice';custody='compact_custody_authorized';actual_tests='actual_tests';actual_executed='actual_executed'}
$baseActual=[ordered]@{
 receipt=@{path='crates/wang-aot/assets/runtime-arm64-windows-signed-base214.materialization.json';bytes=10879;sha256='7192144d9f96f131e0ba7e0144c573479f0795e7c45dfd9711ae0ad061cc986c'};
 asset=@{path='crates/wang-aot/assets/runtime-arm64-windows-signed-base214.exe';bytes=262144;sha256='0bce8cc78119a35052af4f23be7917e581b2fa96e2b4ef8e3ad4a59b8ca7fab6'};
 manifest=@{path='scripts/package-1.1.0/WindowsArm64SignedBase214Materialization.json';bytes=149979;sha256='338b4a6d01e61e3b254b583c0a03b7916c7ec6c383aa5ac8e51d545de42f7501';git='4f0b20e7f566265a4cb4dbb1d50716c1cde6be4a'};
 notice=@{path='crates/wang-aot/assets/stock-windows-arm64-signed-base214-NOTICES.txt';bytes=96389;sha256='dd0b54fb23dd74be83d47f0505ae1d1969eb8fa73ae3c43baa4f63762eeeb33e'};
 exports=@{path='crates/wang-aot/src/win_arm64_signed_base214_exports.txt';bytes=3622;sha256='a100dc7a71ea975aa3d226e931f9a006a73ab4b348dc08a83f0059c0277ef8e7';git='534034c3c2da7823f529d7b1f2a92e6748a19f38'};
 imports=@{path='scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt';bytes=4835;sha256='fd2984ecfcc64e8345012a4057174617f08c4fd95bb0f86c765071df0be14218';git='9581f0bca0affd06f6ab0f3823b16987dfcb9a6e'}
}
foreach($role in @('base','secure')){
 $ap=$authority[$role];Exact $ap @('profile','receipt','receipt_format','receipt_keys','receipt_bindings','asset','manifest','notice','export_count','import_count')
 $expectedProfile=if($role -ceq 'base'){'BASE214'}else{'SECURE223'}
 $expectedExportCount=if($role -ceq 'base'){214}else{223}
 Need ($ap.profile -ceq $expectedProfile -and $ap.export_count -eq $expectedExportCount) 'reviewed signed provider profile'
 IntRange $ap.import_count 1 4096
 foreach($k in @('receipt','manifest','notice')){
  $pin=$ap[$k];Exact $pin @('path','bytes','sha256','git');SafeRelative $pin.path;Pin @{bytes=$pin.bytes;sha256=$pin.sha256;git=$pin.git} $true 2097152
 }
 Exact $ap.asset @('path','bytes','sha256','git','mode');SafeRelative $ap.asset.path;Need ($ap.asset.mode -cin @('100644','100755')) 'canonical provider PE mode'
 Pin @{bytes=$ap.asset.bytes;sha256=$ap.asset.sha256;git=$ap.asset.git} $true 536870912
 $dispatchReceipt=if($role -ceq 'base'){$m.provider_base_receipt}else{$m.provider_secure_receipt}
 Need ($dispatchReceipt.path -ceq $ap.receipt.path -and $dispatchReceipt.git -ceq $ap.receipt.git -and (Same $dispatchReceipt $ap.receipt)) 'caller cannot repin provider receipt'
 Need ($ap.receipt_keys -is [Array] -and $ap.receipt_keys.Count -ge 10 -and $ap.receipt_keys.Count -le 128) 'reviewed receipt schema extent'
 $schemaSeen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
 foreach($k in $ap.receipt_keys){Need ($k -is [string] -and $k -cmatch '^[A-Za-z0-9_]{1,100}$' -and $schemaSeen.Add($k)) 'reviewed receipt schema field'}
 Need ($schemaSeen.Contains('format')) 'receipt format missing'
 Exact $ap.receipt_bindings @('compact','imports','manifest','notice','custody','actual_tests','actual_executed')
 $bindingSeen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
 foreach($k in $ap.receipt_bindings.Keys){$v=$ap.receipt_bindings[$k];Need ($v -is [string] -and $schemaSeen.Contains($v) -and $v -cne 'format' -and $bindingSeen.Add($v)) 'reviewed exact custody field binding'}
 if($role -ceq 'base'){
  Need ($ap.receipt_format -ceq 'wang-win-arm64-signed-base214-compact-custody/1' -and $ap.import_count -eq 149) 'actual signed BASE214 custody format/count'
  Need ($ap.receipt_keys.Count -eq $baseReceiptKeys.Count) 'exact BASE214 custody schema';foreach($k in $baseReceiptKeys){Need ($schemaSeen.Contains($k)) 'actual BASE214 receipt field'}
  foreach($k in $baseBindings.Keys){Need ($ap.receipt_bindings[$k] -ceq $baseBindings[$k]) 'actual BASE214 custody field binding'}
  foreach($k in @('receipt','asset','manifest','notice')){
   $pin=$ap[$k];$known=$baseActual[$k]
   Need ($pin.path -ceq $known.path -and (Same $pin $known)) 'actual signed BASE214 identity'
   if($known.ContainsKey('git')){Need ($pin.git -ceq $known.git) 'actual signed BASE214 Git identity'}
  }
 }else{
  # SECURE product custody is not yet materialized. The reviewed authority
  # must provide its exact distinct final names/schema; no historical v1 or
  # guessed digest/schema is accepted from a workflow-dispatch manifest.
  Need ($ap.receipt_format -is [string] -and $ap.receipt_format -cmatch '^wang-win-arm64-signed-secure223-[a-z0-9-]+/[1-9][0-9]*$') 'final signed SECURE223 reviewed receipt schema required'
  Need ($ap.asset.path -cmatch '^crates/wang-aot/assets/runtime-arm64-windows-signed-secure223(?:[-.][A-Za-z0-9]+)*[.]exe$' -and $ap.receipt.path -cmatch '^crates/wang-aot/assets/runtime-arm64-windows-signed-secure223[.][A-Za-z0-9.-]+[.]json$' -and $ap.notice.path -cmatch '^crates/wang-aot/assets/stock-windows-arm64-signed-secure223[-.][A-Za-z0-9.-]+[.]txt$' -and $ap.manifest.path -cmatch '^scripts/package-1[.]1[.]0/WindowsArm64SignedSecure223[A-Za-z0-9.-]*[.]json$') 'distinct signed SECURE223 paths required'
 }
}
$authoritySourcePaths=@{
 abi_map='crates/wang-aot/src/secure_stock_abi.txt';
 base_exports=$baseActual.exports.path;base_imports=$baseActual.imports.path;
 secure_exports='crates/wang-aot/src/win_arm64_signed_secure223_exports.txt'
}
foreach($k in @('abi_map','base_exports','base_imports','secure_exports','secure_imports')){
 $p=$authority[$k];Exact $p @('path','git','bytes','sha256');SafeRelative $p.path;Pin @{git=$p.git;bytes=$p.bytes;sha256=$p.sha256} $true 1048576
 if($k -ceq 'secure_imports'){Need ($p.path -cmatch '^scripts/package-1[.]1[.]0/WindowsArm64SignedSecure223[A-Za-z0-9.-]*Imports[.]txt$') 'distinct reviewed signed SECURE223 import map required'}
 else{Need ($p.path -ceq $authoritySourcePaths[$k]) 'exact signed ABI/import/export map path'}
 if($k -ceq 'base_exports' -or $k -ceq 'base_imports'){$known=if($k -ceq 'base_exports'){$baseActual.exports}else{$baseActual.imports};Need ($p.git -ceq $known.git -and (Same $p $known)) 'actual BASE214 signed map identity'}
}
$loweringPaths=@('crates/wang-aot/src/lib.rs','crates/wang-aot/src/h2_link.rs','crates/wang-aot/src/h3_link.rs')
Exact $authority.lowering $loweringPaths
foreach($p in $loweringPaths){Pin $authority.lowering[$p] $true 8388608}

foreach($key in @('stdout_hex','stderr_hex')){Need ($m.fallible_positive[$key] -is [string] -and $m.fallible_positive[$key] -cmatch '^(?:[0-9a-f]{2}){0,65536}$') 'positive expected raw output'}
IntRange $m.fallible_negative.exit 1 255;Need ($m.fallible_negative.diagnostic -is [string] -and $m.fallible_negative.diagnostic -cmatch '^E_[A-Z0-9_]{2,80}$') 'negative diagnostic identity'
$fixturePaths=@('examples/Hello.wang','tests/NativeArgs.wang','crates/wang-aot/tests/fixtures/WinArm64OwnedTaskChannel.wang','tests/fixtures/TlsRawFacadeGate.wang','tests/fixtures/TlsRawFacadePeer.py','crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang','crates/wang-h2-tls-runtime/tests/peer_gate.go','crates/wang-aot/tests/fixtures/H3NativeProbe.wang','tests/Ed25519Verify.test.wang','crates/wang-aot/tests/fixtures/H2HeaderEndProbe.wang','crates/wang-aot/tests/fixtures/H3DrainProbe.wang')
Exact $m.fixtures $fixturePaths;foreach($p in $fixturePaths){Pin $m.fixtures[$p] $true 1048576}
$base=(Get-Item -LiteralPath $env:RUNNER_TEMP -Force).FullName
Need ($env:GITHUB_RUN_ID -cmatch '^[0-9]+$' -and $env:GITHUB_RUN_ATTEMPT -cmatch '^[0-9]+$') 'owned run ID'
$root=Join-Path $base ('wang-winarm64-qualification-'+$env:GITHUB_RUN_ID+'-'+$env:GITHUB_RUN_ATTEMPT)
$proof=Join-Path $base ('wang-winarm64-qualification-proof-'+$env:GITHUB_RUN_ID+'-'+$env:GITHUB_RUN_ATTEMPT)
Need (!(Test-Path -LiteralPath $root) -and !(Test-Path -LiteralPath $proof)) 'fresh owned roots'
[IO.Directory]::CreateDirectory($root)|Out-Null;[IO.Directory]::CreateDirectory($proof)|Out-Null
$receipt=[ordered]@{format='wang-winarm64-package-qualification/1';status='failed';stage='authority';cleanup=$false;source_commit=$m.source_commit;source_tree=$m.source_tree;workflow_commit=$ExpectedWorkflow;qualification_run=$env:GITHUB_RUN_ID;qualification_attempt=$env:GITHUB_RUN_ATTEMPT;input_manifest_sha256=(Sha ([Text.Encoding]::UTF8.GetBytes($ManifestText)));provider_authority_git=$ApprovedProviderAuthorityGit;provider_authority_sha256=(Sha $authorityBytes);package_run=$m.package_run_id;package_attempt=$m.package_run_attempt;artifact=$m.aggregate_artifact_id;runner_arch=$env:RUNNER_ARCH;scope='native ARM64 read-only MSI File/Media tables and two selected CAB payloads; no complete CAB inventory, normal install, or compiler rebuild; selected actual only';cwang='0';commands=@();fixtures=[ordered]@{}}
function ApiJson([string]$path){return Json ((& gh api $path) -join [char]10)}
function SourceBytes([string]$path,$pin){
 SafeRelative $path;Pin $pin $true 2097152
 $apiPath="repos/$Repo/contents/"+$path+"?ref="+$m.source_commit
 if($path -ceq 'crates/wang-aot/assets/stock-windows-arm64-signed-secure223-NOTICES.txt'){
  Need ($pin.bytes -eq 924327 -and $pin.git -ceq '0d0302edc78ea565f8d5f7b1e7fadb6ece7c5c8a' -and $pin.sha256 -ceq 'd6b8e65cb4292ceb8d7c1e94553ea1295e9c7b48d33b2bfa905bf12c3fb7c665') 'exact large signed SECURE223 notice pin'
  # Actual contents API envelope is 1274900 bytes; only this exact notice
  # uses a 1.5 MiB envelope cap, still checked against its raw identity.
  $r=Json ((& gh api $apiPath) -join [char]10) 1572864
 }else{$r=ApiJson $apiPath}
 Need ($r.type -ceq 'file' -and $r.encoding -ceq 'base64' -and $r.sha -ceq $pin.git -and $r.size -eq $pin.bytes) ('source custody '+$path)
 [byte[]]$bytes=[Convert]::FromBase64String($r.content)
 Need ($bytes.Length -eq $pin.bytes -and (Sha $bytes) -ceq $pin.sha256 -and (GitBlob $bytes) -ceq $pin.git) ('source raw digest '+$path)
 $receipt.fixtures[$path]=[ordered]@{git=$pin.git;bytes=$pin.bytes;sha256=$pin.sha256}
 return ,$bytes
}
function SourceFile([string]$source,[string]$leaf,$pin){
 SafeRelative $leaf;Need (!$leaf.Contains('/')) 'fixture leaf'
 $dest=Join-Path $root $leaf;Need (!(Test-Path -LiteralPath $dest)) 'fixture destination collision'
 [IO.File]::WriteAllBytes($dest,(SourceBytes $source $pin));return $dest
}
function SourceIdentity([string]$path,[string]$git){
 SafeRelative $path;Oid $git
 $o=ApiJson ("repos/$Repo/contents/"+$path+"?ref="+$m.source_commit)
 Need ($o.type -ceq 'file' -and $o.encoding -ceq 'base64' -and $o.sha -ceq $git -and $o.size -gt 0 -and $o.size -le 1048576) 'frozen source identity'
 [byte[]]$bytes=[Convert]::FromBase64String($o.content);Need ($bytes.Length -eq $o.size -and (GitBlob $bytes) -ceq $git) 'frozen raw Git identity';return ,$bytes
}
function SourceTreePin([string]$path,$pin,[string[]]$modes=@('100644','100755')){
 SafeRelative $path;Pin @{bytes=$pin.bytes;sha256=$pin.sha256;git=$pin.git} $true 536870912
 $tree=$m.source_tree;$components=$path.Split('/')
 for($i=0;$i -lt $components.Count;$i++){
  $t=ApiJson "repos/$Repo/git/trees/$tree";Need ($t.sha -ceq $tree -and !$t.truncated) 'exact nonrecursive source tree'
  $rows=@($t.tree|Where-Object {$_.path -ceq $components[$i]})
  Need ($rows.Count -eq 1) 'unique source tree path'
  $r=$rows[0]
  if($i -lt $components.Count-1){Need ($r.type -ceq 'tree' -and $r.mode -ceq '040000') 'source tree intermediate';Oid $r.sha;$tree=$r.sha}
  else{Need ($r.type -ceq 'blob' -and $r.mode -cin $modes -and $r.sha -ceq $pin.git -and $r.size -eq $pin.bytes) ('exact approved source blob '+$path);return [ordered]@{git=$r.sha;bytes=$r.size;mode=$r.mode;approved_sha256=$pin.sha256;scope='Git tree identity + independent reviewed SHA; binary/raw source not downloaded here'}}
 }
}
function LinesCanonical([byte[]]$raw,[string]$label){
 $t=Decode $raw;Need (!$t.Contains([char]13) -and $t.EndsWith([string][char]10)) ('canonical LF map '+$label)
 $rows=@($t.Substring(0,$t.Length-1).Split([char]10));$seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
 foreach($row in $rows){Need ($row.Length -gt 0 -and $seen.Add($row)) ('unique nonempty map '+$label)}
 return ,$rows
}
function ApprovedSourceMap($row){
 return ,(SourceBytes $row.path @{bytes=$row.bytes;sha256=$row.sha256;git=$row.git})
}
function VerifyProviderAuthority {
 $proofProvider=[ordered]@{}
 $abi=ApprovedSourceMap $authority.abi_map
 $abiLines=LinesCanonical $abi 'secure ABI'
 $abiExpected=@('wang_crypto_verify_ed25519 3 i64 i64','wang_h2_event_v2 7 i64 i64','wang_h2_op 7 i64 i64','wang_h2_op_https 1 i64 i64','wang_h3_drain_op 7 i64 i64','wang_h3_op 7 i64 i64','wang_tls_h2_config 3 i64 i64','wang_tls_op 5 i64 i64','wang_tls_raw_config 1 i64 i64')
 Need (($abiLines -join [char]10) -ceq ($abiExpected -join [char]10)) 'exact nine signed ABI rows'
 $abiNames=@($abiExpected|ForEach-Object {$_.Split(' ')[0]})
 $maps=[ordered]@{}
 foreach($k in @('base_exports','base_imports','secure_exports','secure_imports')){$maps[$k]=LinesCanonical (ApprovedSourceMap $authority[$k]) $k}
 Need ($maps.base_exports.Count -eq 214 -and $maps.secure_exports.Count -eq 223 -and $maps.base_imports.Count -eq $authority.base.import_count -and $maps.secure_imports.Count -eq $authority.secure.import_count) 'reviewed exact export/import counts'
 foreach($n in $maps.base_exports){Need ($n -cin $maps.secure_exports) 'base export absent from secure'}
 $extra=@($maps.secure_exports|Where-Object {$_ -cnotin $maps.base_exports})
 Need ($extra.Count -eq 9) 'secure export exact difference';foreach($n in $abiNames){Need ($n -cin $extra) 'secure export outside exact ABI'}
 foreach($role in @('base','secure')){
  $ap=$authority[$role];$r=Json (Decode (ApprovedSourceMap $ap.receipt)) 2097152
  Exact $r @($ap.receipt_keys)
  $binding=$ap.receipt_bindings
  Need ($r.format -ceq $ap.receipt_format -and $r[$binding.custody] -is [bool] -and $r[$binding.custody] -eq $true -and $r[$binding.actual_tests] -eq 0 -and $r[$binding.actual_executed] -eq 0) 'approved signed structural-only materialization receipt'
  $compact=$r[$binding.compact];Pin $compact;Need (Same $compact $ap.asset) 'signed compact asset custody identity'
  $imports=$r[$binding.imports];Need ($imports -is [Collections.IDictionary] -and $imports.git -ceq $authority[$role+'_imports'].git -and $imports.count -eq $ap.import_count -and (Same $imports $authority[$role+'_imports'])) 'signed exact import map custody'
  $manifest=$r[$binding.manifest];$notice=$r[$binding.notice]
  if($role -ceq 'secure'){Pin $manifest $true;Need ($manifest.git -ceq $ap.manifest.git) 'signed SECURE223 manifest exact Git custody'}
  else{Pin $manifest}
  Pin $notice
  Need ((Same $manifest $ap.manifest) -and (Same $notice $ap.notice)) 'signed manifest/notice custody identities'
  $null=ApprovedSourceMap $ap.manifest;$null=ApprovedSourceMap $ap.notice
  if($role -ceq 'base'){
   Need ($r.scope -ceq 'compact-only candidate custody; no PE execution, Windows runtime qualification or release' -and $r.actual_normal_builds -eq 1 -and $r.actual_shadow_links -eq 0 -and $r.commit -ceq '7b31b60cc4840557681f48a74489c24d18dfaefd' -and $r.prior_repeat.run -eq 53082251044 -and $r.prior_repeat.artifact -eq 18377943751) 'exact actual BASE214 structural materialization receipt'
  }
  $identity=SourceTreePin $ap.asset.path $ap.asset @($ap.asset.mode)
  $proofProvider[$role]=[ordered]@{profile=$ap.profile;receipt_format=$ap.receipt_format;receipt=$ap.receipt;asset=$identity;manifest=$ap.manifest;notice=$ap.notice;export_count=$ap.export_count;import_count=$ap.import_count;maps=[ordered]@{exports=$authority[$role+'_exports'];imports=$authority[$role+'_imports']};scope='approved additive signed materialization custody, no executing provider PE directly'}
 }
 $loweringProof=[ordered]@{}
 foreach($p in $loweringPaths){$loweringProof[$p]=SourceTreePin $p $authority.lowering[$p]}
 $h2=Decode (SourceBytes 'crates/wang-aot/src/h2_link.rs' $authority.lowering['crates/wang-aot/src/h2_link.rs'])
 $h3=Decode (SourceBytes 'crates/wang-aot/src/h3_link.rs' $authority.lowering['crates/wang-aot/src/h3_link.rs'])
 Need ($h2.Contains('"Net.H2NextEventWithEnd" => (15,',[StringComparison]::Ordinal) -and $h2.Contains('"Net.H2NextEvent" => (7,',[StringComparison]::Ordinal) -and $h3.Contains('"Net.H3BeginDrain" => (14,',[StringComparison]::Ordinal) -and $h3.Contains('"Net.H3NextEvent" => (5,',[StringComparison]::Ordinal)) 'exact reviewed semantic mapping anchors'
 $receipt.provider_profiles=$proofProvider;$receipt.secure_abi=[ordered]@{map=$authority.abi_map;rows=$abiExpected;source_lowering=$loweringProof;scope='reviewed source/lowering and exact provider export map; semantic fixture coverage, not direct call instrumentation'}
}
function NewChildEnv([hashtable]$extra=@{}){
 $e=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::OrdinalIgnoreCase)
 $e['SystemRoot']=$env:SystemRoot;$e['WINDIR']=$env:SystemRoot;$e['PATH']='';$e['CWANG']='0';$e['WANG_SANDBOX']=$root
 foreach($n in @('TEMP','TMP','HOME','USERPROFILE','LOCALAPPDATA','APPDATA','WANG_CACHE_DIR','WANG_HOME')){$e[$n]=Join-Path $root 'home'}
 foreach($k in $extra.Keys){Need ($k -cin @('GOTOOLCHAIN','GOOS','GOARCH','CGO_ENABLED','GOPROXY','GOSUMDB','GOCACHE','GOPATH','GOROOT','GOENV')) 'extra child environment';$e[$k]=$extra[$k]}
 return ,$e
}
function LogicalArg([string]$arg){return $arg.Replace($root,'<owned-root>')}
function Record($child,[string]$label,[string]$exe,[string[]]$argv){
 $o=$child.Stdout;$e=$child.Stderr
 $receipt.commands+=@([ordered]@{label=$label;exe=[IO.Path]::GetFileName($exe);argv=@($argv|ForEach-Object {LogicalArg $_});exit=$child.ExitCode;process_machine=('{0:x4}' -f $child.ProcessMachine);native_machine=('{0:x4}' -f $child.NativeMachine);stdout_hex=(Hex $o);stderr_hex=(Hex $e);stdout_sha256=(Sha $o);stderr_sha256=(Sha $e)})
 return [ordered]@{stdout=$o;stderr=$e;exit=$child.ExitCode}
}
function Run([string]$label,[string]$exe,[string[]]$argv,[int]$seconds,[int]$expected=0,[hashtable]$extra=@{},[bool]$native=$true){
 $child=$null;$r=$null;try{
  $child=[WangOwnedChild]::Start($exe,$argv,$root,(NewChildEnv $extra),$native)
  $child.Finish($seconds*1000);$r=Record $child $label $exe $argv
  Need ($r.exit -eq $expected) ('unexpected exit: '+$label)
  return $r
 }catch{if($null -ne $child -and $null -eq $r){$receipt.commands+=@([ordered]@{label=$label;exe=[IO.Path]::GetFileName($exe);argv=@($argv|ForEach-Object {LogicalArg $_});exit=$null;status='aborted';stdout_hex=(Hex $child.Stdout);stderr_hex=(Hex $child.Stderr);stdout_sha256=(Sha $child.Stdout);stderr_sha256=(Sha $child.Stderr)})};throw}
 finally{if($null -ne $child){$child.Dispose()}}
}
function ExpectText($r,[string[]]$lines){Need ((Logical $r.stdout) -ceq (Lines $lines) -and $r.stderr.Length -eq 0) 'exact stdout/stderr marker'}
function Build([string]$label,[string]$source,[string]$wang){
 $dest=Join-Path $root ($label+'-out');Need (!(Test-Path -LiteralPath $dest)) 'fresh native output'
 $null=Run ($label+'-build') $wang @('build-bin',$source,'--backend','native','--target','windows-arm64','--no-plugins','-o',$dest) 90
 $exes=@(Get-ChildItem -LiteralPath $dest -File -Force -Filter '*.exe');Need ($exes.Count -eq 1) 'one native executable'
 $pack=Json ([IO.File]::ReadAllText((Join-Path $dest 'wang.pack.json')));Need ($pack.target -ceq 'bin-aot') 'native pack identity'
 $exe=$exes[0].FullName;$receipt.native[$label]=[ordered]@{file=(Info $exe);pe=(Pe $exe $false)}
 return $exe
}
try {
 [IO.Directory]::CreateDirectory((Join-Path $root 'home'))|Out-Null
 $receipt.stage='artifact'
 $repoMeta=ApiJson "repos/$Repo";Need ($repoMeta.id -eq $RepoId -and !$repoMeta.private -and $repoMeta.default_branch -ceq 'main') 'canonical repository'
 $c=ApiJson "repos/$Repo/git/commits/$($m.source_commit)";Need ($c.sha -ceq $m.source_commit -and $c.tree.sha -ceq $m.source_tree) 'package source tree'
 $null=SourceIdentity '.github/workflows/package-1.1.0.yml' $m.package_workflow_git
 $policy=Json (Decode (SourceIdentity 'scripts/package-1.1.0/TargetPolicy.json' $m.policy_git))
 Need ($policy.format -ceq 'wang-desktop-package-policy/1' -and $policy.version -ceq '1.1.0' -and $policy.approved -eq $true -and $policy.approved_targets -ccontains $Target -and $policy.provider_closure.git_map_sha256 -ceq $m.provider_closure_sha256 -and $policy.targets[$Target].asset_pins -ceq $m.provider_closure_sha256 -and $policy.targets[$Target].runner -ceq 'windows-11-arm' -and $policy.targets[$Target].arch -ceq 'ARM64') 'approved ARM provider closure'
 VerifyProviderAuthority
 $run=ApiJson "repos/$Repo/actions/runs/$($m.package_run_id)"
 Need ($run.id -eq $m.package_run_id -and $run.head_sha -ceq $m.source_commit -and $run.event -ceq 'workflow_dispatch' -and $run.conclusion -ceq 'success' -and $run.run_attempt -eq $m.package_run_attempt -and $run.repository.id -eq $RepoId -and $run.head_repository.id -eq $RepoId -and $run.path -ceq '.github/workflows/package-1.1.0.yml') 'package run identity'
 $u="repos/$Repo/actions/artifacts/$($m.aggregate_artifact_id)";$a=ApiJson $u
 Need ($a.id -eq $m.aggregate_artifact_id -and !$a.expired -and $a.name -ceq ('wang-desktop-packages-attempt-'+$m.package_run_attempt) -and $a.size_in_bytes -eq $m.aggregate_bytes -and $a.digest -ceq ('sha256:'+$m.aggregate_sha256) -and $a.workflow_run.id -eq $m.package_run_id -and $a.workflow_run.head_sha -ceq $m.source_commit -and $a.workflow_run.repository_id -eq $RepoId) 'aggregate artifact identity'
 $zip=Join-Path $root 'aggregate.zip';& gh api "$u/zip" > $zip
 $receipt.aggregate=Info $zip;Need (Same $receipt.aggregate @{bytes=$m.aggregate_bytes;sha256=$m.aggregate_sha256}) 'aggregate raw digest'
 $msi="wang-1.1.0-$Target.msi";$rn="wang-1.1.0-$Target.receipt.json";$sn="wang-1.1.0-$Target.SHA256SUMS";$names=@($msi,$rn,$sn,'install.sh','install.ps1','LICENSE','scope-summary.json')
 $z=[IO.Compression.ZipFile]::OpenRead($zip);$seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal);[long]$total=0
 try{Need ($z.Entries.Count -eq 7) 'seven aggregate leaves';foreach($entry in $z.Entries){$n=$entry.FullName;$total+=$entry.Length
  Need ($n -cin $names -and $seen.Add($n) -and $entry.Length -gt 0 -and $total -le 536870912 -and (($entry.ExternalAttributes -shr 16 -band 0xF000) -in @(0,0x8000))) 'archive leaf bounds'
  [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,(Join-Path $root $n),$false)
 }}finally{$z.Dispose()}
 $r=Json ([IO.File]::ReadAllText((Join-Path $root $rn)));$scope=Json ([IO.File]::ReadAllText((Join-Path $root 'scope-summary.json')))
 Exact $r @('format','source_commit','source_tree','freeze_sha256','run_id','run_attempt','version','target','runner','build_host','cwang','wasm','linker','build_args','build_exit','package_exit','payload','archive','functional_validation','installed_validation','sdk','binary_identity','selected_targets')
 Need ($r.format -ceq 'wang-desktop-package/1' -and $r.source_commit -ceq $m.source_commit -and $r.source_tree -ceq $m.source_tree -and $r.freeze_sha256 -ceq $m.freeze_sha256 -and $r.run_id -eq "$($m.package_run_id)" -and $r.run_attempt -eq $m.package_run_attempt -and $r.version -ceq '1.1.0' -and $r.target -ceq $Target -and $r.runner -ceq 'windows-11-arm' -and $r.cwang -ceq '0' -and $r.build_exit -eq 0 -and $r.package_exit -eq 0 -and $r.functional_validation -ceq 'not_run_in_packaging' -and $r.installed_validation -ceq 'not_run_in_packaging' -and $r.build_host.os -ceq 'Windows' -and $r.build_host.runner_arch -ceq 'ARM64' -and 'host: aarch64-pc-windows-msvc' -cin $r.build_host.rustc -and 'release: 1.97.0' -cin $r.build_host.rustc -and 'commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3' -cin $r.build_host.rustc -and $r.selected_targets.Count -eq 1 -and $r.selected_targets[0] -ceq $Target -and $null -eq $r.sdk -and $null -eq $r.linker -and $r.binary_identity.Count -eq 0) 'package receipt'
 $expectedBuildArgs=@('rustup','run','1.97.0-aarch64-pc-windows-msvc','cargo','build','--locked','--release','-p','wang-cli','-p','wang-host','--target',$Target,'-j2')
 Need (($r.build_args -join [char]0) -ceq ($expectedBuildArgs -join [char]0)) 'package build exact arguments'
 Need ($scope.format -ceq 'wang-desktop-packages-scoped/1' -and $scope.source_commit -ceq $m.source_commit -and $scope.source_tree -ceq $m.source_tree -and $scope.freeze_sha256 -ceq $m.freeze_sha256 -and $scope.run_id -eq "$($m.package_run_id)" -and $scope.run_attempt -eq $m.package_run_attempt -and $scope.selected_targets.Count -eq 1 -and $scope.selected_targets[0] -ceq $Target -and $scope.package_builds -eq 1 -and $scope.all_five_package_custody_complete -eq $false -and $scope.required_desktop_sdk_builds -eq 0 -and $scope.targets.Count -eq 1 -and $scope.target_status.Count -eq 1 -and $scope.target_status[0].package_state -ceq 'package_custody_verified' -and $scope.target_status[0].status_receipt.package_outcome -ceq 'success' -and $scope.target_status[0].status_receipt.upload_outcome -ceq 'success' -and $scope.target_status[0].status_receipt.job_status -ceq 'success' -and $scope.assets.Count -eq 6 -and $scope.functional_validation -ceq 'separate_receipts_not_run_here') 'collector exact ARM scope'
 Need ((ConvertTo-Json $scope.targets[0] -Depth 32 -Compress) -ceq (ConvertTo-Json $r -Depth 32 -Compress) -and (ConvertTo-Json $scope.wasm -Depth 32 -Compress) -ceq (ConvertTo-Json $r.wasm -Depth 32 -Compress)) 'receipt/collector exact data'
 $hashes=[ordered]@{};foreach($n in $names){$hashes[$n]=Info (Join-Path $root $n);if($n -cne 'scope-summary.json'){Need (Same $hashes[$n] $scope.assets[$n]) ('collected hash '+$n)}};$receipt.assets=$hashes
 [string[]]$sumNames=@($names|Where-Object {$_ -cne $sn -and $_ -cne 'scope-summary.json'});[Array]::Sort($sumNames,[StringComparer]::Ordinal)
 $expected=(($sumNames|ForEach-Object {$hashes[$_].sha256+'  '+$_}) -join [char]10)+[char]10
 Need ((Hex ([IO.File]::ReadAllBytes((Join-Path $root $sn)))) -ceq (Hex ([Text.Encoding]::ASCII.GetBytes($expected)))) 'canonical raw LF sums'
 Need ($r.archive.name -ceq $msi -and (Same $r.archive $hashes[$msi]) -and (Same $hashes[$msi] $m.msi)) 'MSI receipt'
 Exact $r.payload @('wang.exe','wang_host.dll');foreach($n in $m.payload.Keys){Need (Same $r.payload[$n] $m.payload[$n]) 'receipt-pinned payload'}
 $receipt.stage='msi-readonly'
 Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class ReadOnlyWangMsi {
 [DllImport("msi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint MsiOpenDatabaseW(string path,IntPtr persist,out uint db);
 [DllImport("msi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint MsiDatabaseOpenViewW(uint db,string sql,out uint view);
 [DllImport("msi.dll",ExactSpelling=true)] static extern uint MsiViewExecute(uint view,uint record);
 [DllImport("msi.dll",ExactSpelling=true)] static extern uint MsiViewFetch(uint view,out uint record);
 [DllImport("msi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint MsiRecordGetStringW(uint rec,uint field,StringBuilder text,ref uint chars);
 [DllImport("msi.dll",ExactSpelling=true)] static extern int MsiRecordGetInteger(uint rec,uint field);
 [DllImport("msi.dll",ExactSpelling=true)] static extern uint MsiRecordReadStream(uint rec,uint field,byte[] data,ref uint bytes);
 [DllImport("msi.dll",ExactSpelling=true)] static extern uint MsiCloseHandle(uint handle);
 [DllImport("msi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint MsiGetSummaryInformationW(uint db,string path,uint updateCount,out uint summary);
 [DllImport("msi.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint MsiSummaryInfoGetPropertyW(uint summary,uint property,out uint type,out int number,out System.Runtime.InteropServices.ComTypes.FILETIME time,StringBuilder text,ref uint chars);
 public static string ReadTemplate(string msi){
  uint db=0,summary=0;Ok(MsiOpenDatabaseW(msi,IntPtr.Zero,out db),"open MSI READONLY");try{Ok(MsiGetSummaryInformationW(db,null,0,out summary),"MSI summary READONLY");uint type,chars=1024;int number;System.Runtime.InteropServices.ComTypes.FILETIME time;var text=new StringBuilder(1024);
   Ok(MsiSummaryInfoGetPropertyW(summary,7,out type,out number,out time,text,ref chars),"MSI template");Need(type==30||type==31,"MSI template type");return text.ToString();
  }finally{if(summary!=0)MsiCloseHandle(summary);MsiCloseHandle(db);}
 }
 static void Need(bool pass,string reason){if(!pass)throw new InvalidDataException(reason);}
 static void Ok(uint status,string reason){Need(status==0,reason+" status "+status);}
 static string Str(uint rec,uint field){uint cap=1024;var b=new StringBuilder(1024);Ok(MsiRecordGetStringW(rec,field,b,ref cap),"MSI field");return b.ToString();}
 static void Query(uint db,string sql,Action<uint> row){uint view=0;Ok(MsiDatabaseOpenViewW(db,sql,out view),"MSI read-only view");try{Ok(MsiViewExecute(view,0),"MSI read-only query");for(int i=0;;i++){uint record;uint status=MsiViewFetch(view,out record);if(status==259)break;Ok(status,"MSI fetch");try{Need(i<8,"MSI table extent");row(record);}finally{MsiCloseHandle(record);}}}finally{MsiCloseHandle(view);}}
 public static long ExtractCabinet(string msi,string cabinet,int exeBytes,int hostBytes,long cabinetCap){
  uint db=0;Ok(MsiOpenDatabaseW(msi,IntPtr.Zero,out db),"open MSI READONLY");try{
   var files=new Dictionary<string,int>(StringComparer.Ordinal);var seq=new HashSet<int>();
   Query(db,"SELECT `File`, `FileSize`, `Sequence` FROM `File`",r=>{var n=Str(r,1);Need(n=="WangExeFile"||n=="WangHostFile","unexpected MSI file");files.Add(n,MsiRecordGetInteger(r,2));Need(seq.Add(MsiRecordGetInteger(r,3)),"duplicate MSI sequence");});
   Need(files.Count==2&&files["WangExeFile"]==exeBytes&&files["WangHostFile"]==hostBytes&&seq.SetEquals(new[]{1,2}),"MSI payload inventory");
   string name=null;
   Query(db,"SELECT `Cabinet`, `LastSequence` FROM `Media`",r=>{Need(name==null&&MsiRecordGetInteger(r,2)==2,"MSI media extent");var v=Str(r,1);Need(v.Length>1&&v.Length<=129&&v[0]=='#',"not embedded cabinet");name=v.Substring(1);foreach(char c in name)Need((c>='a'&&c<='z')||(c>='A'&&c<='Z')||(c>='0'&&c<='9')||c=='.'||c=='_'||c=='-',"unreviewed cabinet name");Need(name!="."&&name!="..","unsafe cabinet name");});
   Need(name!=null,"missing media");
   long total=0;int count=0;
   Query(db,"SELECT `Data` FROM `_Streams` WHERE `Name` = '"+name+"'",r=>{
     Need(++count==1,"duplicate embedded cabinet");using(var f=new FileStream(cabinet,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
       byte[] b=new byte[65536];while(true){uint len=(uint)b.Length;Ok(MsiRecordReadStream(r,1,b,ref len),"MSI stream");if(len==0)break;total+=len;Need(total<=cabinetCap,"cabinet bound");f.Write(b,0,(int)len);}
     }
   });Need(count==1&&total>0,"missing cabinet");return total;
  }finally{MsiCloseHandle(db);}
 }
}
'@
 Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Win32.SafeHandles;
public sealed class WangOwnedChild : IDisposable {
 [StructLayout(LayoutKind.Sequential)] struct SA {public int nLength;public IntPtr lpSecurityDescriptor;[MarshalAs(UnmanagedType.Bool)]public bool bInheritHandle;}
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct SI {
  public int cb;public IntPtr reserved,desktop,title;public uint x,y,xSize,ySize,xChars,yChars,fill,flags;public ushort show,reserved2;public IntPtr reservedBytes,stdin,stdout,stderr;
 }
 [StructLayout(LayoutKind.Sequential)] struct SIEX {public SI startup;public IntPtr attributes;}
 [StructLayout(LayoutKind.Sequential)] struct PI {public IntPtr process,thread;public uint pid,tid;}
 [StructLayout(LayoutKind.Sequential)] struct BASIC {public long perProcessTime,perJobTime;public uint flags;public UIntPtr min,max;public uint active;public UIntPtr affinity;public uint priority,scheduling;}
 [StructLayout(LayoutKind.Sequential)] struct IO {public ulong readOps,writeOps,otherOps,readBytes,writeBytes,otherBytes;}
 [StructLayout(LayoutKind.Sequential)] struct EXT {public BASIC basic;public IO io;public UIntPtr processMem,jobMem,peakProcessMem,peakJobMem;}
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool CreatePipe(out IntPtr read,out IntPtr write,ref SA attributes,uint size);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetHandleInformation(IntPtr handle,uint mask,uint flags);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateJobObjectW(IntPtr security,string name);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetInformationJobObject(IntPtr job,int kind,ref EXT info,uint size);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr job,IntPtr process);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool TerminateJobObject(IntPtr job,uint code);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool InitializeProcThreadAttributeList(IntPtr list,int count,uint flags,ref IntPtr size);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool UpdateProcThreadAttribute(IntPtr list,uint flags,IntPtr attribute,IntPtr value,IntPtr size,IntPtr previous,IntPtr returned);
 [DllImport("kernel32.dll")] static extern void DeleteProcThreadAttributeList(IntPtr list);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string app,StringBuilder command,IntPtr psec,IntPtr tsec,[MarshalAs(UnmanagedType.Bool)]bool inherit,uint flags,IntPtr env,string cwd,ref SIEX startup,out PI process);
 [DllImport("kernel32.dll",SetLastError=true)] static extern uint ResumeThread(IntPtr thread);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool IsWow64Process2(IntPtr process,out ushort processMachine,out ushort nativeMachine);
 [DllImport("kernel32.dll",SetLastError=true)] static extern uint WaitForSingleObject(IntPtr handle,uint ms);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetExitCodeProcess(IntPtr handle,out uint code);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool TerminateProcess(IntPtr process,uint code);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool CloseHandle(IntPtr handle);
 static void Need(bool ok,string why){if(!ok)throw new InvalidOperationException(why+" (Win32 "+Marshal.GetLastWin32Error()+")");}
 static void Close(ref IntPtr x){if(x!=IntPtr.Zero){CloseHandle(x);x=IntPtr.Zero;}}
 static string Quote(string s){
  if(s.Length>0&&s.IndexOfAny(new[]{' ','\t','"'})<0)return s;
  var b=new StringBuilder("\"");int slash=0;
  foreach(char c in s){if(c=='\\'){slash++;continue;}if(c=='"'){b.Append('\\',slash*2+1);b.Append('"');}else{b.Append('\\',slash);b.Append(c);}slash=0;}
  b.Append('\\',slash*2);b.Append('"');return b.ToString();
 }
 const uint CAP=65536;
 IntPtr job,process;FileStream output,error;
 readonly MemoryStream stdout=new MemoryStream(),stderr=new MemoryStream();
 readonly object outLock=new object(),errLock=new object();
 Task outTask,errTask;volatile bool overflow;bool disposed;
 public ushort ProcessMachine{get;private set;} public ushort NativeMachine{get;private set;}
 public uint ExitCode{get;private set;} public byte[] Stdout{get{lock(outLock)return stdout.ToArray();}} public byte[] Stderr{get{lock(errLock)return stderr.ToArray();}}
 WangOwnedChild(){}
 public static WangOwnedChild Start(string exe,string[] argv,string cwd,IDictionary<string,string> env,bool requireNative){
  var child=new WangOwnedChild();IntPtr or=IntPtr.Zero,ow=IntPtr.Zero,er=IntPtr.Zero,ew=IntPtr.Zero,ir=IntPtr.Zero,iw=IntPtr.Zero,block=IntPtr.Zero,attrs=IntPtr.Zero,handles=IntPtr.Zero;bool attrsReady=false;PI pi=new PI();
  try{
   var sa=new SA{nLength=Marshal.SizeOf(typeof(SA)),bInheritHandle=true};
   Need(CreatePipe(out or,out ow,ref sa,0)&&CreatePipe(out er,out ew,ref sa,0)&&CreatePipe(out ir,out iw,ref sa,0),"owned child pipes");
   Need(SetHandleInformation(or,1,0)&&SetHandleInformation(er,1,0)&&SetHandleInformation(iw,1,0),"private parent pipe handles");
   child.job=CreateJobObjectW(IntPtr.Zero,null);Need(child.job!=IntPtr.Zero,"owned job");
   var ext=new EXT();ext.basic.flags=0x2000;Need(SetInformationJobObject(child.job,9,ref ext,(uint)Marshal.SizeOf(typeof(EXT))),"job kill-on-close");
   var command=new StringBuilder(Quote(exe));foreach(var arg in argv){command.Append(' ').Append(Quote(arg));}
   var ordered=new SortedDictionary<string,string>(env,StringComparer.OrdinalIgnoreCase);var e=new StringBuilder();foreach(var pair in ordered){Need(pair.Key.IndexOf('=')<0&&pair.Key.IndexOf('\0')<0&&pair.Value.IndexOf('\0')<0,"environment key/value");e.Append(pair.Key).Append('=').Append(pair.Value).Append('\0');}e.Append('\0');
   block=Marshal.StringToHGlobalUni(e.ToString());
   IntPtr attrSize=IntPtr.Zero;InitializeProcThreadAttributeList(IntPtr.Zero,1,0,ref attrSize);Need(attrSize.ToInt64()>0&&attrSize.ToInt64()<=65536,"attribute extent");
   attrs=Marshal.AllocHGlobal(attrSize);Need(InitializeProcThreadAttributeList(attrs,1,0,ref attrSize),"handle-list attributes");attrsReady=true;
   handles=Marshal.AllocHGlobal(IntPtr.Size*3);Marshal.Copy(new[]{ir,ow,ew},0,handles,3);
   Need(UpdateProcThreadAttribute(attrs,0,new IntPtr(0x00020002),handles,new IntPtr(IntPtr.Size*3),IntPtr.Zero,IntPtr.Zero),"exact inherited pipes");
   var si=new SIEX{startup=new SI{cb=Marshal.SizeOf(typeof(SIEX)),flags=0x100,stdin=ir,stdout=ow,stderr=ew},attributes=attrs};
   Need(CreateProcessW(exe,command,IntPtr.Zero,IntPtr.Zero,true,0x08080404,block,cwd,ref si,out pi),"create suspended child");
   child.process=pi.process;pi.process=IntPtr.Zero;
   Need(AssignProcessToJobObject(child.job,child.process),"assign suspended child to job");
   ushort pm,nm;Need(IsWow64Process2(child.process,out pm,out nm),"actual child ISA");child.ProcessMachine=pm;child.NativeMachine=nm;
   if(requireNative)Need(pm==0&&nm==0xaa64,"child must be native ARM64");
   Close(ref ow);Close(ref ew);Close(ref ir);Close(ref iw);
   child.output=new FileStream(new SafeFileHandle(or,true),FileAccess.Read,4096,false);or=IntPtr.Zero;
   child.error=new FileStream(new SafeFileHandle(er,true),FileAccess.Read,4096,false);er=IntPtr.Zero;
   child.outTask=Task.Run(()=>child.Drain(child.output,child.stdout,child.outLock));
   child.errTask=Task.Run(()=>child.Drain(child.error,child.stderr,child.errLock));
   Need(ResumeThread(pi.thread)==1,"resume exact suspended child");Close(ref pi.thread);return child;
  }catch{if(child.process!=IntPtr.Zero)TerminateProcess(child.process,125);child.Dispose();throw;}
  finally{Close(ref pi.thread);Close(ref pi.process);Close(ref or);Close(ref ow);Close(ref er);Close(ref ew);Close(ref ir);Close(ref iw);if(attrsReady)DeleteProcThreadAttributeList(attrs);if(attrs!=IntPtr.Zero)Marshal.FreeHGlobal(attrs);if(handles!=IntPtr.Zero)Marshal.FreeHGlobal(handles);if(block!=IntPtr.Zero)Marshal.FreeHGlobal(block);}
 }
 void Drain(Stream stream,MemoryStream memory,object gate){
  var b=new byte[4096];try{while(true){int n=stream.Read(b,0,b.Length);if(n==0)break;lock(gate){if(memory.Length+n>CAP){overflow=true;TerminateJobObject(job,125);return;}memory.Write(b,0,n);}}}catch(ObjectDisposedException){if(!disposed)throw;}
 }
 public string ReadyLine(int ms){
  var stop=DateTime.UtcNow.AddMilliseconds(ms);
  while(DateTime.UtcNow<stop){Need(!overflow,"child output bound");var bytes=Stdout;int end=Array.IndexOf(bytes,(byte)10);if(end>=0)return new UTF8Encoding(false,true).GetString(bytes,0,end).TrimEnd('\r');Need(WaitForSingleObject(process,0)!=0,"child exited before ready");Thread.Sleep(10);}
  throw new TimeoutException("owned child readiness timeout");
 }
 public void Finish(int ms){
  var stop=DateTime.UtcNow.AddMilliseconds(ms);
  while(DateTime.UtcNow<stop){Need(!overflow,"child output bound");uint wait=WaitForSingleObject(process,25);Need(wait==0||wait==258,"child wait");if(wait==0&&outTask.IsCompleted&&errTask.IsCompleted){outTask.GetAwaiter().GetResult();errTask.GetAwaiter().GetResult();Need(!overflow,"final child output bound");uint code;Need(GetExitCodeProcess(process,out code),"child exit");ExitCode=code;return;}}
  TerminateJobObject(job,125);throw new TimeoutException("owned child deadline");
 }
 public void Dispose(){
  if(disposed)return;disposed=true;
  if(job!=IntPtr.Zero){TerminateJobObject(job,125);Close(ref job);}
  bool retired=true;if(process!=IntPtr.Zero){retired=WaitForSingleObject(process,5000)==0;Close(ref process);}
  if(output!=null)output.Dispose();if(error!=null)error.Dispose();
  try{if(outTask!=null&&errTask!=null)retired=Task.WaitAll(new[]{outTask,errTask},5000)&&retired;}catch{retired=false;}
  stdout.Dispose();stderr.Dispose();if(!retired)throw new InvalidOperationException("owned child retirement incomplete");
 }
}
'@
 $cab=Join-Path $root 'payload.cab';$template=[ReadOnlyWangMsi]::ReadTemplate((Join-Path $root $msi))
 Need ($template -cmatch '^Arm64;[0-9]+(?:,[0-9]+)*$') 'MSI ARM64 template';$receipt.msi_template=$template
 $receipt.cabinet_bytes=[ReadOnlyWangMsi]::ExtractCabinet((Join-Path $root $msi),$cab,[int]$m.payload['wang.exe'].bytes,[int]$m.payload['wang_host.dll'].bytes,[long]$m.msi.bytes)
 $bin=Join-Path $root 'bin';[IO.Directory]::CreateDirectory($bin)|Out-Null;$expand=Join-Path $env:SystemRoot 'System32\expand.exe'
 $null=Run 'expand-cli' $expand @('-F:WangExeFile',$cab,$bin) 30
 $null=Run 'expand-host' $expand @('-F:WangHostFile',$cab,$bin) 30
 Need (@(Get-ChildItem -LiteralPath $bin -Force).Count -eq 2) 'selected two CAB extracted payloads'
 Move-Item -LiteralPath (Join-Path $bin 'WangExeFile') -Destination (Join-Path $bin 'wang.exe');Move-Item -LiteralPath (Join-Path $bin 'WangHostFile') -Destination (Join-Path $bin 'wang_host.dll')
 $receipt.payload=[ordered]@{};foreach($n in $m.payload.Keys){$p=Join-Path $bin $n;$i=Info $p;Need (Same $i $m.payload[$n]) ('payload hash '+$n);$receipt.payload[$n]=[ordered]@{file=$i;pe=(Pe $p ($n -ceq 'wang_host.dll'))}}
 $wang=Join-Path $bin 'wang.exe';$receipt.native=[ordered]@{}
 $receipt.stage='native-start'
 if(!$ObserveGeneratedPe){
 ExpectText (Run 'version' $wang @('--version') 15) @('wang 1.1.0')
 $targetResult=Run 'targets' $wang @('targets','--json') 15;Need ($targetResult.stderr.Length -eq 0) 'targets stderr';$t=Json (Decode $targetResult.stdout);$w=@($t.native|Where-Object {$_.triple -ceq $Target})
 Need ($t.format -ceq 'wang-targets/1' -and $t.host -ceq 'aarch64-windows' -and $t.inspection -ceq 'configuration-only' -and $w.Count -eq 1 -and $w[0].name -ceq 'windows-arm64' -and $w[0].toolchain -ceq 'in-tree-pe-experimental' -and $w[0].cwang -ceq '0' -and $null -eq $w[0].compiler_setting) 'stock native ARM64 target'
 }
 $probe=Join-Path $root 'NativeProbe.wang';$probeText=@'
fn main(){
    const platform=Runtime.Platform();
    AssertEq(Json.AsString(Json.Get(platform,"os")),"windows");
    AssertEq(Json.AsString(Json.Get(platform,"arch")),"aarch64");
    AssertEq(Json.AsString(Json.Get(platform,"target")),"aarch64-pc-windows-msvc");
    AssertEq(Json.AsI64(Json.Get(platform,"pointer_bits")),64);
    const cpu=Runtime.Cpu();
    AssertEq(Json.AsString(Json.Get(cpu,"arch")),"aarch64");
    AssertEq(Json.AsString(Json.Get(cpu,"simd_baseline")),"vector-baseline+runtime-dispatch");
    Io.Println("native-start");Time.SleepMs(1200);Io.Println("native-ok");
}
'@
 [IO.File]::WriteAllText($probe,($probeText.Replace([string][char]13,'').TrimEnd([char]10)+[char]10),[Text.UTF8Encoding]::new($false))
 Need (Same (Info $probe) @{bytes=590;sha256='9f327094eaf2284462b084adf1d4a5ff146bf096da5add0bb527ff7678a1849d'}) 'native ISA fixture'
 if($ObserveGeneratedPe){
  $receipt.stage='native-pe-observation'
  $exe=Build 'native-probe' $probe $wang
  $generatedInfo=Info $exe 16777216;[byte[]]$generated=[IO.File]::ReadAllBytes($exe)
  Need ($generated.Length -eq $generatedInfo.bytes -and (Sha $generated) -ceq $generatedInfo.sha256) 'bounded exact generated PE read'
  [byte[]]$template=ApprovedSourceMap $authority.base.asset
  [byte[]]$notice=[Text.UTF8Encoding]::new($false,$true).GetBytes((Decode (ApprovedSourceMap $authority.base.notice)).Replace(([string][char]13+[char]10),[string][char]10))
  $receipt.native_pe_observation=[ordered]@{scope='metadata-only exact emitted NativeProbe, no execution or loader success; prior R7 Win32 193 preserved';prior_run=53107662993;prior_artifact=18389331020;prior_receipt_sha256='78e80b1778e6ba8887819ae87535fecb9550a446c0ad9020fd751d09279bd50e';prior_generated=@{bytes=348805;sha256='956ee594572e63c9ee1dd5fae064601dd9ea827651ee0412916ffaaa791a0928'};same_prior_generated=(Same $generatedInfo @{bytes=348805;sha256='956ee594572e63c9ee1dd5fae064601dd9ea827651ee0412916ffaaa791a0928'});generated=(ObservePeBytes $generated 'generated-native-probe' $notice);signed_base=(ObservePeBytes $template 'signed-base214-template' $notice)}
  $receipt.stage='native-pe-observed';$receipt.status='diagnostic';return
 }
 ExpectText (Run 'source-process-ISA' $wang @('run',$probe) 15) @('native-start','native-ok')
 $exe=Build 'native-probe' $probe $wang;ExpectText (Run 'generated-process-ISA' $exe @() 15) @('native-start','native-ok')
 $hello=SourceFile 'examples/Hello.wang' 'Hello.wang' $m.fixtures['examples/Hello.wang'];$exe=Build 'hello' $hello $wang;ExpectText (Run 'hello' $exe @() 15) @('hello wang, total = 10')
 $argSource=SourceFile 'tests/NativeArgs.wang' 'NativeArgs.wang' $m.fixtures['tests/NativeArgs.wang'];$exe=Build 'args' $argSource $wang;ExpectText (Run 'args' $exe @('3306','a b','') 15) @('argv ok')
 $ordinary='crates/wang-aot/tests/fixtures/WinArm64OwnedTaskChannel.wang';$src=SourceFile $ordinary 'WinArm64OwnedTaskChannel.wang' $m.fixtures[$ordinary];$exe=Build 'ordinary-task' $src $wang;ExpectText (Run 'ordinary-task-channel' $exe @() 15) @('7','-9')
 $receipt.stage='approved-fallible'
 $row=$m.fallible_positive;$src=SourceFile $row.path 'ApprovedFalliblePositive.wang' @{bytes=$row.bytes;sha256=$row.sha256;git=$row.git}
 $null=Json (Decode (Run 'fallible-check' $wang @('check',$src,'--ownership','--json') 30).stdout)
 $exe=Build 'fallible-positive' $src $wang;$actual=Run 'fallible-positive' $exe @() 30
 Need ((Hex ([Text.Encoding]::UTF8.GetBytes((Logical $actual.stdout)))) -ceq $row.stdout_hex -and (Hex ([Text.Encoding]::UTF8.GetBytes((Logical $actual.stderr)))) -ceq $row.stderr_hex) 'approved fallible exact logical LF stdout/stderr'
 # The previously checker-refused Arc helper variant is derived only from
 # the verified historical positive bytes, never from caller-supplied edits.
 $row=$m.fallible_negative
 [byte[]]$positiveRaw=[IO.File]::ReadAllBytes($src);$positivePin=$m.fallible_positive
 Need ($positiveRaw.Length -eq $positivePin.bytes -and (Sha $positiveRaw) -ceq $positivePin.sha256 -and (GitBlob $positiveRaw) -ceq $positivePin.git) 'exact verified historical positive bytes before derivation'
 $derived=Decode $positiveRaw;Need (!$derived.Contains([char]13)) 'canonical LF historical fixture'
 $old1='fn legacy_worker(';$new1='fn inspect_arc_alias(value: Arc<int>) -> int { return value.Get(); }'+[char]10+'fn legacy_worker('
 $old2='    const local = owner.Clone();';$new2=$old2+[char]10+'    inspect_arc_alias(owner);'
 foreach($anchor in @(@{old=$old1;new=$new1},@{old=$old2;new=$new2})){
  $first=$derived.IndexOf($anchor.old,[StringComparison]::Ordinal)
  Need ($first -ge 0 -and $first -eq $derived.LastIndexOf($anchor.old,[StringComparison]::Ordinal)) 'unique exact negative derivation anchor'
  $derived=$derived.Replace($anchor.old,$anchor.new,[StringComparison]::Ordinal)
 }
 [byte[]]$negativeRaw=[Text.UTF8Encoding]::new($false,$true).GetBytes($derived)
 Need ($negativeRaw.Length -eq $row.bytes -and (Sha $negativeRaw) -ceq $row.sha256 -and (GitBlob $negativeRaw) -ceq $row.git) 'exact derived checked Arc negative bytes'
 $src=Join-Path $root 'ApprovedFallibleNegative.wang';Need (!(Test-Path -LiteralPath $src)) 'negative fixture destination collision'
 [IO.File]::WriteAllBytes($src,$negativeRaw)
 $receipt.derived_fallible_negative=[ordered]@{origin=$row.path;origin_git=$positivePin.git;git=$row.git;bytes=$row.bytes;sha256=$row.sha256;scope='exact prior checked Arc helper refusal; no AOT domain Close proof claim'}
 $dest=Join-Path $root 'fallible-negative-out';$actual=Run 'fallible-negative' $wang @('build-bin',$src,'--backend','native','--target','windows-arm64','--no-plugins','-o',$dest) 60 ([int]$row.exit)
 $negativeText=(Decode $actual.stdout)+(Decode $actual.stderr)
 Need ($negativeText.Contains($row.diagnostic,[StringComparison]::Ordinal) -and $negativeText.Contains('owned helper arguments or result lack a checked temporary cleanup edge',[StringComparison]::Ordinal) -and (!(Test-Path -LiteralPath $dest) -or @((Get-ChildItem -LiteralPath $dest -Recurse -Force -File -Filter '*.exe')).Count -eq 0)) 'approved checked Arc negative refusal before executable'
 $receipt.stage='secure'
 $p='tests/Ed25519Verify.test.wang';$ed=SourceFile $p 'Ed25519Verify.test.wang' $m.fixtures[$p]
 # Frozen Wang ARM64 native test process supervision is unavailable; use
 # the existing outer owned Win32 Job to run the exact two assertion
 # functions through a separately pinned native main, not wang test.
 [byte[]]$edRaw=[IO.File]::ReadAllBytes($ed)
 $edOriginal=Decode $edRaw;Need (!$edOriginal.Contains([char]13) -and !$edOriginal.Contains('fn main(')) 'exact Ed25519 fixture has no main and canonical LF'
 $edAppend=@('','fn main(){','    Ed25519ExactRfc8032Vector();','    Io.Println("Ed25519ExactRfc8032Vector PASS");','    Ed25519ExactRecoverableLengthBounds();','    Io.Println("Ed25519ExactRecoverableLengthBounds PASS");','}','') -join [char]10
 $edMain=$edOriginal+$edAppend
 [byte[]]$edDerived=[Text.UTF8Encoding]::new($false,$true).GetBytes($edMain)
 Need ($edDerived.Length -eq 2536 -and (Sha $edDerived) -ceq '3cf079d4ba8cba57617c0bf11cc62b1ead3c3a0840cb94c708a24e00db16b738' -and (GitBlob $edDerived) -ceq 'd13b5ffce28470e27fef196f6e918930d872aa8d') 'exact Ed25519 main derived bytes'
 $edMainPath=Join-Path $root 'Ed25519NativeProbe.wang';Need (!(Test-Path -LiteralPath $edMainPath)) 'fresh derived Ed25519 main'
 [IO.File]::WriteAllBytes($edMainPath,$edDerived)
 $receipt.derived_ed25519=[ordered]@{origin=$p;origin_git=$m.fixtures[$p].git;file=(Info $edMainPath);git=(GitBlob $edDerived);scope='two exact assertion bodies unchanged; native test supervision/--native-timeout-ms unsupported on ARM64; outer owned Job runs explicit main'}
 $edExe=Build 'ed25519-native' $edMainPath $wang
 ExpectText (Run 'ed25519-native' $edExe @() 45) @('Ed25519ExactRfc8032Vector PASS','Ed25519ExactRecoverableLengthBounds PASS')
 $tlsP='tests/fixtures/TlsRawFacadeGate.wang';$tls=SourceFile $tlsP 'TlsRawFacadeGate.wang' $m.fixtures[$tlsP];$tlsExe=Build 'tls-raw' $tls $wang
 $tlsPeerP='tests/fixtures/TlsRawFacadePeer.py';$tlsPeer=SourceFile $tlsPeerP 'TlsRawFacadePeer.py' $m.fixtures[$tlsPeerP]
 $h2P='crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang';$h2=SourceFile $h2P 'H2TlsNativeProbe.wang' $m.fixtures[$h2P];$h2Exe=Build 'h2-tls' $h2 $wang
 $h2PeerP='crates/wang-h2-tls-runtime/tests/peer_gate.go';$h2Peer=SourceFile $h2PeerP 'peer_gate.go' $m.fixtures[$h2PeerP]
 $h2EndP='crates/wang-aot/tests/fixtures/H2HeaderEndProbe.wang';$h2End=SourceFile $h2EndP 'H2HeaderEndProbe.wang' $m.fixtures[$h2EndP];$h2EndExe=Build 'h2-header-end' $h2End $wang
 ExpectText (Run 'h2-header-end-v2' $h2EndExe @() 20) @('H2 versioned header end + legacy header code + separate END PASS')
 $h3P='crates/wang-aot/tests/fixtures/H3NativeProbe.wang';$h3=SourceFile $h3P 'H3NativeProbe.wang' $m.fixtures[$h3P];$h3Exe=Build 'h3-pair' $h3 $wang
 $drainP='crates/wang-aot/tests/fixtures/H3DrainProbe.wang';$original=Decode (SourceBytes $drainP $m.fixtures[$drainP]);$derived=$original
 foreach($leaf in @('server.der','server-key.der','ca.der')){
  $old='"/tmp/h3-test-certs/'+$leaf+'"';Need ([regex]::Matches($derived,[regex]::Escape($old)).Count -eq 1) 'exact H3 path derivation';$derived=$derived.Replace($old,('"h3-test-certs/'+$leaf+'"'))
 }
 $drain=Join-Path $root 'H3DrainProbe.Windows.wang';[IO.File]::WriteAllText($drain,$derived,[Text.UTF8Encoding]::new($false))
 $receipt.derived_h3_drain=Info $drain;Need (Same $receipt.derived_h3_drain @{bytes=4294;sha256='ba99ef04a73b25cef35b3a0d7f2f5d58635020179ef16d9add91cb073665bf8c'}) 'exact Windows H3 drain derivation'
 $drainExe=Build 'h3-drain' $drain $wang
 $python=(Get-Command python.exe -CommandType Application|Select-Object -First 1).Source
 $go=(Get-Command go.exe -CommandType Application|Select-Object -First 1).Source
 Need (![string]::IsNullOrEmpty($python) -and ![string]::IsNullOrEmpty($go)) 'preinstalled independent peer tools required'
 $null=Run 'python-version' $python @('--version') 15 0 @{} $false
 $goEnv=@{GOTOOLCHAIN='local';GOOS='windows';GOARCH='arm64';CGO_ENABLED='0';GOPROXY='off';GOSUMDB='off';GOENV='off';GOCACHE=(Join-Path $root 'go-cache');GOPATH=(Join-Path $root 'go-path')}
 $null=Run 'go-version' $go @('version') 15 0 $goEnv $false
 $goExe=Join-Path $root 'h2-peer.exe';$null=Run 'h2-peer-build' $go @('build','-trimpath','-o',$goExe,$h2Peer) 120 0 $goEnv $false
 $receipt.h2_peer=[ordered]@{file=(Info $goExe);pe=(Pe $goExe $false)}
 $certDir=Join-Path $root 'h3-test-certs';[IO.Directory]::CreateDirectory($certDir)|Out-Null
 function New-ProbeCa([string]$Name,[string]$Leaf){
  $k=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
  $rq=[Security.Cryptography.X509Certificates.CertificateRequest]::new("CN=$Name",$k,[Security.Cryptography.HashAlgorithmName]::SHA256)
  $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($true,$false,0,$true))
  $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::KeyCertSign -bor [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::CrlSign,$true))
  $now=[DateTimeOffset]::UtcNow;$cert=$rq.CreateSelfSigned($now.AddMinutes(-5),$now.AddHours(1))
  [IO.File]::WriteAllBytes((Join-Path $certDir "$Leaf.der"),$cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
  return @{key=$k;cert=$cert}
 }
 $ca=$null;$bad=$null;$key=$null
 try{
  $ca=New-ProbeCa 'Local Domain CA' 'ca';$bad=New-ProbeCa 'Independent Untrusted CA' 'bad'
  $key=[Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
  $rq=[Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=localhost',$key,[Security.Cryptography.HashAlgorithmName]::SHA256)
  $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false,$false,0,$true))
  $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,$true))
  $oids=[Security.Cryptography.OidCollection]::new();$null=$oids.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.1'))
  $rq.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($oids,$false))
  $san=[Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new();$san.AddDnsName('localhost');$san.AddIpAddress([Net.IPAddress]::Loopback);$rq.CertificateExtensions.Add($san.Build())
  $now=[DateTimeOffset]::UtcNow;$cert=$rq.Create($ca.cert,$now.AddMinutes(-2),$now.AddMinutes(30),[byte[]]@(1))
  try{
   [IO.File]::WriteAllBytes((Join-Path $certDir 'server.der'),$cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
   [IO.File]::WriteAllBytes((Join-Path $certDir 'server-key.der'),$key.ExportPkcs8PrivateKey())
   Copy-Item -LiteralPath (Join-Path $certDir 'bad.der') -Destination (Join-Path $certDir 'untrusted.der')
   [IO.File]::WriteAllText((Join-Path $certDir 'server.pem'),$cert.ExportCertificatePem())
   [IO.File]::WriteAllText((Join-Path $certDir 'server.key'),$key.ExportPkcs8PrivateKeyPem())
  }finally{$cert.Dispose()}
  $receipt.synthetic_certificates=[ordered]@{ca=(Info (Join-Path $certDir 'ca.der'));server=(Info (Join-Path $certDir 'server.der'));untrusted=(Info (Join-Path $certDir 'untrusted.der'))}
  $py=@'
import pathlib,runpy,sys
p,b,certs=map(pathlib.Path,sys.argv[1:])
peer=runpy.run_path(str(p))
for mode in ("good","name","ca","truncated","deadline","preflight"):
    peer["gate"](certs,b,mode)
'@
  $tlsRun=Run 'tls-native-peer' $python @('-I','-B','-c',$py,$tlsPeer,$tlsExe,$certDir) 75 0 @{} $false
  ExpectText $tlsRun @('good: accepted=1 authenticated_application=65537 bytes','name: accepted=1 authenticated_application=0 bytes','ca: accepted=1 authenticated_application=0 bytes','truncated: accepted=1 authenticated_application=65537 bytes','deadline: accepted=1 authenticated_application=0 bytes','preflight: accepted=0 authenticated_application=0 bytes')
  $h2Run=Run 'h2-native-peer' $goExe @($h2Exe,$certDir) 120
  ExpectText $h2Run @('Wang native TLS ALPN H2 server exact multiplex/credit/256KiB/trailers/reset/GOAWAY','Independent Go TLS ALPN H2 client: one TCP connection, concurrent held+fast streams, exact 256KiB each way, trailers, reset isolation, graceful GOAWAY','Wang native TLS ALPN H2 client two multiplex streams exact 256KiB each way and trailers','Independent Go TLS ALPN H2 origin: client adapter multiplexed two streams on same TCP, exact 256KiB each way and trailers','TLS ALPN H2 negative client: wrong CA/name/HTTP1 ALPN/missing ALPN rejected with zero application bytes')
  $server=$null;$client=$null
  try{
   [string[]]$serverArgs=@('server',(Join-Path $certDir 'server.der'),(Join-Path $certDir 'server-key.der'))
   $server=[WangOwnedChild]::Start($h3Exe,$serverArgs,$root,(NewChildEnv),$true)
   $ready=$server.ReadyLine(5000);Need ($ready -cmatch '^ready 127[.]0[.]0[.]1:([1-9][0-9]{0,4})$' -and [int]$Matches[1] -le 65535) 'H3 loopback readiness'
   [string[]]$clientArgs=@('client',$ready.Substring(6),(Join-Path $certDir 'ca.der'),'localhost')
   $client=[WangOwnedChild]::Start($h3Exe,$clientArgs,$root,(NewChildEnv),$true)
   $client.Finish(20000);$cr=Record $client 'h3-client' $h3Exe $clientArgs;Need ($cr.exit -eq 0) 'H3 client exit'
   $server.Finish(20000);$sr=Record $server 'h3-server' $h3Exe $serverArgs;Need ($sr.exit -eq 0) 'H3 server exit'
   ExpectText $cr @('Wang native H3 client 256KiB, fast while held, trailers, cancel and after PASS')
   ExpectText $sr @($ready,'Wang native H3 server 256KiB, held/fast, trailers, cancel and after PASS')
  }catch{foreach($pair in @(@('h3-server-aborted',$server),@('h3-client-aborted',$client))){if($null -ne $pair[1]){$receipt.commands+=@([ordered]@{label=$pair[0];exit=$null;status='aborted';stdout_hex=(Hex $pair[1].Stdout);stderr_hex=(Hex $pair[1].Stderr);stdout_sha256=(Sha $pair[1].Stdout);stderr_sha256=(Sha $pair[1].Stderr)})}};throw}
  finally{try{if($null -ne $client){$client.Dispose()}}finally{if($null -ne $server){$server.Dispose()}}}
  ExpectText (Run 'h3-drain-goaway' $drainExe @() 30) @('Wang native H3 BeginDrain GOAWAY, no new streams/conns, active 32KiB/trailer and cooperative close PASS')
 }finally{
  if($null -ne $key){$key.Dispose()};if($null -ne $ca){$ca.cert.Dispose();$ca.key.Dispose()};if($null -ne $bad){$bad.cert.Dispose();$bad.key.Dispose()}
  if(Test-Path -LiteralPath $certDir){Remove-Item -LiteralPath $certDir -Recurse -Force}
 }
 $receipt.secure_semantic_fixture_coverage=@('wang_crypto_verify_ed25519','wang_tls_raw_config','wang_tls_op','wang_tls_h2_config','wang_h2_op_https','wang_h2_op','wang_h2_event_v2','wang_h3_op','wang_h3_drain_op')
 $receipt.secure_dispatches=[ordered]@{ed25519='2 exact assertion functions in native derived main, externally supervised; no wang test --native claim';tls_raw='6 independent loopback modes';h2_tls='independent Go both roles and four negatives';h2_event_v2='versioned header end/legacy END';h3='same-stack actual loopback pair, no independent-stack/trust-negative claim';h3_drain='actual 32KiB GOAWAY/admission gate'}
 $receipt.scope_detail='actual source/ISA/ordinary and exact approved fallible plus nine source/lowering-backed secure semantic fixture witnesses; no direct call instrumentation, whole suite, public network, normal MSI install, complete CAB inventory, Kiri/Wine claim'
 foreach($n in $m.payload.Keys){Need (Same (Info (Join-Path $bin $n)) $m.payload[$n]) 'payload immutable after actual'}
 $receipt.stage='completed';$receipt.status='passed'
}finally{
 try{if((Split-Path -Parent $root) -ceq $base -and (Split-Path -Leaf $root) -cmatch '^wang-winarm64-qualification-[0-9]+-[0-9]+$' -and (Test-Path -LiteralPath $root) -and !((Get-Item -LiteralPath $root -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){Remove-Item -LiteralPath $root -Recurse -Force;Need (!(Test-Path -LiteralPath $root)) 'owned scratch cleanup';$receipt.cleanup=$true}}
 catch{$receipt.status='failed';$receipt.stage='cleanup';throw}
 finally{$json=(ConvertTo-Json $receipt -Depth 32 -Compress)+[char]10;$tooLarge=[Text.Encoding]::UTF8.GetByteCount($json) -gt 4194304;if($tooLarge){$receipt.status='failed';$receipt.stage='receipt-bound';foreach($row in $receipt.commands){$null=$row.Remove('stdout_hex');$null=$row.Remove('stderr_hex')};$json=(ConvertTo-Json $receipt -Depth 32 -Compress)+[char]10};[IO.File]::WriteAllText((Join-Path $proof 'qualification.json'),$json,[Text.UTF8Encoding]::new($false));Need (!$tooLarge) 'compact proof bound'}
}
