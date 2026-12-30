# Windows x64 CPU window regression fixtures

Run on a logged-in Windows x64 desktop with the exact locally verified Wang
compiler. The native programs open their own short-lived Win32 tool windows
using show policy 0. They request no activation and need no user interaction.
Only the process started by the close-request test receives a window message.

| Program | Required observation |
| --- | --- |
| EventStream | A 113-byte poll returns the first lifecycle record. Short and stale reads leave the next records intact. Exact 176-byte and 48-byte reads succeed. |
| FrameTransaction | Two independent windows, full and dirty WGCP frames, immutable owned pixels, rejected partial commits and duplicate tiles, cancellation, zero-dirty commit, exact RGBA client readback, handle retirement. |
| WindowMetrics | WGW1 selects extent 128 for a small client and 256 for a scaled client larger than 2048 pixels per edge. The fixture requests metrics only and submits no large frame. |
| CloseRequest | The OS message pump reports a real advisory close request as WGIE kind 12. Window info remains valid until the owner closes the handle. |
| VmBoundary | All nine calls return typed Unsupported in source VM and WBC. Run this negative check only in those modes. |

Run from the Wang repository root in PowerShell 7. Use a new scratch output
directory so an old build cannot satisfy a failed check.

~~~powershell
$env:CWANG = '0'
$compiler = (Resolve-Path ./target/release/wang.exe).Path
$fixtures = 'tests/fixtures/GuiCpuWindow'
$out = Join-Path '.wang-tmp' ('GuiWindow-' + [guid]::NewGuid().ToString('N'))
foreach ($case in 'EventStream', 'FrameTransaction', 'WindowMetrics', 'CloseRequest') {
    & $compiler build "$fixtures/$case.wang" -o $out
    if ($LASTEXITCODE) { throw "build failed for $case" }
    $child = Start-Process "$out/$case.exe" -WindowStyle Hidden -PassThru
    try {
        if ($case -eq 'CloseRequest') {
            for ($attempt = 0; $attempt -lt 100; $attempt++) {
                $child.Refresh()
                if ($child.HasExited -or $child.MainWindowHandle -ne [IntPtr]::Zero) { break }
                Start-Sleep -Milliseconds 15
            }
            if ($child.HasExited -or !$child.CloseMainWindow()) { throw 'window unavailable' }
        }
        if (!$child.WaitForExit(5000) -or $child.ExitCode) { throw "$case failed" }
    } finally {
        if (!$child.HasExited) { $child.Kill($true); $child.WaitForExit() }
        $child.Dispose()
    }
}
~~~

The source VM and executable WBC checks are explicit negative tests. Keep
their outputs separate from the native artifacts.

~~~powershell
& $compiler run "$fixtures/VmBoundary.wang"
if ($LASTEXITCODE) { throw 'source VM boundary failed' }
& $compiler build-bin "$fixtures/VmBoundary.wang" --backend vm -o "$out/vm"
if ($LASTEXITCODE) { throw 'WBC lowering failed' }
& "$out/vm/VmBoundary.exe"
if ($LASTEXITCODE) { throw 'WBC boundary failed' }
~~~

The frame comparison observes the owned client through WM_PRINTCLIENT.
Physical display scanout, keyboard, mouse, IME candidate placement, GPU
presentation and interactive focus require separate verification.
