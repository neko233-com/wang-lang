$ErrorActionPreference='Stop';$raw=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'QualifyWindows.ps1'),[Text.UTF8Encoding]::new($false,$true));$tokens=$null;$errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseInput($raw,[ref]$tokens,[ref]$errors)
if($errors.Count -ne 0){$errors|ForEach-Object {Write-Output $_.Message};exit 1}
$names=@('Need','Sha','GitBlob','Decode','Distinct','Json','Exact','Oid','Digest','IntRange','Pin','Same','ValidateCustody','ValidatePlan','Logical','TestCount')
foreach($n in $names){$nodes=@($ast.FindAll({param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -ceq $n},$false));if($nodes.Count -ne 1){throw ('function '+$n)};Invoke-Expression $nodes[0].Extent.Text}
$target='aarch64-pc-windows-msvc';$commit='a'*40;$tree='b'*40;$key='c'*64;$freeze='d'*64;$n='wang-1.1.1-'+$target+'.msi'
$r=@{version='1.1.1';target=$target;format='wang-desktop-package/1';source_commit=$commit;source_tree=$tree;run_id='123';run_attempt=1;freeze_sha256=$freeze;cwang='0';build_exit=0;package_exit=0;functional_validation='not_run_in_packaging';installed_validation='not_run_in_packaging';archive=@{name=$n;bytes=12;sha256='e'*64};payload=@{'wang.exe'=@{bytes=4;sha256='1'*64};'wang_host.dll'=@{bytes=3;sha256='2'*64}};sdk=$null}
$assets=@{};$assets[$n]=@{bytes=12;sha256='e'*64}
$c=@{custody_key=$key;format='wang-111-detached-target-custody/1';scope='package_custody_only';qualification='separate_actual_receipt_required';source_proof_key='3'*64;handoff_key='4'*64;authority=@{target=$target;source_commit=$commit;source_tree=$tree;run_id=123;run_attempt=1};handoff=@{target=$target;version='1.1.1';format='wang-desktop-package-target-handoff/1';package_state='package_custody_verified';source_commit=$commit;source_tree=$tree;run_id='123';run_attempt=1;freeze_sha256=$freeze;functional_validation='separate_receipt_required';installed_validation='separate_receipt_required';assets=$assets;package_receipt=$r}}
$verified=ValidateCustody $c $key $target;Need ($verified.archive.name -ceq $n) 'custody positive'
function Denied([scriptblock]$block,[string]$marker){$ok=$false;try{& $block|Out-Null}catch{$ok=$_.Exception.Message.Contains($marker)};Need $ok ('expected refusal '+$marker)}
Denied {ValidateCustody $c ('0'*64) $target} 'scope'
$r.sdk=@{abi_version=2};Denied {ValidateCustody $c $key $target} 'SDK';$r.sdk=$null
$raw='f'*64;$plan=@{format='wang-111-windows-qualification-plan/1';version='1.1.1';source_commit=$commit;source_tree=$tree;target=$target;custody_key=$key;custody_sha256=$raw;qualifier_sha256='5'*64;toolchain='in-tree-pe-experimental';cases=@(@{id='One';name='One.test.wang';git='6'*40;sha256='7'*64;bytes=20;modes=@('source','native');tests=1})}
ValidatePlan $plan $c $target $raw
$plan.cases[0].modes=@('native','source');Denied {ValidatePlan $plan $c $target $raw} 'ordered subset';$plan.cases[0].modes=@('source','native')
$plan.cases=@();Denied {ValidatePlan $plan $c $target $raw} 'nonempty'
function Bytes([string]$s){return ,[Text.Encoding]::UTF8.GetBytes($s+[char]10)}
TestCount 'source' (Bytes 'result: 1 passed, 0 skipped, 0 failed, 1 total') 1
TestCount 'wbc' (Bytes 'WBC test result: {"failed":0,"files":1,"passed":1,"skipped":0,"total":1,"unsupported":0}') 1
TestCount 'native' (Bytes 'native: 1 passed, 0 failed, 0 unsupported, 1 file(s)') 1
Denied {TestCount 'native' (Bytes 'native: 0 passed, 0 failed, 1 unsupported, 1 file(s)') 1} 'count/refusal'
Denied {Json '{"a":1,"a":2}'} 'duplicate JSON key'
$target64='x86_64-pc-windows-msvc';$n64='wang-1.1.1-'+$target64+'.msi'
$c.authority.target=$target64;$c.handoff.target=$target64;$r.target=$target64;$r.archive.name=$n64
$c.handoff.assets=@{};$c.handoff.assets[$n64]=@{bytes=12;sha256='e'*64}
$r.sdk=@{abi_version=2;build_exit=0;package_exit=0}
$ok64=ValidateCustody $c $key $target64;Need ($ok64.archive.name -ceq $n64) 'x64 SDK custody positive'
$r.sdk=$null;Denied {ValidateCustody $c $key $target64} 'mandatory x64 SDK'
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
$b=[Text.Encoding]::UTF8.GetBytes($hello)
Need ($b.Length -eq 158 -and (Sha $b) -ceq '384fd6158de36c5d5925977558d9318a8a957fd48c729d20cbbb3dc396e24b06') 'historical common Hello exact'
Write-Output 'WINDOWS_QUALIFIER_AST_AND_INERT_CONTROLS_OK'
