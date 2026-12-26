param(
    [Parameter(Mandatory = $true)][string]$Setup,
    [string]$Rom,
    [string]$LetsGo,
    [string]$Update,
    [string]$Keys,
    [switch]$KeepInstall
)
# Automated checks of the setup exe, run by CI (game only) and locally (pass your own files):
#   install -> files, settings, uninstall entry -> installed game validates its data -> imports
#   -> uninstall removes everything. Exit code 1 on any failed check.
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Stop'
# The machine lock (LG-19, rust-prototype/tools/pc-lock.ps1): a Setup test is one heavy job; it waits while another
# session's smoke set, import or Setup test holds the slot (CI skips the lock). Taken before the mutex below, so a
# second test waits instead of stopping.
. (Join-Path (Split-Path $PSScriptRoot -Parent) 'rust-prototype/tools/pc-lock.ps1')
$pcLock = Enter-PcLock -Slot heavy -Job 'installer/test-setup.ps1'
# Two runs at once would restore each other's temporary Add/Remove entry over the real one.
$lock = New-Object System.Threading.Mutex($false, 'Local\FireRedReforged3D-setup-test')
try { $held = $lock.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $held = $true }
if (-not $held) { Write-Host 'Another setup test is running; try again when it has finished.'; Exit-PcLock $pcLock; exit 1 }
$Setup = (Resolve-Path $Setup).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('fr3d-setup-test-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
$dir = Join-Path $root 'FireRed Reforged 3D'
$result = Join-Path $root 'result.json'
New-Item -ItemType Directory -Force $root | Out-Null
$script:failed = 0
$script:calls = 0
$script:StuckMinutes = 5       # a Setup call that shows no progress (no new log or trail line, no file written) AND used no processor time for this long is stuck, as the run watchdog judges
# A test install registers itself in its OWN Add/Remove Programs entry (setup's --register-as: the real registration code, under
# HKCU\Software\FR3DSetupTest-<name>), never the player's: there is nothing of the player's to back up or put back, and a killed
# run leaves only this key, never the player's entry.
$regName = 'setup-test-' + [guid]::NewGuid().ToString('N').Substring(0, 8)
$regPath = 'HKCU:\Software\FR3DSetupTest-' + $regName

function Test-Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    if ($Ok) { Write-Host "PASS  $Name $Detail" } else { Write-Host "FAIL  $Name $Detail"; $script:failed++ }
}

