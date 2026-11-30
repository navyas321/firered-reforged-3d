# Tests of the machine lock (tools/pc-lock.ps1, LG-19) with no game and no cargo: real processes take the lock
# through a temporary lock file (FR3D_PC_LOCK), and the checks are plain asserts. Exit code 1 if any fails.
#   ./tools/test-pc-lock.ps1
# Covered: two starters (one wins, the other waits and then enters); a holder that died is dropped; a process id
# that now belongs to another process is dropped; heavy and build coexist; two heavy do not; the timeout; the
# JSON never torn or with two holders of one slot while four processes hammer it; a child of a holder shares the
# slot; the wrapper form returns the command's exit code; CI skips the lock; the preflight stops; Python and
# PowerShell see each other's holds. ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
$ErrorActionPreference = 'Stop'
$lib = Join-Path $PSScriptRoot 'pc-lock.ps1'
$pyLib = Join-Path $PSScriptRoot 'pc_lock.py'
$shell = (Get-Process -Id $PID).Path
$top = Join-Path ([IO.Path]::GetTempPath()) ('fr3d-pc-lock-test-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force $top | Out-Null
$env:FR3D_PC_LOCK = Join-Path $top 'pc-heavy.lock'
$env:GITHUB_ACTIONS = $null            # CI skips the lock; these tests need it
$env:FR3D_PC_LOCK_HELD = $null
$env:FR3D_TEST_PCLOCK = $lib
$script:failed = 0
$children = New-Object System.Collections.ArrayList
function Test-Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    if ($Ok) { Write-Host "PASS  $Name $Detail" } else { Write-Host "FAIL  $Name $Detail"; $script:failed++ }
}
. $lib

# A child that takes a slot, holds it, and notes when it got it and when it let go (ticks, UTC).
$holdScript = Join-Path $top 'hold.ps1'
@'
param([string]$Slot, [double]$Hold, [string]$Tag, [string]$Log, [int]$Rounds = 1, [int]$Pause = 0)
. $env:FR3D_TEST_PCLOCK
for ($r = 0; $r -lt $Rounds; $r++) {
    $h = Enter-PcLock -Slot $Slot -Job $Tag -PollMilliseconds 30 -ReportSeconds 3600
    Add-Content -Path "$Log.$Tag" -Value ("in " + [DateTime]::UtcNow.Ticks + " $Slot") -Encoding ascii
    Start-Sleep -Milliseconds ([int]($Hold * 1000))
    Add-Content -Path "$Log.$Tag" -Value ("out " + [DateTime]::UtcNow.Ticks + " $Slot") -Encoding ascii
    Exit-PcLock $h
    if ($Pause) { Start-Sleep -Milliseconds $Pause }
}
'@ | Set-Content -Encoding ascii $holdScript

function Start-Holder([string]$Slot, [double]$Hold, [string]$Tag, [int]$Rounds = 1, [int]$Pause = 0) {
    $p = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -RedirectStandardError (Join-Path $top "err.$Tag.txt") -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $holdScript,
        '-Slot', $Slot, '-Hold', $Hold, '-Tag', $Tag, '-Log', (Join-Path $top 'log'), '-Rounds', $Rounds, '-Pause', $Pause)
    [void]$children.Add($p)
    return $p
}
function Wait-ForLog([string]$Tag, [string]$What, [int]$Seconds = 60) {
    $file = Join-Path $top "log.$Tag"
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) {
        if ((Test-Path $file) -and (Select-String -Path $file -Pattern "^$What " -Quiet)) { return $true }
        Start-Sleep -Milliseconds 50  # fg-wait-ok: bounded by $Seconds
    }
    return $false
}
function Get-Ticks([string]$Tag, [string]$What, [int]$Index = 0) {
    $lines = @(Get-Content (Join-Path $top "log.$Tag") | Where-Object { $_ -like "$What *" })
    return [int64]($lines[$Index] -split ' ')[1]
}
function Read-Lock {
    $fs = Open-PcLockFile $env:FR3D_PC_LOCK
    try { $fs.Position = 0; $r = New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8, $false, 4096, $true); $t = $r.ReadToEnd() } finally { $fs.Dispose() }
    return $t
}
function Clear-Lock { Remove-Item -Force -ErrorAction SilentlyContinue $env:FR3D_PC_LOCK }
function Stop-Children { foreach ($c in $children) { try { if (!$c.HasExited) { $c.Kill() } } catch {} }; $children.Clear() }

