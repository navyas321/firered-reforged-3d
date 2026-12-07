param(
    [Parameter(Mandatory = $true)][string]$Out,
    [Parameter(Mandatory = $true)][string[]]$Tests
)
# Playtest check script (kind_of_run "script-run"): the named tests only, headless, no window. Writes named-tests.ok in $Out last,
# only when every named test passed. Exit 0 = passed, 1 = a test failed, 3 = no result (the build did not run).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$okFile = Join-Path $Out 'named-tests.ok'
if (Test-Path -LiteralPath $okFile) { Remove-Item -LiteralPath $okFile }
$proto = Split-Path $PSScriptRoot -Parent
$log = Join-Path $Out 'named-tests.log'
Push-Location $proto
try {
    $filters = @($Tests | ForEach-Object { $_ })
    & cargo test --release --locked -- @filters *> $log
    $code = $LASTEXITCODE
} finally { Pop-Location }
$text = if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Raw } else { '' }
if ($text -notmatch 'test result') { Write-Host 'no test result'; exit 3 }
$passed = [regex]::Matches($text, '(?m)^test (\S+) \.\.\. ok').Count
if ($code -ne 0 -or $passed -lt $filters.Count) { Write-Host "named tests failed or missing: $passed passed of $($filters.Count) named, exit $code"; exit 1 }
Set-Content -LiteralPath $okFile -Value "passed $passed" -Encoding ASCII
exit 0