function Invoke-Setup([string]$Exe, [string[]]$Arguments) {
    if (Test-Path $result) { Remove-Item $result }
    $quoted = ($Arguments + @('--register-as', $regName)) | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    # Not -Wait for ever: a Setup that shows no progress (no new line in its log or trail, no file written) and used no processor time for StuckMinutes is stopped by its own pid and the call FAILS with
    # Setup's own trail printed (C11 12-21: an update call waited 26 minutes with no CPU and the next call's trail overwrote where it stood). Each call's trail is kept beside the run.
    $p = Start-Process -FilePath $Exe -ArgumentList $quoted -PassThru
    $trail = Join-Path ([IO.Path]::GetTempPath()) 'fr3d-setup-last.txt'
    $seen = ''; $since = Get-Date; $stuck = $false
    while (-not $p.WaitForExit(30000)) {
        $p.Refresh()
        $now = '{0}|{1}|{2}|{3}' -f $p.TotalProcessorTime.TotalSeconds, (Get-Item -LiteralPath $trail -ErrorAction SilentlyContinue).LastWriteTimeUtc.Ticks, (Get-Item -LiteralPath (Join-Path $dir 'setup-log.txt') -ErrorAction SilentlyContinue).LastWriteTimeUtc.Ticks, $p.WorkingSet64
        if ($now -ne $seen) { $seen = $now; $since = Get-Date }
        elseif (((Get-Date) - $since).TotalMinutes -ge $script:StuckMinutes) { $stuck = $true; break }
    }
    if (Test-Path -LiteralPath $trail) { $script:calls++; Copy-Item -LiteralPath $trail -Destination (Join-Path $root ('setup-trail-{0}.txt' -f $script:calls)) -Force }
    if ($stuck) {
        Write-Host ('STUCK  Setup made no progress for {0} minutes (pid {1}); its trail:' -f $script:StuckMinutes, $p.Id)
        if (Test-Path -LiteralPath $trail) { Get-Content -LiteralPath $trail -Tail 12 | ForEach-Object { Write-Host ('   ' + $_) } }
        # The last trail line is the step it began and did not end. A wait the trail does not name is in what follows: the log's end, what Setup started and
        # what its threads wait on (C11 12-21: the step was never named).
        $log = Join-Path $dir 'setup-log.txt'
        if (Test-Path -LiteralPath $log) { Write-Host '   its log ends:'; Get-Content -LiteralPath $log -Tail 8 | ForEach-Object { Write-Host ('   ' + $_) } } else { Write-Host '   it has no setup-log.txt yet' }
        Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)" | ForEach-Object { Write-Host ('   child pid {0} {1}' -f $_.ProcessId, $_.CommandLine) }
        $p.Refresh()
        $waits = $p.Threads | ForEach-Object { if ($_.ThreadState -eq 'Wait') { [string]$_.WaitReason } else { [string]$_.ThreadState } } | Group-Object | ForEach-Object { '{0} x{1}' -f $_.Name, $_.Count }
        Write-Host ('   its threads: ' + ($waits -join ', '))
        & taskkill.exe /PID $p.Id /T /F | Out-Null
        return [pscustomobject]@{ Code = -1; Json = $null }
    }
    $json = $null
    if (Test-Path $result) { $json = Get-Content $result -Raw -Encoding UTF8 | ConvertFrom-Json }
    return [pscustomobject]@{ Code = $p.ExitCode; Json = $json }
}

function Invoke-Game([string[]]$Arguments) {
    $err = Join-Path $root 'game-stderr.txt'
    $p = Start-Process -FilePath (Join-Path $dir 'FireRed Reforged 3D.exe') -ArgumentList $Arguments -WorkingDirectory $dir -PassThru -Wait -RedirectStandardError $err
    $panic = (Test-Path $err) -and (Select-String -Path $err -Pattern 'panicked' -Quiet)
    # The game's own words when it fails (a panic's line, a check's error), for the log (#104: CI printed none).
    $said = if (Test-Path $err) { ((Get-Content $err -Tail 8) -join ' | ') } else { '' }
    return [pscustomobject]@{ Code = $p.ExitCode; Panic = [bool]$panic; Said = $said }
}

