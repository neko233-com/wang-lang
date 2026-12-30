#Requires -Version 7.4
param(
    [Parameter(Mandatory)] [string]$IdeHome,
    [string]$ReleaseTag
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$IdeHome = (Resolve-Path -LiteralPath $IdeHome).Path
Set-Location "$PSScriptRoot/.."
$root = $PWD.Path
[Environment]::CurrentDirectory = $root
$version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.Where({ $_.name -eq 'wang-cli' })[0].version
if ($version -notmatch '^\d+\.\d+\.\d+$' -or ($ReleaseTag -and $ReleaseTag -cne "v$version")) {
    throw "Expected Wang release tag v$version, got $ReleaseTag"
}
$stage = "$root/target/editor-stage-$([guid]::NewGuid().ToString('N'))"
$out = "$root/build/editors/$version"
$productInfo = "$IdeHome/product-info.json"
if ($IsMacOS -and !(Test-Path -LiteralPath $productInfo)) { $productInfo = "$IdeHome/Resources/product-info.json" }
$ide = Get-Content -LiteralPath $productInfo -Raw | ConvertFrom-Json
Write-Host "Wang $version / $($ide.name) $($ide.version) ($($ide.buildNumber))"
$null = New-Item -ItemType Directory -Force -Path $stage, $out
function Pack([string]$folder, [string]$name, [string[]]$required, [switch]$ExactInventory) {
    $file = "$stage/$name"
    if ($folder) { [IO.Compression.ZipFile]::CreateFromDirectory($folder, $file) }
    $archive = [IO.Compression.ZipFile]::OpenRead($file)
    try {
        foreach ($entry in $required) {
            if (!$archive.GetEntry($entry).Length) { throw "Missing $entry in $name" }
        }
        if ($ExactInventory) {
            if (!$folder -or $archive.Entries.Count -ne $required.Count) { throw "Unexpected inventory in $name" }
            $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            foreach ($entry in $archive.Entries) {
                $leaf = $entry.FullName
                if ($required -cnotcontains $leaf -or !$seen.Add($leaf) -or !$entry.Length) { throw "Unexpected or duplicate $leaf in $name" }
                $source = Get-Item -LiteralPath (Join-Path $folder $leaf) -Force
                if ($source.PSIsContainer -or $source.LinkType -or $source.Length -ne $entry.Length) { throw "Unexpected source $leaf in $name" }
                $stream = $entry.Open()
                try {
                    if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -cne (Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash) { throw "Archive bytes differ: $leaf in $name" }
                } finally { $stream.Dispose() }
            }
        }
    } finally { $archive.Dispose() }
    Copy-Item -LiteralPath $file -Destination $out -Force
}

# Keep pinned submodule sources and locks untouched. Each copy is two
# levels below the workspace root so its Cargo path dependencies stay valid.
# Patches update test fixtures only and fail closed on an unexpected source.
function New-EditorInput([string]$Name, [string[]]$Files) {
    $dir = "$root/target/editor-$Name-$([guid]::NewGuid().ToString('N'))"
    $null = New-Item -ItemType Directory -Path $dir
    foreach ($file in $Files) {
        $source = Get-Item -LiteralPath "$root/editors/$Name/$file" -Force
        if ($source.LinkType -or $source.PSIsContainer) { throw "Invalid $Name build input: $file" }
        $null = New-Item -ItemType Directory -Path (Split-Path "$dir/$file") -Force
        Copy-Item -LiteralPath $source.FullName -Destination "$dir/$file"
    }
    # --no-index also permits building a source archive without .git.
    git -C $dir --git-dir=.git apply --no-index --whitespace=error-all "$PSScriptRoot/fixtures/$Name.patch"
    return $dir
}

# Use the actual Wang CLI, not a separately reimplemented style.
cargo build --locked -p wang-cli
$cliRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root/target" }
$cli = (Resolve-Path "$cliRoot/debug/$(if ($IsWindows) {'wang.exe'} else {'wang'})").Path
$env:CARGO_TARGET_DIR = "$root/target/editor-cargo"
$ts = New-EditorInput 'typescript' @('Cargo.toml','Cargo.lock','src/lib.rs','index.mts','README.md','LICENSE','package.json','test.mjs')
cargo build --manifest-path "$ts/Cargo.toml" --release --target wasm32-unknown-unknown
npx --yes --package typescript@5.9.3 tsc "$ts/index.mts" --strict --declaration --target es2022 --module nodenext --outDir "$ts/dist"
Copy-Item "$env:CARGO_TARGET_DIR/wasm32-unknown-unknown/release/wang_language_api.wasm" "$ts/dist/wang.wasm"
node "$ts/test.mjs"
$null = New-Item -ItemType Directory -Path "$stage/typescript"
Copy-Item "$ts/dist", "$ts/README.md", "$ts/LICENSE" "$stage/typescript" -Recurse
$npm = Get-Content "$ts/package.json" -Raw | ConvertFrom-Json
$npm.version = $version
$npm | ConvertTo-Json -Depth 10 | Set-Content "$stage/typescript/package.json"
npm pack "$stage/typescript" --ignore-scripts --pack-destination $out

# VS Code and Rider share the grammar, but Rider never executes extension.js.
$null = New-Item -ItemType Directory -Path "$stage/vscode"
foreach ($file in 'extension.js','language-configuration.json','LICENSE','README.md','syntaxes','.vscodeignore') {
    Copy-Item "editors/vscode/$file" "$stage/vscode" -Recurse
}
Copy-Item "$ts/dist" "$stage/vscode/language" -Recurse
Copy-Item "$PSScriptRoot/snippets" "$stage/vscode/snippets" -Recurse
# Both clients use the pinned grammar. Consume a query's own closing paren
# before resuming the outer annotation, including named arguments.
$grammarPath="$stage/vscode/syntaxes/wang.tmLanguage.json"
$grammar=Get-Content -Raw -LiteralPath $grammarPath | ConvertFrom-Json
$query=[ordered]@{
    name='meta.annotation.query.wang'
    begin='\b(nameof|typeof)\s*(\()'
    beginCaptures=@{'1'=@{name='entity.name.function.call.wang'}; '2'=@{name='punctuation.separator.wang'}}
    end='\)'
    endCaptures=@{'0'=@{name='punctuation.separator.wang'}}
    patterns=@(@{include='#types'},@{include='#builtins'},@{include='#identifier'})
}
$values=$grammar.repository.'anno-values'
$values.patterns=@($query)+$values.patterns
$grammar | ConvertTo-Json -Depth 32 | Set-Content -LiteralPath $grammarPath
$pkg = Get-Content editors/vscode/package.json -Raw | ConvertFrom-Json
$pkg.contributes | Add-Member -NotePropertyName snippets -NotePropertyValue @(
    [pscustomobject]@{language='wang'; path='./snippets/wang.json'}
)
$pkg.version = $version
$pkg | ConvertTo-Json -Depth 15 | Set-Content "$stage/vscode/package.json"
# Exercise the delivered grammar under TextMate/Oniguruma. Test dependencies
# belong to this temporary directory and must not ship in the VSIX or JAR.
$smoke = "$stage/grammar"
$null = New-Item -ItemType Directory -Path $smoke
Copy-Item -LiteralPath 'editors/vscode/package.json','editors/vscode/package-lock.json','editors/vscode/test',"$stage/vscode/syntaxes" -Destination $smoke -Recurse
Push-Location $smoke
try {
    npm ci --ignore-scripts --no-audit --no-fund
    node test/grammar.cjs
} finally { Pop-Location }
node editors/test-vscode.cjs $cli "$ts/dist" "$stage/vscode"
$vsix = "wang-lang-$version.vsix"
Push-Location "$stage/vscode"
try {
    npx --yes @vscode/vsce@3.9.2 package --no-dependencies --out "$stage/$vsix"
} finally { Pop-Location }
Pack '' $vsix @('extension/package.json', 'extension/extension.js', 'extension/syntaxes/wang.tmLanguage.json','extension/language/wang.wasm','extension/snippets/wang.json')

$plugin = "$stage/jetbrains/Wang"
$classes = "$stage/classes"
$null = New-Item -ItemType Directory -Path "$plugin/lib", "$plugin/bundle", "$classes/META-INF" -Force
Copy-Item "$stage/vscode/syntaxes", "$stage/vscode/snippets", "$stage/vscode/language-configuration.json" "$plugin/bundle" -Recurse
$pkg.PSObject.Properties.Remove('main')
$pkg | ConvertTo-Json -Depth 15 | Set-Content "$plugin/bundle/package.json"
$xml = (Get-Content editors/jetbrains/META-INF/plugin.xml -Raw).Replace('@VERSION@', $version)
$xml | Set-Content "$classes/META-INF/plugin.xml"
$cp = @('lib/*','lib/modules/*','plugins/textmate-plugin/lib/*','plugins/textmate-plugin/lib/modules/*') |
    ForEach-Object { "$IdeHome/$_" }
$src = (Get-ChildItem editors/jetbrains/src/*.java).FullName
javac -proc:none --release 21 -encoding UTF-8 -classpath ($cp -join [IO.Path]::PathSeparator) -d $classes @src
jar --create --file "$plugin/lib/wang.jar" -C $classes .
$formatTest = New-EditorInput 'jetbrains' @('test/FormatTest.java')
javac -proc:none --release 21 -encoding UTF-8 -cp $classes -d $classes "$formatTest/test/FormatTest.java"
java -cp $classes com.neko233.wang.FormatTest $cli
$zip = "wang-jetbrains-$version.zip"
Pack "$stage/jetbrains" $zip @('Wang/lib/wang.jar','Wang/bundle/package.json','Wang/bundle/syntaxes/wang.tmLanguage.json','Wang/bundle/snippets/wang.json')
$descriptor = ([xml]$xml).'idea-plugin'
$download = "https://github.com/neko233-com/wang-mig/releases/download/v$version/$zip"
@"
<plugins>
  <plugin id="$($descriptor.id)" url="$download" version="$version">
    <name>Wang</name>
    $($descriptor.'idea-version'.OuterXml)
  </plugin>
</plugins>
"@ | Set-Content "$out/updatePlugins.xml"

# OpenIDEA has its own plugin API. Keep the pinned SDK out of Wang's workspace.
$rev = '11134b72c0ec60a5fad7ae430f24840729e75158'
$sdk = "$root/target/openidea-sdk"
if (!(Test-Path "$sdk/$rev.ready")) {
    $archive = "$root/target/oi-sdk-$rev.zip"
    if (!(Test-Path $archive)) {
        Invoke-WebRequest "https://codeload.github.com/l0ng-ai/openidea/zip/$rev" -OutFile "$stage/sdk.zip"
        Copy-Item "$stage/sdk.zip" $archive
    }
    if ((Get-FileHash $archive).Hash -ne '7B4BD71263E07A937207439E07AEB814AB633AAB52B1379B651315B345E42CFD') { throw "Invalid OpenIDEA SDK archive: $archive" }
    $null = New-Item -ItemType Directory -Path $sdk -Force
    Expand-Archive -LiteralPath $archive -DestinationPath "$stage/sdk"
    Copy-Item "$stage/sdk/openidea-$rev/sdk" $sdk -Force -Recurse
    Copy-Item -LiteralPath "$stage/sdk/openidea-$rev/LICENSE","$stage/sdk/openidea-$rev/NOTICE" -Destination $sdk
    New-Item -ItemType File "$sdk/$rev.ready" | Out-Null
}
# The plugin includes the pinned Apache-2.0 SDK. A ready cache must contain
# the exact original license and notice, not generated or substituted text.
$sdkLicensePins = @{
    LICENSE = 'CFC7749B96F63BD31C3C42B5C471BF756814053E847C10F3EB003417BC523D30'
    NOTICE = 'A8B1E455AFA14CE149CE8A839CE1C793BEADBF01CB3D853783E9B5395D1D9026'
}
foreach ($leaf in $sdkLicensePins.Keys) {
    $input = Get-Item -LiteralPath "$sdk/$leaf" -Force
    if ($input.PSIsContainer -or $input.LinkType -or (Get-FileHash -LiteralPath $input.FullName -Algorithm SHA256).Hash -cne $sdkLicensePins[$leaf]) {
        throw "Pinned OpenIDEA SDK $leaf is missing or invalid; use a verified SDK cache for $rev"
    }
}
$env:CARGO_TARGET_DIR = "$root/target/editor-cargo"
$openidea = New-EditorInput 'openidea' @('Cargo.toml','Cargo.lock','src/lib.rs')
$manifest = "$openidea/Cargo.toml"
cargo test --manifest-path $manifest
cargo build --manifest-path $manifest --release --target wasm32-wasip2
$oi = "$stage/openidea"
$null = New-Item -ItemType Directory -Path $oi
(Get-Content editors/openidea/plugin.toml -Raw).Replace('@VERSION@', $version) | Set-Content "$oi/plugin.toml"
Copy-Item editors/openidea/languages $oi -Recurse
Copy-Item "$env:CARGO_TARGET_DIR/wasm32-wasip2/release/wang_openidea.wasm" "$oi/plugin.wasm"
$pluginLicense = Get-Item -LiteralPath editors/openidea/LICENSE -Force
if ($pluginLicense.PSIsContainer -or $pluginLicense.LinkType -or !$pluginLicense.Length) { throw 'Invalid OpenIDEA plugin MIT LICENSE' }
Copy-Item -LiteralPath $pluginLicense.FullName -Destination "$oi/LICENSE"
Copy-Item -LiteralPath "$sdk/LICENSE" -Destination "$oi/OPENIDEA-SDK-LICENSE"
Copy-Item -LiteralPath "$sdk/NOTICE" -Destination "$oi/OPENIDEA-SDK-NOTICE"
Pack $oi "neko233-com.wang-$version.oiplugin" @('plugin.toml','plugin.wasm','languages/wang.toml','LICENSE','OPENIDEA-SDK-LICENSE','OPENIDEA-SDK-NOTICE') -ExactInventory
Write-Host "Editor packages: $out"
