#Requires -Version 7.4
<#
Separate Windows x64/ARM64 stock package qualification. Trusted maintainer
must verify this versioned script and final plan before execution. No MSI
install, registry/PATH change, external acquisition, compiler rebuild or
release. Only an actual disposable standard matching Windows runner.
#>
[CmdletBinding()]
param(
 [Parameter(Mandatory)][ValidateSet('x86_64-pc-windows-msvc','aarch64-pc-windows-msvc')][string]$Target,
 [Parameter(Mandatory)][string]$CustodyPath,[Parameter(Mandatory)][string]$CustodySha256,
 [Parameter(Mandatory)][string]$CustodyKey,[Parameter(Mandatory)][string]$MsiPath,
 [Parameter(Mandatory)][string]$PlanPath,[Parameter(Mandatory)][string]$PlanSha256,
 [Parameter(Mandatory)][string]$FixturesPath
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$Version='1.1.1'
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
function Pe([string]$path,[bool]$dll,[uint16]$machine){
 $r=[IO.BinaryReader]::new([IO.File]::OpenRead($path));try{
  $s=$r.BaseStream;Need ($s.Length -ge 256 -and $r.ReadUInt16() -eq 0x5a4d) 'MZ';$s.Position=60;$p=$r.ReadUInt32();Need ($p -ge 64 -and $p -lt $s.Length-26) 'PE offset'
  $s.Position=$p;Need ($r.ReadUInt32() -eq 0x4550 -and $r.ReadUInt16() -eq $machine) 'PE target machine';$s.Position=$p+22;$flags=$r.ReadUInt16()
  Need (($flags -band 2) -ne 0 -and (($flags -band 0x2000) -ne 0) -eq $dll -and $r.ReadUInt16() -eq 0x20b) 'PE32+ role'
  return [ordered]@{machine=('{0:x4}' -f $machine);format='PE32+';dll=$dll;flags=$flags}
 }finally{$r.Dispose()}
}

function ReadBounded([string]$path,[long]$cap){
 $i=Info $path $cap
 $raw=[IO.File]::ReadAllBytes($path);Need ($raw.Length -eq $i.bytes -and (Sha $raw) -ceq $i.sha256) 'input changed'
 return ,$raw
}
function ValidateCustody($c,[string]$key,[string]$target){
 Digest $key;Need ($c.custody_key -ceq $key -and $c.format -ceq 'wang-111-detached-target-custody/1' -and $c.scope -ceq 'package_custody_only' -and $c.qualification -ceq 'separate_actual_receipt_required') 'detached custody scope'
 $a=$c.authority;$h=$c.handoff;$r=$h.package_receipt
 Oid $a.source_commit;Oid $a.source_tree;Digest $c.source_proof_key;Digest $c.handoff_key
 IntRange $a.run_id 1 9999999999999999;IntRange $a.run_attempt 1 100
 Need ($a.target -ceq $target -and $h.target -ceq $target -and $r.target -ceq $target -and $h.version -ceq '1.1.1' -and $r.version -ceq '1.1.1' -and $r.format -ceq 'wang-desktop-package/1' -and $h.format -ceq 'wang-desktop-package-target-handoff/1' -and $h.package_state -ceq 'package_custody_verified') 'custody target/version'
 foreach($k in @('source_commit','source_tree','run_attempt')){Need ($a[$k] -ceq $h[$k] -and $h[$k] -ceq $r[$k]) ('custody source '+$k)}
 Need ("$($a.run_id)" -ceq $h.run_id -and $h.run_id -ceq $r.run_id -and $h.freeze_sha256 -ceq $r.freeze_sha256) 'custody run/freeze';Digest $r.freeze_sha256
 Need ($r.cwang -ceq '0' -and $r.build_exit -eq 0 -and $r.package_exit -eq 0 -and $r.functional_validation -ceq 'not_run_in_packaging' -and $r.installed_validation -ceq 'not_run_in_packaging' -and $h.functional_validation -ceq 'separate_receipt_required' -and $h.installed_validation -ceq 'separate_receipt_required') 'custody not qualified yet'
 $n='wang-1.1.1-'+$target+'.msi';Exact $r.archive @('name','bytes','sha256')
 Pin $h.assets[$n];Need ($r.archive.name -ceq $n -and (Same $r.archive $h.assets[$n])) 'exact MSI custody'
 Exact $r.payload @('wang.exe','wang_host.dll');Pin $r.payload['wang.exe'];Pin $r.payload['wang_host.dll']
 if($target -ceq 'x86_64-pc-windows-msvc'){Need ($null -ne $r.sdk -and $r.sdk.build_exit -eq 0 -and $r.sdk.package_exit -eq 0 -and $r.sdk.abi_version -eq 2) 'mandatory x64 SDK custody'}else{Need ($null -eq $r.sdk) 'unexpected ARM SDK'}
 return $r
}
function ValidatePlan($p,$c,[string]$target,[string]$custodySha){
 Exact $p @('format','version','source_commit','source_tree','target','custody_key','custody_sha256','qualifier_sha256','toolchain','cases')
 Need ($p.format -ceq 'wang-111-windows-qualification-plan/1' -and $p.version -ceq '1.1.1' -and $p.source_commit -ceq $c.authority.source_commit -and $p.source_tree -ceq $c.authority.source_tree -and $p.target -ceq $target -and $p.custody_key -ceq $c.custody_key -and $p.custody_sha256 -ceq $custodySha) 'qualification plan source/target/custody'
 Digest $p.qualifier_sha256
 $tool=if($target -ceq 'x86_64-pc-windows-msvc'){'in-tree-pe'}else{'in-tree-pe-experimental'};Need ($p.toolchain -ceq $tool) 'reviewed stock target toolchain'
 Need ($p.cases -is [array] -and $p.cases.Count -ge 1 -and $p.cases.Count -le 6) 'nonempty reviewed affected fixture plan'
 $ids=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
 $names=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
 foreach($row in $p.cases){
  Exact $row @('id','name','git','sha256','bytes','modes','tests')
  Need ($row.id -is [string] -and $row.id -cmatch '^[A-Za-z0-9_-]{1,64}$' -and $row.name -is [string] -and $row.name -cmatch '^[A-Za-z0-9_-]{1,96}\.test\.wang$' -and $ids.Add($row.id) -and $names.Add($row.name)) 'safe unique fixture names'
  Oid $row.git;Digest $row.sha256;IntRange $row.bytes 1 65536;IntRange $row.tests 1 32
  Need ($row.modes -is [array] -and $row.modes.Count -ge 1 -and $row.modes.Count -le 3) 'fixture modes extent'
  $ordered=@('source','wbc','native'|Where-Object {$row.modes -ccontains $_})
  Need (($row.modes -join ',') -ceq ($ordered -join ',')) 'fixture modes exact ordered subset'
 }
}
function Logical([byte[]]$raw){
 $s=Decode $raw;Need (!$s.Replace(([string][char]13+[char]10),[string][char]10).Contains([char]13)) 'bare CR output'
 return $s.Replace(([string][char]13+[char]10),[string][char]10)
}
function ExpectText($r,[string]$expected){
 Need ((Logical $r.stdout) -ceq ($expected+[char]10) -and $r.stderr.Length -eq 0) 'exact stdout/stderr'
}
function TestCount([string]$mode,[byte[]]$raw,[int]$want){
 $t=Logical $raw
 if($mode -ceq 'source'){
  $matches=[regex]::Matches($t,'(?m)^result: (\d+) passed, (\d+) skipped, (\d+) failed, (\d+) total$')
  Need ($matches.Count -eq 1 -and [int]$matches[0].Groups[1].Value -eq $want -and [int]$matches[0].Groups[2].Value -eq 0 -and [int]$matches[0].Groups[3].Value -eq 0 -and [int]$matches[0].Groups[4].Value -eq $want) 'Source test count/refusal'
 }elseif($mode -ceq 'wbc'){
  $rows=@($t.Split([char]10)|Where-Object {$_.StartsWith('WBC test result: ',[StringComparison]::Ordinal)})
  Need ($rows.Count -eq 1) 'WBC summary';$r=Json $rows[0].Substring(17)
  Exact $r @('failed','files','passed','skipped','total','unsupported')
  Need ($r.failed -eq 0 -and $r.files -eq 1 -and $r.passed -eq $want -and $r.skipped -eq 0 -and $r.total -eq $want -and $r.unsupported -eq 0) 'WBC test count/refusal'
 }else{
  $matches=[regex]::Matches($t,'(?m)^native: (\d+) passed, (\d+) failed, (\d+) unsupported, (\d+) file\(s\)$')
  Need ($mode -ceq 'native' -and $matches.Count -eq 1 -and [int]$matches[0].Groups[1].Value -eq $want -and [int]$matches[0].Groups[2].Value -eq 0 -and [int]$matches[0].Groups[3].Value -eq 0 -and [int]$matches[0].Groups[4].Value -eq 1) 'native test count/refusal'
 }
}

# Verify exact real disposable qualification runner authority, not original package GITHUB_* identity.
Need ($IsWindows -and [Environment]::Is64BitProcess -and $env:GITHUB_ACTIONS -ceq 'true' -and $env:RUNNER_OS -ceq 'Windows' -and $env:GITHUB_EVENT_NAME -ceq 'workflow_dispatch' -and $env:GITHUB_REPOSITORY -ceq 'neko233-com/wang-lang' -and $env:GITHUB_REF -ceq 'refs/heads/main') 'actual disposable Windows runner required'
$event=Json (Decode (ReadBounded $env:GITHUB_EVENT_PATH 8388608)) 8388608
Need ($event.repository.id -eq 1485867597 -and $event.repository.private -eq $false -and $event.repository.default_branch -ceq 'main') 'actual public runner repository'
$arch=if($Target -ceq 'x86_64-pc-windows-msvc'){'X64'}else{'ARM64'}
$hostArch=[Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
Need ($env:RUNNER_ARCH -ceq $arch -and $hostArch.ToUpperInvariant() -ceq $arch) 'matching native runner host architecture'
$machine=[uint16]$(if($arch -ceq 'X64'){0x8664}else{0xaa64})
Digest $CustodySha256;Digest $PlanSha256;Digest $CustodyKey
$raw=ReadBounded $CustodyPath 8388608;Need ((Sha $raw) -ceq $CustodySha256) 'trusted exact custody receipt bytes'
$c=Json (Decode $raw) 8388608;$pkg=ValidateCustody $c $CustodyKey $Target
$raw=ReadBounded $PlanPath 1048576;Need ((Sha $raw) -ceq $PlanSha256) 'trusted exact fixture plan bytes'
$p=Json (Decode $raw);ValidatePlan $p $c $Target $CustodySha256
# Post-load consistency only; the trusted maintainer verifies this physical CRLF/LF checkout file before execution.
Need ((Info $PSCommandPath 131072).sha256 -ceq $p.qualifier_sha256) 'reviewed qualifier byte identity'
$fixtureDir=Get-Item -LiteralPath $FixturesPath -Force
Need ($fixtureDir.PSIsContainer -and !($fixtureDir.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'owned fixture directory'
$fixtureEntries=@(Get-ChildItem -LiteralPath $fixtureDir.FullName -Force)
Need ($fixtureEntries.Count -eq $p.cases.Count) 'fixture inventory'
$fixtures=@{}
foreach($row in $p.cases){
 Need (@($fixtureEntries|Where-Object {$_.Name -ceq $row.name}).Count -eq 1) 'fixture exact leaf'
 $b=ReadBounded (Join-Path $fixtureDir.FullName $row.name) 65536
 Need ($b.Length -eq $row.bytes -and (Sha $b) -ceq $row.sha256 -and (GitBlob $b) -ceq $row.git) 'fixture raw identity'
 $fixtures[$row.name]=$b
}
$base=Get-Item -LiteralPath $env:RUNNER_TEMP -Force
Need ($base.PSIsContainer -and !($base.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'ordinary runner scratch base'
$root=Join-Path $base.FullName ('wang-111-win-qualify-'+[Guid]::NewGuid().ToString('N'))
Need (!(Test-Path -LiteralPath $root)) 'fresh owned scratch'
[IO.Directory]::CreateDirectory($root)|Out-Null
$receipt=[ordered]@{format='wang-111-windows-target-qualification/1';version=$Version;target=$Target;authority=$c.authority;custody_key=$CustodyKey;custody_sha256=$CustodySha256;fixture_plan_sha256=$PlanSha256;fixture_plan=$p;scope='matching native Windows stock package payload extraction, selected CAB payloads and approved functional fixtures; not normal install';qualification_run=$env:GITHUB_RUN_ID;qualification_attempt=$env:GITHUB_RUN_ATTEMPT;qualification_workflow_commit=$env:GITHUB_SHA;runner_arch=$arch;functional_validation='failed';installed_validation='not_run';commands=@();owned_scratch_cleanup=$false;supervision='owned assigned-suspended child Job, no arbitrary process claim'}
function NewChildEnv(){
 $e=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::OrdinalIgnoreCase)
 $e['SystemRoot']=$env:SystemRoot;$e['WINDIR']=$env:SystemRoot;$e['PATH']='';$e['CWANG']='0';$e['WANG_SANDBOX']=$root
 foreach($n in @('TEMP','TMP','HOME','USERPROFILE','LOCALAPPDATA','APPDATA','WANG_CACHE_DIR','WANG_HOME')){$e[$n]=Join-Path $root 'home'}
 return ,$e
}
function Run([string]$label,[string]$exe,[string[]]$argv,[int]$seconds){
 $child=$null;$r=$null;$sw=[Diagnostics.Stopwatch]::StartNew()
 try{
  $child=[WangOwnedChild]::Start($exe,$argv,$root,(NewChildEnv),$machine)
  $child.Finish($seconds*1000)
  $o=$child.Stdout;$e=$child.Stderr
  $receipt.commands+=@([ordered]@{label=$label;exe=[IO.Path]::GetFileName($exe);argv=@($argv|ForEach-Object {$_.Replace($root,'<owned-root>')});expected_exit=0;exit=$child.ExitCode;timeout_ms=$seconds*1000;elapsed_ms=$sw.ElapsedMilliseconds;process_machine=('{0:x4}' -f $child.ProcessMachine);native_machine=('{0:x4}' -f $child.NativeMachine);stdout_bytes=$o.Length;stdout_sha256=(Sha $o);stderr_bytes=$e.Length;stderr_sha256=(Sha $e)})
  $r=[ordered]@{stdout=$o;stderr=$e;exit=$child.ExitCode}
  Need ($r.exit -eq 0 -and $r.stderr.Length -eq 0) ('unexpected exit/stderr '+$label)
  return $r
 }catch{
  if($null -ne $child -and $null -eq $r){$o=$child.Stdout;$e=$child.Stderr;$receipt.commands+=@([ordered]@{label=$label;exe=[IO.Path]::GetFileName($exe);argv=@($argv|ForEach-Object {$_.Replace($root,'<owned-root>')});expected_exit=0;exit=$null;timeout_ms=$seconds*1000;elapsed_ms=$sw.ElapsedMilliseconds;status='aborted';stdout_bytes=$o.Length;stdout_sha256=(Sha $o);stderr_bytes=$e.Length;stderr_sha256=(Sha $e)})}
  throw
 }finally{if($null -ne $child){$child.Dispose()}}
}
try{
 [IO.Directory]::CreateDirectory((Join-Path $root 'home'))|Out-Null
 # Stock maintainer PowerShell interop only, after actual runner and custody preflight.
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
 public static WangOwnedChild Start(string exe,string[] argv,string cwd,IDictionary<string,string> env,ushort expectedNative){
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
   Need((expectedNative==0x8664||expectedNative==0xaa64)&&pm==0&&nm==expectedNative,"child must match native target ISA");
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
 $receipt.stage='msi-read-only'
 # Hold ordinary opened MSI with only read sharing; no write/delete sharing.
 $mi=Info $MsiPath
 Need (Same $mi $pkg.archive) 'exact raw MSI archive'
 $held=[IO.File]::Open($MsiPath,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
 try{
  Need ($held.Length -eq $pkg.archive.bytes -and ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($held)).ToLowerInvariant()) -ceq $pkg.archive.sha256) 'held exact raw MSI'
  $template=[ReadOnlyWangMsi]::ReadTemplate($MsiPath)
  $pattern=if($arch -ceq 'X64'){'^x64;[0-9]+(?:,[0-9]+)*$'}else{'^Arm64;[0-9]+(?:,[0-9]+)*$'}
  Need ($template -cmatch $pattern) 'MSI target template';$receipt.msi_template=$template
  $cab=Join-Path $root 'payload.cab'
  $receipt.cabinet_bytes=[ReadOnlyWangMsi]::ExtractCabinet($MsiPath,$cab,[int]$pkg.payload['wang.exe'].bytes,[int]$pkg.payload['wang_host.dll'].bytes,[long]$pkg.archive.bytes)
  $held.Position=0;Need (([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($held)).ToLowerInvariant()) -ceq $pkg.archive.sha256) 'held MSI unchanged'
 }finally{$held.Dispose()}
 $receipt.package_archive=$pkg.archive
 $bin=Join-Path $root 'bin';[IO.Directory]::CreateDirectory($bin)|Out-Null
 $expand=Join-Path $env:SystemRoot 'System32\expand.exe'
 $null=Run 'cab-wang' $expand @('-F:WangExeFile',$cab,$bin) 30
 $null=Run 'cab-host' $expand @('-F:WangHostFile',$cab,$bin) 30
 $files=@(Get-ChildItem -LiteralPath $bin -Force)
 Need ($files.Count -eq 2 -and @($files|Where-Object {$_.Name -ceq 'WangExeFile'}).Count -eq 1 -and @($files|Where-Object {$_.Name -ceq 'WangHostFile'}).Count -eq 1) 'selected CAB extraction extent'
 $null=Info (Join-Path $bin 'WangExeFile');$null=Info (Join-Path $bin 'WangHostFile')
 Move-Item -LiteralPath (Join-Path $bin 'WangExeFile') -Destination (Join-Path $bin 'wang.exe')
 Move-Item -LiteralPath (Join-Path $bin 'WangHostFile') -Destination (Join-Path $bin 'wang_host.dll')
 $receipt.payload=[ordered]@{}
 foreach($n in @('wang.exe','wang_host.dll')){$path=Join-Path $bin $n;$i=Info $path;Need (Same $i $pkg.payload[$n]) 'selected payload raw identity';$receipt.payload[$n]=[ordered]@{file=$i;pe=(Pe $path ($n -ceq 'wang_host.dll') $machine)}}
 $receipt.stage='native-common'
 $wang=Join-Path $bin 'wang.exe'
 $r=Run 'version' $wang @('version') 15;ExpectText $r 'wang 1.1.1'
 $r=Run 'targets' $wang @('targets','--json') 15;$targets=Json (Decode $r.stdout)
 $w=@($targets.native|Where-Object {$_.triple -ceq $Target})
 $expectedHost=if($arch -ceq 'X64'){'x86_64-windows'}else{'aarch64-windows'}
 Need ($targets.format -ceq 'wang-targets/1' -and $targets.host -ceq $expectedHost -and $targets.inspection -ceq 'configuration-only' -and $w.Count -eq 1 -and $w[0].toolchain -ceq $p.toolchain -and $w[0].cwang -ceq '0' -and $null -eq $w[0].compiler_setting) 'stock target configuration'
 $receipt.toolchain_configuration=$w[0]
 $src=Join-Path $root 'Hello.wang'
 $hello=@'
fn main() {
    const name = "wang";
    var total: int = 0;
    for i in 0..5 {
        total += i;
    }
    Io.Println("hello {name}, total = {total}");
}
'@
 $hello=(Logical ([Text.Encoding]::UTF8.GetBytes($hello))).TrimEnd([char]10)+[char]10
 $b=[Text.Encoding]::UTF8.GetBytes($hello);Need ($b.Length -eq 158 -and (Sha $b) -ceq '384fd6158de36c5d5925977558d9318a8a957fd48c729d20cbbb3dc396e24b06') 'common fixture bytes'
 [IO.File]::WriteAllBytes($src,$b);$receipt.hello_source_sha256=Sha $b
 $r=Run 'strict-hello' $wang @('check',$src,'--ownership','--json') 20;$check=Json (Decode $r.stdout)
 Need ($check.format -ceq 'wang-check/1' -and $check.ok -eq $true -and $check.ownership -ceq 'strict' -and $check.diagnostics.Count -eq 0) 'strict Hello check'
 $out=Join-Path $root 'native';$selector=if($arch -ceq 'X64'){'windows'}else{'windows-arm64'}
 $null=Run 'build-native' $wang @('build-bin',$src,'--backend','native','--target',$selector,'--no-plugins','-o',$out) 90
 $exes=@(Get-ChildItem -LiteralPath $out -File -Force -Filter '*.exe');Need ($exes.Count -eq 1) 'exact native executable count'
 $pack=Json (Decode (ReadBounded (Join-Path $out 'wang.pack.json') 1048576));Need ($pack.target -ceq 'bin-aot') 'native pack identity'
 $exe=$exes[0].FullName;$receipt.native_hello=[ordered]@{file=(Info $exe);pe=(Pe $exe $false $machine)}
 $r=Run 'run-native' $exe @() 15;ExpectText $r 'hello wang, total = 10'
 $receipt.stage='reviewed-fixtures'
 foreach($row in $p.cases){
  $path=Join-Path $root $row.name;[IO.File]::WriteAllBytes($path,$fixtures[$row.name])
  foreach($mode in $row.modes){
   $flags=@();if($mode -ceq 'wbc'){$flags=@('--wbc','--wbc-timeout-ms','10000')}elseif($mode -ceq 'native'){$flags=@('--native','--native-timeout-ms','10000')}
   $r=Run ($row.id+':'+$mode) $wang (@('test','--strict','-j','1')+$flags+@($path)) 60
   TestCount $mode $r.stdout ([int]$row.tests)
  }
 }
 $receipt.stage='complete';$receipt.functional_validation='passed'
}catch{
 $receipt.failure_type=$_.Exception.GetType().Name
 $msg=$_.Exception.Message.Replace($root,'<owned-root>');$receipt.failure=$msg.Substring(0,[Math]::Min(300,$msg.Length))
}finally{
 try{
  $dir=Get-Item -LiteralPath $root -Force
  Need ((Split-Path -Parent $root) -ceq $base.FullName -and (Split-Path -Leaf $root) -cmatch '^wang-111-win-qualify-[0-9a-f]{32}$' -and !($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'owned scratch cleanup authority'
  Remove-Item -LiteralPath $root -Recurse -Force
  $receipt.owned_scratch_cleanup=!(Test-Path -LiteralPath $root)
 }catch{$receipt.owned_scratch_cleanup=$false}
 if(!$receipt.owned_scratch_cleanup){$receipt.functional_validation='failed';$receipt.stage='cleanup'}
}
$j=$receipt|ConvertTo-Json -Depth 32 -Compress
Need ([Text.Encoding]::UTF8.GetByteCount($j) -le 1048576) 'qualification receipt bound'
Write-Output $j
if($receipt.functional_validation -cne 'passed'){exit 1}