try {
    # Free commit, free disk and the Setup file, before anything starts (LG-19).
    Assert-PcPreflight -Path ([IO.Path]::GetTempPath()) -Files @($Setup)

    # 0. What a killed setup could leave (decoys, no real keys): the next start must remove it.
    $temp = [IO.Path]::GetTempPath()
    $staleWork = Join-Path $temp 'FireRed Reforged 3D setup'
    New-Item -ItemType Directory -Force (Join-Path $staleWork 'letsgo\.switch') | Out-Null
    Set-Content (Join-Path $staleWork 'letsgo\.switch\title.keys') 'decoy' -Encoding ASCII
    Set-Content (Join-Path $temp 'fr3d-setup-1.out') 'decoy' -Encoding ASCII
    $staleNext = Join-Path $root 'unregistered\.setup-work'
    New-Item -ItemType Directory -Force $staleNext | Out-Null
    Set-Content (Join-Path $staleNext 'game.nca') 'decoy' -Encoding ASCII
    [IO.File]::WriteAllText((Join-Path $temp 'fr3d-setup-work.txt'), $staleNext)

    # 1. Install the game only.
    $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
    Test-Check 'install exits 0' ($r.Code -eq 0) "(exit $($r.Code))"
    Test-Check 'leftovers of a killed setup removed' (-not (Test-Path $staleWork) -and -not (Test-Path (Join-Path $temp 'fr3d-setup-1.out')) -and -not (Test-Path $staleNext) -and -not (Test-Path (Join-Path $temp 'fr3d-setup-work.txt')))
    Test-Check 'install result ok' ([bool]$r.Json.ok) (($r.Json.parts | ForEach-Object { "$($_.part)=$($_.state)" }) -join ', ')
    foreach ($f in 'FireRed Reforged 3D.exe', 'Setup.exe', 'config.ini', 'FireRed Reforged 3D.ico', 'data\world.json', 'data\battle_all.json', 'assets\shaders\letsgo_field.wgsl') {
        Test-Check "installed $f" (Test-Path (Join-Path $dir $f))
    }
    foreach ($private in 'battle', 'music', 'letsgo', 'letsgo_effects', 'models') {
        Test-Check "no game-file folder assets\$private shipped" (-not (Test-Path (Join-Path $dir "assets\$private")))
    }
    $assetSet = (@(Get-ChildItem (Join-Path $dir 'assets') -Directory | ForEach-Object { $_.Name }) | Sort-Object) -join ','
    Test-Check 'exactly the shipped asset folders' ($assetSet -eq 'shaders,textures') "($assetSet)"
    Test-Check 'the project licence and its map installed' ((Test-Path (Join-Path $dir 'licenses\FireRed-Reforged-3D-LICENSE.txt')) -and (Test-Path (Join-Path $dir 'licenses\FireRed-Reforged-3D-LICENSING.md')))
    Test-Check 'licences and notices installed' ((Test-Path (Join-Path $dir 'licenses\THIRD-PARTY-NOTICES.txt')) -and (Test-Path (Join-Path $dir 'licenses\gba-audio-tools-source\LICENSE')) -and (Test-Path (Join-Path $dir 'licenses\gba-audio-tools-source\BUILD.txt')) -and (Test-Path (Join-Path $dir 'licenses\Poppins-OFL.txt')))
    # Modern's tables are made from Pokemon Showdown's data (MIT): its notice travels with data\modern.json.
    if (Test-Path (Join-Path $dir 'data\modern.json')) {
        $notices = Get-Content (Join-Path $dir 'licenses\THIRD-PARTY-NOTICES.txt') -Raw -ErrorAction SilentlyContinue
        Test-Check 'Pokemon Showdown MIT notice with its data' ((Test-Path (Join-Path $dir 'licenses\pokemon-showdown-LICENSE.txt')) -and ($notices -match 'Pokemon Showdown'))
    }
    $crates = Get-Content (Join-Path $dir 'licenses\rust-crates.txt') -Raw -ErrorAction SilentlyContinue
    Test-Check 'Rust crate notices for the game and setup' ($crates -match '(?m)^bevy \S+ .*\bgame\b' -and $crates -match '(?m)^eframe \S+ .*\bsetup\b' -and $crates -match 'Apache License')
    Test-Check 'MinGW runtime licences and versions' ((Test-Path (Join-Path $dir 'licenses\mingw-runtime\libgcc\COPYING.RUNTIME')) -and (Test-Path (Join-Path $dir 'licenses\mingw-runtime\libwinpthread')) -and ((Get-Content (Join-Path $dir 'licenses\mingw-runtime\README.txt') -Raw) -match 'mingw-w64-x86_64-libstdc\+\+ '))
    Test-Check 'install marker lists the game files' ((Get-Content (Join-Path $dir '.fr3d-install') -ErrorAction SilentlyContinue) -contains 'FireRed Reforged 3D.exe')
    $reg = Get-ItemProperty $regPath -ErrorAction SilentlyContinue
    Test-Check 'Add/Remove Programs entry' ($null -ne $reg -and $reg.InstallLocation -eq $dir) "($($reg.DisplayName) $($reg.DisplayVersion))"

    # 2. The installed game validates its maps, warps and textures (headless, no ROM files needed).
    $g = Invoke-Game @('--check', '--no-rom-assets')
    Test-Check 'installed game data check' ($g.Code -eq 0 -and -not $g.Panic) "(exit $($g.Code)) $($g.Said)"

    # 3. Optional imports with the player's own files.
    if ($Rom) {
        $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--rom', $Rom, '--result', $result)
        Test-Check 'FireRed import' ($r.Code -eq 0 -and $r.Json.ok) "(exit $($r.Code))"
        Test-Check 'battle sprites imported' ((Get-ChildItem (Join-Path $dir 'assets\battle') -File -ErrorAction SilentlyContinue).Count -gt 0)
        Test-Check 'music imported and switched on' ((Test-Path (Join-Path $dir 'assets\music\pallet.wav')) -and ((Get-Content (Join-Path $dir 'config.ini')) -contains 'music=1'))
        Test-Check 'FireRed sounds and cries imported' ((Test-Path (Join-Path $dir 'assets\music\sound\se-5.wav')) -and (Test-Path (Join-Path $dir 'assets\music\sound\cry-0.wav')) -and (Test-Path (Join-Path $dir 'assets\music\sound\cry-387.wav')))
        $themes = 'battle_wild', 'battle_trainer', 'victory_wild', 'victory_trainer', 'caught' | Where-Object { -not (Test-Path (Join-Path $dir "assets\music\$_.wav")) }
        Test-Check 'battle and victory music imported' ($themes.Count -eq 0) "(missing: $($themes -join ', '))"
        $g = Invoke-Game @('--check')
        Test-Check 'installed game data check with ROM assets' ($g.Code -eq 0 -and -not $g.Panic) "(exit $($g.Code)) $($g.Said)"
        Test-Check 'no ROM copy left behind' (@(Get-ChildItem $dir -Recurse -Filter '*.gba').Count -eq 0)
        Test-Check 'temporary work folder removed after the import' (-not (Test-Path (Join-Path ([IO.Path]::GetTempPath()) 'FireRed Reforged 3D setup')))
        # D-58 (BL-2928): an update adds again by itself what an older recipe made, from the remembered file.
        $choices = Join-Path $dir 'setup-choices.json'
        $note = Join-Path $dir 'assets\music\import.json'
        $remembered = (Test-Path $choices) -and ((Get-Content $choices -Raw) -match [regex]::Escape((Split-Path $Rom -Leaf)))
        Test-Check 'the FireRed file location is remembered' $remembered
        # Recipe current: the update adds nothing again (the music note is not rewritten).
        $before = (Get-Item $note).LastWriteTimeUtc
        $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
        Test-Check 'update with the recipe current: nothing added again' ($r.Code -eq 0 -and (Get-Item $note).LastWriteTimeUtc -eq $before -and @($r.Json.parts).Count -eq 2) "(exit $($r.Code), $(@($r.Json.parts).Count) parts)"
        # An older music import (recipe 1 and no rows, as the versions before the rows wrote it; the battle themes
        # missing), the file unchanged: added again. The note's number is whatever the frozen one is, and the note
        # made again holds the row that number became.
        $current = [regex]::Match((Get-Content $note -Raw -Encoding UTF8), '"recipe":\s*(\d+)').Groups[1].Value
        $older = (Get-Content $note -Raw -Encoding UTF8) -replace '"recipe":\s*\d+', '"recipe": 1' -replace '(?s)"rows":\s*\[.*?\]', '"rows": []'
        [IO.File]::WriteAllText($note, $older)
        Remove-Item (Join-Path $dir 'assets\music\battle_wild.wav') -ErrorAction SilentlyContinue
        $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
        $again = ($current -ne '1') -and ((Get-Content $note -Raw -Encoding UTF8) -match ('"recipe":\s*' + $current + '\b')) -and ((Get-Content $note -Raw -Encoding UTF8) -match ('"firered_music-' + $current + '"')) -and (Test-Path (Join-Path $dir 'assets\music\battle_wild.wav'))
        Test-Check 'update with an older recipe and the same file: added again, no question' ($r.Code -eq 0 -and $again) "(exit $($r.Code))"
        # The remembered file has gone: the update still finishes, the old import stays, the trail names it.
        [IO.File]::WriteAllText($note, $older)
        $gone = (Get-Content $choices -Raw -Encoding UTF8).Replace((Split-Path $Rom -Leaf), 'moved-away.gba')
        [IO.File]::WriteAllText($choices, $gone)
        $r = Invoke-Setup $Setup @('--unattended', '--no-shortcuts', '--dir', $dir, '--result', $result)
        $trail = Get-Content (Join-Path ([IO.Path]::GetTempPath()) 'fr3d-setup-last.txt') -Raw -ErrorAction SilentlyContinue
        Test-Check 'update with the remembered file gone: finishes, old import kept, named' ($r.Code -eq 0 -and (Test-Path (Join-Path $dir 'assets\music\pallet.wav')) -and $trail -match 'not added again: Added by an older version') "(exit $($r.Code))"
    }
    if ($LetsGo) {
        $a = @('--unattended', '--no-shortcuts', '--dir', $dir, '--letsgo', $LetsGo, '--keys', $Keys, '--result', $result)
        if ($Update) { $a += @('--update', $Update) }
        $r = Invoke-Setup $Setup $a
        Test-Check "Let's Go import" ($r.Code -eq 0 -and $r.Json.ok) "(exit $($r.Code))"
        # (the made world Setup writes: its index names its zones)
        $index = Join-Path $dir 'assets\letsgo\world\index.json'
        Test-Check "Let's Go world made" ((Test-Path $index) -and @((Get-Content $index -Raw -Encoding UTF8 | ConvertFrom-Json).zones).Count -gt 0)
        Test-Check "Let's Go models imported" (Test-Path (Join-Path $dir 'assets\models\slice-models.json'))
        $log = Get-Content (Join-Path $dir 'setup-log.txt') -Raw
        Test-Check 'no key material in the setup log' ($log -notmatch '[0-9a-fA-F]{32}')
        Test-Check 'temporary game data and title keys removed' (-not (Test-Path (Join-Path ([IO.Path]::GetTempPath()) 'FireRed Reforged 3D setup')))
        Test-Check 'no raw tool output files left' (@(Get-ChildItem ([IO.Path]::GetTempPath()) -Filter 'fr3d-setup-*.out' -ErrorAction SilentlyContinue).Count -eq 0)
    }

    # 4. Remove it again with the installed copy of setup, as Add/Remove Programs does.
    if (-not $KeepInstall) {
        $r = Invoke-Setup (Join-Path $dir 'Setup.exe') @('--unattended', '--uninstall', '--dir', $dir, '--result', $result)
        Test-Check 'uninstall exits 0' ($r.Code -eq 0) "(exit $($r.Code))"
        $gone = $false
        foreach ($i in 1..30) { if (-not (Test-Path $dir)) { $gone = $true; break }; Start-Sleep -Milliseconds 500 }
        Test-Check 'uninstall removed the folder' $gone
        Test-Check 'uninstall removed the Add/Remove Programs entry' (-not (Test-Path $regPath))
    }
} finally {
    Exit-PcLock $pcLock
    if (-not $KeepInstall) { Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue }
    if (Test-Path $regPath) { Remove-Item -Path $regPath -Recurse -Force -ErrorAction Stop }
}
if ($script:failed) { Write-Host "$($script:failed) check(s) failed"; exit 1 }
Write-Host 'All setup checks passed'
