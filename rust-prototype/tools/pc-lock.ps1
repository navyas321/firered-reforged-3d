# The machine lock (LG-19, B2): one PC is shared by several sessions, and this file replaces "START" and "END"
# messages between them. Two slots:
#   heavy  ONE at a time: a smoke set, an import, a Setup or update test, a picture run.
#   build  TWO at a time by default (FR3D_BUILD_SLOTS = a whole number from 1 to 8 changes it; anything else is 2):
#          a compile (cargo). It MAY run beside a heavy job. Two holders of the build slot must work in two different
#          build folders: the folder is the job's CARGO_TARGET_DIR (else TGT) when it is set, kept in the entry, and a
#          second starter for the SAME folder waits even though a slot is free. A job that sets neither is not checked.
# A job takes its slot and WAITS while another live process holds the same slot; a holder whose process has
# died (or whose process id now belongs to a different process) frees it at once. Never more than two games
# running is run-smoke.ps1's own two named slots; this lock does not count games.
#
# The lock is ONE JSON file: $env:FR3D_PC_LOCK if set, else pc-heavy.lock in the PARENT folder of the repository
# root (every clone lives beside the others in one folder, so they all find the same file). It holds
#   {"entries":[{"slot":"heavy","pid":1234,"job":"smoke set","started":"<the holder's process start, UTC>","taken":"<UTC>"}]}
# and is only ever read or written through an exclusive file handle (share mode none) with short retries, so
# two starters cannot both win and a reader never sees half a write. On CI (env GITHUB_ACTIONS) the lock is skipped.
#
# Three ways to use it:
#   . ./tools/pc-lock.ps1                      # then:  $h = Enter-PcLock -Slot heavy -Job 'smoke set'
#   try { ...the heavy work... } finally { Exit-PcLock $h }
#   ./tools/pc-lock.ps1 -Slot build -Job 'cargo test' -- cargo test --locked      # runs the command, returns its exit code
#     (from Git Bash:  powershell -NoProfile -File rust-prototype/tools/pc-lock.ps1 -Slot build -Job 'cargo test' -- cargo test)
# A job that is started by one that already holds the slot does not lock again: Enter-PcLock sets
# FR3D_PC_LOCK_HELD to the holder's process id for its children (Start-Job, Python tools), and a slot that this
# process or that holder already has is shared (Enter-PcLock returns a handle that Exit-PcLock does nothing with).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
# No param() block on purpose: a dot-sourced script's parameters would become variables of its caller ($Job, $Slot ...).
# The command form reads $args itself (at the end of this file).

function Get-PcLockPath {
    if ($env:FR3D_PC_LOCK) { return $env:FR3D_PC_LOCK }
    # <clone>\rust-prototype\tools\pc-lock.ps1: the repository root is two folders up, and its parent holds every clone.
    $tools = $PSScriptRoot
    $proto = Split-Path $tools -Parent
    if ((Split-Path $tools -Leaf) -eq 'tools' -and (Split-Path $proto -Leaf) -eq 'rust-prototype') {
        return Join-Path (Split-Path (Split-Path $proto -Parent) -Parent) 'pc-heavy.lock'
    }
    # A copy that lives outside a clone (firered-build\orch-tools): the folder beside it is the shared one.
    return Join-Path $proto 'pc-heavy.lock'
}

