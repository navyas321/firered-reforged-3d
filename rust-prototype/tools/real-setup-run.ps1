param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Setup = $env:FR3D_SETUP_EXE,
    [string]$Rom = $env:FR3D_TEST_ROM,
    [string]$LetsGo = $env:FR3D_LETSGO
)
# Playtest check C11 (kind_of_run "script-run"): one real Setup run on this PC's own game files, into the run's own folder $Out (Setup's
# install, its TEMP and its result all live under $Out; the owner's installed files are not read). It is installer/test-setup.ps1
# (install, validate, import, uninstall) with TEMP moved into $Out, so the run leaves its evidence there. test-setup.ps1 does touch one
# thing of the owner's: Windows has one uninstall entry for the game (HKCU), so it exports the real entry, lets Setup replace it for the
# run, and puts the exported one back at the end.
# The files are named, never looked for: -Setup or FR3D_SETUP_EXE, -Rom or FR3D_TEST_ROM (a FireRed file), -LetsGo or FR3D_LETSGO.
# Writes setup-run.ok in $Out last, only when every check passed. Exit 0 = passed, 1 = a check failed, 3 = no result (no Setup exe or no ROM).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$okFile = Join-Path $Out 'setup-run.ok'
if (Test-Path -LiteralPath $okFile) { Remove-Item -LiteralPath $okFile }
if (-not $Setup -or -not (Test-Path -LiteralPath $Setup)) { Write-Host 'no Setup exe: pass -Setup or set FR3D_SETUP_EXE'; exit 3 }
if (-not $Rom -or -not (Test-Path -LiteralPath $Rom)) { Write-Host 'no FireRed ROM: pass -Rom or set FR3D_TEST_ROM'; exit 3 }
$tmp = Join-Path $Out 'tmp'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TEMP = $tmp; $env:TMP = $tmp
$test = Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'installer\test-setup.ps1'
$log = Join-Path $Out 'setup-run.log'
$args2 = @('-NoProfile', '-File', $test, '-Setup', $Setup, '-Rom', $Rom)
if ($LetsGo -and (Test-Path -LiteralPath $LetsGo)) { $args2 += @('-LetsGo', $LetsGo) }
$null = & powershell.exe @args2 *> $log
$code = $LASTEXITCODE
if ($code -ne 0) { Write-Host "Setup run failed, exit $code (see $log)"; exit 1 }
Set-Content -LiteralPath $okFile -Value 'setup run passed' -Encoding ASCII
exit 0
