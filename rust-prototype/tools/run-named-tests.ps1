param(
    [Parameter(Mandatory = $true)][string]$Out,
    # The tests' full names, comma-joined (powershell.exe -File gives a parameter one value).
    [Parameter(Mandatory = $true)][string]$Tests
)
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
# Playtest check script (kind_of_run "script-run"): the named tests only, headless, no window. Writes named-tests.ok in $Out last,
# only when every named test passed: each one, by its exact name, has its own "test <name> ... ok" line. Exit 0 = passed, 1 = a named
# test failed or did not run, or the build failed, 3 = no result (no cargo on this PC).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$okFile = Join-Path $Out 'named-tests.ok'
if (Test-Path -LiteralPath $okFile) { Remove-Item -LiteralPath $okFile }
$proto = Split-Path $PSScriptRoot -Parent
# No cargo on this PC: no result (exit 3), the only case that is not a verdict.
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Write-Host 'no cargo on this PC: no result'; exit 3 }
$log = Join-Path $Out 'named-tests.log'
Push-Location $proto
try {
    $filters = @($Tests -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    & cargo test --release --locked -- --exact @filters *> $log
    $code = $LASTEXITCODE
} finally { Pop-Location }
$text = if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Raw } else { '' }
# No "test result" line: the tests never ran. A build that failed is a failure (exit 1, cargo's exit named), not "no result".
if ($text -notmatch 'test result') { Write-Host "the build failed: cargo exit $code, no test ran (see $log)"; exit 1 }
$missing = @($filters | Where-Object { $text -notmatch ('(?m)^test ' + [regex]::Escape($_) + ' \.\.\. ok' + [char]13 + '?$') })
if ($code -ne 0 -or $missing.Count -gt 0) { Write-Host "exit $code; named tests that did not pass: $($missing -join ', ')"; exit 1 }
Set-Content -LiteralPath $okFile -Value "passed: $($filters -join ', ')" -Encoding ASCII
exit 0
