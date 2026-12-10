param(
    # The setup being released (or tested).
    [Parameter(Mandatory = $true)][string]$Setup,
    # The setup of the version players have now (the last published release).
    [Parameter(Mandatory = $true)][string]$Previous,
    # Optional: a save and its config.ini to carry through the update (your own files, by path; never
    # committed). Without them the previous version's game makes a save of a new game.
    [string]$Save,
    [string]$Config
)
# The update test, run by CI on every release pull request and release tag build (and locally with -Save):
#   install the previous release -> its game writes a save -> update with the new setup -> the save and
#   the settings are byte-identical -> the new game reads the same progress, saves it, and reads it again
#   -> the new game's data check -> uninstall. Exit code 1 on any failed check.
# Hidden and silent: every program is started without a window. ASCII only (PowerShell 5.1 reads cp1252).
$ErrorActionPreference = 'Stop'
# Each game reads the data its own Setup installed beside it, as a player's game does (lib.rs data_file). CI sets
# FR3D_GAME_DATA to the data this build was made with, and a game reads that folder whenever it is set: the previous
# release's game would then read this release's data, not its own (v0.20.0's check: the 0.19.4 game stopped on it, exit 1).
Remove-Item Env:FR3D_GAME_DATA -ErrorAction SilentlyContinue
# The machine lock (LG-19, rust-prototype/tools/pc-lock.ps1): an update test is one heavy job; it waits while another
# session's smoke set, import or Setup test holds the slot (CI skips the lock). Taken before the mutex below, so a
# second test waits instead of stopping.
. (Join-Path (Split-Path $PSScriptRoot -Parent) 'rust-prototype/tools/pc-lock.ps1')
$pcLock = Enter-PcLock -Slot heavy -Job 'installer/test-update.ps1'
# Shares the setup test's lock: both use the one Add/Remove Programs entry.
$lock = New-Object System.Threading.Mutex($false, 'Local\FireRedReforged3D-setup-test')
try { $held = $lock.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $held = $true }
if (-not $held) { Write-Host 'Another setup test is running; try again when it has finished.'; Exit-PcLock $pcLock; exit 1 }
$Setup = (Resolve-Path $Setup).Path
$Previous = (Resolve-Path $Previous).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('fr3d-update-test-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
$dir = Join-Path $root 'FireRed Reforged 3D'
$result = Join-Path $root 'result.json'
New-Item -ItemType Directory -Force $root | Out-Null
$script:failed = 0
# A test install registers itself in Add/Remove Programs like a real one; keep any real entry safe.
$regKey = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FireRedReforged3D'
$regPath = 'HKCU:\' + $regKey.Substring(5)
$regBackup = Join-Path ([IO.Path]::GetTempPath()) ('fr3d-update-test-registry-' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.reg')
$hadEntry = Test-Path $regPath
if ($hadEntry) { cmd.exe /c "reg.exe export `"$regKey`" `"$regBackup`" /y >nul 2>&1" }

function Test-Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    if ($Ok) { Write-Host "PASS  $Name $Detail" } else { Write-Host "FAIL  $Name $Detail"; $script:failed++ }
}

function Invoke-Setup([string]$Exe, [string[]]$Arguments) {
    if (Test-Path $result) { Remove-Item $result }
    $quoted = $Arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    $p = Start-Process -FilePath $Exe -ArgumentList $quoted -PassThru -Wait -WindowStyle Hidden
    $json = $null
    if (Test-Path $result) { $json = Get-Content $result -Raw -Encoding UTF8 | ConvertFrom-Json }
    return [pscustomobject]@{ Code = $p.ExitCode; Json = $json }
}

# The game's own account of the save in its folder (--save-report: loads as on start, writes what it
# holds, exits before any window opens). -Now also saves it again in that version's format.
function Get-Report([string]$Tag, [switch]$Now) {
    $out = Join-Path $root "report-$Tag.json"
    $err = Join-Path $root "report-$Tag-stderr.txt"
    $a = @('--save-report', ('"' + $out + '"'))
    if ($Now) { $a += '--save-now' }
    $p = Start-Process -FilePath (Join-Path $dir 'FireRed Reforged 3D.exe') -ArgumentList $a -WorkingDirectory $dir -PassThru -Wait -WindowStyle Hidden -RedirectStandardError $err
    $panic = (Test-Path $err) -and (Select-String -Path $err -Pattern 'panicked' -Quiet)
    # A game that ended badly says why on its error stream: shown here, so a failed check names its cause.
    if (($p.ExitCode -ne 0 -or $panic) -and (Test-Path $err)) { Get-Content $err -Tail 15 | ForEach-Object { Write-Host "  $Tag stderr: $_" } }
    $json = $null
    if (Test-Path $out) { $json = Get-Content $out -Raw -Encoding UTF8 | ConvertFrom-Json }
    return [pscustomobject]@{ Code = $p.ExitCode; Panic = [bool]$panic; Json = $json }
}

# What a player would call their progress, as one comparable line.
function Get-Progress($r) {
    if ($null -eq $r) { return 'no report' }
    $party = @($r.party | ForEach-Object { "$($_.species)/$($_.level)/$($_.experience)/$($_.hp)" }) -join ' '
    $bag = (@($r.bag | ForEach-Object { $_ | ConvertTo-Json -Compress -Depth 6 }) | Sort-Object) -join ' '
    $at = $r.position | ConvertTo-Json -Compress -Depth 6
    $wake = $r.respawn | ConvertTo-Json -Compress -Depth 6
    return "party[$party] bag[$bag] money[$($r.money)] map[$($r.map)] at[$at] respawn[$wake]"
}

function Get-Sum([string]$Path) {
    if (Test-Path $Path) { return (Get-FileHash $Path -Algorithm SHA256).Hash } else { return 'missing' }
}

try {
    # Free commit, free disk and the two Setup files, before anything starts (LG-19).
    Assert-PcPreflight -Path ([IO.Path]::GetTempPath()) -Files @($Setup, $Previous)
    $state = Join-Path $dir 'native-state.json'
    $ini = Join-Path $dir 'config.ini'

    # 1. The version players have now. It registers over the entry kept above, so the date the PC's own install
    #    wrote is cleared first: a previous setup that writes no date must not show that one as its own (the
    #    entry is put back whole at the end).
    if ($hadEntry) { Remove-ItemProperty -Path $regPath -Name 'FireRedMade' -ErrorAction SilentlyContinue }
    $r = Invoke-Setup $Previous @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
    Test-Check 'previous version installs' ($r.Code -eq 0 -and [bool]$r.Json.ok) "(exit $($r.Code))"
    $old = (Get-ItemProperty $regPath -ErrorAction SilentlyContinue).DisplayVersion
    Test-Check 'previous version registered' ([bool]$old) "($old)"
    # Its recorded date is the one that setup itself reports (--status, changing nothing; from 0.7.2), or absent;
    # a setup that reports none records none.
    $recorded = "$((Get-ItemProperty $regPath -ErrorAction SilentlyContinue).FireRedMade)"
    $ps = Invoke-Setup $Previous @('--unattended', '--status', '--dir', $dir, '--result', $result)
    $itsOwn = "$($ps.Json.update.setup.made)"
    Test-Check "the previous version's recorded date is its own" (($recorded -eq '') -or ($itsOwn -ne '' -and $recorded -eq $itsOwn)) "(recorded '$recorded', its own '$itsOwn')"

    # 1a. The window's own question (D-234): this setup must offer itself as an update to that install, also
    #     when both carry one version number (a release published again) or the installed number is higher (a
    #     withdrawn release). --status changes nothing.
    $s = Invoke-Setup $Setup @('--unattended', '--status', '--dir', $dir, '--result', $result)
    $offer = "$($s.Json.update.offer)"
    Test-Check 'this setup offers the update' ($offer -in @('Newer', 'SameNumber', 'Replaces')) "($offer; installed $($s.Json.update.installed.version), this $($s.Json.update.setup.version) made $($s.Json.update.setup.made))"
    $oldMade = "$((Get-ItemProperty $regPath -ErrorAction SilentlyContinue).FireRedMade)"

    # 2. Its game writes a save: the given one loaded and saved again, or a new game's.
    if ($Save) { Copy-Item (Resolve-Path $Save).Path $state -Force }
    if ($Config) { Copy-Item (Resolve-Path $Config).Path $ini -Force }
    $made = Get-Report 'made-by-previous' -Now
    Test-Check 'previous game writes a save' ($made.Code -eq 0 -and -not $made.Panic -and (Test-Path $state) -and "$($made.Json.saved)" -notmatch '^failed') "(exit $($made.Code))"
    $want = Get-Progress $made.Json
    $formatBefore = (Get-Content $state -Raw -Encoding UTF8 | ConvertFrom-Json).save_format
    $before = (Get-Sum $state) + ' ' + (Get-Sum $ini)

    # 3. The update.
    $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
    Test-Check 'update exits 0' ($r.Code -eq 0) "(exit $($r.Code))"
    Test-Check 'update result ok' ([bool]$r.Json.ok) (($r.Json.parts | ForEach-Object { "$($_.part)=$($_.state)" }) -join ', ')
    # BL-3107: Setup's marker (the game will not start while it is there) is gone once the update has ended.
    Test-Check 'the update left no updating marker' (-not (Test-Path (Join-Path $dir '.fr3d-updating')))
    $new = (Get-ItemProperty $regPath -ErrorAction SilentlyContinue).DisplayVersion
    $newMade = "$((Get-ItemProperty $regPath -ErrorAction SilentlyContinue).FireRedMade)"
    Test-Check 'Add/Remove Programs shows the new version' ([bool]$new -and ($new -ne $old -or $newMade -ne $oldMade)) "($old -> $new, made '$oldMade' -> '$newMade')"
    Test-Check 'the install records when its game was made' ($newMade -match '^[1-9][0-9]+$') "('$newMade')"
    $s = Invoke-Setup $Setup @('--unattended', '--status', '--dir', $dir, '--result', $result)
    Test-Check 'nothing more is offered after the update' ("$($s.Json.update.offer)" -eq 'Nothing') "($($s.Json.update.offer))"
    Test-Check 'the update left the save and the settings byte-identical' (((Get-Sum $state) + ' ' + (Get-Sum $ini)) -eq $before)

    # 4. The new game reads the same progress, saves it, and reads it again.
    $load = Get-Report 'load'
    Test-Check 'new game loads the save' ($load.Code -eq 0 -and -not $load.Panic -and $null -ne $load.Json) "(exit $($load.Code))"
    Test-Check 'same progress after the update' ((Get-Progress $load.Json) -eq $want) "($want)"
    $saved = Get-Report 'save' -Now
    Test-Check 'new game saves it' ($saved.Code -eq 0 -and -not $saved.Panic -and "$($saved.Json.saved)" -notmatch '^failed') "(exit $($saved.Code))"
    Test-Check 'same progress in the save it wrote' ((Get-Progress $saved.Json) -eq $want)
    $again = Get-Report 'load-again'
    Test-Check 'same progress when read again' ($again.Code -eq 0 -and -not $again.Panic -and (Get-Progress $again.Json) -eq $want)
    $formatAfter = (Get-Content $state -Raw -Encoding UTF8 | ConvertFrom-Json).save_format
    Test-Check 'the save format never goes back' ([int]$formatAfter -ge [int]$formatBefore) "($formatBefore -> $formatAfter)"

    # 5. The updated game validates its maps, warps and textures.
    $err = Join-Path $root 'check-stderr.txt'
    $p = Start-Process -FilePath (Join-Path $dir 'FireRed Reforged 3D.exe') -ArgumentList @('--check', '--no-rom-assets') -WorkingDirectory $dir -PassThru -Wait -WindowStyle Hidden -RedirectStandardError $err
    Test-Check 'updated game data check' ($p.ExitCode -eq 0 -and -not (Select-String -Path $err -Pattern 'panicked' -Quiet)) "(exit $($p.ExitCode))"

    # 6. Remove it with the installed copy of setup, as Add/Remove Programs does.
    $r = Invoke-Setup (Join-Path $dir 'Setup.exe') @('--unattended', '--uninstall', '--dir', $dir, '--result', $result)
    Test-Check 'uninstall exits 0' ($r.Code -eq 0) "(exit $($r.Code))"
    $gone = $false
    foreach ($i in 1..30) { if (-not (Test-Path $dir)) { $gone = $true; break }; Start-Sleep -Milliseconds 500 }  # fg-wait-ok
    Test-Check 'uninstall removed the folder' $gone
} finally {
    Exit-PcLock $pcLock
    cmd.exe /c "reg.exe delete `"$regKey`" /f >nul 2>&1"
    if ($hadEntry) {
        cmd.exe /c "reg.exe import `"$regBackup`" >nul 2>&1"
        Remove-Item $regBackup -ErrorAction SilentlyContinue
        Write-Host 'restored the existing Add/Remove Programs entry'
    }
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
if ($script:failed) { Write-Host "$($script:failed) check(s) failed"; exit 1 }
Write-Host 'All update checks passed'
# The clean-up above ends with reg.exe, which answers 1 when the entry is already gone; a caller that reads
# $LASTEXITCODE (the CI step does) must get this script's own result.
exit 0
