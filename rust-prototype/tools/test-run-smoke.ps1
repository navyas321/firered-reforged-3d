# Proves tools/run-smoke.ps1 never takes an old or foreign result for this run's. An old "all passed"
# result file from this very build is planted in the run's folder before each case. A run that crashes,
# a run that writes nothing, a result from before the run and a fresh passing result written outside the
# run's folder must each fail; a fresh passing result in the run's folder must pass. The build is what the
# exe says (tools/exe-stamp.ps1; the test makes a file that carries a stamp, as the game's exe does): a run reads
# it before it starts, names nothing else, and writes it into the result as build_stamp. A build with
# uncommitted changes must fail without -Quick (the quick gate's switch) and pass with it. A stand-in program plays the game, so this needs no game, GPU or ROM (CI runs it).
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$runner = Join-Path $PSScriptRoot 'run-smoke.ps1'
$top = Join-Path ([IO.Path]::GetTempPath()) ("fr3d-run-smoke-test-" + $PID)
$dir = Join-Path $top 'run'
$elsewhere = Join-Path $top 'elsewhere'
New-Item -ItemType Directory -Force $dir, $elsewhere | Out-Null
$result = Join-Path $dir 'team-smoke-result.json'
$stub = Join-Path $top 'stand-in.ps1'
@'
param([string]$Result, [string]$Elsewhere, [string]$Do, [string]$Commit)
$now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
function Save([string]$path, [string]$commit, [int64]$started) {
    ('{"passed":true,"commit":"' + $commit + '","started":' + $started + '}') | Set-Content -Encoding ascii $path
}
switch ($Do) {
    'crash' { exit 101 }
    'nothing' { exit 0 }
    'old-start' { Save $Result $Commit ($now - 3600000); exit 0 }
    'elsewhere' { Save (Join-Path $Elsewhere 'team-smoke-result.json') $Commit $now; exit 0 }
    'pass' { Save $Result $Commit $now; exit 0 }
    # BL-3081: the graphics device lost. A test run ends with exit code 3 and this line.
    'lost-twice' { [Console]::Error.WriteLine('BL-3081: device lost at 1330 ms; ended (test run)'); exit 3 }
    'lost-once' {
        $mark = Join-Path $Elsewhere 'lost-once.mark'
        if (Test-Path $mark) { Remove-Item $mark; Save $Result $Commit $now; exit 0 }
        Set-Content -Encoding ascii $mark 'x'
        [Console]::Error.WriteLine('BL-3081: device lost at 1330 ms; ended (test run)'); exit 3
    }
    # LG-19: exit -1073740791 (0xC0000409) is any abort of the game. With no allocation line it is a failure; with the
    # line it is out of memory.
    'abort' { exit -1073740791 }
    'alloc' { [Console]::Error.WriteLine('memory allocation of 1048576 bytes failed'); exit -1073740791 }
    # Exit code 3 for another reason is not a lost device: no second try.
    'three' { exit 3 }
    # A game that starts slowly (a loaded PC): fifteen seconds before its first life sign (the file it writes while it lives), one second of play, then its result.
    # A game busy for fourteen seconds with nothing written (a long step): past a two-second check time it is NOT stopped (BUG-ff525c1d), it is busy.
    'busy' {
        $until = (Get-Date).AddSeconds(14)
        while ((Get-Date) -lt $until) { $null = [Math]::Sqrt(2.0) }
        Save $Result $Commit ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()); exit 0
    }
    'slow-start' {
        Start-Sleep -Seconds 15  # fg-wait-ok: the stand-in's own slow start
        Set-Content -Encoding ascii (Join-Path (Split-Path $Result) 'story-progress.json') '{"beat":"x"}'
        Start-Sleep -Seconds 1  # fg-wait-ok: the stand-in's own play
        Save $Result $Commit ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()); exit 0
    }
}
exit 2
'@ | Set-Content -Encoding ascii $stub
$shell = (Get-Command powershell.exe).Source
. (Join-Path $PSScriptRoot 'exe-stamp.ps1')
# A file that carries a stamp the way the game's exe does (src/smoke_report.rs); the stamp is made here, never typed.
function New-StampFile([string]$Stamp) {
    $f = Join-Path $top ('carrier-' + [guid]::NewGuid().ToString('N') + '.bin')
    [IO.File]::WriteAllBytes($f, [Text.Encoding]::ASCII.GetBytes("padding FR3D-BUILD-STAMP[$Stamp] padding"))
    return $f
}
$commit = ([guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')).Substring(0, 40)
$wrong = @()
$slotsWas = $env:FR3D_GAME_SLOTS
try {
    # 'lost-early' is 'lost-once' with the pause after a start in force: the game has ended before the pause
    # is over, as a real lost start does, and its exit code must still be read.
    $cases = 'crash', 'nothing', 'old-start', 'elsewhere', 'pass', 'dirty', 'dirty-quick', 'lost-once', 'lost-early', 'lost-twice', 'three', 'abort', 'alloc'
    foreach ($case in $cases) {
        $stamp = if ($case -like 'dirty*') { "$commit-dirty-" + $commit.Substring(0, 12) } else { $commit }
        $do = if ($case -like 'dirty*') { 'pass' } elseif ($case -eq 'lost-early') { 'lost-once' } else { $case }
        $quick = @{ Quick = ($case -eq 'dirty-quick') }
        if ($case -eq 'lost-early') { $quick.StartGapMs = 1500 }
        ('{"passed":true,"commit":"' + $stamp + '","started":1}') | Set-Content -Encoding ascii $result
        (Get-Item $result).LastWriteTime = (Get-Date).AddHours(-1)
        $passed = $true
        $why = ''
        try {
            $stubArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $stub, '-Result', $result, '-Elsewhere', $elsewhere, '-Do', $do, '-Commit', $stamp)
            $out = & $runner -Mode team-smoke -Exe $shell -Arguments $stubArgs -RunDir $dir -InPlace -StampFrom (New-StampFile $stamp) -TimeoutSeconds 60 @quick
            # The result file is still the game's own JSON around what the runner adds.
            if ($case -eq 'pass') {
                $inFile = Get-Content -Raw $out.result_file | ConvertFrom-Json
                if (-not $inFile.passed -or $inFile.commit -ne $stamp) { throw 'the result file lost the game''s own fields' }
                # The build the exe said it was, in the object and in the file.
                if ($out.build_stamp -ne $stamp -or $inFile.build_stamp -ne $stamp) { throw "build_stamp is '$($out.build_stamp)' / '$($inFile.build_stamp)', the exe said '$stamp'" }
                # The slot taken and the count, in the object and in the file.
                $wantSlots = if ($env:FR3D_GAME_SLOTS) { & $runner -Mode check -SlotCountFor $env:FR3D_GAME_SLOTS } else { 2 }
                if ([string]$out.slots -ne [string]$wantSlots -or [string]$inFile.slots -ne [string]$wantSlots) { throw "slots is '$($out.slots)' / '$($inFile.slots)', not $wantSlots" }
                if ([int]$out.slot -lt 1 -or [int]$out.slot -gt $wantSlots -or [string]$inFile.slot -ne [string]$out.slot) { throw "slot is '$($out.slot)' / '$($inFile.slot)', not 1 to $wantSlots" }
            }
        } catch {
            $passed = $false
            $why = $_.Exception.Message
        }
        # BL-3081 (lead, 12-08): a device lost fails the run, named, and the run is never started again (the stub's mark of its
        # first start is still there: a second start would have taken it and passed).
        $want = $case -in 'pass', 'dirty-quick'
        $said = if ($passed) { 'passed' } else { "failed ($why)" }
        if ($passed -ne $want) { $wrong += "${case}: the runner $said" }
        if ($case -in 'lost-once', 'lost-early') {
            $mark = Join-Path $elsewhere 'lost-once.mark'
            if ($why -notmatch 'device was lost \(BL-3081' -or -not (Test-Path $mark)) { $wrong += "${case}: a lost device must fail, named, with no second start ($why)" }
            if (Test-Path $mark) { Remove-Item $mark }
        }
        Write-Output ('{0,-12} {1}' -f $case, $said)
        if ($case -eq 'abort' -and -not $passed -and (Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory / 1MB -ge 4) {
            if ($why -match 'OUT OF MEMORY' -or $why -notmatch 'team-smoke failed') { $wrong += "abort: exit -1073740791 with no allocation line and plenty of commit must be a failure, not out of memory ($why)" }
        }
        if ($case -eq 'alloc' -and -not $passed -and $why -notmatch 'OUT OF MEMORY') { $wrong += "alloc: the allocation line must be reported as out of memory ($why)" }
    }
    # Reading the stamp out of a file: found in the first chunk, found across the boundary of two chunks, and '' for a
    # file that holds none (a build from before the stamp); a missing file is an error, never an empty answer.
    $big = Join-Path $top 'big.bin'
    $pad = New-Object byte[] (8MB - 10)
    $mark = [Text.Encoding]::ASCII.GetBytes("FR3D-BUILD-STAMP[$commit]")
    $fs = [IO.File]::Create($big); $fs.Write($pad, 0, $pad.Length); $fs.Write($mark, 0, $mark.Length); $fs.Write($pad, 0, 100); $fs.Dispose()
    $none = Join-Path $top 'none.bin'
    [IO.File]::WriteAllBytes($none, [Text.Encoding]::ASCII.GetBytes('FR3D-BUILD-STAMP[ not a stamp'))
    $gone = ''
    try { $null = Get-ExeStamp (Join-Path $top 'no-such.bin') } catch { $gone = $_.Exception.Message }
    $readOk = ((Get-ExeStamp (New-StampFile $commit)) -eq $commit) -and ((Get-ExeStamp $big) -eq $commit) -and ((Get-ExeStamp $none) -eq '') -and ($gone -match 'no such file')
    Write-Output ('{0,-12} {1}' -f 'read stamp', $(if ($readOk) { 'read from the file, across a chunk boundary; none = empty; a missing file is an error' } else { 'WRONG' }))
    if (!$readOk) { $wrong += 'Get-ExeStamp did not read the stamp out of the files' }
    # An exe with no stamp is refused unless -Unstamped says it is an old build.
    $refusedNoStamp = $false
    try { & $runner -Mode launcher-smoke -Exe $shell -Arguments @('--launcher-smoke') -StampFrom $none -InPlace -TimeoutSeconds 30 | Out-Null } catch { $refusedNoStamp = $_.Exception.Message -match 'carries no build stamp' }
    Write-Output ('{0,-12} {1}' -f 'no stamp', $(if ($refusedNoStamp) { 'refused' } else { 'NOT refused' }))
    if (!$refusedNoStamp) { $wrong += 'an exe with no stamp was not refused' }
    # The game count (FR3D_GAME_SLOTS): 2 with no variable, a whole number from 1 to 8 as it is, anything else 2.
    # Read through the runner's own function (-SlotCountFor); no game is started.
    $parse = [ordered]@{ '' = 2; '1' = 1; '2' = 2; '3' = 3; '8' = 8; ' 4 ' = 4; '0' = 2; '9' = 2; '-1' = 2; 'x' = 2; '3x' = 2; '2.5' = 2; '99999' = 2 }
    $bad = @()
    foreach ($k in $parse.Keys) {
        $got = [string](& $runner -Mode check -SlotCountFor $k)
        if ($got -ne [string]$parse[$k]) { $bad += "'$k' gave '$got', not $($parse[$k])" }
    }
    Write-Output ('{0,-12} {1}' -f 'slot count', $(if ($bad) { "WRONG: $($bad -join '; ')" } else { 'default 2; 1 to 8 as given; 0, 9, x and the like give 2' }))
    if ($bad) { $wrong += "FR3D_GAME_SLOTS parsing: $($bad -join '; ')" }
    # The next test counts runs against the default of two, whatever this shell has set; the variable is put back after.
    $env:FR3D_GAME_SLOTS = $null
    # At most two at once (LG-19): five stand-ins that each stay for two seconds, started side by side, each
    # noting how many are alive when it starts. More than two alive means the runner's slots do not hold.
    $alive = Join-Path $top 'alive'
    New-Item -ItemType Directory -Force $alive | Out-Null
    $slow = Join-Path $top 'slow.ps1'
    @'
param([string]$Result, [string]$Commit, [string]$Alive)
$mine = Join-Path $Alive ([guid]::NewGuid().ToString('N'))
Set-Content -Path $mine -Value '1' -Encoding ascii
Add-Content -Path (Join-Path (Split-Path $Alive -Parent) 'seen.txt') -Value @(Get-ChildItem $Alive -File).Count -Encoding ascii
Start-Sleep -Seconds 2
Remove-Item $mine -Force
('{"passed":true,"commit":"' + $Commit + '","started":' + [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + '}') | Set-Content -Encoding ascii $Result
'@ | Set-Content -Encoding ascii $slow
    $jobs = 1..5 | ForEach-Object {
        Start-Job -ArgumentList $runner, $shell, $slow, (Join-Path $top "slot$_"), $alive, $commit, (New-StampFile $commit) -ScriptBlock {
            param($runner, $shell, $slow, $dir, $alive, $commit, $carrier)
            New-Item -ItemType Directory -Force $dir | Out-Null
            $res = Join-Path $dir 'team-smoke-result.json'
            try {
                & $runner -Mode team-smoke -Exe $shell -Arguments @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $slow, '-Result', $res, '-Commit', $commit, '-Alive', $alive) -RunDir $dir -InPlace -StampFrom $carrier -TimeoutSeconds 60 | Out-Null
                'passed'
            } catch { 'failed: ' + $_.Exception.Message }
        }
    }
    $side = @($jobs | Wait-Job | ForEach-Object { Receive-Job $_ | Select-Object -Last 1 })
    $jobs | Remove-Job -Force
    $most = (Get-Content (Join-Path $top 'seen.txt') | ForEach-Object { [int]$_ } | Measure-Object -Maximum).Maximum
    $ok = @($side | Where-Object { $_ -eq 'passed' }).Count
    Write-Output ('{0,-12} {1} of 5 passed, most at once {2}' -f 'slots', $ok, $most)
    if ($ok -ne 5) { $wrong += "slots: only $ok of 5 side-by-side runs passed ($(@($side | Where-Object { $_ -ne 'passed' }) -join '; '))" }
    if ($most -gt 2) { $wrong += "slots: $most runs were alive at once (the limit is 2)" }
    # A run whose arguments name no test mode, or ask for fullscreen, is refused before anything starts:
    # it would be an ordinary, visible game (2026-11-29). The stand-in must never have been started.
    $mark = Join-Path $top 'started.txt'
    $would = @('-NoProfile', '-Command', "Set-Content -Path '$mark' -Value 1")
    foreach ($case in @(@{ Name = 'no test flag'; Extra = @('--pad-prompts') }, @{ Name = 'fullscreen'; Extra = @('--launcher-smoke', '--fullscreen') }, @{ Name = 'joined flags'; Extra = @('--battle-flow-smoke,refused') })) {
        $refused = $false
        try { & $runner -Mode launcher-smoke -Exe $shell -Arguments ($case.Extra + $would) -Quick -TimeoutSeconds 30 | Out-Null } catch { $refused = $_.Exception.Message -match 'names no test mode|shows the window' }
        Write-Output ('{0,-12} {1}' -f $case.Name, $(if ($refused -and !(Test-Path $mark)) { 'refused, nothing started' } else { 'NOT refused' }))
        if (!$refused -or (Test-Path $mark)) { $wrong += "unsafe arguments ($($case.Name)) were not refused before the program started" }
    }
    # The clock from the game's first life sign (-ClockFromFile): a game that starts slowly (fifteen seconds before it writes its life sign, one second of
    # play) passes a three-second clock counted from its first life sign, and is stopped by the same clock counted from its start (long enough that a loaded PC's slow reading of
    # the CPU still falls inside the wait).
    foreach ($withSign in $true, $false) {
        $progress = Join-Path $dir 'story-progress.json'
        if (Test-Path $progress) { Remove-Item $progress }
        ('{"passed":true,"commit":"' + $commit + '","started":1}') | Set-Content -Encoding ascii $result
        (Get-Item $result).LastWriteTime = (Get-Date).AddHours(-1)
        $slowArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $stub, '-Result', $result, '-Elsewhere', $elsewhere, '-Do', 'slow-start', '-Commit', $commit)
        $more = @{ StallSeconds = 1; CpuWindowSeconds = 1 }      # (a run past its check time is stopped only when quiet AND without CPU: the windows are short here)
        if ($withSign) { $more.ClockFromFile = 'story-progress.json' }
        $slowOk = $true
        $slowWhy = ''
        try { $null = & $runner -Mode team-smoke -Exe $shell -Arguments $slowArgs -RunDir $dir -InPlace -StampFrom (New-StampFile $commit) -TimeoutSeconds 3 @more } catch { $slowOk = $false; $slowWhy = $_.Exception.Message }
        $name = if ($withSign) { 'slow start, clock from its life sign' } else { 'slow start, clock from its start' }
        Write-Output ('{0,-40} {1}' -f $name, $(if ($slowOk) { 'passed' } else { "failed ($slowWhy)" }))
        if ($slowOk -ne $withSign) { $wrong += "${name}: the runner $(if ($slowOk) { 'passed' } else { "failed ($slowWhy)" })" }
        if (-not $withSign -and $slowWhy -notmatch 'no end after 3 s') { $wrong += "${name}: the three-second clock from the start should have stopped it ($slowWhy)" }
    }
    # BUG-ff525c1d: the seconds are a CHECK TIME. A game still using the CPU past it is left running, with one line saying so; the run passes.
    Remove-Item -ErrorAction SilentlyContinue (Join-Path $dir 'past-check-time.txt')
    ('{"passed":true,"commit":"' + $commit + '","started":1}') | Set-Content -Encoding ascii $result
    (Get-Item $result).LastWriteTime = (Get-Date).AddHours(-1)
    # (The window is 6 s, never 1: a stopped game is one with under 1 s of CPU in it, and a busy one on a loaded PC does not get a whole core.)
    $busyOk = $true; $busyWhy = ''
    try { $null = & $runner -Mode team-smoke -Exe $shell -Arguments @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $stub, '-Result', $result, '-Elsewhere', $elsewhere, '-Do', 'busy', '-Commit', $commit) -RunDir $dir -InPlace -StampFrom (New-StampFile $commit) -TimeoutSeconds 2 -StallSeconds 1 -CpuWindowSeconds 6 } catch { $busyOk = $false; $busyWhy = $_.Exception.Message }
    Write-Output ('{0,-40} {1}' -f 'busy past the check time', $(if ($busyOk) { 'passed' } else { "failed ($busyWhy)" }))
    if (-not $busyOk) { $wrong += "busy past the check time: stopped though it used the CPU ($busyWhy)" }
    if (-not (Test-Path (Join-Path $dir 'past-check-time.txt'))) { $wrong += 'busy past the check time: no line says it is past its check time' }
    # Auto HDR off for a run's own copy only: the stored preference gets AutoHDREnable=2096, an entry Windows
    # made keeps its other fields, and the stand-in program the cases above ran in place was never touched.
    $prefs = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
    $fake = Join-Path $top 'auto-hdr\game.exe'
    $bare = Join-Path $top 'auto-hdr-bare\game.exe'
    try {
        if (!(Test-Path $prefs)) { New-Item -Path $prefs -Force | Out-Null }
        New-ItemProperty -Path $prefs -Name $fake -Value 'AppStatus=1;AutoHDREnable=2097;' -PropertyType String -Force | Out-Null
        $said = & $runner -Mode check -AutoHdrOffFor $fake
        $stored = [string](Get-ItemProperty -Path $prefs -Name $fake).$fake
        $ok = $stored -eq 'AppStatus=1;AutoHDREnable=2096;' -and $said -eq $stored
        $inPlace = [string](Get-ItemProperty -Path $prefs -Name $shell -ErrorAction SilentlyContinue).$shell
        if ($inPlace -match 'AutoHDREnable=2096') { $ok = $false }
        # The end of a run forgets an entry that holds only the switch, and keeps one with other fields.
        $null = & $runner -Mode check -AutoHdrOffFor $bare
        $bareSet = [string](Get-ItemProperty -Path $prefs -Name $bare -ErrorAction SilentlyContinue).$bare
        & $runner -Mode check -AutoHdrForget $bare
        & $runner -Mode check -AutoHdrForget $fake
        $bareLeft = [string](Get-ItemProperty -Path $prefs -Name $bare -ErrorAction SilentlyContinue).$bare
        $fakeLeft = [string](Get-ItemProperty -Path $prefs -Name $fake -ErrorAction SilentlyContinue).$fake
        if ($bareSet -ne 'AutoHDREnable=2096;' -or $bareLeft -or $fakeLeft -ne 'AppStatus=1;AutoHDREnable=2096;') { $ok = $false }
        $seen = "stored '$stored', in place '$inPlace', bare '$bareSet' then '$bareLeft', kept '$fakeLeft'"
        Write-Output ('{0,-12} {1}' -f 'auto hdr', $(if ($ok) { 'off for the copy, other fields kept, forgotten after the run' } else { "WRONG: $seen" }))
        if (!$ok) { $wrong += "Auto HDR for a run's copy: $seen" }
    } finally {
        Remove-ItemProperty -Path $prefs -Name $fake -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $prefs -Name $bare -ErrorAction SilentlyContinue
    }
    # Row failed-run-files-kept-across-builds: a run of a second build removes the first build's run folder, but what the first build's
    # FAILED run kept stays where it was copied (runs-failed beside runs), named by build and stamp, and the runner's error says where.
    . (Join-Path $PSScriptRoot 'run-keep.ps1')
    $runsT = Join-Path $top 'runs-keep'
    $keepT = Join-Path $top 'runs-failed-keep'
    $buildA = 'aaaaaaaaaaaa'
    $buildB = 'bbbbbbbbbbbb'
    $aDir = Join-Path $runsT $buildA
    New-Item -ItemType Directory -Force $aDir | Out-Null
    Set-Content -Encoding ascii (Join-Path $aDir 'smoke-errors.log') 'the graphics device was lost: first build'
    Set-Content -Encoding ascii (Join-Path $aDir 'crash-log.txt') 'crash entry of the first build'
    $keptA = Save-FailedRun @((Join-Path $aDir 'smoke-errors.log'), (Join-Path $aDir 'crash-log.txt'), (Join-Path $aDir 'no-such-file.log'), $null) $keepT $buildA '20261210-100559' '' -WarningVariable warnMissing -WarningAction SilentlyContinue
    $bDir = Join-Path $runsT $buildB
    New-Item -ItemType Directory -Force $bDir | Out-Null
    Remove-EarlierBuilds $runsT $buildB
    $keepOk = (Split-Path $keptA -Leaf) -ceq "$buildA-20261210-100559" -and -not (Test-Path $aDir) -and (Test-Path $bDir) -and
        (Get-Content -Raw (Join-Path $keptA 'smoke-errors.log')) -ceq "the graphics device was lost: first build`r`n" -and
        (Get-Content -Raw (Join-Path $keptA 'crash-log.txt')) -ceq "crash entry of the first build`r`n" -and
        -not (Test-Path (Join-Path $keptA 'no-such-file.log')) -and
        "$warnMissing" -ceq "failed run: $(Join-Path $aDir 'no-such-file.log') does not exist, so it is not kept in $keptA"
    # A folder with a file in use stays (rmdir says so in words and exits 0): it is named in a warning with those words, and the run goes on.
    $cDir = Join-Path $runsT 'cccccccccccc'
    New-Item -ItemType Directory -Force $cDir | Out-Null
    $held = [System.IO.File]::Open((Join-Path $cDir 'held.log'), 'Create', 'ReadWrite', 'None')
    try { Remove-EarlierBuilds $runsT $buildB -WarningVariable warnC -WarningAction SilentlyContinue } finally { $held.Dispose() }
    $keepOk = $keepOk -and (Test-Path $cDir) -and (Test-Path $bDir) -and ("$warnC" -like "*the run folder of an earlier build stays ($cDir)*being used by another process*")
    Remove-EarlierBuilds $runsT $buildB
    $keepOk = $keepOk -and -not (Test-Path $cDir)
    # A second failure (another build, and a named run) lands beside the first, never over it.
    $keptB = Save-FailedRun @() $keepT $buildB '20261210-110000' 'shots'
    $keepOk = $keepOk -and (Test-Path (Join-Path $keptA 'smoke-errors.log')) -and (Split-Path $keptB -Leaf) -ceq "$buildB-20261210-110000-shots"
    # The same build, stamp and name twice never overwrites: the second copy is an error, and the first one's files are as they were.
    $again = ''
    try { [void](Save-FailedRun @() $keepT $buildA '20261210-100559' '') } catch { $again = "$($_.Exception.Message)" }
    $keepOk = $keepOk -and $again -ceq "An item with the specified name $keptA already exists." -and (Get-Content -Raw (Join-Path $keptA 'smoke-errors.log')) -ceq "the graphics device was lost: first build`r`n"
    # run-smoke.ps1 itself: a failed run (the stand-in exits 101) copies its files to -FailedRoot, the error says where, and the copies are
    # the run's own files byte for byte (the real failure branch, with the stand-in program).
    $keepRun = Join-Path $top 'run-keep-real'
    $keepRoot = Join-Path $top 'runs-failed-real'
    New-Item -ItemType Directory -Force $keepRun | Out-Null
    $stampK = $commit
    ('{"passed":true,"commit":"' + $stampK + '","started":1}') | Set-Content -Encoding ascii $result
    (Get-Item $result).LastWriteTime = (Get-Date).AddHours(-1)
    $said = ''
    try { [void](& $runner -Mode team-smoke -Exe $shell -Arguments @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $stub, '-Result', $result, '-Elsewhere', $elsewhere, '-Do', 'crash', '-Commit', $stampK) -RunDir $keepRun -InPlace -FailedRoot $keepRoot -StampFrom (New-StampFile $stampK) -TimeoutSeconds 60) } catch { $said = "$($_.Exception.Message)" }
    $keptReal = @(Get-ChildItem -LiteralPath $keepRoot -Directory)
    $wired = $keptReal.Count -eq 1 -and $said.EndsWith("; and in $($keptReal[0].FullName))") -and $said -cmatch 'failed: ' -and $keptReal[0].Name.StartsWith('run-keep-real-')
    if ($wired) {
        $own = @(Get-ChildItem -LiteralPath $keepRun -File | Where-Object { $_.Name -notmatch '\.failed-' } | Where-Object { $_.Name -like 'team-smoke*' })
        $copies = @(Get-ChildItem -LiteralPath $keptReal[0].FullName -File)
        $wired = $copies.Count -ge 1 -and (($copies.Name | Sort-Object) -join '|') -ceq (($own.Name | Sort-Object) -join '|')
        foreach ($c in $copies) { $wired = $wired -and ((Get-FileHash $c.FullName).Hash -ceq (Get-FileHash (Join-Path $keepRun $c.Name)).Hash) }
    }
    # A failed-runs folder that cannot be made (its parent is a file): the run's own failure text is still the error, and it ends with the
    # folder named and PowerShell's own reason for it (the reason is taken from making that folder here, not typed).
    $blocker = Join-Path $top 'runs-failed-blocker.txt'
    Set-Content -Encoding ascii $blocker 'a file where a folder is needed'
    $badRoot = Join-Path $blocker 'runs-failed'
    $reason = ''
    try { [void](Save-FailedRun @() $badRoot 'x' 'y' '') } catch { $reason = "$($_.Exception.Message)" }
    ('{"passed":true,"commit":"' + $stampK + '","started":1}') | Set-Content -Encoding ascii $result
    (Get-Item $result).LastWriteTime = (Get-Date).AddHours(-1)
    $saidBad = ''
    try { [void](& $runner -Mode team-smoke -Exe $shell -Arguments @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $stub, '-Result', $result, '-Elsewhere', $elsewhere, '-Do', 'crash', '-Commit', $stampK) -RunDir $keepRun -InPlace -FailedRoot $badRoot -StampFrom (New-StampFile $stampK) -TimeoutSeconds 60) } catch { $saidBad = "$($_.Exception.Message)" }
    $copyFault = $reason -ne '' -and $saidBad -cmatch 'failed: ' -and $saidBad.EndsWith("; its files could NOT be copied to ${badRoot}: ${reason})")
    Write-Output ('{0,-12} {1}' -f 'failed keep', $(if ($keepOk -and $wired -and $copyFault) { 'a second build removes the first build''s run folder; its failed files stay in runs-failed' } else { "WRONG: kept=$keepOk wired=$wired copyFault=$copyFault (said: $saidBad)" }))
    if (-not $keepOk) { $wrong += 'a failed run''s files did not survive the next build''s removal of the earlier build folders' }
    if (-not $copyFault) { $wrong += "run-smoke.ps1 does not say, after the run's own failure, that its files could not be copied (reason: $reason; said: $saidBad)" }
    if (-not $wired) { $wrong += "run-smoke.ps1 does not copy a failed run to its failed-runs folder and name it in its error (said: $said)" }
    # Row picture-run-uses-the-exes-own-shaders: the shader the game reads beside the exe is the exe's own; a run whose shader is of another
    # commit gets that commit's own shader text, and a commit that cannot be read stops by name before the game starts (12-10: a line exe ran with #984's longer uniform: ~28,000 validation errors, 30 GB, a lost device).
    . (Join-Path $PSScriptRoot 'run-shaders.ps1')
    $repo = Join-Path $top 'shader-repo'
    $rt = Join-Path $repo 'rust-prototype'
    New-Item -ItemType Directory -Force (Join-Path $rt 'shaders') | Out-Null
    $sh = Join-Path $rt 'shaders\letsgo_field.wgsl'
    Set-Content -Encoding ascii $sh 'struct Fade { a: vec4<f32>, }'
    $g = @('-c', 'user.name=t', '-c', 'user.email=t@example.com', '-C', $repo)
    & git @g init -q
    & git @g add -A
    & git @g commit -q -m one
    $c1 = (& git @g rev-parse HEAD).Trim()
    $exeDir = Join-Path $top 'shader-exe'
    New-Item -ItemType Directory -Force $exeDir | Out-Null
    $exeF = Join-Path $exeDir 'game.exe'
    Set-Content -Encoding ascii $exeF 'x'
    $got = @{}
    $got.same = Resolve-RunShader $exeF $c1 $rt
    Set-Content -Encoding ascii $sh 'struct Fade { a: vec4<f32>, f: vec4<f32>, }'
    $got.dirty = Resolve-RunShader $exeF "$c1-dirty-abc" $rt
    $got.unstamped = Resolve-RunShader $exeF 'unstamped' $rt
    # (owner 12-17) a tree whose shader is of another commit no longer stops the run: the run gets the exe's commit's own text, never this tree's
    $different = ''; $differentText = ''; try { $different = Resolve-RunShader $exeF $c1 $rt 6>$null; $differentText = (Get-Content -Raw -LiteralPath $different).Trim() } catch { $different = 'THREW: ' + $_.Exception.Message }
    $unknown = ''; try { [void](Resolve-RunShader $exeF ('0' * 40) $rt) } catch { $unknown = $_.Exception.Message }
    New-Item -ItemType Directory -Force (Join-Path $exeDir 'shaders') | Out-Null
    Set-Content -Encoding ascii (Join-Path $exeDir 'shaders\letsgo_field.wgsl') 'the exe''s own'
    $own = Resolve-RunShader $exeF $c1 $rt
    $shOk = $got.same -eq $sh -and $got.dirty -eq $sh -and $got.unstamped -eq $sh -and
        $different -ne $sh -and $differentText -eq 'struct Fade { a: vec4<f32>, }' -and $unknown -match 'cannot be read' -and $own -eq (Join-Path $exeDir 'shaders\letsgo_field.wgsl')
    # run-smoke.ps1 asks before it takes the machine lock or starts anything, and copies that file beside the game.
    $rtext = Get-Content -Raw $runner
    $shWired = $rtext.IndexOf('Resolve-RunShader $Exe $Commit $root') -gt 0 -and $rtext.IndexOf('Resolve-RunShader $Exe $Commit $root') -lt $rtext.IndexOf('Enter-PcLock -Slot heavy') -and
        $rtext.Contains("Copy-Item -Force `$shaderFile (Join-Path `$shaders 'letsgo_field.wgsl')")
    Write-Output ('{0,-12} {1}' -f 'shaders', $(if ($shOk -and $shWired) { 'the exe''s own shader, or this tree''s only when it is the exe''s commit''s, else that commit''s own text; a commit that cannot be read stops the run by name' } else { "WRONG: resolve=$shOk wired=$shWired same=$($got.same) different=$different unknown=$unknown" }))
    if (-not $shOk) { $wrong += 'Resolve-RunShader did not pick or refuse the shader as the rule says' }
    if (-not $shWired) { $wrong += 'run-smoke.ps1 does not resolve the shader before the machine lock and copy it beside the game' }
    # -Preflight: the checks of the first seconds, alone. Exit 0 with 'preflight ok: ...' when the exe (a clean stamp), its shader (the file beside it), the assets folder and
    # the game data are there; exit 3 with 'FAIL: <the first miss>' when one is not; no game started, nothing written (no runs folder).
    $pfDir = Join-Path $top 'pf'
    # The runner as a copy in a tree of its own (tools next to data), so the data folder it checks is this test's and no runs folder is made in the real tree.
    $pfTools = Join-Path $pfDir 'rp\tools'
    New-Item -ItemType Directory -Force (Join-Path $pfDir 'exe\shaders'), (Join-Path $pfDir 'import\assets'), (Join-Path $pfDir 'rp\data'), $pfTools | Out-Null
    foreach ($f in 'run-smoke.ps1', 'run-keep.ps1', 'run-shaders.ps1', 'pc-lock.ps1', 'exe-stamp.ps1') { Copy-Item -Force (Join-Path $PSScriptRoot $f) (Join-Path $pfTools $f) }
    $pfRunner = Join-Path $pfTools 'run-smoke.ps1'
    $pfExe = Join-Path $pfDir 'exe\game.exe'
    [IO.File]::WriteAllBytes($pfExe, [Text.Encoding]::ASCII.GetBytes("padding FR3D-BUILD-STAMP[$commit] padding"))
    'struct U { a: vec4<f32> };' | Set-Content -Encoding ascii (Join-Path $pfDir 'exe\shaders\letsgo_field.wgsl')
    $pfArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $pfRunner, '-Mode', 'team-smoke', '-Arguments', '--team-smoke', '-Exe', $pfExe, '-Assets', (Join-Path $pfDir 'import'), '-Preflight')
    $pfOk = & $shell @pfArgs 2>&1 | Out-String
    $pfOkCode = $LASTEXITCODE
    Remove-Item -Force (Join-Path $pfDir 'exe\shaders\letsgo_field.wgsl')
    $pfNoShader = & $shell @pfArgs 2>&1 | Out-String
    $pfNoShaderCode = $LASTEXITCODE
    $pfOkRight = $pfOkCode -eq 0 -and $pfOk -match 'preflight ok: ' -and $pfNoShaderCode -eq 3 -and $pfNoShader -match '(?m)^FAIL: ' -and $pfNoShader -match 'letsgo_field' -and
        -not (Test-Path -LiteralPath (Join-Path $pfDir 'rp\runs')) -and -not (Test-Path -LiteralPath (Join-Path $pfDir 'rp\output'))
    Write-Output ('{0,-12} {1}' -f 'preflight', $(if ($pfOkRight) { '-Preflight says ok, or FAIL for the first miss, and starts nothing' } else { "WRONG: ok: $pfOkCode $pfOk; no shader: $pfNoShaderCode $pfNoShader" }))
    if (-not $pfOkRight) { $wrong += '-Preflight did not say ok for a complete setup, or did not FAIL (exit 3) for a missing shader' }
    # A job script that has no -Preflight must say so and stop, never run the whole job with the switch swallowed into $args (a script without [CmdletBinding()] does that).
    # Each is run only when its text carries the guard (it is the first statement after the parameters, so nothing else starts).
    $noSwitch = @('smokes', 'take-shots', 'readme-shots', 'real-setup-run', 'portraits-all', 'quick', 'run-named-tests', 'run-slow-tests', 'check', 'check-battle', 'setup', 'release-page', 'deploy_slice_models', 'build', 'fetch-reference', 'fetch-modern', 'fetch-music-reference', 'test-run-smoke', 'test-pc-lock', 'test-run-slow-tests')
    $swallowed = @()
    foreach ($n in $noSwitch) {
        $f = Join-Path $PSScriptRoot ($n + '.ps1')
        if ((Get-Content -Raw -LiteralPath $f) -notmatch [regex]::Escape("if (`$args -contains '-Preflight') { Write-Host")) { $swallowed += "$n (no guard)"; continue }
        # (the child's own refusal comes on stderr, which under 'Stop' would end this test before it is read; its lines wrap)
        $ErrorActionPreference = 'Continue'
        # Each record as its bare text, then no white space at all: the refusal is wrapped anywhere, even inside a word.
        $o = ((& $shell -NoProfile -ExecutionPolicy Bypass -File $f -Preflight 2>&1 | ForEach-Object { "$_" }) -join '') -replace '\s', ''
        $ErrorActionPreference = 'Stop'
        # exit 3 with FAIL: from the guard, or PowerShell's own refusal of an unknown parameter (a script that declares its own switches fully)
        if (-not (($LASTEXITCODE -eq 3 -and $o -match 'FAIL:.*hasno-Preflight') -or ($LASTEXITCODE -ne 0 -and $o -match 'parametercannotbefound'))) { $swallowed += "$n (exit $LASTEXITCODE)" }
    }
    Write-Output ('{0,-12} {1}' -f 'no-switch', $(if (-not $swallowed) { 'a job script without -Preflight says so and stops' } else { 'WRONG: ' + ($swallowed -join ', ') }))
    if ($swallowed) { $wrong += 'a job script without -Preflight did not stop when called with it: ' + ($swallowed -join ', ') }
} finally {
    $env:FR3D_GAME_SLOTS = $slotsWas
    Remove-Item -Recurse -Force $top
}
if ($wrong) { throw ('run-smoke.ps1 judged wrongly: ' + ($wrong -join '; ')) }
Write-Output 'run-smoke.ps1: an old result never passes for a new run; the build is read from the exe; a dirty build only with -Quick; at most two runs at once; no run without a test mode or with --fullscreen; a device lost fails the run, named, and is never started again'
