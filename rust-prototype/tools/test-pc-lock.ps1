# Tests of the machine lock (tools/pc-lock.ps1, LG-19) with no game and no cargo: real processes take the lock
# through a temporary lock file (FR3D_PC_LOCK), and the checks are plain asserts. Exit code 1 if any fails.
#   ./tools/test-pc-lock.ps1
# Covered: two starters (one wins, the other waits and then enters); a holder that died is dropped; a process id
# that now belongs to another process is dropped; heavy and build coexist; two heavy do not; two builders hold
# the build slot at once and a third waits (FR3D_BUILD_SLOTS), one build folder is never held twice; the queue (waiters
# get a free slot in the order they came, a dead waiter's ticket is skipped, a live older ticket holds a newcomer back, a
# copy from before the queue reads the new file and keeps the tickets), the place and the long-hold lines, FR3D_HEAVY_SLOTS;
# the timeout; the
# JSON never torn or with two holders of one slot while four processes hammer it; a child of a holder shares the
# slot; the wrapper form returns the command's exit code; CI skips the lock; the preflight stops; Python and
# PowerShell see each other's holds. ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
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

    # 3b. The build slot admits two builders (a third waits), the heavy slot still one; one build folder, one holder.
    Clear-Lock
    $env:FR3D_BUILD_SLOTS = $null; $env:CARGO_TARGET_DIR = $null; $env:TGT = $null
    Test-Check 'the default is two build slots' ((Get-PcSlotCount 'build') -eq 2)
    foreach ($case in @(@('1', 1), @('3', 3), @('8', 8), @('0', 2), @('9', 2), @('x', 2), @('', 2), @(' 4 ', 4), @('-1', 2), @('2.5', 2))) {
        Test-Check "FR3D_BUILD_SLOTS '$($case[0])' gives $($case[1]) build slots" ((Get-PcSlotCount 'build' $case[0]) -eq $case[1])
    }
    Test-Check 'the heavy slot is always one' ((Get-PcSlotCount 'heavy' '5') -eq 1)
    $a = Start-Holder 'build' 6 'two-a'
    $b = Start-Holder 'build' 6 'two-b'
    if (-not ((Wait-ForLog 'two-a' 'in') -and (Wait-ForLog 'two-b' 'in'))) { Test-Check 'two builders hold the build slot at once' $false } else {
        $text = Read-Lock
        Test-Check 'two builders hold the build slot at once' ([regex]::Matches($text, '"slot":\s*"build"').Count -eq 2) "($text)"
        $threw = ''
        try { Enter-PcLock -Slot build -Job 'third builder' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'a third builder waits (times out saying who holds it)' ($threw -match 'the build slot, still held by pid') "($threw)"
        $hv = Start-Holder 'heavy' 3 'hv'
        Test-Check 'the heavy slot is free beside two builds' (Wait-ForLog 'hv' 'in')
        $threw = ''
        try { Enter-PcLock -Slot heavy -Job 'second heavy' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'the heavy slot still admits one' ($threw -match 'the heavy slot, still held by pid') "($threw)"
        $hv.WaitForExit(30000) | Out-Null
    }
    $a.WaitForExit(30000) | Out-Null; $b.WaitForExit(30000) | Out-Null
    Clear-Lock
    # One slot by the variable: the second builder waits.
    $env:FR3D_BUILD_SLOTS = '1'
    $a = Start-Holder 'build' 4 'one-a'
    if (Wait-ForLog 'one-a' 'in') {
        $threw = ''
        try { Enter-PcLock -Slot build -Job 'second builder' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'FR3D_BUILD_SLOTS=1 gives one build slot again' ($threw -match 'the build slot, still held by pid') "($threw)"
    }
    $a.WaitForExit(30000) | Out-Null
    $env:FR3D_BUILD_SLOTS = $null
    Clear-Lock
    # A freed slot goes to the waiter: two hold, a third waits, one leaves, the third enters.
    $a = Start-Holder 'build' 1.5 'rel-a'
    $b = Start-Holder 'build' 9 'rel-b'
    if ((Wait-ForLog 'rel-a' 'in') -and (Wait-ForLog 'rel-b' 'in')) {
        $t0 = Get-Date
        $h3 = Enter-PcLock -Slot build -Job 'third, waits for the first to leave' -TimeoutMinutes 0.5 -PollMilliseconds 30
        Test-Check 'a third builder enters when one of the two leaves' ($h3.Owned -and ((Get-Date) - $t0).TotalSeconds -lt 20)
        Exit-PcLock $h3
    }
    $b.Kill(); $a.WaitForExit(30000) | Out-Null
    Clear-Lock
    # The same build folder is never held twice (a different spelling of it is the same folder).
    $env:TGT = 'C:\x\one-target'
    $a = Start-Holder 'build' 5 'f1'
    if (Wait-ForLog 'f1' 'in') {
        Test-Check 'the entry names the build folder' ((Read-Lock) -match '"folder":\s*"c:/x/one-target"')
        $env:TGT = 'C:/X/One-Target/'
        $threw = ''
        try { Enter-PcLock -Slot build -Job 'same folder' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'a second builder for the same build folder waits although a slot is free' ($threw -match 'the build slot, still held by pid') "($threw)"
        $env:TGT = 'C:\x\two-target'
        $h = Enter-PcLock -Slot build -Job 'another folder' -TimeoutMinutes 0.2 -PollMilliseconds 30
        Test-Check 'a builder in another build folder enters beside it' $h.Owned
        Exit-PcLock $h
        $env:TGT = $null
        $env:CARGO_TARGET_DIR = 'C:\x\one-target'
        $threw = ''
        try { Enter-PcLock -Slot build -Job 'same folder by CARGO_TARGET_DIR' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'CARGO_TARGET_DIR names the folder too' ($threw -match 'the build slot, still held by pid') "($threw)"
        $env:CARGO_TARGET_DIR = $null
    }
    $a.WaitForExit(30000) | Out-Null
    $env:TGT = $null
    Clear-Lock

    # 3c. The queue: first come, first served.
    Clear-Lock
    $env:FR3D_BUILD_SLOTS = $null; $env:FR3D_HEAVY_SLOTS = $null; $env:FR3D_HEAVY_MAX_MIN = $null
    foreach ($case in @(@('1', 1), @('2', 2), @('3', 1), @('0', 1), @('x', 1), @('', 1), @(' 2 ', 2), @('-1', 1))) {
        Test-Check "FR3D_HEAVY_SLOTS '$($case[0])' gives $($case[1]) heavy slots" ((Get-PcSlotCount 'heavy' $case[0]) -eq $case[1])
    }
    Test-Check 'one heavy slot by default' ((Get-PcSlotCount 'heavy') -eq 1)
    Test-Check 'a heavy hold is named after 20 minutes by default' ((Get-PcHeavyMaxMinutes '') -eq 20)
    Test-Check 'FR3D_HEAVY_MAX_MIN is read as a number above 0' ((Get-PcHeavyMaxMinutes '35') -eq 35 -and (Get-PcHeavyMaxMinutes '0') -eq 20 -and (Get-PcHeavyMaxMinutes 'x') -eq 20 -and (Get-PcHeavyMaxMinutes '-3') -eq 20)

    # Three waiters come in turn behind a holder; they must get the slot in that order, whoever polls first.
    function Wait-ForTicket([string]$Tag, [int]$Seconds = 60) {
        $end = (Get-Date).AddSeconds($Seconds)
        while ((Get-Date) -lt $end) {
            if ((Read-Lock) -match ('"slot":\s*"queue-heavy"[^}]*"job":\s*"' + $Tag + '"')) { return $true }
            Start-Sleep -Milliseconds 50  # fg-wait-ok: bounded by $Seconds
        }
        return $false
    }
    $hold = Start-Holder 'heavy' 5 'q-hold'
    if (-not (Wait-ForLog 'q-hold' 'in')) { Test-Check 'a holder took heavy for the queue test' $false } else {
        $w1 = Start-Holder 'heavy' 0.2 'q-w1'
        $t1 = Wait-ForTicket 'q-w1'
        $w2 = Start-Holder 'heavy' 0.2 'q-w2'
        $t2 = Wait-ForTicket 'q-w2'
        $w3 = Start-Holder 'heavy' 0.2 'q-w3'
        $t3 = Wait-ForTicket 'q-w3'
        Test-Check 'a waiter writes its ticket into the lock file' ($t1 -and $t2 -and $t3)
        $hold.WaitForExit(30000) | Out-Null
        $ok = (Wait-ForLog 'q-w1' 'out' 60) -and (Wait-ForLog 'q-w2' 'out' 60) -and (Wait-ForLog 'q-w3' 'out' 60)
        Test-Check 'all three waiters got the slot' $ok
        if ($ok) {
            $i1 = Get-Ticks 'q-w1' 'in'; $i2 = Get-Ticks 'q-w2' 'in'; $i3 = Get-Ticks 'q-w3' 'in'
            Test-Check 'the waiters got the slot in the order they came' ($i1 -lt $i2 -and $i2 -lt $i3) "($i1 $i2 $i3)"
            Test-Check 'each waited for the one before it to let go' ($i2 -ge (Get-Ticks 'q-w1' 'out') -and $i3 -ge (Get-Ticks 'q-w2' 'out'))
        }
    }
    Clear-Lock

    # A dead waiter's ticket is skipped and dropped.
    $dead = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'exit 0')
    $deadStart = Get-PcIso $dead.StartTime
    $dead.WaitForExit()
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, ('{"entries":[{"slot":"queue-heavy","pid":' + $dead.Id + ',"job":"a dead waiter","started":"' + $deadStart + '","taken":"2001-01-01T00:00:00.000Z"}]}'))
    $t0 = Get-Date
    $h = Enter-PcLock -Slot heavy -Job 'behind a dead ticket' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'a dead waiter does not hold the queue' (((Get-Date) - $t0).TotalSeconds -lt 10 -and $h.Owned)
    Test-Check 'the dead ticket is dropped from the file' ((Read-Lock) -notmatch 'a dead waiter')
    Exit-PcLock $h

    # A live older ticket holds a newcomer back although the slot is free; a waiter that gives up takes its ticket out.
    Clear-Lock
    $sleeper = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 120')
    [void]$children.Add($sleeper)
    $sleepStart = Get-PcProcStart $sleeper.Id
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, ('{"entries":[{"slot":"queue-heavy","pid":' + $sleeper.Id + ',"job":"the older waiter","started":"' + $sleepStart + '","taken":"2001-01-01T00:00:00.000Z"}]}'))
    $threw = ''
    try { Enter-PcLock -Slot heavy -Job 'the newcomer' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 6>$null | Out-Null } catch { $threw = $_.Exception.Message }
    Test-Check 'a live older ticket keeps a newcomer waiting although no one holds the slot' ($threw -match 'waited') "($threw)"
    $text = Read-Lock
    Test-Check 'a waiter that gives up removes its own ticket and leaves the other' ($text -notmatch 'the newcomer' -and $text -match 'the older waiter')
    $sleeper.Kill()
    $h = Enter-PcLock -Slot heavy -Job 'after the older waiter died' -TimeoutMinutes 0.2 -PollMilliseconds 30
    Test-Check 'when the older waiter is gone the newcomer takes the slot' $h.Owned
    Exit-PcLock $h
    Clear-Lock

    # The place in the queue and who holds the slot, said on the waiter's output; a long heavy hold is named.
    $hold = Start-Holder 'heavy' 8 'pl-hold'
    if (-not (Wait-ForLog 'pl-hold' 'in')) { Test-Check 'a holder took heavy for the place test' $false } else {
        $w1 = Start-Holder 'heavy' 0.1 'pl-w1'
        [void](Wait-ForTicket 'pl-w1')
        $env:FR3D_HEAVY_MAX_MIN = '0.005'
        $said = & { try { Enter-PcLock -Slot heavy -Job 'pl-me' -TimeoutMinutes 0.04 -PollMilliseconds 30 -ReportSeconds 1 } catch { Write-Output "THREW $($_.Exception.Message)" } } 6>&1 | Out-String
        $env:FR3D_HEAVY_MAX_MIN = $null
        Test-Check 'a waiter says its place in the queue' ($said -match 'place 2 of 2 in the queue') "($said)"
        Test-Check 'and who holds the slot and for how long' ($said -match 'held by pid \d+ \(pl-hold\) for \d+ min') "($said)"
        Test-Check 'a heavy hold over the limit is named loudly, nothing is killed' ($said -match 'LONG HOLD: the heavy slot has been held for' -and -not $hold.HasExited)
        $env:FR3D_HEAVY_MAX_MIN = $null
        $hold.WaitForExit(30000) | Out-Null
        $w1.WaitForExit(30000) | Out-Null
    }
    Clear-Lock

    # FR3D_HEAVY_SLOTS=2: two heavy holders at once, a third waits.
    $env:FR3D_HEAVY_SLOTS = '2'
    $a = Start-Holder 'heavy' 5 'hv2-a'
    $b = Start-Holder 'heavy' 5 'hv2-b'
    if (-not ((Wait-ForLog 'hv2-a' 'in') -and (Wait-ForLog 'hv2-b' 'in'))) { Test-Check 'two heavy holders at once with FR3D_HEAVY_SLOTS=2' $false } else {
        Test-Check 'two heavy holders at once with FR3D_HEAVY_SLOTS=2' ([regex]::Matches((Read-Lock), '"slot":\s*"heavy"').Count -eq 2)
        $threw = ''
        try { Enter-PcLock -Slot heavy -Job 'third heavy' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 6>$null | Out-Null } catch { $threw = $_.Exception.Message }
        Test-Check 'a third heavy job waits' ($threw -match 'the heavy slot, still held by pid') "($threw)"
    }
    $a.WaitForExit(30000) | Out-Null; $b.WaitForExit(30000) | Out-Null
    $env:FR3D_HEAVY_SLOTS = $null
    Clear-Lock

    # A copy of the script from before the queue (its reading and taking, as they were) reads a file that holds tickets
    # without an error, keeps them when it rewrites the file, and does not wait for them (it may jump the queue).
    function Invoke-OldTake([string]$Slot) {
        $fs = Open-PcLockFile $env:FR3D_PC_LOCK
        try {
            $fs.Position = 0
            $r = New-Object IO.StreamReader($fs, (New-Object Text.UTF8Encoding($false)), $false, 4096, $true)
            try { $text = $r.ReadToEnd() } finally { $r.Dispose() }
            $last = $text.LastIndexOf('}')
            $doc = ConvertFrom-Json $text.Substring(0, $last + 1)
            $entries = @($doc.entries | Where-Object { $_ -and $_.slot -and $null -ne $_.pid } |
                ForEach-Object { [pscustomobject]@{ slot = "$($_.slot)"; pid = [int]$_.pid; job = "$($_.job)"; started = (ConvertTo-PcText $_.started); taken = (ConvertTo-PcText $_.taken) } })
            $alive = @($entries | Where-Object { Test-PcAlive $_ })
            $same = @($alive | Where-Object { $_.slot -eq $Slot })
            if (!$same) {
                $alive += [pscustomobject]@{ slot = $Slot; pid = $PID; job = 'an old copy'; started = (Get-PcProcStart $PID); taken = (Get-PcIso (Get-Date)) }
                $list = @($alive | ForEach-Object { [ordered]@{ slot = "$($_.slot)"; pid = [int]$_.pid; job = "$($_.job)"; started = "$($_.started)"; taken = "$($_.taken)" } })
                $json = ConvertTo-Json -InputObject ([ordered]@{ entries = $list }) -Depth 4
                $bytes = (New-Object Text.UTF8Encoding($false)).GetBytes($json)
                $fs.Position = 0; $fs.Write($bytes, 0, $bytes.Length); $fs.SetLength($bytes.Length); $fs.Flush($true)
                return 'took'
            }
            return 'held'
        } finally { $fs.Dispose() }
    }
    $sleeper = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 120')
    [void]$children.Add($sleeper)
    $sleepStart = Get-PcProcStart $sleeper.Id
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, ('{"entries":[{"slot":"queue-heavy","pid":' + $sleeper.Id + ',"job":"a waiter with a ticket","started":"' + $sleepStart + '","taken":"2001-01-01T00:00:00.000Z","folder":""}]}'))
    $res = ''; $err = ''
    try { $res = Invoke-OldTake 'heavy' } catch { $err = $_.Exception.Message }
    Test-Check 'a copy from before the queue reads a file with tickets without an error' ($err -eq '') "($err)"
    Test-Check 'it does not wait for the tickets (it may jump the queue until its tree has the new script)' ($res -eq 'took')
    Test-Check 'and the tickets are still in the file after its rewrite' ((Read-Lock) -match 'a waiter with a ticket')
    $res = Invoke-OldTake 'heavy'
    Test-Check 'a copy from before the queue still waits for a holder' ($res -eq 'held')
    $sleeper.Kill()
    # The new script reads a file in the old format (no ticket, no folder field): a heavy holder of an old copy holds.
    Clear-Lock
    $env:FR3D_PC_LOCK_HELD = $null
    $threw = ''
    $other = Start-Process -FilePath $shell -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 60')
    [void]$children.Add($other)
    [IO.File]::WriteAllText($env:FR3D_PC_LOCK, ('{"entries":[{"slot":"heavy","pid":' + $other.Id + ',"job":"old format","started":"' + (Get-PcProcStart $other.Id) + '","taken":"2026-01-01T00:00:00.000Z"}]}'))
    try { Enter-PcLock -Slot heavy -Job 'new reads old' -TimeoutMinutes 0.03 -PollMilliseconds 30 -ReportSeconds 1 6>$null | Out-Null } catch { $threw = $_.Exception.Message }
    Test-Check 'the new script reads a file in the old format and waits for its holder' ($threw -match 'still held by pid \d+ \(old format\)') "($threw)"
    $other.Kill()
    Clear-Lock

    # 5. The file stays whole and never names two holders of one slot while four processes hammer it.
    $log = 'log'
    $env:FR3D_BUILD_SLOTS = '1'   # the turns of two build holders are compared for overlap: one slot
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
                $slots = @($doc.entries | Where-Object { $_.slot -notlike 'queue-*' } | ForEach-Object { $_.slot })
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
    $env:FR3D_BUILD_SLOTS = $null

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
    $env:FR3D_BUILD_SLOTS = '1'
    if (Wait-ForLog 'w' 'in') {
        & $shell -NoProfile -ExecutionPolicy Bypass -File $lib -Slot build -Job 'wrapped, too late' -TimeoutMinutes 0.03 -- $shell -NoProfile -Command 'exit 0' | Out-Null
        Test-Check 'the wrapper form gives up with 124 when the slot stays taken' ($LASTEXITCODE -eq 124) "(got $LASTEXITCODE)"
    }
    $a.WaitForExit(30000) | Out-Null
    $env:FR3D_BUILD_SLOTS = $null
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
