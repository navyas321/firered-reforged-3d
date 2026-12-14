# Runs the slow tests listed in slow-tests.txt, each alone in its own process (cargo test -- --ignored --exact), release build, no window.
# Fails (exit 1) when one fails or when one does not run exactly one test (a listed test that was renamed or removed counts as a failure).
# Every test is run even after a failure, so one red run shows all of them.
# cargo writes its progress to stderr: that is not an error; the exit code and the result line decide.
# A passing test shows its last 25 lines. A failing one shows its WHOLE cargo output, so every rustc error block (error[E0597] with its
# --> place and notes) is in the CI log (#705: three E0597 were cut off by the last 25 lines). When a later test fails to COMPILE with the
# very same error blocks (one compile failure fails every listed test), it names the test above that printed them in full instead of printing
# them again. A test that compiled and failed is always printed whole (its panic is its own, whatever cargo's last error line says).
# -List and -Cargo are for tools/test-run-slow-tests.ps1 (a list of its own and a stand-in cargo); CI passes neither.
param([string]$List = '', [string]$Cargo = 'cargo')
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
if (-not $List) { $List = Join-Path $root 'slow-tests.txt' }
if (Test-Path (Join-Path $PSScriptRoot 'cargo\bin')) {
    $env:RUSTUP_HOME = Join-Path $PSScriptRoot 'rustup'
    $env:CARGO_HOME = Join-Path $PSScriptRoot 'cargo'
    $env:PATH = "$env:CARGO_HOME\bin;C:\msys64\mingw64\bin;$env:PATH"
}
Push-Location $root
$failed = @()
$printed = @{}   # the error lines of a failure printed in full -> the test that printed them
try {
    $lines = Get-Content -LiteralPath $List | Where-Object { $_.Trim() -and -not $_.TrimStart().StartsWith('#') }
    if (-not $lines) { throw "$List lists no test" }
    foreach ($line in $lines) {
        $crate, $name = $line.Trim() -split '\s+', 2
        $target = switch ($crate) {
            'lib' { @('--lib', '--no-default-features') }
            'bin' { @('--bin', 'firered-native-prototype') }
            default { throw "slow-tests.txt: '$line' must start with lib or bin" }
        }
        "=== $line"
        $out = & $Cargo test --release --locked @target -- --ignored --exact $name --nocapture 2>&1 | ForEach-Object { "$_" }
        $code = $LASTEXITCODE
        if ($code -ne 0 -or -not ($out -match '1 passed; 0 failed')) {
            $failed += $line
            # A compile failure (cargo's "could not compile") is keyed on its whole error blocks: each line starting "error" and the lines
            # under it up to the next blank line (place, code, notes). A failure that is not a compile failure is always printed whole.
            $key = ''
            if ($out -match '^error: could not compile ') {
                $blocks = New-Object System.Collections.Generic.List[string]; $in = $false
                foreach ($o in $out) {
                    if ($o -match '^error') { $in = $true } elseif (-not $o.Trim()) { $in = $false }
                    if ($in) { $blocks.Add($o) }
                }
                $key = $blocks -join "`n"
            }
            if ($key -and $printed.ContainsKey($key)) {
                "(the same compile errors as '$($printed[$key])' above, whose whole cargo output is printed there; its last 25 lines:)"
                $out | Select-Object -Last 25
            } else {
                if ($key) { $printed[$key] = $line }
                "--- the whole cargo output of $line ($($out.Count) lines, exit $code):"
                $out
            }
            "::error::slow test failed or did not run: $line"
        } else {
            $out | Select-Object -Last 25
        }
    }
} finally { Pop-Location }
if ($failed) { "FAILED:"; $failed; exit 1 }
'all slow tests passed'
