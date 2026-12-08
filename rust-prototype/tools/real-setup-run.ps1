param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Setup = $env:FR3D_SETUP_EXE,
    [string]$Rom = $env:FR3D_TEST_ROM,
    [string]$LetsGo = $env:FR3D_LETSGO,
    [string]$Update = $env:FR3D_LETSGO_UPDATE,
    [string]$Keys = $env:FR3D_KEYS
)
# Playtest check C11 (kind_of_run "script-run"): one real Setup run on this PC's own game files, into the run's own folder $Out (Setup's
# install, its TEMP and its result all live under $Out; the owner's installed files are not read). It is installer/test-setup.ps1
# (install, validate, import, uninstall) with TEMP moved into $Out, so the run leaves its evidence there. test-setup.ps1 does touch one
# thing of the owner's: Windows has one uninstall entry for the game (HKCU), so it exports the real entry, lets Setup replace it for the
# run, and puts the exported one back at the end.
# The files are named, never looked for: -Setup or FR3D_SETUP_EXE, -Rom or FR3D_TEST_ROM (a FireRed file); for the Let's Go part also
# -LetsGo or FR3D_LETSGO with -Keys or FR3D_KEYS (and -Update or FR3D_LETSGO_UPDATE if there is one). A file that is named and not there
# is no result, never skipped.
# Writes setup-run.ok in $Out last, only when every check passed. Exit 0 = passed, 1 = a check failed, 3 = no result (a file missing).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$okFile = Join-Path $Out 'setup-run.ok'
if (Test-Path -LiteralPath $okFile) { Remove-Item -LiteralPath $okFile }
if (-not $Setup -or -not (Test-Path -LiteralPath $Setup)) { Write-Host 'no Setup exe: pass -Setup or set FR3D_SETUP_EXE'; exit 3 }
if (-not $Rom -or -not (Test-Path -LiteralPath $Rom)) { Write-Host 'no FireRed ROM: pass -Rom or set FR3D_TEST_ROM'; exit 3 }
if ($LetsGo -and -not (Test-Path -LiteralPath $LetsGo)) { Write-Host "the Let's Go file named is not there: $LetsGo"; exit 3 }
if ($LetsGo -and (-not $Keys -or -not (Test-Path -LiteralPath $Keys))) { Write-Host "a Let's Go run needs its keys file: pass -Keys or set FR3D_KEYS"; exit 3 }
if ($Update -and -not (Test-Path -LiteralPath $Update)) { Write-Host "the Let's Go update file named is not there: $Update"; exit 3 }
$tmp = Join-Path $Out 'tmp'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TEMP = $tmp; $env:TMP = $tmp
$test = Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'installer\test-setup.ps1'
$log = Join-Path $Out 'setup-run.log'
$args2 = @('-NoProfile', '-File', $test, '-Setup', $Setup, '-Rom', $Rom)
if ($LetsGo) { $args2 += @('-LetsGo', $LetsGo, '-Keys', $Keys) }
if ($Update) { $args2 += @('-Update', $Update) }
# Windows PowerShell 5.1 turns a child's stderr line into an error record; under 'Stop' that would end this script before the child's
# exit code is read. The child's own exit code is the verdict.
$ErrorActionPreference = 'Continue'
$null = & powershell.exe @args2 *> $log
$code = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($code -ne 0) { Write-Host "Setup run failed, exit $code (see $log)"; exit 1 }
Set-Content -LiteralPath $okFile -Value 'setup run passed' -Encoding ASCII
exit 0