try {
    # 1. Two starters: one wins, the other waits, then enters after the first let go.
    Clear-Lock
    $a = Start-Holder 'heavy' 3 'a'
    if (-not (Wait-ForLog 'a' 'in')) { Test-Check 'starter A got the heavy slot' $false } else {
        $b = Start-Holder 'heavy' 0.2 'b'
        Start-Sleep -Milliseconds 1200  # fg-wait-ok: B has started by now and must be waiting
        $bIn = Test-Path (Join-Path $top 'log.b')
        Test-Check 'the second starter waits while the first holds' (-not $bIn)
        $a.WaitForExit(30000) | Out-Null
        $gotB = Wait-ForLog 'b' 'out'
        Test-Check 'the second starter enters after the first left' $gotB
        if ($gotB) { Test-Check 'B entered after A let go' ((Get-Ticks 'b' 'in') -ge (Get-Ticks 'a' 'out')) }
    }
    $b.WaitForExit(30000) | Out-Null
    Test-Check 'both left the file with no holders' ((Read-Lock) -notmatch '"slot"')

    # 2. A holder that died is dropped.
    Clear-Lock
    $dead = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'exit 0')
    $deadStart = Get-PcIso $dead.StartTime
    $dead.WaitForExit()
    $json = '{"entries":[{"slot":"heavy","pid":' + $dead.Id + ',"job":"a dead job","started":"' + $deadStart + '","taken":"' + $deadStart + '"}]}'
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, $json)
    $t0 = Get-Date
    $h = Enter-PcLock -Slot heavy -Job 'after the dead one' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'a dead holder frees the slot at once' (((Get-Date) - $t0).TotalSeconds -lt 10 -and $h.Owned)
    $text = Read-Lock
    Test-Check 'the dead holder is gone from the file' ($text -notmatch 'a dead job' -and $text -match 'after the dead one')
    Exit-PcLock $h
    Test-Check 'Exit-PcLock leaves no entry' ((Read-Lock) -notmatch '"slot"')

    # 2b. A process id that is running but is not the process that took the slot is dropped; the real one is kept.
    Clear-Lock
    $sleeper = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 120')
    [void]$children.Add($sleeper)
    $realStart = Get-PcProcStart $sleeper.Id
    $json = '{"entries":[{"slot":"heavy","pid":' + $sleeper.Id + ',"job":"stale-4711","started":"2001-01-01T00:00:00.000Z","taken":"2001-01-01T00:00:00.000Z"}]}'
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, $json)
    $h = Enter-PcLock -Slot heavy -Job 'after the reused id' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'an id that now belongs to another process is dropped' ($h.Owned -and (Read-Lock) -notmatch 'stale-4711')
    Exit-PcLock $h
    $json = '{"entries":[{"slot":"heavy","pid":' + $sleeper.Id + ',"job":"the real holder","started":"' + $realStart + '","taken":"' + $realStart + '"}]}'
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, $json)
    $threw = $false
    try { Enter-PcLock -Slot heavy -Job 'waiting' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message -match 'still held by pid' }
    Test-Check 'a live holder with its own start time keeps the slot, and the wait times out saying who holds it' $threw
    $sleeper.Kill()
    Clear-Lock

    # 3. Heavy and build coexist; 4. two heavy do not (and the timeout).
    $a = Start-Holder 'heavy' 5 'c'
    if (-not (Wait-ForLog 'c' 'in')) { Test-Check 'a holder took heavy' $false } else {
        $t0 = Get-Date
        $hb = Enter-PcLock -Slot build -Job 'a compile beside a heavy job' -TimeoutMinutes 0.2 -PollMilliseconds 30
        Test-Check 'a build starts beside a heavy job' (((Get-Date) - $t0).TotalSeconds -lt 3 -and $hb.Owned)
        $text = Read-Lock
        Test-Check 'the file holds both slots' ($text -match '"slot":\s*"heavy"' -and $text -match '"slot":\s*"build"')
        Exit-PcLock $hb
        $t0 = Get-Date
        $threw = ''
        try { Enter-PcLock -Slot heavy -Job 'second heavy' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'two heavy jobs do not run together: the second times out' ($threw -match 'waited .* the heavy slot|waited \d+ min for the heavy slot') "($threw)"
        Test-Check 'the timeout came in about two seconds' (((Get-Date) - $t0).TotalSeconds -lt 15)
    }
    $a.WaitForExit(30000) | Out-Null
    Clear-Lock

    # 5. The file stays whole and never names two holders of one slot while four processes hammer it.
    $log = 'log'
    $kids = @(
        (Start-Holder 'heavy' 0.05 'h1' 5 20), (Start-Holder 'heavy' 0.05 'h2' 5 20),
        (Start-Holder 'build' 0.05 'b1' 5 20), (Start-Holder 'build' 0.05 'b2' 5 20))
    $reads = 0; $torn = 0; $double = 0
    while (@($kids | Where-Object { -not $_.HasExited }).Count) {
        $text = Read-Lock
        $reads++
        if ($text.Trim()) {
            try {
                $doc = $text | ConvertFrom-Json
                $slots = @($doc.entries | ForEach-Object { $_.slot })
                if (@($slots | Group-Object | Where-Object { $_.Count -gt 1 }).Count) { $double++ }
            } catch { $torn++ }
        }
        Start-Sleep -Milliseconds 20  # fg-wait-ok: reads between the children's turns, until they all end
    }
    Test-Check "the lock file was never torn ($reads reads)" ($torn -eq 0)
    Test-Check 'the lock file never named two holders of one slot' ($double -eq 0)
    foreach ($slot in 'heavy', 'build') {
        $tags = if ($slot -eq 'heavy') { 'h1', 'h2' } else { 'b1', 'b2' }
        $spans = @()
        foreach ($t in $tags) { foreach ($i in 0..4) { $spans += [pscustomobject]@{ From = (Get-Ticks $t 'in' $i); To = (Get-Ticks $t 'out' $i) } } }
        $spans = @($spans | Sort-Object From)
        $overlap = 0
        for ($i = 1; $i -lt $spans.Count; $i++) { if ($spans[$i].From -lt $spans[$i - 1].To) { $overlap++ } }
        Test-Check "no two $slot turns overlapped ($($spans.Count) turns)" ($overlap -eq 0 -and $spans.Count -eq 10)
    }
    Test-Check 'the file is whole and empty at the end' ((ConvertFrom-Json (Read-Lock)).entries.Count -eq 0)

    # 6. A child of a holder shares the slot (FR3D_PC_LOCK_HELD) instead of waiting for it.
    Clear-Lock
    $parent = Enter-PcLock -Slot heavy -Job 'the parent' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'the holder tells its children who it is' ($env:FR3D_PC_LOCK_HELD -eq "$PID")
    $kid = Start-Holder 'heavy' 0.1 'kid'
    $shared = Wait-ForLog 'kid' 'out' 30
    Test-Check 'a child of the holder is not made to wait for it' $shared
    Test-Check 'the child did not take or drop the parent''s entry' ((Read-Lock) -match 'the parent')
    Exit-PcLock $parent
    Test-Check 'the parent''s Exit-PcLock removes it and clears the variable' ((Read-Lock) -notmatch '"slot"' -and -not $env:FR3D_PC_LOCK_HELD)
    $again = Enter-PcLock -Slot heavy -Job 'twice' -TimeoutMinutes 0.2 -PollMilliseconds 30
    $nested = Enter-PcLock -Slot heavy -Job 'twice, nested' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'the same process taking the slot again shares it' (-not $nested.Owned)
    Exit-PcLock $nested
    Test-Check 'the nested Exit-PcLock keeps the outer hold' ((Read-Lock) -match '"twice"')
    Exit-PcLock $again
    Test-Check 'and the outer one lets go' ((Read-Lock) -notmatch '"slot"')

    # 7. The wrapper form returns the command's exit code and does not keep the lock.
    foreach ($case in @(@{ Code = 0 }, @{ Code = 7 })) {
        & $shell -NoProfile -ExecutionPolicy Bypass -File $lib -Slot build -Job 'wrapped' -- $shell -NoProfile -Command "exit $($case.Code)" | Out-Null
        Test-Check "the wrapper form returns the command's exit code $($case.Code)" ($LASTEXITCODE -eq $case.Code) "(got $LASTEXITCODE)"
    }
    & $shell -NoProfile -ExecutionPolicy Bypass -File $lib -Slot build -Job 'wrapped' -- $shell -NoProfile -Command 'Write-Output $args' -Job x | Out-Null
    Test-Check 'words after -- that look like options go to the command' ($LASTEXITCODE -eq 0)
    Test-Check 'the wrapper form left no entry' ((Read-Lock) -notmatch '"slot"')
    $a = Start-Holder 'build' 4 'w'
    if (Wait-ForLog 'w' 'in') {
        & $shell -NoProfile -ExecutionPolicy Bypass -File $lib -Slot build -Job 'wrapped, too late' -TimeoutMinutes 0.03 -- $shell -NoProfile -Command 'exit 0' | Out-Null
        Test-Check 'the wrapper form gives up with 124 when the slot stays taken' ($LASTEXITCODE -eq 124) "(got $LASTEXITCODE)"
    }
    $a.WaitForExit(30000) | Out-Null
    Clear-Lock

    # 8. On CI the lock is skipped.
    Clear-Lock
    $env:GITHUB_ACTIONS = 'true'
    $h = Enter-PcLock -Slot heavy -Job 'on CI'
    Test-Check 'CI skips the lock and writes no file' (-not $h.Owned -and -not (Test-Path $env:FR3D_PC_LOCK))
    Exit-PcLock $h
    $env:GITHUB_ACTIONS = $null

    # 9. The preflight.
    $says = ''
    try { Assert-PcPreflight -MinCommitGB 1000000 -WaitMinutes 0 } catch { $says = $_.Exception.Message }
    Test-Check 'too little free commit is an out-of-memory stop' ($says -match '^OUT OF MEMORY') "($says)"
    $says = ''
    try { Assert-PcPreflight -MinCommitGB 0.1 -MinDiskGB 100000000 } catch { $says = $_.Exception.Message }
    Test-Check 'too little free disk stops the run' ($says -match 'free disk') "($says)"
    $says = ''
    try { Assert-PcPreflight -MinCommitGB 0.1 -MinDiskGB 0.1 -Files @((Join-Path $top 'nothing-here.png')) } catch { $says = $_.Exception.Message }
    Test-Check 'a missing file stops the run, named' ($says -match 'nothing-here\.png') "($says)"
    $says = 'none'
    try { Assert-PcPreflight -MinCommitGB 0.1 -MinDiskGB 0.1 -Files @($lib) } catch { $says = $_.Exception.Message }
    Test-Check 'enough memory, disk and files: it goes on' ($says -eq 'none') "($says)"

    # 10. Python and PowerShell see each other's holds (needs a Python; skipped without one).
    $py = if ($env:FR3D_PYTHON) { $env:FR3D_PYTHON } else { (Get-Command python -ErrorAction SilentlyContinue).Source }
    if (-not $py) {
        Write-Host 'SKIP  Python interop: no python on this PC'
    } else {
        Clear-Lock
        $pyHold = Join-Path $top 'pyhold.py'
        @'
import sys, time
sys.path.insert(0, sys.argv[1])
from pc_lock import pc_lock
with pc_lock('heavy', 'python holder'):
    open(sys.argv[2], 'w').write('in')
    time.sleep(float(sys.argv[3]))
'@ | Set-Content -Encoding ascii $pyHold
        $flag = Join-Path $top 'py-in.txt'
        $pp = Start-Process -FilePath $py -PassThru -WindowStyle Hidden -ArgumentList @('-I', $pyHold, $PSScriptRoot, $flag, '4')
        [void]$children.Add($pp)
        $end = (Get-Date).AddSeconds(30)
        while (-not (Test-Path $flag) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 50 }  # fg-wait-ok: bounded above
        $says = ''
        try { Enter-PcLock -Slot heavy -Job 'after python' -TimeoutMinutes 0.03 -PollMilliseconds 30 | Out-Null } catch { $says = $_.Exception.Message }
        Test-Check 'a Python holder keeps PowerShell waiting' ($says -match 'python holder') "($says)"
        $pp.WaitForExit(30000) | Out-Null
        $h = Enter-PcLock -Slot heavy -Job 'after python left' -TimeoutMinutes 0.2 -PollMilliseconds 30
        Test-Check 'and PowerShell enters when Python let go' $h.Owned
        $pyTry = Join-Path $top 'pytry.py'
        @'
import sys
sys.path.insert(0, sys.argv[1])
from pc_lock import pc_lock
try:
    with pc_lock('heavy', 'python waiter', timeout_minutes=0.03, poll=0.03):
        print('ENTERED')
except TimeoutError as e:
    print('TIMEOUT', e)
'@ | Set-Content -Encoding ascii $pyTry
        # Not as a child of the holder (that would share the slot, as test 6 shows): without the holder's variable.
        $keep = $env:FR3D_PC_LOCK_HELD
        $env:FR3D_PC_LOCK_HELD = $null
        $ErrorActionPreference = 'Continue'  # PowerShell 5.1 turns a native program's stderr into an error otherwise
        $out = (& $py -I $pyTry $PSScriptRoot 2>$null) -join ' '
        $ErrorActionPreference = 'Stop'
        $env:FR3D_PC_LOCK_HELD = $keep
        Test-Check 'a PowerShell holder keeps Python waiting' ($out -match 'TIMEOUT' -and $out -match 'pid') "($out)"
        Exit-PcLock $h
    }
} finally {
    Stop-Children
    if ($script:failed) { Get-ChildItem $top -Filter "err.*" | ForEach-Object { Write-Host "$($_.Name): $(Get-Content $_.FullName -Raw)" } }
    Remove-Item -Recurse -Force $top -ErrorAction SilentlyContinue
}
if ($script:failed) { Write-Host "$($script:failed) check(s) failed"; exit 1 }
Write-Host 'All machine lock checks passed'
exit 0
