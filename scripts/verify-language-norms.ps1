#requires -Version 7.4
# Small maintainer receipt for the public check JSON contract; no compiler build.
param(
    [Parameter(Mandatory)][string]$Wang,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$Sha256
)
$ErrorActionPreference = 'Stop'
$Wang = (Resolve-Path -LiteralPath $Wang).Path
$actualHash = (Get-FileHash -LiteralPath $Wang -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualHash -cne $Sha256.ToLowerInvariant()) { throw 'Compiler SHA-256 mismatch' }
$root = [IO.Directory]::CreateTempSubdirectory('wang-language-norms-').FullName
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$results = [Collections.Generic.List[object]]::new()
function Write-Fixture([string]$Name, [string]$Source) {
    [IO.File]::WriteAllText((Join-Path $root $Name), $Source, $utf8)
}
function Check-Fixture([string]$Name, [string]$Source, [string]$ExpectedCode, [string]$ExpectedMessage, [string]$ExpectedToken, [switch]$Positive) {
    $file = "$Name.wang"
    Write-Fixture $file $Source
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = $Wang
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.StandardOutputEncoding = $utf8
    $info.StandardErrorEncoding = $utf8
    $info.Environment['CWANG'] = '0'
    $info.Environment['WANG_HOME'] = Join-Path $root 'wang-home'
    foreach ($arg in @('check', $file, '--json')) { $info.ArgumentList.Add($arg) }
    $proc = [Diagnostics.Process]::new()
    $proc.StartInfo = $info
    try {
        if (!$proc.Start()) { throw "$Name could not start" }
        $stdout = $proc.StandardOutput.ReadToEndAsync()
        $stderr = $proc.StandardError.ReadToEndAsync()
        if (!$proc.WaitForExit(10000)) {
            $proc.Kill($true)
            $proc.WaitForExit()
            throw "$Name timed out"
        }
        $stdout = $stdout.GetAwaiter().GetResult()
        $stderr = $stderr.GetAwaiter().GetResult()
        $status = $proc.ExitCode
    } finally { $proc.Dispose() }
    if ($stderr.Length -ne 0) { throw "$Name unexpected stderr: $stderr" }
    $doc = $stdout | ConvertFrom-Json -Depth 16
    if ($doc.format -cne 'wang-check/1' -or $doc.ok -isnot [bool]) { throw "$Name unexpected JSON contract" }
    $diagnostics = @($doc.diagnostics)
    $summary = [ordered]@{ name=$Name; exit=$status; ok=$doc.ok; diagnostic_code=$null; span=$null; passed=$true }
    if ($Positive) {
        if ($status -ne 0 -or !$doc.ok -or $diagnostics.Count -ne 0) { throw "$Name expected successful check: $stdout" }
    } else {
        if ($status -eq 0 -or $doc.ok -or $diagnostics.Count -ne 1) { throw "$Name expected one rejection: $stdout" }
        $diag = $diagnostics[0]
        if ($diag.severity -cne 'error' -or [IO.Path]::GetFileName($diag.file) -cne $file -or $diag.line -ne 1 -or $diag.end_line -ne 1) { throw "$Name wrong diagnostic location: $stdout" }
        if ($ExpectedCode.Length -gt 0) {
            if ($diag.code -cne $ExpectedCode) { throw "$Name wrong diagnostic code: $stdout" }
        } elseif ($null -ne $diag.code) { throw "$Name diagnostic assigned a code; review and update the receipt: $stdout" }
        if (!$diag.message.Contains($ExpectedMessage, [StringComparison]::Ordinal)) { throw "$Name wrong diagnostic message: $stdout" }
        # All synthetic source rows are ASCII, so byte spans and columns can
        # be checked directly without assuming UTF-16 equals UTF-8 in general.
        $start = [int]$diag.span.start; $end = [int]$diag.span.end
        if ($start -lt 0 -or $end -le $start -or $end -gt $Source.Length -or $diag.column -ne ($start+1) -or $diag.end_column -ne ($end+1) -or $Source.Substring($start,$end-$start) -cne $ExpectedToken) { throw "$Name wrong exact source byte span: $stdout" }
        $summary.diagnostic_code = $diag.code
        $summary.span = @{ start=$start; end=$end }
    }
    $results.Add($summary)
}
try {
    Write-Fixture 'Holder.wang' 'class Holder { Value:int32; fn hidden()->int32{return self.Value;} fn Read()->int32{return self.hidden();} }'
    Check-Fixture 'Nested' 'class Outer { class Inner {} } fn main() {}' 'E_NESTED_TYPE_DECLARATION' 'may only be declared at module scope' 'class'
    Check-Fixture 'IfCondition' 'fn main(){if true {}}' 'E_CONDITION_PARENS' 'wrap the entire `if` condition in parentheses' 'true'
    Check-Fixture 'WhileCondition' 'fn main(){while false {}}' 'E_CONDITION_PARENS' 'wrap the entire `while` condition in parentheses' 'false'
    Check-Fixture 'ResultError' 'fn main(){ const bad:Result<int32,int32> = Result.Err(1); }' 'E_RESULT_ERR_REMOVED' 'renamed to `Result.Error`' 'Result.Err'
    Check-Fixture 'Annotation' '@test fn Probe() {} fn main() {}' 'E_ANNOTATION_RENAMED' 'annotation `@test` was renamed to `@Test`' 'test'
    Check-Fixture 'LegacyLet' 'fn main(){ let old = 1; }' 'E_LEGACY_BINDING' 'expected `;` after expression; found identifier `old`' 'old'
    Check-Fixture 'LegacyVal' 'fn main(){ val old = 1; }' 'E_LEGACY_BINDING' 'expected `;` after expression; found identifier `old`' 'old'
    Check-Fixture 'Immutable' 'fn main(){ const value = 1; value = 2; }' 'E_IMMUTABLE_BINDING' 'cannot assign to immutable variable `value`; use `var`' 'value'
    Check-Fixture 'PrivateMethod' 'import "Holder.wang" as holder; fn main(){const a=new holder.Holder{Value:1};AssertEq(a.hidden(),1);}' 'E_PRIVATE_METHOD' 'method `hidden` is private' 'a.hidden'
    Check-Fixture 'ModuleComposition' 'import "Holder.wang" as holder; class Box { Item:holder.Holder; } fn main(){const box=new Box{Item:new holder.Holder{Value:2}};AssertEq(box.Item.Read(),2);}' '' '' '' -Positive
    Check-Fixture 'CanonicalBindings' 'enum EnumResult { Ok = 0, Err = 1 } @Test fn Probe(){} fn Make(value:int32)->Result<int32,int32>{if (value<0){return Result.Error(value);}return Result.Ok(value);} fn main(){const items=[1,2];var sum:int32=0;for value in items {sum+=value as int32;}while (sum<4){sum+=1;}const result=Make(sum);AssertEq(EnumResult.Err,EnumResult.Err);}' '' '' '' -Positive
    if ($results.Count -ne 11) { throw 'Incomplete fixture inventory' }
    [ordered]@{format='wang-language-norms/1';ok=$true;compiler_sha256=$actualHash;cwang='0';passed=$results.Count;negative=9;positive=2;results=$results} | ConvertTo-Json -Depth 5 -Compress
} finally {
    # Delete only the exact unique directory created above, never caller input.
    $owned = Get-Item -LiteralPath $root -Force
    if ($owned.FullName -cne $root -or !($owned.Name.StartsWith('wang-language-norms-', [StringComparison]::Ordinal)) -or ($owned.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Refusing cleanup: scratch identity changed' }
    Remove-Item -LiteralPath $root -Recurse -Force
}
