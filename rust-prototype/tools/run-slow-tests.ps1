# Runs the slow tests listed in slow-tests.txt, each alone in its own process (cargo test -- --ignored --exact), release build, no window.
# Fails (exit 1) when one fails or when one does not run exactly one test (a listed test that was renamed or removed counts as a failure).
# Every test is run even after a failure, so one red run shows all of them.
# cargo writes its progress to stderr: that is not an error; the exit code and the result line decide.
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
if (Test-Path (Join-Path $PSScriptRoot 'cargo\bin')) {
    $env:RUSTUP_HOME = Join-Path $PSScriptRoot 'rustup'
    $env:CARGO_HOME = Join-Path $PSScriptRoot 'cargo'
    $env:PATH = "$env:CARGO_HOME\bin;C:\msys64\mingw64\bin;$env:PATH"
}
Push-Location $root
$failed = @()
try {
    $lines = Get-Content (Join-Path $root 'slow-tests.txt') | Where-Object { $_.Trim() -and -not $_.TrimStart().StartsWith('#') }
    if (-not $lines) { throw 'slow-tests.txt lists no test' }
    foreach ($line in $lines) {
        $crate, $name = $line.Trim() -split '\s+', 2
        $target = switch ($crate) {
            'lib' { @('--lib', '--no-default-features') }
            'bin' { @('--bin', 'firered-native-prototype') }
            default { throw "slow-tests.txt: '$line' must start with lib or bin" }
        }
        "=== $line"
        $out = cargo test --release --locked @target -- --ignored --exact $name --nocapture 2>&1 | ForEach-Object { "$_" }
        $code = $LASTEXITCODE
        $out | Select-Object -Last 25
        if ($code -ne 0 -or -not ($out -match '1 passed; 0 failed')) {
            $failed += $line
            "::error::slow test failed or did not run: $line"
        }
    }
} finally { Pop-Location }
if ($failed) { "FAILED:"; $failed; exit 1 }
'all slow tests passed'
