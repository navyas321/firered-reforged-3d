param(
    [Parameter(Mandatory = $true)][string]$Out,
    # The tests' full names, comma-joined (powershell.exe -File gives a parameter one value).
    [Parameter(Mandatory = $true)][string]$Tests
)
# Playtest check script (kind_of_run "script-run"): the named tests only, headless, no window. Writes named-tests.ok in $Out last,
# only when every named test passed: each one, by its exact name, has its own "test <name> ... ok" line. Exit 0 = passed, 1 = a named
# test failed or did not run, 3 = no result (the build did not run).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$okFile = Join-Path $Out 'named-tests.ok'
if (Test-Path -LiteralPath $okFile) { Remove-Item -LiteralPath $okFile }
$proto = Split-Path $PSScriptRoot -Parent
$log = Join-Path $Out 'named-tests.log'
Push-Location $proto
try {
    $filters = @($Tests -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    & cargo test --release --locked -- --exact @filters *> $log
    $code = $LASTEXITCODE
} finally { Pop-Location }
$text = if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Raw } else { '' }
if ($text -notmatch 'test result') { Write-Host 'no test result'; exit 3 }
$missing = @($filters | Where-Object { $text -notmatch ('(?m)^test ' + [regex]::Escape($_) + ' \.\.\. ok' + [char]13 + '?$') })
if ($code -ne 0 -or $missing.Count -gt 0) { Write-Host "exit $code; named tests that did not pass: $($missing -join ', ')"; exit 1 }
Set-Content -LiteralPath $okFile -Value "passed: $($filters -join ', ')" -Encoding ASCII
exit 0
