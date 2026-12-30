# Current Wang CLI golden corpus

Six small source cases compare the official Rust-hosted Wang CLI output,
exit code and diagnostics. Existing input and expected files retain their
exact bytes. No self-hosted compiler, C toolchain or fallback is required.

## Layout

```text
tests/golden-cli/
  README.md
  cases/<case-name>/
    Input.wang | Input.test.wang   # source fed to the compiler
    expected.json                 # invocations and expected result
    *.stdout.txt / *.stderr.txt    # exact expected streams
```

`expected.json`:

```json
{
  "description": "why this case exists",
  "input": "Input.wang",
  "invocations": [
    {
      "name": "check",
      "args": ["check", "<input>"],
      "exit": 0,
      "stdout": "check.stdout.txt",
      "stderr": null
    }
  ]
}
```

`<input>` is replaced by the absolute path of the case input. `null` means
the stream must be empty; a file name means the stream must match that file.

## Running the gate

```powershell
$env:CWANG = '0'
pwsh -NoProfile -File scripts/verify-cli-goldens.ps1 -WangBin ./target/debug/wang
# With one named case:
pwsh -NoProfile -File scripts/verify-cli-goldens.ps1 -WangBin ./target/debug/wang -Case hello-run
```

The caller supplies an existing official compiler explicitly or via
`WANG_BIN` / normal Rust build path. Missing compiler is a failure. Nothing
is built or downloaded.

## Normalisation

Both actual and expected text go through the same rules before comparison:

- CRLF becomes LF; a leading UTF-8 BOM is removed.
- The case directory becomes `<case>` and `<case>\` becomes `<case>/`.
- Test durations `(N ms)` become `(<ms>)`.

Anything else is compared byte for byte. Do not edit an expectation just to make a red
case green; a changed expectation is a language/compiler behaviour change and needs review.

## Corpus

| Case | Invocation | What it pins |
| --- | --- | --- |
| `hello-run` | `run` | minimal program output and exit 0 |
| `check-ok` | `check`, `run` | class/function/call accepted and executed |
| `type-error` | `check` | stable type-mismatch diagnostic, exit 1 |
| `parse-error` | `check` | stable parser diagnostics, exit 1 |
| `runtime-error` | `run` | stable out-of-bounds diagnostic, exit 1 |
| `test-runner` | `test -j 1` | `@Test` discovery, summary line, normalised durations |

The corpus is intentionally small. It covers the `run`, `check` and `test`
surfaces that the current compiler must match.