function Get-PcIso([DateTime]$When) { $When.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ') }

# The start time of a running process as text, 'unknown' when it runs but will not say, $null when it is not running.
function Get-PcProcStart([int]$ProcId) {
    try { $p = [Diagnostics.Process]::GetProcessById($ProcId) } catch { return $null }
    try {
        if ($p.HasExited) { return $null }
        return Get-PcIso $p.StartTime
    } catch { return 'unknown' } finally { $p.Dispose() }
}

# Is this entry's holder still the process that took the slot?
function Test-PcAlive($Entry) {
    $now = Get-PcProcStart ([int]$Entry.pid)
    if ($null -eq $now) { return $false }
    if ($now -eq 'unknown' -or !$Entry.started -or "$($Entry.started)" -eq 'unknown') { return $true }
    try {
        $a = [DateTimeOffset]::Parse($now, [Globalization.CultureInfo]::InvariantCulture)
        $b = [DateTimeOffset]::Parse("$($Entry.started)", [Globalization.CultureInfo]::InvariantCulture)
        return [Math]::Abs(($a - $b).TotalSeconds) -le 2
    } catch { return $true }
}

# The lock file, opened so that nobody else can have it open at the same time. Short retries; never forever.
function Open-PcLockFile([string]$Path) {
    $dir = Split-Path $Path -Parent
    if ($dir -and !(Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
    $end = [DateTime]::UtcNow.AddSeconds(30)
    $rand = New-Object Random
    while ($true) {
        try {
            return [IO.File]::Open($Path, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
        } catch [IO.IOException], [UnauthorizedAccessException] {
            if ([DateTime]::UtcNow -gt $end) { throw "pc-lock: could not open $Path for 30 s: $($_.Exception.Message)" }
            Start-Sleep -Milliseconds $rand.Next(15, 70)  # fg-wait-ok: a retry of a file open, 30 s at most
        }
    }
}

# PowerShell 7's ConvertFrom-Json turns an ISO date string into a DateTime: put it back as the same text.
function ConvertTo-PcText($Value) {
    if ($Value -is [DateTime]) { return Get-PcIso $Value }
    return "$Value"
}

# How many holders a slot admits: heavy always 1; build 2, or FR3D_BUILD_SLOTS when that is a whole number from 1 to 8.
function Get-PcSlotCount([string]$Slot, [string]$Text = $env:FR3D_BUILD_SLOTS) {
    if ($Slot -ne 'build') { return 1 }
    $t = if ($null -eq $Text) { '' } else { $Text.Trim() }
    if ($t -match '^[0-9]{1,3}$') {
        $n = [int]$t
        if ($n -ge 1 -and $n -le 8) { return $n }
    }
    return 2
}

# The build folder a job works in, as one comparable text ('' when it names none).
function Get-PcFolder {
    $f = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { $env:TGT }
    if (!$f) { return '' }
    return ($f.Replace('\', '/').TrimEnd('/')).ToLowerInvariant()
}

function Read-PcEntries([IO.FileStream]$Stream) {
    $Stream.Position = 0
    $reader = New-Object IO.StreamReader($Stream, (New-Object Text.UTF8Encoding($false)), $false, 4096, $true)
    try { $text = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $last = $text.LastIndexOf('}')
    if ($last -lt 0) { return @() }
    try { $doc = ConvertFrom-Json $text.Substring(0, $last + 1) } catch { return @() }
    if ($null -eq $doc -or $null -eq $doc.entries) { return @() }
    return @($doc.entries | Where-Object { $_ -and $_.slot -and $null -ne $_.pid } |
        ForEach-Object { [pscustomobject]@{ slot = "$($_.slot)"; pid = [int]$_.pid; job = "$($_.job)"; started = (ConvertTo-PcText $_.started); taken = (ConvertTo-PcText $_.taken); folder = "$($_.folder)" } })
}

function Write-PcEntries([IO.FileStream]$Stream, $Entries) {
    $list = @($Entries | ForEach-Object {
        $e = [ordered]@{ slot = "$($_.slot)"; pid = [int]$_.pid; job = "$($_.job)"; started = "$($_.started)"; taken = "$($_.taken)" }
        if ($_.folder) { $e['folder'] = "$($_.folder)" }
        $e
    })
    $json = ConvertTo-Json -InputObject ([ordered]@{ entries = $list }) -Depth 4
    $bytes = (New-Object Text.UTF8Encoding($false)).GetBytes($json)
    $Stream.Position = 0
    $Stream.Write($bytes, 0, $bytes.Length)
    $Stream.SetLength($bytes.Length)
    $Stream.Flush($true)
}

$script:PcLocks = New-Object System.Collections.ArrayList

# Takes the slot, waiting while a live process holds it. Returns a handle for Exit-PcLock.
#   -TimeoutMinutes: how long to wait before giving up (an error); -ReportSeconds: how often it says who holds it.
function Enter-PcLock {
    param(
        [ValidateSet('heavy', 'build')][string]$Slot = 'heavy',
        [string]$Job = '',
        [double]$TimeoutMinutes = 180,
        [int]$PollMilliseconds = 1500,
        [int]$ReportSeconds = 60
    )
    if ($env:GITHUB_ACTIONS) { return [pscustomobject]@{ Slot = $Slot; Owned = $false; Why = 'CI'; Path = $null; PrevHeld = $env:FR3D_PC_LOCK_HELD } }
    $path = Get-PcLockPath
    $me = [int]$PID
    $owners = @($me)
    if ("$env:FR3D_PC_LOCK_HELD" -match '^\d+$') { $owners += [int]$env:FR3D_PC_LOCK_HELD }
    $myStart = Get-PcProcStart $me
    $limit = Get-PcSlotCount $Slot
    $folder = if ($Slot -eq 'build') { Get-PcFolder } else { '' }
    if (!$Job) { $Job = "pid $me" }
    $began = Get-Date
    $deadline = $began.AddMinutes($TimeoutMinutes)
    $nextSay = $began
    while ($true) {
        $holder = $null
        $shared = $false
        $fs = Open-PcLockFile $path
        try {
            $entries = @(Read-PcEntries $fs)
            $alive = @($entries | Where-Object { Test-PcAlive $_ })
            $same = @($alive | Where-Object { $_.slot -eq $Slot })
            if ($same | Where-Object { $owners -contains [int]$_.pid }) {
                $shared = $true
            } elseif (@($same).Count -lt $limit -and !($folder -and ($same | Where-Object { $_.folder -eq $folder }))) {
                $alive += [pscustomobject]@{ slot = $Slot; pid = $me; job = $Job; started = $myStart; taken = (Get-PcIso (Get-Date)); folder = $folder }
                Write-PcEntries $fs $alive
            } else {
                $holder = $null
                if ($folder) { $holder = $same | Where-Object { $_.folder -eq $folder } | Select-Object -First 1 }
                if (!$holder) { $holder = $same | Select-Object -First 1 }
                if ($alive.Count -ne $entries.Count) { Write-PcEntries $fs $alive }
            }
        } finally { $fs.Dispose() }
        if ($shared) { return [pscustomobject]@{ Slot = $Slot; Owned = $false; Why = 'already held'; Path = $path; PrevHeld = $env:FR3D_PC_LOCK_HELD } }
        if (!$holder) { break }
        $now = Get-Date
        if ($now -gt $deadline) {
            throw "pc-lock: waited $([int]($now - $began).TotalMinutes) min for the $Slot slot, still held by pid $($holder.pid) ($($holder.job)) since $($holder.taken)"
        }
        if ($now -ge $nextSay) {
            Write-Host "pc-lock: waiting for the $Slot slot: held by pid $($holder.pid) ($($holder.job)) since $($holder.taken); waited $([int]($now - $began).TotalSeconds) s ($Job)"
            $nextSay = $now.AddSeconds($ReportSeconds)
        }
        Start-Sleep -Milliseconds $PollMilliseconds  # fg-wait-ok: bounded by -TimeoutMinutes above
    }
    $handle = [pscustomobject]@{ Slot = $Slot; Owned = $true; Why = 'taken'; Path = $path; PrevHeld = $env:FR3D_PC_LOCK_HELD; Pid = $me }
    $env:FR3D_PC_LOCK_HELD = "$me"
    [void]$script:PcLocks.Add($handle)
    $waited = [int]((Get-Date) - $began).TotalSeconds
    if ($waited -ge 1) { Write-Host "pc-lock: took the $Slot slot after waiting $waited s ($Job)" }
    return $handle
}

# Gives the slot back. With no handle: the one taken last by this process. Safe to call twice.
function Exit-PcLock($Handle) {
    if (!$Handle) {
        if (!$script:PcLocks.Count) { return }
        $Handle = $script:PcLocks[$script:PcLocks.Count - 1]
    }
    $script:PcLocks.Remove($Handle)
    if (!$Handle.Owned) { return }
    $Handle.Owned = $false
    if ($Handle.Path) {
        $fs = Open-PcLockFile $Handle.Path
        try {
            $entries = @(Read-PcEntries $fs)
            $keep = @($entries | Where-Object { !($_.slot -eq $Handle.Slot -and [int]$_.pid -eq [int]$Handle.Pid) -and (Test-PcAlive $_) })
            Write-PcEntries $fs $keep
        } finally { $fs.Dispose() }
    }
    if ($null -eq $Handle.PrevHeld) { Remove-Item Env:\FR3D_PC_LOCK_HELD -ErrorAction SilentlyContinue } else { $env:FR3D_PC_LOCK_HELD = $Handle.PrevHeld }
}

# Free commit in GB: Win32_OperatingSystem.FreeVirtualMemory (in KB). The measure tools/smokes.ps1 uses.
function Get-PcFreeCommitGB { [Math]::Round((Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory / 1MB, 1) }

# The checks before a heavy job or a game starts (LG-19): free commit (waits, up to -WaitMinutes, then it is an
# out-of-memory stop, never a pass or a fail), free disk on the drive of -Path, and the files the run needs.
function Assert-PcPreflight {
    param(
        [string]$Path = $PSScriptRoot,
        [string[]]$Files = @(),
        [double]$MinCommitGB = 6,
        [double]$MinDiskGB = 10,
        [double]$WaitMinutes = 20,
        [int]$PollSeconds = 10
    )
    $from = Get-Date
    while ((Get-PcFreeCommitGB) -lt $MinCommitGB -and ((Get-Date) - $from).TotalMinutes -lt $WaitMinutes) { Start-Sleep -Seconds $PollSeconds }  # fg-wait-ok: bounded by -WaitMinutes
    $free = Get-PcFreeCommitGB
    if ($free -lt $MinCommitGB) { throw "OUT OF MEMORY (not a result): free commit $free GB, the run needs $MinCommitGB GB (waited $WaitMinutes min)" }
    $full = [IO.Path]::GetFullPath($Path)
    $root = [IO.Path]::GetPathRoot($full)
    if ($root -match '^[A-Za-z]:\\$') {
        $disk = [Math]::Round((New-Object IO.DriveInfo($root)).AvailableFreeSpace / 1GB, 1)
        if ($disk -lt $MinDiskGB) { throw "pc-lock: free disk on $root is $disk GB, the run needs $MinDiskGB GB" }
    }
    $missing = @($Files | Where-Object { $_ -and !(Test-Path $_) })
    if ($missing) { throw "pc-lock: the run's files are not there: $($missing -join ', ')" }
}

# Runs a command under a slot and returns its exit code (124 when the wait timed out, 127 when it did not start).
function Invoke-UnderPcLock {
    param([string]$Slot, [string]$Job, [double]$TimeoutMinutes = 180, [string[]]$Command, [switch]$Preflight)
    $words = @($Command)
    if ($words.Count -and $words[0] -eq '--') { $words = @($words | Select-Object -Skip 1) }
    if (!$words.Count) { Write-Host 'pc-lock: no command after --'; return 2 }
    try { $h = Enter-PcLock -Slot $Slot -Job $(if ($Job) { $Job } else { $words -join ' ' }) -TimeoutMinutes $TimeoutMinutes } catch { Write-Host $_.Exception.Message; return 124 }
    try {
        if ($Preflight) { Assert-PcPreflight }
        $global:LASTEXITCODE = $null
        $rest = @($words | Select-Object -Skip 1)
        try { & $words[0] @rest | Out-Host } catch { Write-Host "pc-lock: could not run '$($words[0])': $($_.Exception.Message)"; return 127 }
        if ($null -eq $global:LASTEXITCODE) { return 0 }
        return [int]$global:LASTEXITCODE
    } catch {
        Write-Host $_.Exception.Message
        return 1
    } finally { Exit-PcLock $h }
}

if ($MyInvocation.InvocationName -ne '.') {
    $slotArg = $null; $jobArg = ''; $timeoutArg = 180.0; $preflightArg = $false
    $words = @()
    for ($i = 0; $i -lt $args.Count; $i++) {
        $a = [string]$args[$i]
        if ($a -eq '--') { $words = @($args | Select-Object -Skip ($i + 1) | ForEach-Object { [string]$_ }); break }
        elseif ($a -ieq '-Slot') { $i++; $slotArg = [string]$args[$i] }
        elseif ($a -ieq '-Job') { $i++; $jobArg = [string]$args[$i] }
        elseif ($a -ieq '-TimeoutMinutes') { $i++; $timeoutArg = [double]$args[$i] }
        elseif ($a -ieq '-Preflight') { $preflightArg = $true }
        else { $words = @($args | Select-Object -Skip $i | ForEach-Object { [string]$_ }); break }
    }
    if ($slotArg -in 'heavy', 'build') {
        exit (Invoke-UnderPcLock -Slot $slotArg -Job $jobArg -TimeoutMinutes $timeoutArg -Command $words -Preflight:$preflightArg)
    }
    Write-Host 'usage: pc-lock.ps1 -Slot heavy|build -Job <text> [-TimeoutMinutes n] [-Preflight] -- <command...>   (or dot-source it for Enter-PcLock / Exit-PcLock)'
    Write-Host "the lock file: $(Get-PcLockPath)"
}
