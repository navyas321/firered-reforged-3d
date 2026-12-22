# The play test runner and its queue (0.18.0, design/PLAYTEST-0.18.0.md pieces 3 and 5).
#
# The game is played by itself, leg by leg, from saved states. A leg ends at its beat or at a bug record; either way
# the next leg starts. Nothing waits for a fix. Everything this tool keeps lives in FB\playtest (FB = the folder that
# holds the worktrees; FR3D_PLAYTEST_DIR changes it):
#   table.json            one row per leg (and per check): not-run, running, partial, reached, bug, skipped-over, lost
#   queue\open|taken|fixed|closed\BUG-xxxxxxxx.json    a record's folder IS its state; moving the file is the only change
#   queue\files\BUG-xxxxxxxx\    the state before, the state at the fault, the picture, kept beside the record
#   states\               end states of legs, resume states of cut legs, made states (with their .made.json), seeds
#   runs\<build>\<run>\   one folder per run (the exe is copied once per build)
#   briefs\<id>.md        a builder's brief, written from the record alone
#   waiting\<id>.json     proofs waiting for a place in the next hold
#
# Commands (one per call):
#   -Init                        read the route file, make table.json (rows added for new legs, none removed)
#   -Status                      the table, one line per row
#   -Round -Exe <exe> [-Wt <worktree of the exe>] [-Assets <import>] [-Only K01,K02] [-NoLegs] [-Probe]
#                                ONE heavy hold, up to two games side by side: waiting proofs first, then the first legs
#                                of the table that have not run, are not running and have a start state. -Probe uses a
#                                place for a game that is stopped on purpose (the runner's own proof: a game-died record).
#   -Brief [-Id BUG-x] [-Class code|pc] [-Line 0.18.0]    write briefs for every open record (or the one named)
#   -Take -Id BUG-x [-By who]    the planner hands a record out: brief written if missing, record moves open -> taken
#   -Release -Id BUG-x           a record goes back from taken to open
#   -Release -Leg K01            frees a row held by the same fault outside the game twice in a row, or hands a lost row in again
#   -Close -Id BUG-x -Reason t   a record moves to closed
#   -Prove -Id BUG-x -Exe <the pull request's build> [-Wt <its worktree>] [-Queue] [-NoLegs] [-Pr n] [-Assets <import>]
#                                [-BaseCi <dir> -BaseWt <worktree>] (a record of a paired check, C13, needs the base as -Check does)
#                                plays the record's leg from its state_before in a place of the next hold; -Queue only
#                                writes the waiting file. Fixed = the leg reaches the beat after the record's beat and
#                                no fault of that signature is written; the same signature again adds a seen row.
#   -Check -Id C02[,C13] -Exe <exe> [-Wt <worktree of the exe>] [-Assets <import>]
#                                plays the named targeted checks (the route's `"checks"` rows, design section 5B): each is ONE hidden
#                                smoke (run-smoke takes the heavy slot itself) or the whole test set (C10); a failing check writes the same
#                                bug record as a leg (leg = the check's id, signature check|<id>|<first failing check>), a pass makes the
#                                row reached. A check with no smoke yet (written false) says what it owes and is not played.
#                                A check whose route row says "paired" (C13, D-824) also needs -BaseCi <the CI exe folder of the build
#                                players have> -BaseWt <its worktree>: the base walks the same smoke first, then the build, and the
#                                verdict is tools\stutter_paired.py's (the after at or below the base), not the smoke's own rule.
#   -Skip -Leg K08 [-Id BUG-x] -Exe <exe>   makes the state after the leg (piece 4's --make-state) from its start state
#                                and the route's makes row, and gives it to the legs that start from it (start_made)
#   -Seed -Leg K13 -State <file> [-After beat] [-Made]   registers a start state for a leg (a seed made elsewhere)
#   -Seeds [-Only K13,S01]   makes the route file's seeds over a new game (the state-maker) and sets each as its leg's start
#   -AddRead -File <json>        files faults known from reading (source "read"): a list of {kind, signature, leg, beat,
#                                map, text, picture}; a later hit merges into them
#   -Preflight                   the checks every mode runs first on each build it plays a game on, here on their own: the exe exists and its stamp is
#                                a clean commit; it carries --make-state; the assets are an install copy (an import.json of a recipe group) and lack
#                                nothing the exe's own recipes add (the table at the exe's commit, by the game's rule, imports.rs still_missing_of);
#                                the world.json the runner reads (FR3D_GAME_DATA's, else the worktree's) is there. A miss prints the cause and what to
#                                do and exits 3 before anything is written (table.json, the queue, the log): a fault outside the game is never a result
#                                and never a bug record. With -Preflight a miss prints 'FAIL: <the first miss>' (then 'also:' lines) and exits 3; an ok prints
#                                'preflight ok: <what was checked>' and exits 0; the shader of the exe's commit is checked too, and -Leg K03 checks the route has the
#                                leg and its start state is on disk. A check of the test set and a round with no -Exe play no build of their own; a waiting
#                                proof's own build is checked when the round picks it, and a miss refuses that proof only.
#   -Dedup                       folds the open queue once: records of one cause become one record (the oldest) with a seen list
#                                of every map and a count; the others move to queue\folded\ (nothing is removed). A fault filed
#                                later with an open cause is folded the same way (see Get-CauseKey).
#   Every picture and video a run takes is copied at the run's end to FB\playtest-media\<leg>\<run time>\ (the record id in
#   the name) and listed in playtest-media\index.json {leg, beat, map, run, record, path}; nothing removes them.
#   -Tour [-TourBatch 12]       the map tour as a list of batches (tools\tour-plan.ps1): FB\playtest\tour\<build>\plan.json lists the maps and
#                                the batches; each batch is its own short job (its own process and game) and writes batch-NNN.result.json whole and
#                                final when the game has ended its list; started again, it makes only the batches with no result. A place's
#                                picture waits for the scenery to report loaded, with no cap.
#                                -TourMaps route2,route3 tours only those maps (a plan of its own beside the whole tour's; a name the game lacks stops it).
#   -Notes [-Out file]           the bug list and the table as markdown, for the release notes
#   -Publish [-Out file]         the play test's result as a fact in the repo: <wt>\rust-prototype\playtest-results.json (or -Out), one row per
#                                leg and check of the table: id, kind, state (reached, bug, owes, not-run), the commit of the exe and the date
#                                of the run that gave the state, made_start for a leg, and for a bug its record id and one line of its cause
#                                (for owes, what it still owes). No path of this PC is written: a path in a cause is cut to its file name, and
#                                run-smoke's own notes on this PC (its free memory, where it kept a failed run) are left out. A state that is no
#                                result (held, partial, running, skipped-over, not-written) is not-run. tests/readme_facts.rs reads the file:
#                                after a publish, run it with FR3D_WRITE_FACTS=1 so the README says what the play test reached.
#
# Formats this tool reads from the other pieces (the design fixes them; a name that differs is read by its alias):
#   rust-prototype\playtest-route.json   {"legs":[{"id","start","after","end","proofs","makes"}], "checks":[...]} (a bare
#       array of legs is read too); start = the leg whose end state starts this one, "" or "NEW GAME" = a new game.
#   story-progress.json  {build, leg, beat, act, frame, map, cell, last_line, script_label, battle_turn, train_to}
#   story-fault.json     {kind, text, map, cell, script_label, beat, act, picture, state_at, ...} or {"faults":[...]}
#       with kind one of panic, script-error, stuck, battle-endless, warp-unwalkable, flag-not-set, beat-timeout, spike.
#   The game gets FR3D_STORY_FROM, _AFTER, _ACT (the act a cut leg plays on at), _TRAIN_TO (the level its Train act trained to), _STOP_AFTER, _LEG_SECONDS and RUST_BACKTRACE=1, and FR3D_STORY_LEG (the watcher's name for the leg).
#
# The machine: one heavy hold per round (tools\pc-lock.ps1), at most two games in it, none over 20 minutes
# (run-smoke -TimeoutSeconds 1140 with the game's own clock at 840 s); every game goes through tools\run-smoke.ps1.
# A run that fails for a reason outside the game (memory, the graphics device, a missing file, a dirty build) is no
# record and no result: the row goes back and the reason is said. No folder is ever removed by this tool.
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
param(
    [switch]$Preflight, [switch]$Init, [switch]$Status, [switch]$Round, [switch]$Brief, [switch]$Take, [switch]$Release, [switch]$Rerun, [switch]$Close,
    [switch]$Prove, [switch]$Skip, [switch]$Notes, [switch]$Publish, [switch]$AddRead, [switch]$Dedup, [switch]$Seed, [switch]$Seeds, [switch]$Tour, [switch]$Census, [int]$CensusMax = 300, [int]$TourBatch = 12, [string[]]$TourMaps, [switch]$TourBatchRun, [string]$PlanDir = '', [int]$BatchNo = -1, [switch]$RunOne, [switch]$Check,
    [string]$Id = '', [string]$Leg = '', [string]$Spec = '', [string]$Exe = '', [string]$Wt = '', [string]$Assets = '',
    [string[]]$Only, [switch]$NoLegs, [switch]$WithLegs, [switch]$Queue, [switch]$Probe, [int]$ProbeSeconds = 45,
    [string]$Line = '', [string]$Class = 'code', [string]$By = '', [string]$Reason = '', [string]$Pr = '',
    [string]$State = '', [string]$After = '', [switch]$Made, [string]$File = '', [string]$Out = '',
    [string]$BaseCi = '', [string]$BaseWt = '',
    # D-1029: `fast` makes every made start with the route's fast team (the state maker's --team fast); a run with it is marked team: fast in the table.
    [string]$Team = '',
    # Loud void: a round whose build would void a leg's resume state stops, unless this says to play from the earlier state.
    [switch]$StartFromEarlierState
)
$ErrorActionPreference = 'Stop'
$Tools = $PSScriptRoot
$OwnRoot = Split-Path (Split-Path $Tools -Parent) -Parent
if (-not $Wt) { $Wt = $OwnRoot }
$Wt = [IO.Path]::GetFullPath($Wt)
$FB = Split-Path $OwnRoot -Parent
$PT = if ($env:FR3D_PLAYTEST_DIR) { $env:FR3D_PLAYTEST_DIR } else { Join-Path $FB 'playtest' }
$QueueDir = Join-Path $PT 'queue'
# Every picture and video a run takes is kept for 1.0.0 (the owner, 2026-12-05): outside every worktree, never removed.
$MediaDir = if ($env:FR3D_PLAYTEST_MEDIA) { $env:FR3D_PLAYTEST_MEDIA } else { Join-Path $FB 'playtest-media' }
$StatesDir = Join-Path $PT 'states'
$RunsDir = Join-Path $PT 'runs'
$BriefsDir = Join-Path $PT 'briefs'
$WaitingDir = Join-Path $PT 'waiting'
$Folders = @('open', 'taken', 'fixed', 'closed')
# The leg clock (audit 12-16): 1500 s once the stall watch reads wall time (story_watch STUCK_SECONDS, story_smoke BEAT_SECONDS), so a
# stalled walker stops in under 5 min and a whole League fits one run; the run timeout stays 300 s past it.
$LegSeconds = 1500
$RunTimeout = 1800
$MaxLegRuns = 12
# No default assets folder (find picture-tools-silent-fallback-to-output-smoke, 12-10): the old default, tail-wt's output-smoke, has building boxes without a roof height,
# so the game panicked at models.rs:1968 on an outdoor map, after a PC slot was spent. A run that names no -Assets stops here, before any game starts, and says what to name.
function Get-AssetsDir {
    if (-not $Assets) {
        throw ('playtest.ps1: no assets folder named: pass -Assets <folder> (a folder that holds assets\ with the field import and roof heights: the install named by PLAY_INSTALL in FB\playtest\current.env, read only, or the import output of the PR that ships new importer data). ' +
            'There is no default: the old one, tail-wt\rust-prototype\output-smoke, has no roof heights and the game panics at models.rs:1968 on an outdoor map.')
    }
    $Assets
}
if ($Only) { $Only = @($Only | ForEach-Object { "$_" -split '[,;\s]+' } | Where-Object { $_ }) }
. (Join-Path $Tools 'pc-lock.ps1')
. (Join-Path $Tools 'exe-stamp.ps1')
. (Join-Path $Tools 'run-shaders.ps1')
. (Join-Path $Tools 'tour-plan.ps1')
$TourMapsGiven = $PSBoundParameters.ContainsKey('TourMaps')   # -TourMaps given with no name in it is an error, never the whole tour

# ---------------------------------------------------------------- small helpers

function Get-Utf8 { New-Object Text.UTF8Encoding($false) }
function Get-NowIso { (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') }
function Say([string]$Text) {
    Write-Host $Text
    try {
        if (-not (Test-Path -LiteralPath $PT)) { New-Item -ItemType Directory -Force -Path $PT | Out-Null }
        Add-Content -LiteralPath (Join-Path $PT 'playtest.log') -Value ("{0} {1}" -f (Get-NowIso), $Text) -Encoding ascii
    } catch { }
}
function Read-Json([string]$Path) {
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) { return $null }
    try {
        $t = [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8)
        if (-not $t.Trim()) { return $null }
        return (ConvertFrom-Json $t)
    } catch { return $null }
}
# Written whole into FB\playtest\.tmp, then renamed over its place: a reader never sees half a file.
function Save-Json([string]$Path, $Obj, [int]$Depth = 10) {
    $dir = Split-Path $Path -Parent
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $text = ConvertTo-Json -InputObject $Obj -Depth $Depth
    $text = $text -replace '\\u0027', "'" -replace '\\u003c', '<' -replace '\\u003e', '>' -replace '\\u0026', '&'
    $tmpDir = Join-Path $PT '.tmp'
    if (-not (Test-Path -LiteralPath $tmpDir)) { New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null }
    $tmp = Join-Path $tmpDir ([guid]::NewGuid().ToString('N') + '.json')
    [IO.File]::WriteAllText($tmp, $text, (Get-Utf8))
    if (Test-Path -LiteralPath $Path) { [IO.File]::Replace($tmp, $Path, [NullString]::Value) } else { [IO.File]::Move($tmp, $Path) }
}
function Pick($O, [string[]]$Names, $Default = $null) {
    if ($null -eq $O) { return $Default }
    foreach ($n in $Names) {
        $p = $O.PSObject.Properties[$n]
        if ($p -and $null -ne $p.Value -and "$($p.Value)" -ne '') { return $p.Value }
    }
    return $Default
}
function Set-Prop($O, [string]$Name, $Value) {
    if ($O.PSObject.Properties[$Name]) { $O.$Name = $Value } else { Add-Member -InputObject $O -NotePropertyName $Name -NotePropertyValue $Value -Force }
}
function Get-Plain([string]$Text) { if ($null -eq $Text) { return '' }; return ($Text -replace '\x1b\[[0-9;]*m', '') }
function Get-Dash([string]$Text) { if ($Text) { return $Text }; return '-' }
function Get-CellText($Cell) {
    if ($null -eq $Cell) { return '' }
    if ($Cell -is [array]) { return '(' + ((@($Cell) | ForEach-Object { "$_" }) -join ', ') + ')' }
    return "$Cell"
}
function Get-Oneline([string]$Text, [int]$Max = 160) {
    $t = (Get-Plain $Text) -replace '\s+', ' '
    $t = $t.Trim()
    if ($t.Length -gt $Max) { return $t.Substring(0, $Max - 3) + '...' }
    return $t
}
function Test-Dirty([string]$Stamp) { return [bool]($Stamp -match '-dirty-') }
function Get-CleanStamp([string]$Stamp) { return ($Stamp -replace '-dirty-.*$', '') }

# ---------------------------------------------------------------- the route and the table

function Get-RoutePath { Join-Path $Wt 'rust-prototype\playtest-route.json' }
function Get-Route {
    $p = Get-RoutePath
    if (-not (Test-Path -LiteralPath $p)) { throw "playtest-route.json is not in $Wt\rust-prototype (piece 1, branch work/playtest-route-watch)" }
    $doc = Read-Json $p
    if ($null -eq $doc) { throw "playtest-route.json could not be read: $p" }
    $legsRaw = if ($doc -is [array]) { @($doc) } elseif ($doc.PSObject.Properties['legs']) { @($doc.legs) } else { @() }
    $checksRaw = if ($doc -isnot [array] -and $doc.PSObject.Properties['checks']) { @($doc.checks) } else { @() }
    $out = New-Object System.Collections.ArrayList
    foreach ($pair in @(@('leg', $legsRaw), @('check', $checksRaw))) {
        foreach ($r in $pair[1]) {
            if ($null -eq $r) { continue }
            $id = "$(Pick $r @('id', 'name'))"
            if (-not $id) { continue }
            $start = "$(Pick $r @('start', 'start_leg', 'from', 'starts_from') '')"
            if ($start -match '^(?i)new\s*game$') { $start = '' }
            [void]$out.Add([pscustomobject]@{
                id = $id; kind = $pair[0]; start = $start
                after = "$(Pick $r @('after', 'after_beat', 'start_after') '')"
                end = "$(Pick $r @('end', 'end_beat', 'ends_at', 'until') '')"
                proofs = @(Pick $r @('proofs', 'proof') @())
                makes = $(if ($r.PSObject.Properties['makes']) { $r.makes } else { $null })
                written = $(if ($r.PSObject.Properties['written']) { [bool]$r.written } else { $true })
                raw = $r
            })
        }
    }
    return ,@($out.ToArray())
}
function Get-TablePath { Join-Path $PT 'table.json' }
function Read-Table {
    $t = Read-Json (Get-TablePath)
    if ($null -eq $t) { return [pscustomobject]@{ version = 1; updated = ''; rows = @() } }
    $t.rows = @($t.rows)
    return $t
}
function Save-Table($T) {
    Set-Prop $T 'updated' (Get-NowIso)
    Save-Json (Get-TablePath) $T 8
}
function Get-Row($T, [string]$RowId) { return (@($T.rows) | Where-Object { $_.id -eq $RowId } | Select-Object -First 1) }
function New-Row($R) {
    return [pscustomobject]([ordered]@{
        id = $R.id; kind = $R.kind; start_leg = $R.start; after = $R.after; end = $R.end
        state = 'not-run'; start_state = $null; start_after = $R.after; start_made = $false
        end_state = $null; end_after = $null; end_made = $false; bug = $null; runs = 0
        resume_state = $null; resume_after = $null; reached_beats = @(); run_dir = $null; commit = $null; at = $null
        owner_pid = 0; note = ''; last_error = ''
    })
}
function Use-Table([scriptblock]$Do) {
    $m = New-Object System.Threading.Mutex($false, 'Local\fr3d-playtest-table')
    $got = $false
    try {
        # No time limit: a holder keeps the table for one read-and-save only, and a holder that dies releases it (an abandoned mutex is ours).
        try { $got = $m.WaitOne() } catch [System.Threading.AbandonedMutexException] { $got = $true }
        $t = Read-Table
        Repair-Table $t
        Update-Starts $t
        & $Do $t
        Save-Table $t
    } finally { if ($got) { $m.ReleaseMutex() }; $m.Dispose() }
}
function Test-Alive([int]$ProcId) {
    if ($ProcId -le 0) { return $false }
    return [bool](Get-Process -Id $ProcId -ErrorAction SilentlyContinue)
}
# A row left "running" by a runner that is gone goes back to where it was.
function Repair-Table($T) {
    foreach ($r in @($T.rows)) {
        if ($r.state -eq 'running' -and -not (Test-Alive ([int]$r.owner_pid))) {
            Set-Prop $r 'state' $(if ($r.resume_state) { 'partial' } else { 'not-run' })
            Set-Prop $r 'owner_pid' 0
            Set-Prop $r 'note' 'its runner ended before the run was read'
        }
    }
}
# The row a leg's start state comes from: its start leg when that leg is written, else the nearest written leg up the start chain
# (K18 starts from S03, which has no beats yet: its start is K17's end state, after K17's end beat, a beat of the real chain).
$script:RouteMemo = $null
function Get-StartSource($T, $Row) {
    if (-not $script:RouteMemo) { $script:RouteMemo = Get-Route }
    $route = $script:RouteMemo
    $cur = "$($Row.start_leg)"
    for ($guard = 0; $cur -and $guard -lt 60; $guard++) {
        $rr = $route | Where-Object { $_.id -eq $cur } | Select-Object -First 1
        if (-not $rr) { return $null }
        if ($rr.written) { return (Get-Row $T $cur) }
        $cur = "$($rr.start)"
    }
    return $null
}
# The beat a leg's start state was left after: the end of the nearest written leg up its start chain ('' when it starts a new game).
function Get-ChainAfter($Route, [string]$LegId) {
    $me = $Route | Where-Object { $_.id -eq $LegId } | Select-Object -First 1
    $cur = if ($me) { "$($me.start)" } else { '' }
    for ($guard = 0; $cur -and $guard -lt 60; $guard++) {
        $rr = $Route | Where-Object { $_.id -eq $cur } | Select-Object -First 1
        if (-not $rr) { return '' }
        if ($rr.written) { return "$($rr.end)" }
        $cur = "$($rr.start)"
    }
    return ''
}
function Update-Starts($T) {
    foreach ($r in @($T.rows)) {
        if ($r.kind -ne 'leg' -or $r.state -ne 'not-run' -or $r.start_state -or -not $r.start_leg) { continue }
        $src = Get-StartSource $T $r
        if ($src -and $src.end_state -and (Test-Path -LiteralPath $src.end_state)) {
            Set-Prop $r 'start_state' $src.end_state
            Set-Prop $r 'start_after' $src.end
            Set-Prop $r 'start_made' ([bool]$src.end_made)
        }
    }
}
function Invoke-Init {
    $route = Get-Route
    Use-Table {
        param($t)
        $have = @($t.rows | ForEach-Object { $_.id })
        $rows = @($t.rows)
        foreach ($r in $route) { if ($have -notcontains $r.id) { $rows += (New-Row $r) } }
        # The route file is the truth for a leg's place in the chain: a row made from an older file takes its start leg and its after and
        # end beats again, and a leg given the old end beat as its start beat takes the new one and is played again (12-08: P01's row kept
        # its end from before the chain was written, its made state gave P02 that name, and P02 was held for naming no beat).
        foreach ($r in $route) {
            $row = $rows | Where-Object { $_.id -eq $r.id } | Select-Object -First 1
            if (-not $row) { continue }
            $oldEnd = "$($row.end)"
            if ($oldEnd -ne "$($r.end)") {
                foreach ($o in $rows) {
                    if ($o.kind -eq 'leg' -and "$($o.start_after)" -eq $oldEnd -and "$($o.start_leg)" -eq "$($r.id)") {
                        Set-Prop $o 'start_after' "$($r.end)"
                        if ($o.state -in 'skipped-over', 'held') { Set-Prop $o 'state' 'not-run'; Set-Prop $o 'outside_count' 0 }
                        Say "table: $($o.id) starts after ""$($r.end)"" ($($r.id)'s end in the route file; the table had ""$oldEnd"")"
                    }
                }
            }
            Set-Prop $row 'start_leg' "$($r.start)"; Set-Prop $row 'after' "$($r.after)"; Set-Prop $row 'end' "$($r.end)"
        }
        $t.rows = $rows
        # D-1033: a leg proven once stays proven. A reached leg keeps "reached", its commit and its run (the exe it was reached on). Where the route's proofs for it
        # have changed since its run, a SEPARATE field `proof_older_than` names the change (the first commit after its run whose route holds other proofs for it); where its run's route
        # cannot be read, `proof_unchecked` says why. Neither changes the result: only -Rerun -Leg sets a reached leg back.
        foreach ($r in @($t.rows | Where-Object { $_.kind -eq 'leg' -and $_.state -eq 'reached' -and "$($_.commit)" -match '^[0-9a-f]{40}$' })) {
            $now = @($route | Where-Object { "$($_.id)" -eq "$($r.id)" })
            if ($now.Count -ne 1) { throw "init: leg $($r.id) is reached in the table but the route holds it $($now.Count) times (it must be once)" }
            try { $ran = @((Get-RouteAt "$($r.commit)").legs | Where-Object { "$($_.id)" -eq "$($r.id)" }) }
            catch {
                # Its proofs cannot be compared: the leg stays reached (D-1033) and the field says the proofs were not compared, and why.
                $why = "the route at its run's commit $($r.commit) cannot be read here ($($_.Exception.Message)), so its proofs cannot be compared"
                Say "init: leg $($r.id) stays reached at $($r.commit): $why"
                Set-Prop $r 'proof_unchecked' $why
                Set-Prop $r 'proof_older_than' $null
                continue
            }
            $was = if ($ran.Count -eq 1) { ConvertTo-Json -Compress -Depth 6 @($ran[0].proofs) } else { '' }
            $is = ConvertTo-Json -Compress -Depth 6 @($now[0].proofs)
            Set-Prop $r 'proof_unchecked' $null
            if ($was -ne $is) {
                # The named change: the first commit after the run (oldest first) whose route holds other proofs for this leg than the run's.
                if ((& git -C $Wt status --porcelain -- rust-prototype/playtest-route.json | Out-String).Trim()) { throw "init: leg $($r.id)'s proofs differ from its run's, and the route file has uncommitted changes in $Wt, so the change cannot be named; commit it first" }
                $after = @(& git -C $Wt log --reverse --format=%H "$($r.commit)..HEAD" -- rust-prototype/playtest-route.json | Where-Object { $_ })
                $change = ''
                foreach ($c in $after) {
                    $at = @((Get-RouteAt "$c").legs | Where-Object { "$($_.id)" -eq "$($r.id)" })
                    if ($at.Count -eq 1 -and (ConvertTo-Json -Compress -Depth 6 @($at[0].proofs)) -ne $was) { $change = "$c"; break }
                }
                if ($change -notmatch '^[0-9a-f]{40}$') { throw "init: leg $($r.id)'s proofs differ from its run's at $($r.commit), and no commit of the route file after it (in $Wt) holds the change, so it cannot be named" }
                Set-Prop $r 'proof_older_than' $change
                Say "init: leg $($r.id) stays reached at $($r.commit); its proofs are older than the route change $change"
            } else { Set-Prop $r 'proof_older_than' $null }
        }
        Update-Starts $t
    }
    $t = Read-Table
    Say ("table: {0} legs and {1} checks ({2})" -f @($t.rows | Where-Object { $_.kind -eq 'leg' }).Count, @($t.rows | Where-Object { $_.kind -eq 'check' }).Count, (Get-TablePath))
}
function Get-LegOrder([string]$LegId) {
    $t = Read-Table
    $i = 0
    foreach ($r in @($t.rows)) { if ($r.id -eq $LegId) { return $i }; $i++ }
    return 100000
}

# ---------------------------------------------------------------- the queue

function Get-BugId([string]$Signature) {
    $sha = [Security.Cryptography.SHA1]::Create()
    try { $b = $sha.ComputeHash((Get-Utf8).GetBytes($Signature)) } finally { $sha.Dispose() }
    return 'BUG-' + (($b | Select-Object -First 4 | ForEach-Object { $_.ToString('x2') }) -join '')
}
function Find-Record([string]$RecId) {
    foreach ($f in $Folders) {
        $p = Join-Path (Join-Path $QueueDir $f) "$RecId.json"
        if (Test-Path -LiteralPath $p) { return [pscustomobject]@{ Folder = $f; Path = $p; Rec = (Read-Json $p) } }
    }
    return $null
}
function Get-AllRecords {
    $all = @()
    foreach ($f in $Folders) {
        $d = Join-Path $QueueDir $f
        if (-not (Test-Path -LiteralPath $d)) { continue }
        foreach ($file in Get-ChildItem -LiteralPath $d -Filter 'BUG-*.json' -File) {
            $r = Read-Json $file.FullName
            if ($r) { $all += [pscustomobject]@{ Folder = $f; Path = $file.FullName; Rec = $r } }
        }
    }
    return $all
}
function Move-Record($Found, [string]$To) {
    $dir = Join-Path $QueueDir $To
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $dest = Join-Path $dir (Split-Path $Found.Path -Leaf)
    Move-Item -LiteralPath $Found.Path -Destination $dest
    # A record that leaves the open ones (closed, fixed, withdrawn) takes the known-faults entries its `known` field names off the list, and the README's
    # list made from it, unless another open record still names them (tools/known_faults_sync.py --closed). The worktree's files change: the lead commits them.
    if ($To -in 'closed', 'fixed', 'withdrawn' -and $Found.Rec.PSObject.Properties['known'] -and @($Found.Rec.known).Count) {
        $sync = Join-Path $Wt 'rust-prototype\tools\known_faults_sync.py'
        if (Test-Path -LiteralPath $sync) {
            $said = & python -I $sync --closed $dest --queue (Join-Path $QueueDir 'open') 2>&1
            Say "$($Found.Rec.id) -> $To : $said"
        }
    }
    return [pscustomobject]@{ Folder = $To; Path = $dest; Rec = $Found.Rec }
}
function Get-Signature($F) {
    if ($F.PSObject.Properties['signature'] -and "$($F.signature)") { return "$($F.signature)" }
    $k = "$($F.kind)"
    $map = "$($F.map)"
    $label = "$($F.label)"
    switch -Regex ($k) {
        '^(stuck|script-error|beat-timeout)$' {
            if (-not $map -and -not $label) { return "$k|$(Get-Dash $F.beat)" }
            return "$k|$(Get-Dash $map)|$(Get-Dash $label)"
        }
        '^battle-endless$' { return "$k|$(Get-Dash $map)|$(Get-Dash $(if ($F.trainer) { $F.trainer } else { $label }))" }
        '^panic$' {
            $place = ''
            if ($F.file) { $place = ("$($F.file)" -replace '\\', '/') + ':' + "$($F.line)" }
            elseif ("$($F.text)" -match '([\w./\\-]+\.rs):(\d+)') { $place = ($Matches[1] -replace '\\', '/') + ':' + $Matches[2] }
            return "$k|$(Get-Dash $place)"
        }
        '^missing-asset$' { return "$k|$($F.path)" }
        '^flag-not-set$' { return "$k|$(Get-Dash $F.proof)" }
        '^warp-unwalkable$' { return "$k|$(Get-Dash $F.target_map)|$(Get-Dash (Get-CellText $F.target_cell))" }
        '^game-died$' { return "$k|$($F.exit_class)|$(Get-Dash $F.beat)" }
        '^spike$' { return "$k|$(Get-Dash $map)" }
        default { return "$k|$(Get-Dash $map)|$(Get-Dash $label)" }
    }
}
# ONE RECORD PER CAUSE. A cause key is the signature with the map names and the numbers taken out, so the same fault met on
# 216 maps (a ground texture the game does not have, one per map) is one record that lists the maps. The map names are the
# ids of the game under test's world.json (FR3D_GAME_DATA first, else the checked-in one): missing or unreadable stops with the file named.
# The world.json of the game under test, the one file every mode reads and the preflight checks: FR3D_GAME_DATA's when it is set, else the
# worktree's checked-in data\world.json.
function Get-WorldFile([string]$WtPath) {
    if ($env:FR3D_GAME_DATA) { return (Join-Path $env:FR3D_GAME_DATA 'world.json') }
    return (Join-Path $WtPath 'rust-prototype\data\world.json')
}
function Get-MapIds {
    if ($script:MapIds) { return $script:MapIds }
    $file = Get-WorldFile $Wt
    $world = Read-Json $file
    if (-not $world) { throw "the map names for the cause key are missing or unreadable: $file" }
    $script:MapIds = @(@($world.maps) | ForEach-Object { "$($_.id)" } | Where-Object { $_ } | Sort-Object { $_.Length } -Descending)
    return $script:MapIds
}
function Get-CauseKey([string]$Signature) {
    if ($Signature -like 'spike|*') { return $Signature }  # a spike's cause is its map (each map's load is its own work): the map stays in the key
    $key = $Signature
    foreach ($id in (Get-MapIds)) {
        $key = [regex]::Replace($key, '(?<![A-Za-z0-9])' + [regex]::Escape($id) + '(?![A-Za-z0-9])', '<map>', 'IgnoreCase')
    }
    # Whole numbers (a cell, a count, a line) go; a name that holds a number (C18, b4f) stays.
    return [regex]::Replace($key, '(?<![A-Za-z0-9_.])\d+(?:\.\d+)?(?![A-Za-z0-9_])', '#')
}
function Get-RecCause($Rec) {
    if ($Rec.PSObject.Properties['cause'] -and "$($Rec.cause)") { return "$($Rec.cause)" }
    return Get-CauseKey "$($Rec.signature)"
}
# One row of a record's seen list: where this fault was met (the signature holds the asset or the map).
function New-SeenRow($Rec, [string]$When) {
    [pscustomobject]@{ leg = "$($Rec.leg)"; commit = "$($Rec.commit)"; at = $When; run_dir = "$($Rec.run_dir)"; signature = "$($Rec.signature)"; map = "$($Rec.map)" }
}
function Find-OpenCause([string]$Cause) {
    $d = Join-Path $QueueDir 'open'
    foreach ($file in Get-ChildItem -LiteralPath $d -Filter 'BUG-*.json' -File | Sort-Object Name) {
        $r = Read-Json $file.FullName
        if ($r -and (Get-RecCause $r) -eq $Cause) { return [pscustomobject]@{ Folder = 'open'; Path = $file.FullName; Rec = $r } }
    }
    return $null
}
function Save-Picture([string]$Png, [string]$Dest) {
    Copy-Item -LiteralPath $Png -Destination $Dest -Force
    try {
        Add-Type -AssemblyName System.Drawing
        $img = [System.Drawing.Image]::FromFile($Png)
        try {
            $w = [Math]::Min(400, $img.Width)
            $h = [int]($img.Height * $w / [Math]::Max(1, $img.Width))
            $bmp = New-Object System.Drawing.Bitmap($w, [Math]::Max(1, $h))
            try {
                $g = [System.Drawing.Graphics]::FromImage($bmp)
                try { $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic; $g.DrawImage($img, 0, 0, $w, $bmp.Height) } finally { $g.Dispose() }
                $bmp.Save(([IO.Path]::ChangeExtension($Dest, 'jpg')), [System.Drawing.Imaging.ImageFormat]::Jpeg)
            } finally { $bmp.Dispose() }
        } finally { $img.Dispose() }
    } catch { }
}
# Does this build hold the fix of a record that was fixed? (A hit from an older build is no "came back".)
function Test-HoldsFix($Rec, [string]$HitCommit) {
    $fix = $Rec.PSObject.Properties['fix']
    if (-not $fix -or -not $fix.Value) { return $false }
    $fixCommit = Get-CleanStamp "$($fix.Value.commit)"
    $hit = Get-CleanStamp $HitCommit
    if (-not $fixCommit -or -not $hit) { return $false }
    if ($fixCommit -eq $hit) { return $true }
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $null = & git -C $Wt merge-base --is-ancestor $fixCommit $hit 2>&1
        return ($LASTEXITCODE -eq 0)
    } catch { return $false } finally { $ErrorActionPreference = $old }
}
# Files one fault: a new record in open\, or a seen row on the record that has this signature (open, taken, fixed, closed).
# $Ctx: leg, commit, run_dir, state_before, after, next_beat, start_made, source, probe (seconds), pr
function Add-Fault($F, $Ctx) {
    $sig = Get-Signature $F
    # A death the clock stopped (a probe, or a game that ran out its time) lands on a different beat every time: one rule, no beat.
    if ($F.kind -eq 'game-died' -and "$($F.exit_class)" -eq 'timeout' -and -not ($F.PSObject.Properties['signature'] -and "$($F.signature)")) { $sig = "game-died|clock|$($Ctx.leg)" }
    # A lost graphics device lands wherever the game was: one record for every loss, each a seen row with its run's own loss and memory lines.
    $lostOne = ($F.kind -eq 'device-lost')
    if ($lostOne) { $sig = 'device-lost|gpu' }
    $recId = Get-BugId $sig
    $now = Get-NowIso
    $seen = [pscustomobject]@{ leg = "$($Ctx.leg)"; commit = "$($Ctx.commit)"; at = $now; run_dir = "$($Ctx.run_dir)" }
    if ($lostOne) {
        Set-Prop $seen 'map' "$($F.map)"
        Set-Prop $seen 'text' "$($F.text)"
        Set-Prop $seen 'log_tail' @($F.log_tail | ForEach-Object { Get-Plain "$_" })
    }
    $found = Find-Record $recId
    if ($found) {
        $rec = $found.Rec
        Set-Prop $rec 'seen' (@($rec.seen) + @($seen))
        Set-Prop $rec 'count' ([int]$rec.count + 1)
        # A fault (a loss, a failed check) seen after its record was closed is never hidden in the closed record: it comes back open (C09, BUG-2636598a).
        $came = (($found.Folder -eq 'fixed') -and (Test-HoldsFix $rec "$($Ctx.commit)")) -or ($found.Folder -eq 'closed')
        # A record that never came back has no came_back: @($null) would carry a null row in front of the first one.
        if ($came) { Set-Prop $rec 'came_back' (@($rec.came_back | Where-Object { $null -ne $_ }) + @($seen)) }
        Save-Json $found.Path $rec
        if ($came) { [void](Move-Record $found 'open') }
        return [pscustomobject]@{ id = $recId; is_new = $false; folder = $(if ($came) { 'open' } else { $found.Folder }); came_back = $came; signature = $sig }
    }
    $cause = Get-CauseKey $sig
    $same = Find-OpenCause $cause
    if ($same) {
        # The same cause as an open record (another map, the same fault): no new record; the record gains a seen row and a count.
        $rec = $same.Rec
        $row = [pscustomobject]@{ leg = "$($Ctx.leg)"; commit = "$($Ctx.commit)"; at = $now; run_dir = "$($Ctx.run_dir)"; signature = $sig; map = "$($F.map)" }
        Set-Prop $rec 'seen' (@($rec.seen) + @($row))
        Set-Prop $rec 'count' ([int]$rec.count + 1)
        Set-Prop $rec 'cause' $cause
        Save-Json $same.Path $rec
        return [pscustomobject]@{ id = "$($rec.id)"; is_new = $false; folder = 'open'; came_back = $false; signature = $sig }
    }
    $files = Join-Path (Join-Path $QueueDir 'files') $recId
    New-Item -ItemType Directory -Force -Path $files | Out-Null
    $before = $Ctx.state_before
    if ($before -and (Test-Path -LiteralPath $before) -and $F.kind -ne 'missing-asset') {
        $copy = Join-Path $files 'state_before.json'
        Copy-Item -LiteralPath $before -Destination $copy -Force
        $madeSide = @("$before.made.json", ([IO.Path]::ChangeExtension($before, $null).TrimEnd('.') + '.made.json')) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if ($madeSide) { Copy-Item -LiteralPath $madeSide -Destination (Join-Path $files 'state_before.made.json') -Force }
        $before = $copy
    }
    $at = $null
    if ($F.state_at -and (Test-Path -LiteralPath $F.state_at)) {
        $at = Join-Path $files 'state_at.json'
        Copy-Item -LiteralPath $F.state_at -Destination $at -Force
    }
    $pic = $null
    if ($F.picture -and (Test-Path -LiteralPath $F.picture)) {
        $pic = Join-Path $files 'picture.png'
        Save-Picture $F.picture $pic
    }
    $rec = [pscustomobject]([ordered]@{
        id = $recId; kind = "$($F.kind)"; signature = $sig; leg = "$($Ctx.leg)"; beat = "$($F.beat)"; act = "$($F.act)"
        text = "$($F.text)"; map = "$($F.map)"; cell = $F.cell
        after = "$($Ctx.after)"; next_beat = $(if ($Ctx.next_beat) { "$($Ctx.next_beat)" } else { $null })
        state_before = $before; state_at = $at; start_made = [bool]$Ctx.start_made
        log_tail = @($F.log_tail | ForEach-Object { Get-Plain "$_" }); picture = $pic
        commit = "$($Ctx.commit)"; run_dir = "$($Ctx.run_dir)"; replay = "playtest.ps1 -Prove $recId"
        seen = @($seen); count = 1; cause = $cause; source = $(if ($Ctx.source) { "$($Ctx.source)" } else { 'play' }); created = $now
    })
    if ($Ctx.probe) { Set-Prop $rec 'replay_timeout_seconds' ([int]$Ctx.probe); Set-Prop $rec 'probe' $true }
    Save-Json (Join-Path (Join-Path $QueueDir 'open') "$recId.json") $rec
    return [pscustomobject]@{ id = $recId; is_new = $true; folder = 'open'; came_back = $false; signature = $sig }
}
# -Dedup: folds the open queue once. Records of one cause become the oldest of them, with every one's seen rows (each naming its
# signature, so the maps are listed) and the sum of the counts; the others move to queue\folded\ whole (nothing is removed).
function Invoke-Dedup {
    $open = Join-Path $QueueDir 'open'
    $recs = @(Get-ChildItem -LiteralPath $open -Filter 'BUG-*.json' -File | ForEach-Object { $r = Read-Json $_.FullName; if ($r) { [pscustomobject]@{ Path = $_.FullName; Rec = $r; Cause = (Get-RecCause $r) } } })
    $before = $recs.Count
    $folded = 0
    $dest = Join-Path $QueueDir 'folded'
    foreach ($g in ($recs | Group-Object Cause)) {
        $members = @($g.Group | Sort-Object { "$($_.Rec.created)" }, { $_.Rec.id })
        if ($members.Count -lt 2) { continue }
        $keep = $members[0]
        $rec = $keep.Rec
        $rows = @()
        foreach ($m in $members) {
            $r = $m.Rec
            $mine = @($r.seen)
            if ($mine.Count -eq 0) { $mine = @(New-SeenRow $r "$($r.created)") }
            foreach ($row in $mine) {
                if (-not $row.PSObject.Properties['signature']) { Set-Prop $row 'signature' "$($r.signature)" }
                $rows += $row
            }
        }
        $total = 0
        foreach ($m in $members) { $total += [Math]::Max(1, [int]$m.Rec.count) }
        Set-Prop $rec 'seen' $rows
        Set-Prop $rec 'count' $total
        Set-Prop $rec 'cause' $g.Name
        Set-Prop $rec 'folded' @($members | Select-Object -Skip 1 | ForEach-Object { "$($_.Rec.id)" })
        Save-Json $keep.Path $rec
        if (-not (Test-Path -LiteralPath $dest)) { New-Item -ItemType Directory -Force -Path $dest | Out-Null }
        foreach ($m in ($members | Select-Object -Skip 1)) { Move-Item -LiteralPath $m.Path -Destination (Join-Path $dest (Split-Path $m.Path -Leaf)); $folded++ }
    }
    $after = @(Get-ChildItem -LiteralPath $open -Filter 'BUG-*.json' -File).Count
    Say "dedup: $before open records folded to $after ($folded moved to queue\folded)"
}
Function Invoke-AddRead {
    if (-not $File) { $File = Join-Path $Wt 'rust-prototype\playtest-read-faults.json' }  # the committed read list
    if (-not (Test-Path -LiteralPath $File)) { throw "-AddRead: $File does not exist" }
    $list = Read-Json $File
    if ($null -eq $list) { throw "-AddRead: $File could not be read" }
    foreach ($e in @($list)) {
        $f = [pscustomobject]@{
            kind = "$(Pick $e @('kind') 'stuck')"; text = "$(Pick $e @('text') '')"; map = "$(Pick $e @('map') '')"; cell = $(Pick $e @('cell')); label = "$(Pick $e @('label', 'script_label') '')"
            beat = "$(Pick $e @('beat') '')"; act = ''; picture = "$(Pick $e @('picture') '')"; state_at = $null; file = Pick $e @('file'); line = Pick $e @('line'); path = "$(Pick $e @('path') '')"
            proof = "$(Pick $e @('proof') '')"; target_map = "$(Pick $e @('target_map') '')"; target_cell = Pick $e @('target_cell'); trainer = "$(Pick $e @('trainer') '')"; exit_class = ''; log_tail = @()
        }
        if ($e.PSObject.Properties['signature'] -and $e.signature) {
            # A signature given by hand: the record is filed under it exactly.
            $sig = "$($e.signature)"
            $recId = Get-BugId $sig
            if (Find-Record $recId) { Say "$recId already filed ($sig)"; continue }
            $rec = [pscustomobject]([ordered]@{
                id = $recId; kind = $f.kind; signature = $sig; leg = "$(Pick $e @('leg') '')"; beat = $f.beat; act = ''; text = $f.text; map = $f.map; cell = $f.cell
                after = ''; next_beat = $null; state_before = $null; state_at = $null; start_made = $false; log_tail = @(); picture = $(if ($f.picture) { $f.picture } else { $null })
                commit = ''; run_dir = ''; replay = "playtest.ps1 -Prove $recId"; seen = @(); count = 0; source = 'read'; created = (Get-NowIso)
            })
            Save-Json (Join-Path (Join-Path $QueueDir 'open') "$recId.json") $rec
            Say "$recId filed from reading: $sig"
        } else {
            $r = Add-Fault $f @{ leg = "$(Pick $e @('leg') '')"; commit = ''; run_dir = ''; source = 'read' }
            Say "$($r.id) filed from reading: $($r.signature)"
        }
    }
}

# ---------------------------------------------------------------- one game (the child of a round)

if ($RunOne) {
    $s = Read-Json $Spec
    if ($null -eq $s) { exit 2 }
    New-Item -ItemType Directory -Force -Path $s.dir | Out-Null
    # What an earlier run of this folder left is never read as this run's.
    Get-ChildItem -LiteralPath $s.dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(story-.*|playtest-run\.(json|pid)|make-state.*)$' } | Remove-Item -Force -ErrorAction SilentlyContinue
    # An empty value means "not set": the variable is taken away, never left empty.
    foreach ($p in $s.env.PSObject.Properties) {
        if ("$($p.Value)" -eq '') { Remove-Item -Path ("Env:" + $p.Name) -ErrorAction SilentlyContinue } else { Set-Item -Path ("Env:" + $p.Name) -Value "$($p.Value)" }
    }
    $run = $null
    try {
        $args2 = @{ Mode = $s.mode; Arguments = @($s.arguments); TimeoutSeconds = [int]$s.timeout }
        # The clock counts from the game's first life sign (it writes story-progress.json while it lives), not from the process start: a game that starts slowly on a loaded PC is not timed for its start.
        # (A build from before this knob has a runner without it: it keeps its clock from the start.)
        if ($s.mode -eq 'story-smoke' -and (Get-Command $s.runsmoke).Parameters.ContainsKey('ClockFromFile')) { $args2.ClockFromFile = 'story-progress.json' }
        if ($s.no_result) { $args2.NoResult = $true }
        if ($s.standin) {
            $shell = (Get-Command powershell.exe).Source
            $args2.Exe = $shell
            $args2.Arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $s.standin) + @($s.arguments)
            $args2.RunDir = $s.dir
            $args2.InPlace = $true
            $args2.StampFrom = $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE
        } else {
            $args2.Exe = $s.exe
            $args2.Assets = $s.assets
            $args2.RunDir = $s.build_dir
            $args2.Name = $s.name
        }
        $r = & $s.runsmoke @args2
        $run = [ordered]@{ ok = $true; message = ''; passed = $true; at = (Get-NowIso) }
    } catch {
        $run = [ordered]@{ ok = $false; message = $_.Exception.Message; passed = $false; at = (Get-NowIso) }
    }
    Save-Json (Join-Path $s.dir 'playtest-run.json') $run
    exit 0
}

# ---------------------------------------------------------------- reading a run's own folder

# The words of an act: the watcher's act_text when it has one (its act is a number), else the act as given.
function Get-ActWord($O) { return "$(Pick $O @('act_text', 'act') '')" }
function Get-FaultList($Dir, $Progress) {
    $doc = Read-Json (Join-Path $Dir 'story-fault.json')
    if ($null -eq $doc) { return @() }
    $items = if ($doc -is [array]) { @($doc) } elseif ($doc.PSObject.Properties['faults']) { @($doc.faults) } else { @($doc) }
    $list = @()
    foreach ($d in $items) {
        if ($null -eq $d) { continue }
        $kind = "$(Pick $d @('kind', 'type') '')".ToLowerInvariant()
        if (-not $kind) { continue }
        $pic = "$(Pick $d @('picture', 'screenshot') '')"
        if ($pic -and -not [IO.Path]::IsPathRooted($pic)) { $pic = Join-Path $Dir $pic }
        $sat = "$(Pick $d @('state_at', 'state', 'state_file') '')"
        if ($sat -and -not [IO.Path]::IsPathRooted($sat)) { $sat = Join-Path $Dir $sat }
        $list += [pscustomobject]@{
            kind = $kind; signature = "$(Pick $d @('signature') '')"; text = "$(Pick $d @('text', 'why', 'message', 'detail') '')"
            map = "$(Pick $d @('map') (Pick $Progress @('map') ''))"; cell = $(Pick $d @('cell') (Pick $Progress @('cell')))
            label = "$(Pick $d @('script_label', 'label', 'script') (Pick $Progress @('script_label', 'label') ''))"
            beat = "$(Pick $d @('beat') (Pick $Progress @('beat') ''))"; act = "$(Pick $d @('act_text', 'act') (Get-ActWord $Progress))"
            picture = $pic; state_at = $sat; file = Pick $d @('file', 'source_file'); line = Pick $d @('line')
            path = "$(Pick $d @('path') '')"; proof = "$(Pick $d @('proof', 'flag') '')"; target_map = "$(Pick $d @('target_map') '')"
            target_cell = Pick $d @('target_cell'); trainer = "$(Pick $d @('trainer') '')"; exit_class = ''
            log_tail = @(Pick $d @('log_tail') @())
        }
    }
    return $list
}
# story-spikes.json: a list of {map, ms, frame, cell, beat}; the worst frame per map, noted, never an end of the run. Since T1 of
# reports/bug-triage-2026-12-14.md the game writes a row only for a frame in which its own work was over 500 ms (story_watch.rs), with
# own_ms, its slowest timed system (slowest, slowest_ms), the process's CPU (cpu_ms), the PC's busy share (busy_pct) and the machine line
# (graphics memory, game instances running): the record's text carries them. Its other slow frames (story-slow-frames.json) are never filed.
function Get-SpikeText($d, [string]$map) {
    $text = "the worst frame on $map took $(Pick $d @('ms') '?') ms (frame $(Pick $d @('frame') '?'))"
    $own = Pick $d @('own_ms')
    if ($null -ne $own) {
        $busy = Pick $d @('busy_pct')
        $text += "; the game's own work in it $own ms: its slowest timed system $(Pick $d @('slowest') '?') $(Pick $d @('slowest_ms') '?') ms, the process's CPU $(Pick $d @('cpu_ms') 'not read') ms, the PC $(if ($null -ne $busy) { "$busy% busy" } else { 'busy share not read' })"
        $machine = "$(Pick $d @('machine') '')"
        if ($machine) { $text += "; machine: $machine" }
    }
    return $text
}
function Get-SpikeList($Dir, $Progress) {
    $doc = Read-Json (Join-Path $Dir 'story-spikes.json')
    if ($null -eq $doc) { return @() }
    $items = if ($doc -is [array]) { @($doc) } elseif ($doc.PSObject.Properties['spikes']) { @($doc.spikes) } else { @($doc) }
    $list = @()
    foreach ($d in $items) {
        if ($null -eq $d) { continue }
        $map = "$(Pick $d @('map') '')"
        if (-not $map) { continue }
        $list += [pscustomobject]@{
            kind = 'spike'; signature = ''; text = (Get-SpikeText $d $map)
            map = $map; cell = Pick $d @('cell'); label = ''; beat = "$(Pick $d @('beat') '')"; act = (Get-ActWord $Progress)
            picture = ''; state_at = ''; file = $null; line = $null; path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''; log_tail = @()
        }
    }
    return $list
}
# The three shapes of a game log line that name a file or model the game could not find. Get-MissingAssets files ONE `missing-asset` record per
# path from them (a run goes on, as the runner has always done); Get-ShaderErrors leaves exactly these lines to that record and still stops a run
# on every OTHER shader or asset error (a file that is there but fails to load or parse, a shader that does not compile).
$MissingAssetPatterns = @('Path not found:\s*(.+?)\s*$', '(?i)(missing model|model not found|failed to load model)[:\s]+(\S+)', '(?i)\bno model for\s+(\S+)')
function Test-MissingAssetLine([string]$l) { foreach ($p in $MissingAssetPatterns) { if ($l -match $p) { return $true } }; return $false }
function Get-MissingAssets([string]$Dir) {
    $p = Join-Path $Dir 'story-smoke-errors.log'
    if (-not (Test-Path -LiteralPath $p)) { return @() }
    $paths = @{}
    foreach ($line in [IO.File]::ReadLines($p)) {
        $l = Get-Plain $line
        if ($l -match $MissingAssetPatterns[0]) {
            $raw = $Matches[1]
            $rel = $raw
            $i = $raw.ToLowerInvariant().LastIndexOf('\assets\')
            if ($i -ge 0) { $rel = $raw.Substring($i + 8) } else { $j = $raw.ToLowerInvariant().LastIndexOf('/assets/'); if ($j -ge 0) { $rel = $raw.Substring($j + 8) } }
            $paths[($rel -replace '\\', '/')] = $l
        } elseif ($l -match $MissingAssetPatterns[1]) {
            $paths[('model ' + ($Matches[2] -replace '\\', '/'))] = $l
        } elseif ($l -match $MissingAssetPatterns[2]) {
            $paths[('model ' + ($Matches[1] -replace '\\', '/'))] = $l
        }
    }
    return @($paths.Keys | Sort-Object | ForEach-Object { [pscustomobject]@{ path = $_; line = $paths[$_] } })
}
# The lead's levels a run's walker reported in its Train act: story_smoke.rs notes "training on <map>: the lead is level N" in the run's error stream
# (story-smoke-errors.log) once when the act's first step runs (the level the round began with) and again each time the level rises. In order.
function Get-TrainLevels([string]$Dir) {
    $p = Join-Path $Dir 'story-smoke-errors.log'
    if (-not (Test-Path -LiteralPath $p)) { return @() }
    $lv = @()
    foreach ($line in [IO.File]::ReadLines($p)) {
        if ((Get-Plain $line) -match 'training on \S+: the lead is level (\d+)\s*$') { $lv += [int]$Matches[1] }
    }
    return $lv
}
function Get-LogTail($Dir, $Result) {
    if ($Result -and $Result.PSObject.Properties['log'] -and @($Result.log).Count) { return @(@($Result.log) | Select-Object -Last 40) }
    $p = Join-Path $Dir 'story-smoke-errors.log'
    if (Test-Path -LiteralPath $p) { return @(Get-Content -LiteralPath $p -Tail 40 | ForEach-Object { Get-Plain $_ }) }
    return @()
}
# The run's error logs: what run-smoke kept of the game's error stream, <mode>-errors.log (a leg's story-smoke-errors.log, a check's
# <mode>-errors.log, a tour batch's ride-smoke-errors.log), in the run's own folder.
function Get-ErrorLogs($Dir) {
    if (-not (Test-Path -LiteralPath $Dir)) { return @() }
    return @(Get-ChildItem -LiteralPath $Dir -File -Filter '*-errors.log' | Sort-Object Name | ForEach-Object { $_.FullName })
}
# The lines in which the game's watch says the graphics device was lost (gpu_watch.rs), from the run's error logs.
function Get-DeviceLost($Dir) {
    return @(Get-ErrorLogs $Dir | ForEach-Object { Select-String -LiteralPath $_ -Pattern '^\[gpu\] device lost at ' } | ForEach-Object { Get-Oneline $_.Line 200 })
}
# The lines in which the game's shader or asset loading failed, from the run's error logs: Bevy's composer says `error: ...` with the shader file and
# line under it (v0.19.2: `redefinition of srgb_decode`, shaders/letsgo_field.wgsl:201:4, and no Let's Go model was drawn while the leg "played"), an ERROR
# line of the render, shader or asset code, a shader or pipeline that failed to compile or build. A run whose game log holds one is not a played leg.
function Get-ShaderErrors($Dir) {
    $hits = @()
    foreach ($f in @(Get-ErrorLogs $Dir)) {
        $lines = @([IO.File]::ReadAllLines($f))
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $l = Get-Plain $lines[$i]
            if (Test-MissingAssetLine $l) { continue }
            $ahead = (@($lines[$i..([Math]::Min($i + 3, $lines.Count - 1))] | ForEach-Object { Get-Plain $_ }) -join ' ')
            if (($l -match '^error:' -and $ahead -match '\.wgsl:\d+:\d+') -or $l -match '(?i)\bERROR\b.*\b(shader|wgsl|naga|pipeline|bevy_render|bevy_shader|bevy_asset)\b' -or $l -match '(?i)(failed to compile|could not compile|shader.*(failed|invalid)|failed to (create|build) .*pipeline)') {
                $hits += (Get-Oneline $l 200)
            }
        }
    }
    return @($hits | Select-Object -Unique)
}
function New-ShaderFault($Dir, $Hits, [string]$Map, $Cell, [string]$Beat, [string]$Label, [string]$Act) {
    return [pscustomobject]@{ kind = 'shader-error'; text = "the game's log holds a shader or asset error ($(@($Hits).Count) lines): $($Hits[0])"; map = $Map; cell = $Cell
        label = $Label; beat = $Beat; act = $Act; picture = ''; state_at = ''; file = $null; line = $null
        path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = 'shader-error'; log_tail = @($Hits | Select-Object -First 40) }
}
# The game's graphics memory lines (gpu_watch.rs memory_line: its own use, its budget, the game instances running), once a minute and at a
# loss, from the run's error logs: the numbers a device-lost record carries.
function Get-MemoryLines($Dir) {
    return @(Get-ErrorLogs $Dir | ForEach-Object { Select-String -LiteralPath $_ -Pattern '^\[gpu\] memory at ' } | ForEach-Object { Get-Oneline $_.Line 300 })
}
# A lost graphics device as a fault (a leg, a check or a tour batch alike): its text names the loss, its log tail holds the loss lines and the
# game's last memory lines (gpu-device-lost-under-load), and what the game did after it (a panic on the swap chain) is not the fault.
function New-LostFault($Dir, $Lost, [string]$Map, $Cell, [string]$Beat, [string]$Label, [string]$Act) {
    $mem = @(Get-MemoryLines $Dir)
    return [pscustomobject]@{ kind = 'device-lost'; text = "the graphics device was lost: $($Lost[0])"; map = $Map; cell = $Cell
        label = $Label; beat = $Beat; act = $Act; picture = ''; state_at = ''; file = $null; line = $null
        path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = 'device-lost'; log_tail = @($Lost) + @($mem) }
}
# What one run said, read from its folder alone.
function Get-RunOutcome($Job) {
    $dir = $Job.dir
    $o = [ordered]@{ job = $Job; env_fault = $null; result = $null; reached = @(); beat_maps = @{}; beats = @(); ending = $null; extras = @(); leg_cut = $false
                     reached_end = $false; end_state = $null; resume_state = $null; progress = $null; assets = @(); commit = $Job.commit }
    $run = Read-Json (Join-Path $dir 'playtest-run.json')
    if ($null -eq $run) { $o.env_fault = 'the child of this game left no playtest-run.json'; return [pscustomobject]$o }
    $msg = "$($run.message)"
    $res = Read-Json (Join-Path $dir 'story-smoke-result.json')
    $prog = Read-Json (Join-Path $dir 'story-progress.json')
    $o.result = $res
    $o.progress = $prog
    $faults = @(Get-FaultList $dir $prog)
    $ending = @($faults | Where-Object { $_.kind -ne 'spike' } | Select-Object -First 1)
    $o.extras = @($faults | Where-Object { $_.kind -eq 'spike' }) + @(Get-SpikeList $dir $prog)
    $o.assets = @(Get-MissingAssets $dir)
    if ($res) {
        $o.beats = @($res.beats)
        $o.reached = @(@($res.reached) | ForEach-Object { "$($_.beat)" })
        # The map each beat's picture was taken on: the run's own result lists it with the beat (reached: beat, frame, map). The still of a beat is
        # listed with that map, not with the map the leg stood on when the round ended.
        foreach ($rb in @($res.reached)) { if ($rb.beat -and $rb.map) { $o.beat_maps["$($rb.beat)"] = "$($rb.map)" } }
        $o.leg_cut = [bool]$res.leg
        if ($res.commit) { $o.commit = "$($res.commit)" }
    }
    $beatNow = ''
    if ($o.beats.Count -gt $o.reached.Count) { $beatNow = "$($o.beats[$o.reached.Count])" } elseif ($o.beats.Count) { $beatNow = "$($o.beats[-1])" }
    $tail = @(Get-LogTail $dir $res)
    # A reason outside the game: no record, no result, the row goes back.
    $outside = '(?i)OUT OF MEMORY|could not start the game|setting up .* failed|another run held|is not in the run|has uncommitted changes|free disk|the run''s files are not there|pc-lock'
    # A lost graphics device is the game's fault with its evidence, never a reason outside it (lead, 12-08: K04 lost it three times on Route 4,
    # twice with no driver reset, and the PC itself hard-reset the same day): the run stops, the record names the loss and the game's own
    # graphics memory (gpu-device-lost-under-load), and what the game did after it (a panic on the swap chain) is not the record.
    $lost = @(Get-DeviceLost $dir)
    if ($lost.Count) {
        $o.ending = New-LostFault $dir $lost "$(Pick $prog @('map') '')" (Pick $prog @('cell')) "$(Pick $prog @('beat') $beatNow)" "$(Pick $prog @('script_label', 'label') '')" "$(Get-ActWord $prog)"
        # The run is not a result (lead 12-08): it files the device-lost record and nothing else (review of #754). Its frame spikes and missing
        # assets are no game faults of their own here (the loss may be their cause): they are kept in that record's log tail.
        $o.ending.log_tail = @($o.ending.log_tail) + @($o.extras | ForEach-Object { "spike: $($_.text)" }) + @($o.assets | ForEach-Object { "missing asset: $($_.line)" })
        $o.extras = @()
        $o.assets = @()
        return [pscustomobject]$o
    }
    # A shader or asset error in the game's own log (v0.19.2: a shader that did not compile drew no Let's Go model, and the legs still reached their beats):
    # the run is the game's fault with the error lines as its evidence, never a played leg. Its frame spikes and missing assets are no faults of their own here.
    $broken = @(Get-ShaderErrors $dir)
    if ($broken.Count) {
        $o.ending = New-ShaderFault $dir $broken "$(Pick $prog @('map') '')" (Pick $prog @('cell')) "$(Pick $prog @('beat') $beatNow)" "$(Pick $prog @('script_label', 'label') '')" "$(Get-ActWord $prog)"
        $o.ending.log_tail = @($o.ending.log_tail) + @($o.assets | ForEach-Object { "missing asset: $($_.line)" })
        $o.extras = @()
        $o.assets = @()
        $o.reached_end = $false
        return [pscustomobject]$o
    }
    if (-not $res -and -not $ending.Count -and $msg -match $outside) { $o.env_fault = $msg; return [pscustomobject]$o }
    # A result of another build (the exe was not built from this worktree) or from before the run is no result of this one.
    if ($msg -match '(?i)the result is from build|older than this run|the result''s run started') { $o.env_fault = $msg; return [pscustomobject]$o }
    if ($res -and $res.stopped_at -and "$($res.stopped_at)" -match 'could not be read') { $o.env_fault = "the start state could not be read: $($res.stopped_at)"; return [pscustomobject]$o }
    if ($ending.Count) {
        $f = $ending[0]
        if (-not $f.beat) { $f.beat = $beatNow }
        if (-not $f.picture) {
            $stopped = Join-Path $dir 'story-stopped.png'
            if (Test-Path -LiteralPath $stopped) { $f.picture = $stopped }
            elseif ($o.reached.Count -gt 0) {
                $ix = [array]::IndexOf(@($o.beats), $o.reached[-1])
                $last = Join-Path $dir ('story-{0:D2}.png' -f ($ix + 1))
                if ($ix -ge 0 -and (Test-Path -LiteralPath $last)) { $f.picture = $last }
            }
        }
        if (-not $f.state_at) { foreach ($n in 'story-state-fault.json', 'story-fault-state.json') { if (Test-Path -LiteralPath (Join-Path $dir $n)) { $f.state_at = Join-Path $dir $n; break } } }
        if (-not @($f.log_tail).Count) { $f.log_tail = $tail }
        $o.ending = $f
    } elseif ($res -and $res.stopped_at -and -not $res.passed) {
        $o.ending = [pscustomobject]@{ kind = 'beat-timeout'; text = "$($res.stopped_at)"; map = "$(Pick $prog @('map') '')"; cell = Pick $prog @('cell'); label = "$(Pick $prog @('script_label', 'label') '')"
            beat = $beatNow; act = (Get-ActWord $prog); picture = $(if (Test-Path -LiteralPath (Join-Path $dir 'story-stopped.png')) { Join-Path $dir 'story-stopped.png' } else { '' })
            state_at = ''; file = $null; line = $null; path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''; log_tail = $tail }
        if ("$($res.stopped_at)" -match '^(.+?): not reached in') { $o.ending.beat = $Matches[1] }
        if ("$($res.stopped_at)" -match 'map (\S+) Cell\((\d+), (\d+)\)') { if (-not $o.ending.map) { $o.ending.map = $Matches[1] }; if ($null -eq $o.ending.cell) { $o.ending.cell = @([int]$Matches[2], [int]$Matches[3]) } }
        if ("$($res.stopped_at)" -match 'script running \w+ \[([^\]]+)\]') { if (-not $o.ending.label) { $o.ending.label = $Matches[1] } }
    } elseif ($res -and $res.error -and -not $res.passed) {
        $o.ending = [pscustomobject]@{ kind = 'script-error'; text = "$($res.error)"; map = "$(Pick $prog @('map') '')"; cell = Pick $prog @('cell'); label = "$(Pick $prog @('script_label', 'label') '')"
            beat = $beatNow; act = (Get-ActWord $prog); picture = ''; state_at = ''; file = $null; line = $null; path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''; log_tail = $tail }
    } elseif (-not $res) {
        $class = 'no-result'
        if ($msg -match 'no end after (\d+) s') { $class = 'timeout' } elseif ($msg -match 'exit code (-?\d+)') { $class = "exit $($Matches[1])" }
        $o.ending = [pscustomobject]@{ kind = 'game-died'; text = $(if ($msg) { $msg } else { 'the game ended with no result' }); map = "$(Pick $prog @('map') '')"; cell = Pick $prog @('cell')
            label = "$(Pick $prog @('script_label', 'label') '')"; beat = "$(Pick $prog @('beat') $beatNow)"; act = (Get-ActWord $prog); picture = ''; state_at = ''; file = $null; line = $null
            path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = $class; log_tail = $tail }
    }
    if ($o.ending -eq $null -and $res -and $Job.end) {
        $o.reached_end = ($o.reached -contains $Job.end)
        if ($o.reached_end) {
            $ix = [array]::IndexOf(@($o.beats), $Job.end)
            $st = Join-Path $dir ('story-state-{0:D2}.json' -f ($ix + 1))
            if (Test-Path -LiteralPath $st) { $o.end_state = $st } else { $o.env_fault = "the state after the end beat is missing: $st" }
        }
        if ($o.leg_cut -and -not $o.reached_end) {
            $rs = Join-Path $dir 'story-state-leg.json'
            if (Test-Path -LiteralPath $rs) { $o.resume_state = $rs } else { $o.env_fault = 'a clock-cut run left no story-state-leg.json' }
        }
        if (-not $o.reached_end -and -not $o.leg_cut -and -not $o.env_fault) {
            $o.env_fault = "the run passed without the end beat ""$($Job.end)"" (is it in the game's beat list?)"
        }
    }
    # D-1148 (owner 12-16, "resume the leg from the last place reached"): the PLACE the run stood in, not the last beat. A run the watcher ended as
    # `stuck` with the game free (its text says: script running false, locked false, battle false) keeps the state the game stood in
    # (story-fault-state.json) and the act it stood at (the progress's `act`, as a clock cut's resume has) as the leg's resume, so a walker-only fix
    # plays on from that act (FR3D_STORY_AFTER the last beat reached, FR3D_STORY_ACT the act), not a whole beat back (P02: Kindle Road, 31,000
    # frames, replayed after rounds 90 and 91). Any other fault, or a game not free, falls back to the last beat's state below.
    if ($o.ending -and $o.ending.kind -eq 'stuck' -and -not $o.resume_state) {
        $faultState = Join-Path $dir 'story-fault-state.json'
        $actNow = "$(Pick $prog @('act') '')"
        if ("$($o.ending.text)" -match 'script running false' -and "$($o.ending.text)" -match 'locked false' -and "$($o.ending.text)" -match 'battle false' -and $actNow -match '^\d+$' -and (Test-Path -LiteralPath $faultState)) {
            $o.resume_state = $faultState
            $o['resume_progress'] = [pscustomobject]@{ map = "$(Pick $prog @('map') '')"; cell = (Get-CellText (Pick $prog @('cell'))); act = $actNow; label = ''; train_to = "$(Pick $prog @('train_to') '')" }
        }
    }
    # Otherwise a run that ended in a fault after reaching a beat keeps that beat's state
    # (story-state-NN.json of the last beat reached) as the leg's resume, so a walker-only fix plays on from there, not from the leg's start.
    if ($o.ending -and $o.ending.kind -ne 'device-lost' -and -not $o.resume_state -and @($o.reached).Count) {
        $ixLast = [array]::IndexOf(@($o.beats), "$(@($o.reached)[-1])")
        $stLast = if ($ixLast -ge 0) { Join-Path $dir ('story-state-{0:D2}.json' -f ($ixLast + 1)) } else { '' }
        if ($stLast -and (Test-Path -LiteralPath $stLast)) { $o.resume_state = $stLast }
    }
    return [pscustomobject]$o
}

# ---------------------------------------------------------------- preflight

# The recipes table the exe carries (lib.rs RECIPES, imports.rs): the join of installer\recipes that the build made (D-1039; no joined file is in a
# commit). A clean stamp is a commit, so the table is the join of that commit's row files by that commit's own tools\join_recipes.py, taken out of
# the worktree's repository at the stamp into a folder of its own (never the worktree's files as they are now). $null when the commit lacks them.
function Get-ExeRecipes([string]$WtPath, [string]$Stamp) {
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("exe-recipes-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force $tmp | Out-Null
    try {
        $zip = Join-Path $tmp 'tree.zip'
        & git -C $WtPath archive --format=zip -o $zip $Stamp installer/recipes tools/join_recipes.py 2>$null
        if ($LASTEXITCODE -ne 0) { return $null }
        Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $tmp 'tree')
        $out = Join-Path $tmp 'recipes.json'
        & python (Join-Path $tmp 'tree\tools\join_recipes.py') --out $out 2>$null | Out-Null
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $out)) { return $null }
        try { return (ConvertFrom-Json ([IO.File]::ReadAllText($out, (New-Object Text.UTF8Encoding($false))))) } catch { return $null }
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}
# The gains the game itself would say the import lacks: imports.rs still_missing_of, line for line. A group with no import.json, or a note
# from a newer table (a recipe number past the last `was`, or a row this table does not list), says nothing; a row the import does not hold
# counts only when it has `gains`.
# serde_json's as_u64: a whole number at or above 0 (a JSON integer), else nothing.
function Get-U64($V) { if (($V -is [int] -or $V -is [long]) -and $V -ge 0) { return [long]$V }; return $null }
function Get-StillMissing($Table, [string]$AssetsRoot) {
    $gains = @()
    foreach ($r in @($Table.recipes)) {
        if (-not $r.group -or -not $r.folder -or $null -eq $r.rows) { continue }
        $folder = "$($r.folder)" -replace '^assets/', ''
        $notes = Read-Json (Join-Path (Join-Path $AssetsRoot $folder) 'import.json')
        if ($null -eq $notes) { continue }
        $note = @($notes) | Where-Object { "$($_.group)" -eq "$($r.group)" } | Select-Object -First 1
        if (-not $note) { continue }
        $have = if ($note.PSObject.Properties['recipe'] -and $null -ne (Get-U64 $note.recipe)) { Get-U64 $note.recipe } else { 0 }
        $held = @($note.rows | Where-Object { $_ -is [string] })
        $rows = @($r.rows)
        $was = @($rows | Where-Object { $_.PSObject.Properties['was'] -and $null -ne (Get-U64 $_.was) } | ForEach-Object { Get-U64 $_.was })
        $last = if ($was.Count) { ($was | Measure-Object -Maximum).Maximum } else { 0 }
        if ($have -gt $last -or @($held | Where-Object { $heldId = $_; -not @($rows | Where-Object { "$($_.id)" -eq $heldId }).Count }).Count) { continue }
        foreach ($row in $rows) {
            $holds = ($row.PSObject.Properties['was'] -and $null -ne (Get-U64 $row.was) -and (Get-U64 $row.was) -le $have) -or ($row.id -is [string] -and $held -contains $row.id)
            if (-not $holds -and $row.PSObject.Properties['gains'] -and $row.gains -is [string] -and $gains -notcontains $row.gains) { $gains += $row.gains }
        }
    }
    return $gains
}
# What stands between ONE build's game and a result that means something: every miss is a fault OUTSIDE the game, said with what to do.
# Reads the exe's bytes, its commit and files; runs nothing. The runner's own test plays a stand-in program with no exe: nothing to check.
function Get-BuildMisses([string]$ExePath, [string]$WtPath, [string]$AssetsDir, [string]$Who) {
    if ($env:FR3D_PLAYTEST_STANDIN) { return @() }
    if (-not $ExePath -or -not (Test-Path -LiteralPath $ExePath -PathType Leaf)) { return @("${Who}: no exe at '$ExePath': give -Exe <the build> (or write its path into FB\playtest\exe.txt)") }
    $misses = @()
    $stamp = $null
    try { $stamp = Get-ExeStamp $ExePath } catch { return @("${Who}: the exe $ExePath is not readable: $($_.Exception.Message)") }
    $clean = $false
    if (-not $stamp) { $misses += "${Who}: the exe $ExePath carries no build stamp (built before FR3D-BUILD-STAMP): build it again from a clean commit" }
    elseif ($stamp -notmatch '^[0-9a-f]{40}$') { $misses += "${Who}: the exe's stamp is not a clean commit ($stamp): commit the worktree's changes and build again, so a result names a commit" }
    else { $clean = $true }
    if (-not (Test-ExeHas $ExePath '--make-state')) { $misses += "${Who}: the exe has no --make-state (a build from before the state-maker): build the line again" }
    $assetsRoot = Join-Path $AssetsDir 'assets'
    if (-not (Test-Path -LiteralPath $assetsRoot -PathType Container)) { $misses += "${Who}: the import is not at ${assetsRoot}: give -Assets <a full install copy>, never a part of one" }
    elseif ($clean) {
        $table = Get-ExeRecipes $WtPath $stamp
        if (-not $table) { $misses += "${Who}: the exe's commit $stamp (its installer\recipes) is not in the repository of ${WtPath}: -Wt must be the worktree the exe was built from" }
        else {
            $groups = @(@($table.recipes) | Where-Object { $_.folder -and (Test-Path -LiteralPath (Join-Path (Join-Path $assetsRoot ("$($_.folder)" -replace '^assets/', '')) 'import.json')) })
            if (-not $groups.Count) { $misses += "${Who}: no import.json of any recipe group under ${assetsRoot}: it is not an install copy; give -Assets <a full install copy>" }
            $lack = @(Get-StillMissing $table $assetsRoot)
            if ($lack.Count) { $misses += "${Who}: the assets lack what the exe's recipes add ($($lack -join '; ')): run Setup again on a full install copy, or give -Assets a newer copy" }
        }
    }
    # -Preflight only (a played run gets this from run-smoke.ps1, which stops by the same rule before its game starts): the shader the game
    # reads beside the exe is the one of the exe's commit (D-1025, tools/run-shaders.ps1).
    if ($Preflight -and $stamp) {
        try { $shaderFile = Resolve-RunShader $ExePath $stamp (Split-Path $PSScriptRoot -Parent); if (-not (Test-Path -LiteralPath $shaderFile)) { $misses += "${Who}: the shader file $shaderFile is not there" } }
        catch { $misses += "${Who}: $($_.Exception.Message)" }
    }
    # The map data every mode reads (Get-WorldFile: the tour's and the census's lists, the cause keys) and the game reads.
    $world = Get-WorldFile $WtPath
    $w = Read-Json $world
    if (-not $w -or -not $w.PSObject.Properties['maps']) { $misses += "${Who}: the game data is missing or unreadable at ${world}: make it first (tools\make_data.ps1, then set FR3D_GAME_DATA)" }
    return $misses
}
# -Preflight -Leg K03: the route file has the leg, and a leg that starts from another leg has its start state on disk (the table's start_state;
# a seed registered with -Seed is one). Reads only: the table is read, never saved.
function Get-LegMisses {
    if (-not $Leg) { return @() }
    $route = Get-Route
    $rr = $route | Where-Object { $_.id -eq $Leg } | Select-Object -First 1
    if (-not $rr) { return @("the route file ($(Get-RoutePath)) has no leg $Leg") }
    $start = "$($rr.start)"
    if (-not $start -or $start -eq 'NEW GAME') { return @() }
    $row = Get-Row (Read-Table) $Leg
    if ($row -and $row.start_state -and (Test-Path -LiteralPath "$($row.start_state)")) { return @() }
    return @("leg $Leg starts from $start and has no start state on disk: play $start first, or register a seed (playtest.ps1 -Seed -Leg $Leg -State <file>)")
}
# The builds this command plays a game on, each read before anything is written: (exe, worktree, assets, who). A command that plays no game
# (a check of the test set, a round with no -Exe that plays only waiting proofs) has none here; a waiting proof's own build is checked
# when the round picks it (Invoke-Round), so a proof's bad build refuses that proof and not the round's legs.
function Get-PreflightBuilds {
    # (Not $exe: PowerShell's names are not case-sensitive, and a local $exe would hide the -Exe parameter from Get-ExePath.)
    $buildExe = ''; $why = ''
    try { $buildExe = Get-ExePath } catch { $why = "$($_.Exception.Message)" }
    # The assets folder is asked for only where a game is played on this build (Get-AssetsDir stops by name without -Assets): a command that
    # plays no game and reads no assets (a cargo-test check, a round with -NoLegs or no -Exe) is not refused for lacking them; a foot-slide check measures the made models in assets/models and names the folder.
    $make = { param([string]$who) [pscustomobject]@{ exe = $buildExe; wt = $Wt; assets = (Get-AssetsDir); who = $who; why = $why } }
    if ($Preflight -or $Skip -or $Seeds -or $Tour -or $Census) { return @(& $make 'the build') }
    if ($Round) { if ($NoLegs -or -not $buildExe) { return @() }; return @(& $make "the round's build") }
    if ($Check -or $Prove) {
        $route = Get-Route   # (Get-Route returns the array itself: @() around it would nest it and no check row would match)
        $f = $null
        $ids = if ($Check) { @($Id -split '[,;\s]+' | Where-Object { $_ }) } else { $f = Find-Record $Id; if ($f) { @("$($f.Rec.leg)") } else { @() } }
        $checks = @($route | Where-Object { $_.kind -eq 'check' -and $ids -contains $_.id })
        if ($Prove -and $f -and -not $checks.Count) { return @(& $make "the proof of $Id") }
        if (@($checks | Where-Object { $_.written -and "$(Pick $_.raw @('kind_of_run') 'smoke')" -notin 'cargo-test', 'foot-slide' }).Count) { return @(& $make 'the build') }
    }
    return @()
}
$script:BuildChecked = @{}
# One build's misses, once per (exe, worktree, assets) in a run.
function Get-BuildMissesOnce($B) {
    if ($B.why) { return @("$($B.who): $($B.why)") }
    $key = "$($B.exe)|$($B.wt)|$($B.assets)"
    if (-not $script:BuildChecked.ContainsKey($key)) { $script:BuildChecked[$key] = @(Get-BuildMisses "$($B.exe)" "$($B.wt)" "$($B.assets)" "$($B.who)") }
    return @($script:BuildChecked[$key])
}

# ---------------------------------------------------------------- jobs of a round

function Get-ExePath {
    $e = $Exe
    if (-not $e -and (Test-Path -LiteralPath (Join-Path $PT 'exe.txt'))) { $e = (Get-Content -LiteralPath (Join-Path $PT 'exe.txt') -TotalCount 1).Trim() }
    if (-not $e -and $env:FR3D_PLAYTEST_STANDIN) { return (Get-Command powershell.exe).Source }
    if (-not $e) { throw 'no game: give -Exe <the build> (or write its path into FB\playtest\exe.txt)' }
    return (Resolve-Path -LiteralPath $e).Path
}
# The stamp of a build is what its exe says (tools/exe-stamp.ps1): read from the file, never worked out from a worktree,
# never typed. A check that runs no game (the whole test set) has no exe: its folder is named "no-exe".
$script:Stamps = @{}
function Get-BuildStamp([string]$ExePath = '') {
    # The runner's own test plays a stand-in program that carries no stamp: the test writes a file that does.
    if ($env:FR3D_PLAYTEST_STANDIN) { return (Get-ExeStamp $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE) }
    if (-not $ExePath) { $ExePath = Join-Path $Wt 'rust-prototype\target\release\firered-native-prototype.exe' }
    if (-not (Test-Path -LiteralPath $ExePath)) { return 'no-exe' }
    if (-not $script:Stamps.ContainsKey($ExePath)) {
        $c = Get-ExeStamp $ExePath
        if (-not $c) { throw "the exe $ExePath carries no build stamp (built before FR3D-BUILD-STAMP); build it again" }
        $script:Stamps[$ExePath] = $c
    }
    return $script:Stamps[$ExePath]
}
# A check that runs no game has no exe to read a stamp from (and the worktree's release exe, if any, is not the code the check runs): what it ran on is the
# worktree's own clean commit. A worktree with uncommitted changes to tracked files is refused: the row would name code that is not what ran.
function Get-WorktreeCommit {
    $oldErr = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $dirty = @(& git -C $Wt status --porcelain --untracked-files=no 2>&1)
        if ($LASTEXITCODE -ne 0) { throw "git status in $Wt failed: $($dirty -join ' ')" }
        $sha = (& git -C $Wt rev-parse HEAD 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $sha -notmatch '^[0-9a-f]{40}$') { throw "git rev-parse HEAD in $Wt failed: $sha" }
    } finally { $ErrorActionPreference = $oldErr }
    if ($dirty.Count) { throw "the worktree $Wt has uncommitted changes ($($dirty.Count) tracked file(s), first: $("$($dirty[0])".Trim())); commit them first, so the row names the code it ran on" }
    return $sha
}
# A job names its own worktree, exe and import: a proof of a pull request's build and a leg of the round's build can share a hold.
function New-Job([hashtable]$H) {
    $job = [pscustomobject]$H
    if (-not $job.PSObject.Properties['wt'] -or -not $job.wt) {
        Set-Prop $job 'wt' $Wt
        Set-Prop $job 'exe' $script:RoundExe
        Set-Prop $job 'assets' $script:AssetsDir
    }
    $stamp = Get-BuildStamp "$($job.exe)"
    $stamp12 = $stamp.Substring(0, [Math]::Min(12, $stamp.Length))
    $buildDir = Join-Path $RunsDir $stamp12
    $safe = ($job.name -replace '[^\w-]+', '_')
    Set-Prop $job 'build_dir' $buildDir
    Set-Prop $job 'dir' (Join-Path $buildDir $safe)
    Set-Prop $job 'name' $safe
    Set-Prop $job 'commit' $stamp
    Set-Prop $job 'runsmoke' (Join-Path "$($job.wt)" 'rust-prototype\tools\run-smoke.ps1')
    return $job
}
function Get-JobEnv($Job) {
    $e = [ordered]@{ RUST_BACKTRACE = '1'; FR3D_STORY_LEG = "$($Job.leg)"; FR3D_STORY_LEG_SECONDS = "$LegSeconds" }
    if ($Job.start_state) { $e['FR3D_STORY_FROM'] = "$($Job.start_state)" } else { $e['FR3D_STORY_FROM'] = '' }
    if ($Job.start_state -and $Job.after) { $e['FR3D_STORY_AFTER'] = "$($Job.after)" } else { $e['FR3D_STORY_AFTER'] = '' }
    $e['FR3D_STORY_STOP_AFTER'] = "$($Job.end)"
    if ($Job.start_state -and $Job.PSObject.Properties['start_act'] -and "$($Job.start_act)" -ne '') { $e['FR3D_STORY_ACT'] = "$($Job.start_act)" } else { $e['FR3D_STORY_ACT'] = '' }
    # ... and with the level its Train act trained to (the `train_to` of that progress): a cut after a lost battle does not send the lead back to the
    # same fight at the level that lost (K02.2, 12-14). A build whose walker writes no train_to gets none.
    if ($Job.start_state -and $Job.PSObject.Properties['start_train'] -and "$($Job.start_train)" -ne '') { $e['FR3D_STORY_TRAIN_TO'] = "$($Job.start_train)" } else { $e['FR3D_STORY_TRAIN_TO'] = '' }
    if ($Job.probe_seconds) { $e['FR3D_PLAYTEST_PROBE'] = '1' }
    return $e
}
function Select-Jobs($T, $Route, [int]$Places) {
    $jobs = @()
    # 1. A waiting proof takes a place before a new leg does.
    if (Test-Path -LiteralPath $WaitingDir) {
        foreach ($w in Get-ChildItem -LiteralPath $WaitingDir -Filter 'BUG-*.json' -File | Sort-Object LastWriteTime) {
            if ($jobs.Count -ge $Places) { break }
            $wf = Read-Json $w.FullName
            $found = if ($wf) { Find-Record "$($wf.id)" } else { $null }
            if (-not $found -or $found.Folder -notin 'open', 'taken') { Move-Item -LiteralPath $w.FullName -Destination ($w.FullName + '.stale') -Force; continue }
            $rec = $found.Rec
            $row = Get-Row $T $rec.leg
            $rr = $Route | Where-Object { $_.id -eq $rec.leg } | Select-Object -First 1
            if (-not $rr -or $rr.kind -ne 'leg') { Say "$($rec.id): its leg $($rec.leg) is not a leg of the route; a check's record is proven by -Prove, which plays the check"; continue }
            if (-not $rr.written) { Say "$($rec.id): its leg $($rec.leg) is not written yet (written false in the route); not played"; continue }
            $start = if ($wf.resume_state) { "$($wf.resume_state)" } elseif ($rec.state_before) { "$($rec.state_before)" } else { '' }
            $after = if ($wf.resume_state) { "$($wf.resume_after)" } else { "$($rec.after)" }
            if (-not $start -and $rr.start) {
                if ($row -and $row.start_state -and (Test-Path -LiteralPath "$($row.start_state)")) { $start = "$($row.start_state)"; $after = "$($row.start_after)" }
                else { Say "$($rec.id): its leg $($rec.leg) starts from $($rr.start) and the record holds no state; not played (it would start a new game)"; continue }
            }
            $timeout = if ($rec.PSObject.Properties['replay_timeout_seconds'] -and $rec.replay_timeout_seconds) { [int]$rec.replay_timeout_seconds } else { 0 }
            $jobs += (New-Job @{ kind = 'prove'; leg = $rec.leg; record = $rec.id; name = "prove-$($rec.id)"; run_id = "prove-$($rec.id)"; start_state = $start; after = $after
                end = $rr.end; start_made = [bool]$rec.start_made; next_beat = "$($rec.next_beat)"; probe_seconds = $timeout; wait_file = $w.FullName
                reached_before = @($wf.reached_seen); pr = "$($wf.pr)"; wt = "$($wf.wt)"; exe = "$($wf.exe)"; assets = $(if ($wf.assets) { "$($wf.assets)" } else { Get-AssetsDir }) })
        }
    }
    # 2. A probe: a game stopped on purpose, one place.
    $probePlace = [bool]$script:ProbeRound
    # 3. The first legs of the table that have not run, are not running and have a start state.
    if (-not $NoLegs -and $script:RoundExe) {
        foreach ($r in @($T.rows)) {
            if ($jobs.Count + $(if ($probePlace) { 1 } else { 0 }) -ge $Places) { break }
            if ($r.kind -ne 'leg') { continue }
            if ($Only -and $Only -notcontains $r.id) { continue }
            if ($r.state -notin 'not-run', 'partial') { continue }
            if ($jobs | Where-Object { $_.leg -eq $r.id }) { continue }
            $rr = $Route | Where-Object { $_.id -eq $r.id } | Select-Object -First 1
            if (-not $rr) { continue }
            if (-not $rr.written) { continue }
            $start = ''
            $after = ''
            $startAct = ''
            $startTrain = ''
            # A leg the clock cut plays on at the act it was cut in (the `act` of the progress the cut left): a cut mid-Train does not redo the Heal trip,
            # and trains to the level the cut run trained to (its `train_to`).
            if ($r.state -eq 'partial') { $start = "$($r.resume_state)"; $after = "$($r.resume_after)"; if ($r.PSObject.Properties['resume_progress'] -and $r.resume_progress) { $startAct = "$($r.resume_progress.act)"; if ($r.resume_progress.PSObject.Properties['train_to']) { $startTrain = "$($r.resume_progress.train_to)" } }; if (-not $start -or -not (Test-Path -LiteralPath $start)) { continue } }
            elseif ($r.start_leg) {
                if (-not $r.start_state -or -not (Test-Path -LiteralPath $r.start_state)) { continue }
                $start = "$($r.start_state)"; $after = "$($r.start_after)"
                # A state with no beat to start after would be played from the game's own default (Cerulean City): never.
                if (-not $after) { Say "$($r.id): its start state names no beat it stands after; not played"; continue }
                # The first act of a leg stands on the map its start leg ended on: a start state on another map would send the walker from a place the
                # route never left (12-10: K05 ran from a state in Pewter, its first act Go(route25) stands in Cerulean).
                $srcRow = Get-StartSource $T $r
                if (-not $srcRow) { Say "$($r.id): REFUSED, the leg it starts from ($($r.start_leg)) has no row in the table to say where its first act stands; not played"; continue }
                if (-not "$($srcRow.end_state)" -or -not (Test-Path -LiteralPath "$($srcRow.end_state)")) { Say "$($r.id): REFUSED, the end state of $($srcRow.id), where its first act stands, is missing ($($srcRow.end_state)); not played"; continue }
                $wantMap = (Get-StartPosition "$($srcRow.end_state)").map
                $haveMap = (Get-StartPosition $start).map
                if ($haveMap -ne $wantMap) { Say "$($r.id): REFUSED, its start state $start stands on map $haveMap but its first act stands on $wantMap (the end of $($srcRow.id)); not played"; continue }
            }
            $n = [int]$r.runs + 1
            $jobs += (New-Job @{ kind = 'leg'; leg = $r.id; record = ''; name = "$($r.id).$n"; run_id = "$($r.id).$n"; start_state = $start; start_act = $startAct; start_train = $startTrain; after = $after; end = $rr.end
                start_made = [bool]$r.start_made; next_beat = ''; probe_seconds = 0; wait_file = ''; reached_before = @(); pr = '' })
        }
    }
    if ($probePlace -and $jobs.Count -lt $Places -and $script:RoundExe) {
        $first = $Route | Where-Object { $_.kind -eq 'leg' -and -not $_.start -and $_.written } | Select-Object -First 1
        if ($first) {
            $jobs += (New-Job @{ kind = 'probe'; leg = $first.id; record = ''; name = "probe-$($first.id)"; run_id = "probe-$($first.id)"; start_state = ''; after = ''; end = $first.end
                start_made = $false; next_beat = ''; probe_seconds = $ProbeSeconds; wait_file = ''; reached_before = @(); pr = '' })
        }
    }
    return $jobs
}

# ---------------------------------------------------------------- state-maker (piece 4) and the skip

function Test-ExeHas([string]$Path, [string]$Needle) {
    $enc = [Text.Encoding]::GetEncoding(28591)
    $fs = [IO.File]::OpenRead($Path)
    try {
        $buf = New-Object byte[] (8MB)
        $carry = ''
        while (($n = $fs.Read($buf, 0, $buf.Length)) -gt 0) {
            $text = $carry + $enc.GetString($buf, 0, $n)
            if ($text.Contains($Needle)) { return $true }
            $carry = $text.Substring([Math]::Max(0, $text.Length - $Needle.Length))
        }
    } finally { $fs.Dispose() }
    return $false
}
function Invoke-StateMaker([string]$FromState, [string]$Leg, [string]$OutState, [string]$Tag, $Build, [string]$SkippedLeg = '', [string]$BugId = '') {
    $exePath = "$($Build.exe)"
    if (-not $env:FR3D_PLAYTEST_STANDIN -and -not (Test-ExeHas $exePath '--make-state')) { return 'this build has no --make-state (piece 4 is not in it)' }
    $rs = "$($Build.runsmoke)"
    $stamp = "$($Build.commit)"
    $stamp12 = $stamp.Substring(0, [Math]::Min(12, $stamp.Length))
    $buildDir = Join-Path $RunsDir $stamp12
    $name = "make-$Tag"
    $dir = Join-Path $buildDir $name
    # The route file is the one source of truth: the state-maker reads the leg's makes from it, no recipe file is written.
    $a = @('--make-state', ((Get-RoutePath) + '#' + $Leg), '--out', $OutState)
    if ($FromState) { $a += @('--from', $FromState) }
    if ($SkippedLeg) { $a += @('--skipped-leg', $SkippedLeg) }
    if ($BugId) { $a += @('--bug', $BugId) }
    if ($Team) { $a += @('--team', $Team) }
    New-Item -ItemType Directory -Force -Path (Split-Path $OutState -Parent) | Out-Null
    try {
        if ($env:FR3D_PLAYTEST_STANDIN) {
            New-Item -ItemType Directory -Force -Path $dir | Out-Null
            $env:FR3D_STORY_LEG = $Tag
            $null = & $rs -Mode make-state -NoResult -Arguments (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $env:FR3D_PLAYTEST_STANDIN) + $a) -Exe (Get-Command powershell.exe).Source -RunDir $dir -InPlace -StampFrom $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE -TimeoutSeconds 120
        } else {
            $null = & $rs -Mode make-state -NoResult -Arguments $a -Exe $exePath -Assets "$($Build.assets)" -RunDir $buildDir -Name $name -TimeoutSeconds 300
        }
    } catch { return "the state-maker run failed: $($_.Exception.Message)" }
    if (-not (Test-Path -LiteralPath $OutState)) { return 'the state-maker wrote no state' }
    $side = @("$OutState.made.json", ([IO.Path]::ChangeExtension($OutState, $null).TrimEnd('.') + '.made.json')) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $side) { return 'the state-maker wrote no .made.json beside the state' }
    return ''
}
# After a bug: the state the leg's play would have given, made from its start state and the leg's makes row (read by the
# state-maker from the route file); the legs that start from it carry start_made until a real state replaces it.
function Invoke-SkipLeg([string]$LegId, [string]$BugId, $Route, $Build) {
    $T = Read-Table
    $row = Get-Row $T $LegId
    $rr = $Route | Where-Object { $_.id -eq $LegId } | Select-Object -First 1
    if (-not $row -or -not $rr) { Say "skip $LegId : no such leg"; return }
    if ($row.state -eq 'reached' -and -not $row.end_made) { Say "skip $LegId : the leg is reached from a real state; its end state is not overwritten by a made one"; return }
    if (-not $row.start_state -or -not (Test-Path -LiteralPath $row.start_state)) { Say "skip $LegId : it has no start state to make from (a new game); the legs after it wait for a real one"; return }
    if (-not $rr.makes) { Say "skip $LegId : the route file has no makes row for it"; return }
    $outState = Join-Path $StatesDir "$LegId.made.json"
    $why = Invoke-StateMaker "$($row.start_state)" $LegId $outState $LegId $Build $LegId $BugId
    if ($why) { Say "skip $LegId : $why"; return }
    Use-Table {
        param($t)
        $r = Get-Row $t $LegId
        Set-Prop $r 'end_state' $outState
        Set-Prop $r 'end_after' $rr.end
        Set-Prop $r 'end_made' $true
        Set-Prop $r 'note' "skipped after ${BugId}: the state after the leg was made"
        Spread-End $t $r
    }
    Say "skip $LegId : made $outState (the legs that start from $LegId begin from it, marked made)"
}
# The end state of a leg is the start of the legs that start from it.
function Spread-End($T, $Row) {
    foreach ($s in @($T.rows)) {
        if ($s.kind -ne 'leg') { continue }
        $srcRow = Get-StartSource $T $s
        if (-not $srcRow -or $srcRow.id -ne $Row.id) { continue }
        if ($s.state -eq 'not-run' -or $s.state -eq 'skipped-over') {
            Set-Prop $s 'start_state' $Row.end_state; Set-Prop $s 'start_after' $Row.end; Set-Prop $s 'start_made' ([bool]$Row.end_made)
        } elseif ($s.state -in @('bug', 'partial') -and $s.start_made -and -not $Row.end_made) {
            # It ran from a made state and found a bug of its own (the record stays and merges), or was cut by the clock and plays on from
            # where it was (12-08: K04 ran from K03.made, was cut, and played on from that start after K03 was reached; the made state had
            # the new game's whiteout place): it runs again from the real one.
            Set-Prop $s 'start_state' $Row.end_state; Set-Prop $s 'start_after' $Row.end; Set-Prop $s 'start_made' $false
            Set-Prop $s 'state' 'not-run'; Set-Prop $s 'runs' 0; Set-Prop $s 'resume_state' $null; Set-Prop $s 'resume_after' $null
            Set-Prop $s 'note' "runs again from the real state after $($Row.id) was reached"
        } elseif ($s.state -eq 'lost' -and $s.start_made -and -not $Row.end_made) {
            # A lost row from a made start stays lost (nothing plays it again by itself), but when it is handed in again it plays from the real start.
            Set-Prop $s 'start_state' $Row.end_state; Set-Prop $s 'start_after' $Row.end; Set-Prop $s 'start_made' $false
            Set-Prop $s 'resume_state' $null; Set-Prop $s 'resume_after' $null
        }
        # A leg that already ran from a made state and was reached stays marked made start.
    }
}

# ---------------------------------------------------------------- what a round does with a run

function Add-RunFaults($Oc, $Ctx) {
    $filed = @()
    if ($Oc.ending) { $r = Add-Fault $Oc.ending $Ctx; $filed += $r; Say ("  {0}: {1} {2} {3}" -f $Oc.job.run_id, $(if ($r.is_new) { 'NEW' } else { 'again' }), $r.id, $r.signature) }
    foreach ($sp in $Oc.extras) { $r = Add-Fault $sp $Ctx; $filed += $r }
    foreach ($a in $Oc.assets) {
        $f = [pscustomobject]@{ kind = 'missing-asset'; text = $a.line; map = ''; cell = $null; label = ''; beat = ''; act = ''; picture = ''; state_at = ''; file = $null; line = $null; path = $a.path
            proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''; log_tail = @() }
        $r = Add-Fault $f $Ctx
        $filed += $r
    }
    return $filed
}
function Get-NextBeat($Oc, [string]$Beat) {
    $b = @($Oc.beats)
    $i = [array]::IndexOf($b, $Beat)
    if ($i -ge 0 -and $i + 1 -lt $b.Count) { return "$($b[$i + 1])" }
    return ''
}
# The moment a run ends: every picture and video in its folder is copied to playtest-media\<leg>\<run time>\ with the
# record id in the name, and listed in playtest-media\index.json. Nothing is moved or deleted; a copy already there is kept as it is.
function Save-RunMedia($Oc, [string]$RecId) {
    $job = $Oc.job
    $dir = "$($job.dir)"
    if (-not $dir -or -not (Test-Path -LiteralPath $dir)) { return }
    $files = @(Get-ChildItem -LiteralPath $dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -match '^\.(png|jpg|jpeg|gif|mp4|webm|avi|mkv|mov)$' })
    if (-not $files.Count) { return }
    $legName = ("$($job.leg)" -replace '[^\w.-]+', '_')
    $runTime = (Get-Date).ToString('yyyyMMdd-HHmmss')
    $dest = Join-Path (Join-Path $MediaDir $legName) $runTime
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $rid = if ($RecId) { $RecId } else { 'norecord' }
    $beats = @($Oc.beats)
    $map = ''
    if ($Oc.ending -and $Oc.ending.map) { $map = "$($Oc.ending.map)" } elseif ($Oc.progress) { $map = "$(Pick $Oc.progress @('map') '')" }
    $beatMaps = if ($Oc.PSObject.Properties['beat_maps']) { $Oc.beat_maps } else { @{} }
    $rows = @()
    foreach ($f in $files) {
        $beat = ''
        $at = $map   # the map the picture was taken on: the ending's for the stopped picture and the rest; a beat picture's own below
        if ($f.Name -match '^story-(\d+)\.(png|jpg)$') {
            $ix = [int]$Matches[1] - 1
            if ($ix -ge 0 -and $ix -lt $beats.Count) { $beat = "$($beats[$ix])" }
            # A beat picture is taken when the beat is reached: the map of that moment is the one the result lists for the beat (none listed: none said).
            $at = if ($beat -and $beatMaps.ContainsKey($beat)) { "$($beatMaps[$beat])" } else { '' }
        }
        elseif ($Oc.ending) { $beat = "$($Oc.ending.beat)" }
        $name = "$rid`__$($job.run_id)`__$($f.Name)"
        $to = Join-Path $dest $name
        if (-not (Test-Path -LiteralPath $to)) { Copy-Item -LiteralPath $f.FullName -Destination $to }
        $rows += [ordered]@{ leg = "$($job.leg)"; beat = $beat; map = $at; run = "$($job.run_id)"; record = $RecId; path = $to; at = (Get-NowIso) }
    }
    $m = New-Object System.Threading.Mutex($false, 'Local\fr3d-playtest-media')
    $got = $false
    try {
        try { $got = $m.WaitOne() } catch [System.Threading.AbandonedMutexException] { $got = $true }   # no limit: index.json is never written without the lock
        $idx = Join-Path $MediaDir 'index.json'
        # An index that is not there yet starts a new one. One that is there and cannot be read (locked, empty, cut off in the middle, not JSON)
        # stops the save by name and is kept as it is: writing it back with only this run's rows would lose every earlier row without a word
        # (read-781, find media-index-silent-wipe). The pictures are already copied; the next save lists them once the index is mended.
        $all = @()
        if (Test-Path -LiteralPath $idx) {
            try {
                $text = [IO.File]::ReadAllText($idx, [Text.Encoding]::UTF8)
                $cur = ConvertFrom-Json $text
                if (-not $text.TrimStart().StartsWith('[')) { throw 'it holds no list of rows' }   # by the text: 5.1 returns a list whole, 7 one row at a time
            } catch { throw "index.json cannot be read ($($_.Exception.Message)): $idx is kept as it is and the rows of this run are not listed" }
            $all = if ($null -eq $cur) { @() } else { @($cur) }
        }
        Save-Json $idx (@($all) + @($rows)) 6
    } finally { if ($got) { $m.ReleaseMutex() }; $m.Dispose() }
}
# One counter for a fault outside the game: the same one twice in a row holds the row (or the waiting proof) until -Release or -Seed.
function Get-OutsideKey([string]$Text) { return ((($Text -replace '\d+', '#') -replace '\s+', ' ').Trim()) }
function Step-Outside($Obj, [string]$Fault) {
    $key = Get-OutsideKey $Fault
    $c = 1
    if ($Obj.PSObject.Properties['outside_last'] -and "$($Obj.outside_last)" -eq $key) { $c = [int]$Obj.outside_count + 1 }
    Set-Prop $Obj 'outside_last' $key
    Set-Prop $Obj 'outside_count' $c
    return $c
}
# Applies one run to the table and the queue. Returns a one-line verdict and, for a bug, the leg to skip.
# Section 7: one contact sheet of a leg's pictures (the beat pictures story-NN.png, story-stopped.png and every way-*.png the game takes
# at a stair, ladder, hole or warp pad), saved as ways.jpg in the run folder. Returns the path, or '' when there is nothing to show.
function New-LookSheet([string]$Dir, [string]$Leg) {
    $pics = @(Get-ChildItem -LiteralPath $Dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(story-.*|way-.*)[.]png$' } | Sort-Object Name)
    if (-not $pics.Count) { return '' }
    try {
        Add-Type -AssemblyName System.Drawing
        $cols = 3; $tw = 480; $th = 270; $lab = 22
        $rows = [Math]::Ceiling($pics.Count / $cols)
        $bmp = New-Object System.Drawing.Bitmap ($cols * $tw), ($rows * ($th + $lab))
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.Clear([System.Drawing.Color]::Black)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $font = New-Object System.Drawing.Font 'Consolas', 10
        for ($i = 0; $i -lt $pics.Count; $i++) {
            $x = ($i % $cols) * $tw; $y = [Math]::Floor($i / $cols) * ($th + $lab)
            $img = $null
            try { $img = [System.Drawing.Image]::FromFile($pics[$i].FullName); $g.DrawImage($img, $x, ($y + $lab), $tw, $th) } catch { } finally { if ($img) { $img.Dispose() } }
            $g.DrawString("$Leg $($pics[$i].Name)", $font, [System.Drawing.Brushes]::White, $x + 4, $y + 3)
        }
        $out = Join-Path $Dir 'ways.jpg'
        $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Jpeg)
        $g.Dispose(); $bmp.Dispose()
        return $out
    } catch { Say "look sheet of $Leg not made: $($_.Exception.Message)"; return '' }
}
# The sheet is filed as a look record (same queue and shape as every record) so the read finds it: the orchestrator looks at it full size
# before the leg counts as reached and closes the record, or files a look fault of its own for what it saw.
function Add-LookSheetRecord($Job, [string]$Sheet, $Ctx) {
    $f = [pscustomobject]@{ kind = 'look'; signature = "look|$($Job.leg)|sheet-to-read"; beat = ''; act = ''; map = ''; cell = $null
        text = "READ: the look sheet of leg $($Job.leg) ($Sheet): stairs that do not read as stairs, a blocking cell drawn as open floor, a building sunk into the ground, a step between two maps, two kinds of water, floating pieces. Close it when read; file a look fault for each thing seen."
        log_tail = @(); picture = $Sheet; state_at = $null }
    $c = @{} + $Ctx; $c.source = 'sheet'
    return (Add-Fault $f $c)
}
function Apply-Run($Oc) {
    $job = $Oc.job
    $ctx = @{ leg = $job.leg; commit = $Oc.commit; run_dir = $job.dir; state_before = $job.start_state; after = $job.after; start_made = $job.start_made; next_beat = ''
              probe = $(if ($job.probe_seconds) { $job.probe_seconds } else { 0 }) }
    if ($Oc.ending) { $ctx.next_beat = Get-NextBeat $Oc "$($Oc.ending.beat)" }
    $verdict = ''
    $skipLeg = ''
    $skipBug = ''
    if ($Oc.env_fault) {
        try { Save-RunMedia $Oc '' } catch { Say "media of $($job.run_id) not kept: $($_.Exception.Message)" }
        $held = $false
        if ($job.kind -eq 'leg') {
            Use-Table {
                param($t)
                $r = Get-Row $t $job.leg
                if (-not $r) { return }
                $c = Step-Outside $r "$($Oc.env_fault)"
                Set-Prop $r 'owner_pid' 0; Set-Prop $r 'last_error' $Oc.env_fault
                if ($c -ge 2) { Set-Prop $r 'state' 'held'; Set-Prop $r 'note' "held: the same fault outside the game twice ($($Oc.env_fault)); -Release -Leg $($job.leg) frees it"; $script:HeldNow = $true }
                else { Set-Prop $r 'state' $(if ($r.resume_state) { 'partial' } else { 'not-run' }) }
            }
            $held = [bool]$script:HeldNow
            $script:HeldNow = $false
        } elseif ($job.kind -eq 'prove' -and $job.wait_file -and (Test-Path -LiteralPath $job.wait_file)) {
            $wf = Read-Json $job.wait_file
            if ($wf) {
                $c = Step-Outside $wf "$($Oc.env_fault)"
                Save-Json $job.wait_file $wf
                if ($c -ge 2) { Move-Item -LiteralPath $job.wait_file -Destination ($job.wait_file + '.held') -Force; $held = $true }
            }
        }
        return [pscustomobject]@{ verdict = "$($job.run_id): NOT A RESULT, a fault outside the game: $($Oc.env_fault)$(if ($held) { '; the same fault twice, so it is HELD (not played again until -Release)' })"; skip_leg = ''; skip_bug = '' }
    }
    # (A run that lost its graphics device is not a result: no look sheet is filed for it.)
    if ($job.kind -eq 'leg' -and -not $env:FR3D_PLAYTEST_NOSHEET -and -not ($Oc.ending -and $Oc.ending.kind -eq 'device-lost')) {
        $sheet = New-LookSheet "$($job.dir)" "$($job.leg)"
        if ($sheet) { $lr = Add-LookSheetRecord $job $sheet $ctx; Say "  $($job.run_id): look sheet filed $($lr.id) ($sheet)" }
    }
    $filed = @(Add-RunFaults $Oc $ctx)
    $mediaRec = if ($job.kind -eq 'prove') { "$($job.record)" } elseif ($Oc.ending -and $filed.Count) { "$($filed[0].id)" } else { '' }
    try { Save-RunMedia $Oc $mediaRec } catch { Say "media of $($job.run_id) not kept: $($_.Exception.Message)" }
    if ($job.kind -eq 'probe') {
        # A probe that lost its graphics device is no result either: its verdict names the device-lost record it filed, as a leg's does.
        if ($Oc.ending -and $Oc.ending.kind -eq 'device-lost') {
            if (-not $filed.Count) { throw "$($job.run_id): the probe lost its graphics device and no device-lost record was filed" }
            return [pscustomobject]@{ verdict = "$($job.run_id): probe NOT A RESULT, the graphics device was lost ($($filed[0].id)); hand the probe in again to run it"; skip_leg = ''; skip_bug = '' }
        }
        return [pscustomobject]@{ verdict = "$($job.run_id): probe, $(@($filed | Where-Object { $_.signature -like 'game-died*' } | ForEach-Object { $_.id }) -join ', ')"; skip_leg = ''; skip_bug = '' }
    }
    $endId = if ($Oc.ending -and $filed.Count) { $filed[0].id } else { '' }
    if ($job.kind -eq 'prove') {
        $seenBeats = @($job.reached_before) + @($Oc.reached)
        $past = if ($job.next_beat) { $seenBeats -contains $job.next_beat } else { $Oc.reached_end }
        $rec = Find-Record $job.record
        $lost = $Oc.ending -and $Oc.ending.kind -eq 'device-lost'
        if ($lost) {
            # Lead 12-08: a run that lost its graphics device is not a result, whatever beats it passed before the loss: never FIXED or NOT FIXED.
            # The proof ends here and is not played again by itself (no retries): -Prove -Id hands it in again.
            $verdict = "PROVE $($job.record): NOT DECIDED, not a result: the graphics device was lost ($endId, open); the proof ends here, -Prove -Id $($job.record) hands it in again"
            if ($job.wait_file -and (Test-Path -LiteralPath $job.wait_file)) { Move-Item -LiteralPath $job.wait_file -Destination ($job.wait_file + '.undecided') -Force }
        } elseif (@($filed | Where-Object { "$($_.id)" -eq "$($job.record)" }).Count -gt 0) {
            $verdict = "PROVE $($job.record): NOT FIXED, the same signature came back ($(if ($Oc.ending) { "$($Oc.ending.kind) at $($Oc.ending.beat)" } else { 'filed again by the run' })); a seen row was added"
            if ($job.wait_file -and (Test-Path -LiteralPath $job.wait_file)) { Move-Item -LiteralPath $job.wait_file -Destination ($job.wait_file + '.notfixed') -Force }
        } elseif ($past) {
            $fix = [ordered]@{ pr = $job.pr; commit = $Oc.commit; run_dir = $job.dir; at = (Get-NowIso); run = $job.run_id }
            if ($rec) { Set-Prop $rec.Rec 'fix' ([pscustomobject]$fix); Save-Json $rec.Path $rec.Rec; [void](Move-Record $rec 'fixed') }
            $reachedText = if ($job.next_beat) { '"' + $job.next_beat + '"' } else { 'its end' }
            $verdict = "PROVE $($job.record): FIXED, the leg reached $reachedText with no fault of that signature"
            if ($job.wait_file -and (Test-Path -LiteralPath $job.wait_file)) { Move-Item -LiteralPath $job.wait_file -Destination ($job.wait_file + '.done') -Force }
        } elseif ($Oc.leg_cut -and -not $Oc.ending) {
            $wf = Read-Json $job.wait_file
            if ($wf) {
                Set-Prop $wf 'resume_state' ((Copy-Resume $Oc $job)); Set-Prop $wf 'resume_after' $(if ($Oc.reached.Count) { "$($Oc.reached[-1])" } else { "$($job.after)" }); Set-Prop $wf 'reached_seen' @($seenBeats)
                Save-Json $job.wait_file $wf
            }
            $verdict = "PROVE $($job.record): NOT DECIDED YET, the clock cut the run; it plays on in the next hold"
        } else {
            $verdict = "PROVE $($job.record): NOT DECIDED, the run ended elsewhere ($(if ($Oc.ending) { "$($Oc.ending.kind) at $($Oc.ending.beat), $endId" } else { 'no end beat' })); the record stays"
            if ($job.wait_file -and (Test-Path -LiteralPath $job.wait_file)) { Move-Item -LiteralPath $job.wait_file -Destination ($job.wait_file + '.undecided') -Force }
        }
        # The leg's row follows only when this record is the row's own bug.
        Use-Table {
            param($t)
            $r = Get-Row $t $job.leg
            if (-not $r) { return }
            if ($r.state -eq 'bug' -and $r.bug -eq $job.record -and -not $lost) {
                Apply-LegRow $t $r $Oc $job $endId
            }
        }
        if ($Oc.ending -and -not $lost -and $endId -and $endId -ne $job.record) { $skipLeg = $job.leg; $skipBug = $endId }
        return [pscustomobject]@{ verdict = $verdict; skip_leg = $skipLeg; skip_bug = $skipBug }
    }
    Use-Table { param($t); $r = Get-Row $t $job.leg; Apply-LegRow $t $r $Oc $job $endId }
    $row = Get-Row (Read-Table) $job.leg
    if ($row.state -eq 'reached' -and $Oc.reached_end -and -not $Oc.ending) { Close-OlderRecords "$($job.leg)" "$($Oc.commit)" }
    if ($Oc.ending -and $Oc.ending.kind -eq 'device-lost') {
        # Lead 12-08: a device-lost leg is never a pass and never a bug end. It is not a result: its record stays open and names the loss, and the
        # leg ends here. Nothing plays it again by itself (no retries): -Release -Leg hands it in again. The legs after it start from a made state
        # (the skip line says what was made), as after any leg that ended; nothing is counted past the loss.
        return [pscustomobject]@{ verdict = "$($job.run_id): NOT A RESULT, the graphics device was lost ($endId, device-lost|gpu, open); the leg ends here, -Release -Leg $($job.leg) hands it in again"; skip_leg = $job.leg; skip_bug = $endId }
    }
    switch ($row.state) {
        'reached' { $verdict = "$($job.run_id): reached ""$($job.end)""$(if ($row.end_made) { ' (made start)' })" }
        'partial' { $verdict = "$($job.run_id): cut by the clock after $(@($Oc.reached).Count) beats; plays on from its saved state" }
        'bug' { $verdict = "$($job.run_id): BUG $($row.bug) ($($Oc.ending.kind) at ""$($Oc.ending.beat)"")"; $skipLeg = $job.leg; $skipBug = "$($row.bug)" }
        default { $verdict = "$($job.run_id): $($row.state)" }
    }
    return [pscustomobject]@{ verdict = $verdict; skip_leg = $skipLeg; skip_bug = $skipBug }
}
function Copy-Resume($Oc, $Job) {
    if (-not $Oc.resume_state) { return '' }
    $dest = Join-Path $StatesDir ("{0}.resume.json" -f $Job.leg)
    New-Item -ItemType Directory -Force -Path $StatesDir | Out-Null
    Copy-Item -LiteralPath $Oc.resume_state -Destination $dest -Force
    return $dest
}
# The map and cell a game save begins on (its state's own `map` and `position`): what a run's end is compared with to know whether it made a step.
function Get-StartPosition([string]$Path) {
    $doc = Read-Json $Path
    if ($null -eq $doc -or $null -eq $doc.state -or -not "$($doc.state.map)" -or $null -eq $doc.state.position) { throw "the start state $Path has no map and position to compare a run's end with" }
    return [pscustomobject]@{ map = "$($doc.state.map)"; cell = (Get-CellText @($doc.state.position)) }
}
function Apply-LegRow($T, $Row, $Oc, $Job, [string]$EndId) {
    Set-Prop $Row 'owner_pid' 0
    Set-Prop $Row 'runs' ([int]$Row.runs + 1)
    Set-Prop $Row 'team' "$Team"
    Set-Prop $Row 'at' (Get-NowIso)
    Set-Prop $Row 'commit' $Oc.commit
    Set-Prop $Row 'run_dir' $Job.dir
    Set-Prop $Row 'last_error' ''
    Set-Prop $Row 'outside_count' 0
    if ($Oc.ending -and $Oc.ending.kind -eq 'device-lost') {
        # Not a result (lead 12-08): the beats of the lost run are not counted and the row is not a bug. The row is `lost`, which no round
        # picks: it plays again only when it is handed in again (-Release -Leg, or a new -Seed of it).
        Set-Prop $Row 'state' 'lost'; Set-Prop $Row 'bug' $EndId
        Set-Prop $Row 'note' "not a result: the graphics device was lost in $($Job.run_id) ($EndId, open); -Release -Leg $($Row.id) hands it in again"
        return
    }
    Set-Prop $Row 'reached_beats' (@($Row.reached_beats) + @($Oc.reached))
    if ($Oc.ending) {
        Set-Prop $Row 'state' 'bug'; Set-Prop $Row 'bug' $EndId
        # D-1148: the last beat reached stays the leg's resume; -Release -Leg then plays the leg on from there (a row with a resume state is `partial`).
        if ($Oc.resume_state) {
            # The place the run stood in (a stuck run with the game free): the last beat reached before it (this run's, else the one it began after) and the act.
            $placeProg = if ($Oc.PSObject.Properties['resume_progress']) { $Oc.resume_progress } else { $null }
            $afterBeat = if (@($Oc.reached).Count) { "$(@($Oc.reached)[-1])" } else { "$($Job.after)" }
            Set-Prop $Row 'resume_state' (Copy-Resume $Oc $Job); Set-Prop $Row 'resume_after' $afterBeat; Set-Prop $Row 'resume_progress' $placeProg
        }
        return
    }
    if ($Oc.reached_end) {
        New-Item -ItemType Directory -Force -Path $StatesDir | Out-Null
        $dest = Join-Path $StatesDir ("{0}.end.json" -f $Row.id)
        Copy-Item -LiteralPath $Oc.end_state -Destination $dest -Force
        Set-Prop $Row 'end_state' $dest; Set-Prop $Row 'end_after' $Row.end; Set-Prop $Row 'end_made' ([bool]$Job.start_made)
        Set-Prop $Row 'state' 'reached'; Set-Prop $Row 'bug' $null
        Set-Prop $Row 'resume_state' $null
        Spread-End $T $Row
        return
    }
    if ($Oc.leg_cut) {
        $copy = Copy-Resume $Oc $Job
        $last = if ($Oc.reached.Count) { "$($Oc.reached[-1])" } else { "$($Job.after)" }
        # A beat longer than the clock (the Viridian Forest walk) is cut part-way and plays on from its saved state. A run is the chain driver's STUCK
        # only when its game made no step: map, cell, act AND script label at the cut are all what they were when the run began. A run begins at
        # the progress the cut before it left (resume_progress), or, from a saved state of a leg's start, on that state's own map and cell at act 0
        # with no script.
        $startProg = $null
        if ($Row.PSObject.Properties['resume_progress'] -and $Row.resume_progress -and "$($Job.start_state)" -eq "$($Row.resume_state)") { $startProg = $Row.resume_progress }
        else { $sp = Get-StartPosition $Job.start_state; $startProg = [pscustomobject]@{ map = $sp.map; cell = $sp.cell; act = '0'; label = '' } }
        $endProg = [pscustomobject]@{ map = "$(Pick $Oc.progress @('map') '')"; cell = (Get-CellText (Pick $Oc.progress @('cell'))); act = "$(Pick $Oc.progress @('act') '0')"; label = "$(Pick $Oc.progress @('script_label', 'label') '')"; train_to = "$(Pick $Oc.progress @('train_to') '')" }
        Set-Prop $Row 'resume_progress' $endProg
        $moved = ($endProg.map -ne $startProg.map) -or ($endProg.cell -ne $startProg.cell) -or ($endProg.act -ne $startProg.act) -or ($endProg.label -ne $startProg.label)
        # A round inside the walker's Train act (its act text is Train(...)) moves by level: the lead's level at the round's end above the one it began
        # with is progress (the walker trains in grass and adds no beat); a Train round that gained none is the bug, and its record says so.
        $inTrain = ("$(Get-ActWord $Oc.progress)" -match '^Train\(')
        $trainLevels = @(Get-TrainLevels $Job.dir)
        if ($inTrain -and $trainLevels.Count -and $trainLevels[-1] -gt $trainLevels[0]) { $moved = $true }
        if (-not $Oc.reached.Count -and $Job.kind -eq 'leg' -and -not $moved) {
            # A run of the whole clock that added no beat: the chain driver's STUCK. Filed as the design's beat-timeout.
            $timeoutText = if ($inTrain) { "a Train round of $LegSeconds s from ""$($Job.after)"" gained no level (the lead stayed at level $(if ($trainLevels.Count) { $trainLevels[-1] } else { 'unknown: the walker reported none' }))" } else { "a run of $LegSeconds s from ""$($Job.after)"" added no beat of the leg" }
            $f = [pscustomobject]@{ kind = 'beat-timeout'; text = $timeoutText; map = "$(Pick $Oc.progress @('map') '')"; cell = Pick $Oc.progress @('cell')
                label = "$(Pick $Oc.progress @('script_label', 'label') '')"; beat = "$(if (@($Oc.beats).Count) { $Oc.beats[0] } else { '' })"; act = (Get-ActWord $Oc.progress); picture = ''; state_at = $copy; file = $null; line = $null
                path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''; log_tail = @(Get-LogTail $Job.dir $Oc.result) }
            $r = Add-Fault $f @{ leg = $Job.leg; commit = $Oc.commit; run_dir = $Job.dir; state_before = $Job.start_state; after = $Job.after; start_made = $Job.start_made; next_beat = '' }
            Set-Prop $Row 'state' 'bug'; Set-Prop $Row 'bug' $r.id
            return
        }
        if ([int]$Row.runs -ge $MaxLegRuns) { Set-Prop $Row 'note' "cut by the clock $MaxLegRuns times without its end beat" }
        Set-Prop $Row 'resume_state' $copy; Set-Prop $Row 'resume_after' $last; Set-Prop $Row 'state' 'partial'
    }
}

# ---------------------------------------------------------------- the round

# The hand-off to the reads (the owner, 2026-12-07: Fable looks at every screenshot): playtest\read-list.json, one row per look sheet
# (ways.jpg) and per proof still, with the picture's path, map, leg and what should be on screen. Rewritten after every pass; a row
# keeps its read state ('read', 'faults') once the read has set it. The faults a read finds are filed as look records.
function Write-ReadList {
    $idx = Read-Json (Join-Path $MediaDir 'index.json')
    if (-not $idx) { $idx = @() }
    $listPath = Join-Path $PT 'read-list.json'
    $old = @{}
    $prev = Read-Json $listPath
    if ($prev) { foreach ($o in @($prev)) { if ($o.path) { $old["$($o.path)"] = $o } } }
    $rows = @()
    $seen = @{}
    foreach ($m in @($idx)) {
        $path = "$($m.path)"
        if (-not $path -or $seen.ContainsKey($path) -or -not (Test-Path -LiteralPath $path)) { continue }
        $name = [IO.Path]::GetFileName($path)
        if ($name -notmatch '[.](png|jpg|jpeg)$') { continue }
        $seen[$path] = $true
        $leg = "$($m.leg)"; $beat = "$($m.beat)"
        if ($name -match '__ways[.]jpg$') {
            $kind = 'sheet'
            $expect = "The contact sheet of leg $leg's pictures, read full size: every way between floors reads as one (visible treads, rails with steps, reaching the floor it leads to); no blocking cell drawn as open floor (the invisible wall); no building or gate sunk into the ground; one kind of water; no floating pieces; no step between two maps; the scene is the place the leg's beats name."
        } elseif ($name -match '__story-stopped[.]png$') {
            $kind = 'still'
            $expect = "Where leg $leg stopped ($beat) on $($m.map): the picture should show the reason it stopped (a wall, a missing door, a battle that did not start) and nothing else wrong."
        } elseif ($name -match '__story-\d+[.]png$') {
            $kind = 'still'
            $expect = "Leg $leg at the beat '$beat' on $($m.map): the place and scene that beat names, drawn whole and right (ground, buildings, people, water, the player standing on a walkable cell)."
        } elseif ($leg -eq 'C17') {
            $kind = 'still'
            $expect = "A trainer's walk-up or battle opening (BEN, Route 3): the trainer and the player only; no shoes or feet of another character model standing beside or inside either."
        } elseif ($leg -eq 'C19') {
            $kind = 'still'
            $expect = "The Cycling Road: the player on the BICYCLE or on the ARCANINE at every step on the road (never on foot there), the vehicle drawn under him; at the gates the attendant's line."
        } elseif ($leg -eq 'C18') {
            $kind = 'still'
            $expect = "The player on the BICYCLE, on the owner's own assets: the bicycle is visible (wheels, frame) under the rider and moves with him."
        } elseif ($leg -eq 'C16') {
            $kind = 'still'
            $expect = "The team screen after a battle with a poisoned CHARMANDER: the purple PSN badge beside its name; or the antidote's chooser and result."
        } else {
            $kind = 'still'
            $expect = "Picture $name of the run $($m.run) (leg or check $leg): the screen the smoke named it for, drawn whole and right."
        }
        $row = [ordered]@{ path = $path; kind = $kind; leg = $leg; map = "$($m.map)"; beat = $beat; run = "$($m.run)"; record = "$($m.record)"; expect = $expect; read = $false; faults = @() }
        if ($old.ContainsKey($path)) { foreach ($k in 'read', 'read_by', 'read_at', 'faults') { if ($old[$path].PSObject.Properties[$k]) { $row[$k] = $old[$path].$k } } }
        $rows += [pscustomobject]$row
    }
    # The map tour's sheets: one row per map (playtest-media\tour\<map>.jpg).
    $tourDir = Join-Path $MediaDir 'tour'
    if (Test-Path -LiteralPath $tourDir) {
        foreach ($f in @(Get-ChildItem -LiteralPath $tourDir -Filter '*.jpg' -File)) {
            $path = $f.FullName
            if ($seen.ContainsKey($path)) { continue }
            $mapName = [IO.Path]::GetFileNameWithoutExtension($f.Name)
            $row = [ordered]@{ path = $path; kind = 'tour'; leg = 'tour'; map = $mapName; beat = ''; run = ''; record = ''
                expect = "Map ${mapName}: the player at its spawn cell, four views at the field camera's height (north, east, south, west) and the overhead, the map's name stamped on the sheet: the ground, walls, water, doors and buildings drawn whole and right; one kind of water; nothing floating or sunk; every cell a player can walk looks walkable and every drawn wall blocks."
                read = $false; faults = @() }
            if ($old.ContainsKey($path)) { foreach ($k in 'read', 'read_by', 'read_at', 'faults') { if ($old[$path].PSObject.Properties[$k]) { $row[$k] = $old[$path].$k } } }
            $rows += [pscustomobject]$row
        }
    }
    Save-Json $listPath @($rows) 6
    Say "read-list: $(@($rows).Count) pictures ($(@($rows | Where-Object { -not $_.read }).Count) not read yet) in $listPath"
}
# The first life sign of the game a started job runs: its run folder holds a story-progress.json written after the job began (the same signal as
# run-smoke's -ClockFromFile), or the job has ended without one (a game that died first leaves the wait; the job's own result says why). The wait has
# no time limit: it is bounded by the job, which ends when its game does. Returns $true for a life sign, $false for a job that ended without one.
function Wait-FirstLifeSign($Job, [string]$Dir, [datetime]$Since) {
    $life = Join-Path $Dir 'story-progress.json'
    $script:LifeSignAt = $null
    while ($true) {
        # The write time compared is kept in $script:LifeSignAt, the one value the round's log line prints (no second read of the file).
        $at = if (Test-Path -LiteralPath $life) { (Get-Item -LiteralPath $life).LastWriteTimeUtc } else { $null }
        if ($null -ne $at -and $at -ge $Since.ToUniversalTime()) { $script:LifeSignAt = $at; return $true }
        if ($Job.State -in 'Completed', 'Failed', 'Stopped') {
            $at = if (Test-Path -LiteralPath $life) { (Get-Item -LiteralPath $life).LastWriteTimeUtc } else { $null }
            if ($null -ne $at -and $at -ge $Since.ToUniversalTime()) { $script:LifeSignAt = $at; return $true }
            return $false
        }
        $null = Wait-Job -Job $Job -Timeout 1   # fg-wait-ok: ends when the job ends or the life sign shows; the job is the bound
    }
}
# A resume state belongs to the build that wrote it (12-10: K05 resumed on 6c05e96 from a state the pin build 17fb4c6 wrote, with Pewter's story var
# at 0, and circled Pewter's Gym Guide). A round on another build does not resume from it: the file is marked void by name (<file>.void, as the
# states folder already does) and the leg plays from its start state.
# D-1148: the files of the play test itself. A resume written by another build is kept when the two builds differ in these files alone (a walker or
# state-maker fix: the game's own code is the same, so the state is still what the game makes); any other changed file of the game (`$script:GameFiles`) voids it, as before (12-10).
$script:PlaytestOnlyFiles = @(
    '^rust-prototype/src/story_smoke[^/]*\.rs$', '^rust-prototype/app-base/src/story_smoke[^/]*\.rs$',
    '^rust-prototype/src/(story_watch|state_maker|story_route|story_legs_static|route)\.rs$',
    '^rust-prototype/story-order-result\.json$', '^rust-prototype/playtest-[^/]*$', '^rust-prototype/tools/(test-)?playtest[^/]*\.ps1$'
)
# The files that can change what the game does (P02 slowness report, 12-17, fix 3): the ones the build stamp counts (build.rs PATHS: src, shaders, app,
# app-base, build.rs, Cargo.toml, Cargo.lock) and the game's real data under data/ (the made data files; a provenance file records where a file came
# from and changes nothing the game plays). A change in any other file (.gitattributes, a tool script, a document, a recipe) is not the game.
$script:GameFiles = @(
    '^rust-prototype/(src|shaders|app|app-base)/', '^rust-prototype/(build\.rs|Cargo\.toml|Cargo\.lock)$',
    '^rust-prototype/data/(?![^/]*provenance\.json$).+$'
)
function Test-PlaytestOnlyDiff([string]$From, [string]$To) {
    if (-not $From -or -not $To) { return $false }
    $oldErr = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $names = @(& git -C $Wt diff --name-only $From $To 2>$null)
        if ($LASTEXITCODE -ne 0) { return $false }
    } finally { $ErrorActionPreference = $oldErr }
    foreach ($n in $names) {
        $n = "$n".Trim()
        if (-not $n) { continue }
        # Only a file of the game itself can void a resume (and not one of the play test's own, listed above).
        if (-not (@($script:GameFiles | Where-Object { $n -match $_ }).Count)) { continue }
        if (-not (@($script:PlaytestOnlyFiles | Where-Object { $n -match $_ }).Count)) { return $false }
    }
    return $true
}
# The legs whose resume state this round's build would void (written by another build, and the two differ in a file of the game itself).
function Get-ForeignResumes($Table) {
    foreach ($r in @($Table.rows | Where-Object { $_.kind -eq 'leg' -and $_.state -eq 'partial' -and "$($_.resume_state)" -and (-not $Only -or $Only -contains $_.id) })) {
        if (-not "$($r.commit)") { throw "leg $($r.id) is partial with a resume state but its row names no build: cannot tell whether $($r.resume_state) is this build's" }
        if ("$($r.commit)" -eq $script:RoundStamp) { continue }
        if (Test-PlaytestOnlyDiff "$($r.commit)" "$($script:RoundStamp)") { continue }
        $r
    }
}
function Void-ForeignResumes {
    # Round 128 lost 11 minutes to a voided resume nobody saw: a round that would void one says so on its first line and STOPS (nothing is
    # changed), unless it was started with -StartFromEarlierState, which says the legs may play from their start states.
    if (-not $StartFromEarlierState) {
        $would = @(Get-ForeignResumes (Read-Table))
        if ($would.Count) {
            $list = (@($would | ForEach-Object { "$($_.id) (resume written by build $($_.commit))" }) -join ', ')
            $msg = "ROUND STOPPED: this round's build $($script:RoundStamp) would void the resume state of $list, and the leg would play from an earlier start state. Nothing was changed. Start the round with -StartFromEarlierState to play from the earlier state, or build the round on the build that wrote the resume."
            Say $msg
            throw $msg
        }
    }
    Use-Table {
        param($t)
        foreach ($r in @($t.rows | Where-Object { $_.kind -eq 'leg' -and $_.state -eq 'partial' -and "$($_.resume_state)" -and (-not $Only -or $Only -contains $_.id) })) {
            if (-not "$($r.commit)") { throw "leg $($r.id) is partial with a resume state but its row names no build: cannot tell whether $($r.resume_state) is this build's" }
            if ("$($r.commit)" -eq $script:RoundStamp) { continue }
            if (Test-PlaytestOnlyDiff "$($r.commit)" "$($script:RoundStamp)") {
                Say "round: leg $($r.id): resume state $($r.resume_state) was written by build $($r.commit), the round's build is $($script:RoundStamp): they differ in play-test files only, kept"
                continue
            }
            $from = "$($r.resume_state)"
            $voided = "its resume file $from was already gone"
            if (Test-Path -LiteralPath $from) {
                $void = "$from.void"
                if (Test-Path -LiteralPath $void) { $void = "$from.void-$($r.commit)" }
                Move-Item -LiteralPath $from -Destination $void
                $voided = "moved to $void"
            }
            Set-Prop $r 'resume_state' $null; Set-Prop $r 'resume_after' $null; Set-Prop $r 'resume_progress' $null
            Set-Prop $r 'state' 'not-run'
            Set-Prop $r 'note' "its resume state was written by build $($r.commit), not $($script:RoundStamp): void ($voided), plays from its start state"
            Say "round: leg $($r.id): resume state $from was written by build $($r.commit), the round's build is $($script:RoundStamp): void ($voided), the leg plays from its start state"
        }
    }
}
function Invoke-Round {
    $route = Get-Route
    Invoke-Init
    $script:ProbeRound = [bool]$Probe
    $script:RoundExe = $null
    try { $script:RoundExe = Get-ExePath } catch { }
    # Legs are played only with an exe and without -NoLegs: a round that plays none (only waiting proofs, which name their own folder or are given
    # one below) never reads the round's assets and is not refused for lacking them.
    $script:AssetsDir = if ($NoLegs -or -not $script:RoundExe) { "$Assets" } else { Get-AssetsDir }
    if (-not $script:RoundExe -and -not $NoLegs) { Say 'round: no -Exe given, so only waiting proofs (which carry their own build) are played' }
    if (-not $env:FR3D_PLAYTEST_STANDIN -and $script:RoundExe -and -not $NoLegs -and -not (Test-Path -LiteralPath (Join-Path $script:AssetsDir 'assets'))) { throw "the import is not at $($script:AssetsDir)\assets (give -Assets)" }
    $script:RoundStamp = if ($script:RoundExe -and -not $NoLegs) { Get-BuildStamp "$($script:RoundExe)" } else { '' }
    if ($script:RoundStamp) { Void-ForeignResumes }
    # Peek first: nothing to play is no reason to wait for the heavy slot.
    $peek = @(Select-Jobs (Read-Table) $route 2)
    if (-not $peek.Count) { Say 'round: nothing to play (no waiting proof, no leg with a start state that has not run)'; return }
    $hold = Enter-PcLock -Slot heavy -Job "playtest round ($(@($peek | ForEach-Object { $_.run_id }) -join ', '))"
    $started = @()
    try {
        $script:Picked = @()
        Use-Table {
            param($t)
            $script:Picked = @(Select-Jobs $t $route 2)
            foreach ($j in $script:Picked) {
                if ($j.kind -eq 'leg') { $r = Get-Row $t $j.leg; Set-Prop $r 'state' 'running'; Set-Prop $r 'owner_pid' $PID }
            }
        }
        $jobs = @($script:Picked)
        Say ("round: {0}" -f (@($jobs | ForEach-Object { "$($_.run_id) on $($_.commit)" }) -join ' and '))
        $refused = @()
        $i = 0
        foreach ($j in $jobs) {
            # One job's trouble is that job's own: it is refused with its reason and the others go on; the wait below is always reached.
            try {
                if (Test-Dirty "$($j.commit)") { $refused += [pscustomobject]@{ job = $j; why = "the build $($j.commit) has uncommitted changes; commit and build again" }; continue }
                # A waiting proof plays its own build (its exe, worktree and assets): that build is checked here, and a miss refuses this job only.
                $pm = @(Get-BuildMissesOnce ([pscustomobject]@{ exe = "$($j.exe)"; wt = "$($j.wt)"; assets = "$($j.assets)"; who = "$($j.run_id)'s build"; why = '' }))
                if ($pm.Count) { $refused += [pscustomobject]@{ job = $j; why = "preflight: $($pm -join '; ')" }; continue }
                if ($i -gt 0) {
                    # The first game holds its memory only once it lives: this job starts, and its free-memory check runs, after the first game's first
                    # life sign (no pause by the clock, no waiting preflight). The check refuses this job by name when the memory is not there.
                    $prev = $started[$started.Count - 1]
                    $seen = Wait-FirstLifeSign $prev.job "$($prev.spec.dir)" $prev.since
                    Say ("round: {0} {1}{2}; {3} starts now" -f $prev.spec.run_id, $(if ($seen) { 'showed its first life sign' } else { 'ended without a life sign' }), $(if ($seen) { ", the story-progress.json write time the gate compared: {0:HH:mm:ss.fff}" -f $script:LifeSignAt.ToLocalTime() } else { '' }), $j.run_id)
                    if ($hold.Owned -and -not $env:FR3D_PLAYTEST_STANDIN) { Assert-PcPreflight -Path $PT -WaitMinutes 0 }
                } elseif ($hold.Owned -and -not $env:FR3D_PLAYTEST_STANDIN) {
                    Assert-PcPreflight -Path $PT -Files @($j.exe, (Join-Path "$($j.assets)" 'assets'))
                }
                $timeout = if ($j.probe_seconds) { [int]$j.probe_seconds } else { $RunTimeout }
                $specObj = [ordered]@{
                    dir = $j.dir; build_dir = $j.build_dir; name = $j.name; mode = 'story-smoke'; no_result = $false; arguments = @('--story-smoke'); commit = $j.commit
                    runsmoke = $j.runsmoke; timeout = $timeout; exe = $j.exe; assets = $j.assets
                    standin = $(if ($env:FR3D_PLAYTEST_STANDIN) { $env:FR3D_PLAYTEST_STANDIN } else { $null }); env = (Get-JobEnv $j)
                }
                $specFile = Join-Path (Join-Path $PT '.tmp') ("spec-{0}.json" -f ($j.name))
                Save-Json $specFile $specObj 6
                $since = Get-Date
                $job = Start-Job -ScriptBlock { param($self, $spec) & $self -RunOne -Spec $spec } -ArgumentList $PSCommandPath, $specFile
                $started += [pscustomobject]@{ job = $job; spec = $j; since = $since }
                $i++
            } catch {
                $refused += [pscustomobject]@{ job = $j; why = "$($_.Exception.Message)" }
            }
        }
        if ($started.Count) {
            # No limit on the wait for the jobs: a job waits for a game slot and for the start gate as long as it takes (run-smoke.ps1), and the game's own run
            # is timed by run-smoke's -TimeoutSeconds ($timeout above) only from the moment it holds a slot and has started. A limit here counted the wait for a
            # slot as run time and could stop a job that had not started its game.
            $null = Wait-Job -Job @($started | ForEach-Object { $_.job })
            foreach ($s in $started) {
                $null = Receive-Job -Job $s.job -ErrorAction SilentlyContinue
                Remove-Job -Job $s.job -Force
            }
        }
        $skips = @()
        foreach ($rf in $refused) {
            $j = $rf.job
            $oc = [pscustomobject]@{ job = $j; env_fault = "$($rf.why)"; ending = $null; extras = @(); assets = @(); reached = @(); beats = @(); commit = $j.commit; leg_cut = $false; reached_end = $false; progress = $null; result = $null }
            Say (Apply-Run $oc).verdict
        }
        foreach ($s in $started) {
            $oc = Get-RunOutcome $s.spec
            $res = Apply-Run $oc
            Say $res.verdict
            if ($res.skip_leg) { $skips += [pscustomobject]@{ skip_leg = $res.skip_leg; skip_bug = $res.skip_bug; job = $s.spec } }
        }
        # After the games have ended (never more than two at once): the state a bug's leg would have given.
        foreach ($sk in $skips) { Invoke-SkipLeg $sk.skip_leg $sk.skip_bug $route $sk.job }
    } finally {
        Exit-PcLock $hold
        # A row still marked running by this runner (an error above) goes back.
        try { Use-Table { param($t); foreach ($r in @($t.rows)) { if ($r.state -eq 'running' -and [int]$r.owner_pid -eq $PID) { Set-Prop $r 'state' $(if ($r.resume_state) { 'partial' } else { 'not-run' }); Set-Prop $r 'owner_pid' 0 } } } } catch { }
    }
}

# ---------------------------------------------------------------- brief, take, prove, notes

function Get-MapFolder($Rec) {
    $label = ''
    if ($Rec.PSObject.Properties['signature'] -and "$($Rec.signature)" -match '^[a-z-]+\|[^|]*\|([^|]+)$') { $label = $Matches[1] }
    if ($label -match '^([A-Za-z0-9]+(?:_[A-Za-z0-9]+)*?)_(?:EventScript|OnTransition|OnLoad|OnResume|OnWarp|OnFrame|MapScripts|Text|Movement)') { return $Matches[1] }
    return ''
}
function Get-BriefText($Rec, [string]$Cls, [string]$LineText) {
    $L = New-Object System.Collections.ArrayList
    $cell = Get-CellText $Rec.cell
    $mapText = if ($Rec.map) { "map $($Rec.map) $cell" } else { 'map not known' }
    $beat = if ($Rec.beat) { $Rec.beat } else { '(no beat)' }
    $robot = [string]::Concat([char]0xD83E, [char]0xDD16)
    $first = "Fix $($Rec.id): $($Rec.kind) at ""$beat"" (leg $($Rec.leg)), $mapText."
    [void]$L.Add($first)
    [void]$L.Add('')
    [void]$L.Add("You are a $(if ($Cls -eq 'pc') { 'PC' } else { 'CODE-ONLY' }) builder for FireRed Reforged 3D (public repo navyas321/firered-reforged-3d). FB = $FB. Read FB\orch-tools\session-tools\BUILDER-RULES.md once first (identity, no ``git add -A``, .ps1 files ASCII only, never remove folders, no window on the owner's screen: long jobs via conhost --headless or the Bash tool's background, never Start-Process). Never state how long work takes. $(if ($Cls -eq 'pc') { 'You may play the leg yourself (below) under the heavy slot, one hold, one game, under 20 minutes.' } else { 'CODE-ONLY: you run nothing hidden; the planner proves your fix with playtest.ps1 -Prove.' })")
    [void]$L.Add('')
    [void]$L.Add('PIECE: one bug the play test found. The record is the whole fact base; the files beside it are copies, yours to read.')
    [void]$L.Add("- Record: $(Get-RecordPath $Rec.id)   (kind $($Rec.kind), signature $($Rec.signature), seen $($Rec.count) time(s), source $(if ($Rec.PSObject.Properties['source']) { $Rec.source } else { 'play' }))")
    $said = Get-Oneline ([string]$Rec.text) 600
    [void]$L.Add("What the game said: $said.")
    $tail = @($Rec.log_tail | Select-Object -Last 14)
    $tailText = if ($tail.Count) { (@($tail | ForEach-Object { Get-Oneline ([string]$_) 200 })) -join ' | ' } else { '(none: this fault was found by reading, not by play)' }
    [void]$L.Add("Last lines: $tailText.")
    [void]$L.Add("Picture: $(if ($Rec.picture) { $Rec.picture } else { '(none)' }).")
    $sb = if ($Rec.state_before) { "$($Rec.state_before)" } else { '(the leg starts from a NEW GAME)' }
    $sa = if ($Rec.state_at) { "$($Rec.state_at)" } else { '(the game could not save one)' }
    [void]$L.Add("The state to see it from: $sb (the fault's own: $sa).$(if ($Rec.start_made) { ' This start was MADE by the state-maker (a leg before it was skipped after its own bug), not played: say so in your pull request if it matters to the fix.' })")
    $seenText = (@($Rec.seen) | ForEach-Object { '{0} on {1}' -f $_.leg, $_.commit }) -join '; '
    [void]$L.Add("Build it was seen on: $($Rec.commit).   Seen: $seenText.")
    $mf = Get-MapFolder $Rec
    $scriptPath = if ($mf) { "reference/pokefirered/data/maps/$mf/scripts.inc" } else { 'reference/pokefirered/data/maps/<Map>/scripts.inc' }
    $reads = "Read first: FireRed's own script for this map ($scriptPath) and the game's code the script label runs through"
    [void]$L.Add("$reads (the decomp is at FB\src\rust-prototype\reference\pokefirered; the game's own parts first: grep the label and the map name in rust-prototype/src and rust-prototype/data). FireRed's code decides what the game should do.")
    [void]$L.Add('')
    [void]$L.Add('THE RULE: a fix is a rule for every case, never a patch for one. Name the cause in FireRed''s terms, then fix ONE function or table that every case goes through (not this map, not this script label). List in your pull request the other maps, scripts and trainers the same rule now covers. Change the game, not the smoke, unless the smoke pressed a key no player would. A counted fact is the game''s, never the importer''s.')
    [void]$L.Add('')
    [void]$L.Add("WORKTREE AND BRANCH: from the repository behind FB\orch-wt-release (never touch orch-wt-release itself): git worktree add FB\pt-$($Rec.id)-wt -b work/pt-$($Rec.id) origin/release/$LineText. Its remote is origin; every gh command carries --repo navyas321/firered-reforged-3d. Your own build folder: FB\pt-$($Rec.id)-run (seed it first, rule 12).")
    $reaches = if ($Rec.next_beat) { '"' + $Rec.next_beat + '"' } else { 'the end of the leg' }
    $mayRun = if ($Cls -eq 'pc') { 'You may run that command yourself once, on your final commit.' } else { 'You run nothing hidden.' }
    [void]$L.Add("PROOF: the same leg from the same saved state. Done = your pull request names $($Rec.id) and the planner's ``playtest.ps1 -Prove $($Rec.id) -Exe <your build>`` plays leg $($Rec.leg) from the state above and reaches $reaches with no fault of signature $($Rec.signature). $mayRun")
    [void]$L.Add("TEST: cargo check and the tests of the module you touch while you work; ONE test through the real path a player takes (the key, the menu, the A press), against FireRed's own line, beginning where the player begins. The whole test set is GitHub's.")
    [void]$L.Add("PULL REQUEST: into next/$LineText, a DRAFT first, titled ""Fix $($Rec.id): $($Rec.kind) at $beat"". Its text: the rule by number, the FireRed lines followed, what was run, what waits. It ends: $robot Generated with [Claude Code](https://claude.com/claude-code). Push, then a Fable reader reads it BEFORE any check round; answer the read, then read GitHub's check (gh pr checks <n> --repo navyas321/firered-reforged-3d).")
    [void]$L.Add('LAST REPLY: short. Branch and tip, pull request number, the check verdict, anything not done and why, any design question.')
    return ($L -join "`r`n")
}
function Get-RecordPath([string]$RecId) { $f = Find-Record $RecId; if ($f) { return $f.Path }; return '(not found)' }
function Get-LineName {
    if ($Line) { return $Line }
    $p = Join-Path $PT 'line.txt'
    if (Test-Path -LiteralPath $p) { return (Get-Content -LiteralPath $p -TotalCount 1).Trim() }
    return '0.18.0'
}
function Write-Brief($Found) {
    New-Item -ItemType Directory -Force -Path $BriefsDir | Out-Null
    $p = Join-Path $BriefsDir ("{0}.md" -f $Found.Rec.id)
    $text = Get-BriefText $Found.Rec $Class (Get-LineName)
    [IO.File]::WriteAllText($p, $text + "`r`n", (Get-Utf8))
    return $p
}
function Invoke-Brief {
    $list = @(Get-AllRecords | Where-Object { $_.Folder -eq 'open' -and (-not $Id -or $_.Rec.id -eq $Id) })
    if ($Id -and -not $list.Count) { $f = Find-Record $Id; if ($f) { $list = @($f) } else { throw "no record $Id" } }
    $order = @{}
    $i = 0
    foreach ($r in @((Read-Table).rows)) { $order[$r.id] = $i; $i++ }
    $list = @($list | Sort-Object @{ Expression = { if ($order.ContainsKey("$($_.Rec.leg)")) { $order["$($_.Rec.leg)"] } else { 100000 } } }, @{ Expression = { $_.Rec.id } })
    foreach ($f in $list) {
        $p = Write-Brief $f
        Say ("{0}  leg {1}  {2}  {3}" -f $f.Rec.id, $f.Rec.leg, $f.Rec.kind, $p)
    }
    if (-not $list.Count) { Say 'no open record' }
}
function Invoke-Take {
    if (-not $Id) { throw '-Take needs -Id' }
    $f = Find-Record $Id
    if (-not $f) { throw "no record $Id" }
    if ($f.Folder -ne 'open') { throw "$Id is in $($f.Folder), not open" }
    $p = Write-Brief $f
    Set-Prop $f.Rec 'taken_by' $By
    Set-Prop $f.Rec 'taken_at' (Get-NowIso)
    Save-Json $f.Path $f.Rec
    [void](Move-Record $f 'taken')
    Say "$Id handed out (taken): brief $p"
}
function Invoke-Release {
    if ($Leg -and -not $Id) {
        Use-Table { param($t); $r = Get-Row $t $Leg; if (-not $r) { throw "no row $Leg" }; Set-Prop $r 'state' $(if ($r.resume_state) { 'partial' } else { 'not-run' }); Set-Prop $r 'outside_count' 0; Set-Prop $r 'last_error' '' }
        Say "$Leg freed: it plays again in the next round"
        return
    }
    $f = Find-Record $Id
    if (-not $f -or $f.Folder -ne 'taken') { throw "$Id is not in taken" }
    [void](Move-Record $f 'open')
    Say "$Id back in open"
}
# -Rerun -Leg Kxx [-Reason text] (find playtest-rerun-verb, 12-09): a leg reached (or partial, bug, held) on an older build is played
# again: its row goes back to not-run with its start kept, its reached beats, resume point, bug and outside count cleared, and the
# change said in the row's note and playtest.log. Refused for a row that is running now.
function Invoke-Rerun {
    if (-not $Leg) { throw '-Rerun needs -Leg <leg or check id>' }
    $said = ''
    Use-Table {
        param($t)
        $r = Get-Row $t $Leg
        if (-not $r) { throw "no row $Leg" }
        if ($r.state -eq 'running') { throw "$Leg is running now; it can be set to play again once it ends" }
        $commit = "$($r.commit)"
        $was = "$($r.state) on $($commit.Substring(0, [Math]::Min(8, $commit.Length))), runs $($r.runs)"
        Set-Prop $r 'state' 'not-run'
        Set-Prop $r 'reached_beats' @()
        Set-Prop $r 'resume_state' $null
        Set-Prop $r 'resume_after' $null
        Set-Prop $r 'bug' $null
        Set-Prop $r 'owner_pid' 0
        Set-Prop $r 'outside_count' 0
        $why = if ($Reason) { ": $Reason" } else { '' }
        Set-Prop $r 'note' "set back to not-run $(Get-NowIso) (was $was)$why"
        $script:said = "$Leg set back to not-run (was $was)$why"
    }
    Say $script:said
}
# A leg or check that passes on a build closes the open records of the same leg or check that were filed on an OLDER build of the
# same line (the record's commit is an ancestor of the passing commit), naming the passing commit. A record that this very pass saw
# again (a seen row at the passing commit) is live and stays; so does one with no commit (found by reading) or one on another line.
function Close-OlderRecords([string]$LegId, [string]$PassCommit) {
    $pass = Get-CleanStamp "$PassCommit"
    if (-not $LegId -or -not $pass -or $pass -eq 'no-exe') { return }
    foreach ($h in @(Get-AllRecords | Where-Object { $_.Folder -eq 'open' -and "$($_.Rec.leg)" -eq $LegId })) {
        $rec = $h.Rec
        # The lost graphics device is no fault of the leg it was first seen on (it lands wherever the game was): a leg passing says nothing of it.
        if ("$($rec.kind)" -eq 'device-lost') { continue }
        $old = Get-CleanStamp "$($rec.commit)"
        if (-not $old -or $old -eq $pass) { continue }
        if (@($rec.seen | Where-Object { (Get-CleanStamp "$($_.commit)") -eq $pass }).Count) { continue }
        $oldErr = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try { $null = & git -C $Wt merge-base --is-ancestor $old $pass 2>&1; $isOlder = ($LASTEXITCODE -eq 0) } catch { $isOlder = $false } finally { $ErrorActionPreference = $oldErr }
        if (-not $isOlder) { continue }
        Set-Prop $rec 'closed_reason' "$LegId passed on the newer build $pass; this record was filed on the older build $old"
        Set-Prop $rec 'closed_at' (Get-NowIso)
        Save-Json $h.Path $rec
        [void](Move-Record $h 'closed')
        Say "$($rec.id) closed: $LegId passed on the newer build $pass (filed on $old)"
    }
}
function Invoke-Close {
    $f = Find-Record $Id
    if (-not $f) { throw "no record $Id" }
    Set-Prop $f.Rec 'closed_reason' $Reason
    Set-Prop $f.Rec 'closed_at' (Get-NowIso)
    Save-Json $f.Path $f.Rec
    [void](Move-Record $f 'closed')
    Say "$Id closed: $Reason"
}

# A check's record: the check is played again on the given build; no fault of that signature = fixed.
function Invoke-ProveCheck($Found, $Rr) {
    $rec = $Found.Rec
    $isTest = ("$(Pick $Rr.raw @('kind_of_run') 'smoke')" -in 'cargo-test', 'foot-slide', 'script-run')
    # A cargo-test check reads no assets; a foot-slide check plays no game but measures the made models in assets/models, so it names the folder too.
    $script:AssetsDir = if ($isTest -and "$(Pick $Rr.raw @('kind_of_run') 'smoke')" -ne 'foot-slide') { "$Assets" } else { Get-AssetsDir }
    $buildExe = if ($isTest) { '' } else { (Get-ExePath) }
    # No game: the commit it ran on is the worktree's own, clean (as -Check does); a dirty worktree decides nothing.
    $ranOn = ''
    if ($isTest) {
        try { $ranOn = Get-WorktreeCommit }
        catch { Say "PROVE $($rec.id): NOT DECIDED, $($_.Exception.Message); the record stays"; return }
    } else { $ranOn = Get-BuildStamp $buildExe }
    $build = [pscustomobject]@{ exe = $buildExe; assets = $script:AssetsDir; commit = $ranOn; runsmoke = (Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1') }
    $o = Invoke-OneCheck $Rr $build
    # The check did not run to its end: nothing is proved either way, and the record stays as it is.
    if ($o.lost) { Say "PROVE $($rec.id): NOT DECIDED, the graphics device was lost ($($o.record)); the record stays"; return }
    if ($o.env_fault) { Say "PROVE $($rec.id): NOT DECIDED, $($o.verdict)"; return }
    $again = @("$($o.record)" -split ',') -contains "$($rec.id)"
    if ($again) { Say "PROVE $($rec.id): NOT FIXED, the same signature came back; a seen row was added"; return }
    # A check that failed with another fault has not shown this one gone (its first failure may stop it before this one's point).
    if (-not $o.passed) { Say "PROVE $($rec.id): NOT FIXED, the check failed with another fault: $($o.verdict)"; return }
    $fix = [ordered]@{ pr = $Pr; commit = $build.commit; run_dir = (Join-Path (Join-Path $RunsDir $build.commit.Substring(0, [Math]::Min(12, $build.commit.Length))) "check-$($Rr.id)"); at = (Get-NowIso); run = "check-$($Rr.id)" }
    Set-Prop $rec 'fix' ([pscustomobject]$fix); Save-Json $Found.Path $rec; [void](Move-Record $Found 'fixed')
    Use-Table { param($t); $r = Get-Row $t "$($Rr.id)"; if ($r -and $r.state -eq 'bug' -and $r.bug -eq "$($rec.id)") { Set-Prop $r 'state' $(if ($o.passed) { $(if ("$(Pick $Rr.raw @('owed') '')") { 'owes' } else { 'reached' }) } else { 'bug' }); if ($o.passed) { Set-Prop $r 'bug' $null } else { Set-Prop $r 'bug' "$($o.record)" } } }
    Say "PROVE $($rec.id): FIXED, $($o.verdict)"
}
function Invoke-Prove {
    if (-not $Id) { throw '-Prove needs -Id' }
    $f = Find-Record $Id
    if (-not $f) { throw "no record $Id" }
    if ($f.Folder -notin 'open', 'taken') { throw "$Id is in $($f.Folder); a proof is for an open or taken record" }
    $routeNow = Get-Route
    $checkRow = $routeNow | Where-Object { $_.id -eq "$($f.Rec.leg)" -and $_.kind -eq 'check' } | Select-Object -First 1
    if ($checkRow) { Invoke-ProveCheck $f $checkRow; return }
    New-Item -ItemType Directory -Force -Path $WaitingDir | Out-Null
    $exePath = Get-ExePath
    if (-not $WithLegs) { $script:NoLegs = $true }
    $w = [ordered]@{ id = $Id; exe = $exePath; wt = $Wt; assets = $(if ($Assets) { $Assets } else { '' }); pr = $Pr; queued = (Get-NowIso); resume_state = ''; resume_after = ''; reached_seen = @() }
    Save-Json (Join-Path $WaitingDir "$Id.json") $w 4
    Say "$Id waits for a place in the next hold (waiting\$Id.json)"
    if ($Queue) { return }
    Invoke-Round
}
function Get-StateText($Row) {
    switch ($Row.state) {
        'reached' { return "reached ($(if ($Row.end_made -or $Row.start_made) { 'made start' } else { 'real start' }))" }
        'bug' { return "bug $($Row.bug) ($(if ($Row.start_made) { 'made start' } else { 'real start' }))" }
        'running' { return 'running' }
        'partial' { return 'playing (cut by the clock, plays on)' }
        'skipped-over' { return 'skipped over' }
        'not-written' { return 'not written: the check has no smoke yet' }
        'owes' { return "ran, still owes part of its item ($($Row.note))" }
        'held' { return 'HELD (a fault outside the game, twice)' }
        'lost' { return "NOT A RESULT (the graphics device was lost, $($Row.bug))" }
        default { return 'not run' }
    }
}
function Invoke-Notes {
    $t = Read-Table
    $recs = @(Get-AllRecords)
    $order = @{}
    $i = 0
    foreach ($r in @($t.rows)) { $order[$r.id] = $i; $i++ }
    $recs = @($recs | Sort-Object @{ Expression = { if ($order.ContainsKey("$($_.Rec.leg)")) { $order["$($_.Rec.leg)"] } else { 100000 } } }, @{ Expression = { $_.Rec.id } })
    $L = New-Object System.Collections.ArrayList
    [void]$L.Add('### The play test: bugs as they stand')
    [void]$L.Add('')
    if ($recs.Count) {
        [void]$L.Add('| Id | Kind | Leg or check | What the game said | State |')
        [void]$L.Add('|---|---|---|---|---|')
        foreach ($r in $recs) {
            $state = switch ($r.Folder) { 'fixed' { 'fixed' } 'closed' { 'closed' } 'taken' { 'open (being fixed)' } default { 'open' } }
            $said = (Get-Oneline "$($r.Rec.text)" 140) -replace '\|', '/'
            [void]$L.Add("| $($r.Rec.id) | $($r.Rec.kind) | $($r.Rec.leg) | $said | $state |")
        }
    } else { [void]$L.Add('No bug has been recorded.') }
    [void]$L.Add('')
    $legs = @($t.rows | Where-Object { $_.kind -eq 'leg' })
    $checks = @($t.rows | Where-Object { $_.kind -eq 'check' })
    [void]$L.Add("### The play test: $($legs.Count) legs and $($checks.Count) checks")
    [void]$L.Add('')
    [void]$L.Add('| Row | Ends at | Result |')
    [void]$L.Add('|---|---|---|')
    foreach ($r in @($t.rows)) { [void]$L.Add("| $($r.id) | $(($r.end) -replace '\|', '/') | $(Get-StateText $r) |") }
    $reached = @($t.rows | Where-Object { $_.state -eq 'reached' }).Count
    $bugs = @($t.rows | Where-Object { $_.state -eq 'bug' }).Count
    $unrun = @($t.rows | Where-Object { $_.state -in 'not-run', 'running', 'partial', 'owes', 'not-written' }).Count
    $lostRows = @($t.rows | Where-Object { $_.state -eq 'lost' }).Count
    [void]$L.Add('')
    [void]$L.Add("$reached reached, $bugs ending in a bug, $unrun not yet run, playing, or a check that ran but still owes part of its item, $lostRows not a result (the graphics device was lost), of $(@($t.rows).Count).")
    $text = $L -join "`r`n"
    if ($Out) { [IO.File]::WriteAllText($Out, $text + "`r`n", (Get-Utf8)); Say "notes written: $Out" } else { Write-Output $text }
}
# A record's cause as one line with nothing of this PC in it: run-smoke's notes on the machine ("[free commit at its end: N GB]",
# "(kept: *.failed-x.* in <folder>)") are left out and every path that is left is cut to its last part.
function Get-PublicCause([string]$Text) {
    $t = Get-Plain $Text
    $t = $t -replace '\s*\[free commit at its end: [^\]]*\]', ''
    $t = $t -replace '(?s)\s*\(kept: .*$', ''   # the note is the end of the cause (run-smoke's throw ends with it); a cause cut short inside it loses the rest too
    $t = [regex]::Replace($t, '(?i)(?<![\w/\\])(?:[a-z]:[\\/]|\\\\[^\\\s]+\\|/[a-z]/)[^\s"''<>|;,()\[\]]*', {
        param($m)
        $parts = @($m.Value -split '[\\/]' | Where-Object { $_ -ne '' })
        if ($parts.Count -gt 0) { return $parts[$parts.Count - 1] }
        return ''
    })
    return (Get-Oneline $t 160)
}
function Find-RecordAnywhere([string]$RecId) {
    $f = Find-Record $RecId
    if ($f) { return $f }
    $p = Join-Path (Join-Path $QueueDir 'folded') "$RecId.json"
    if (Test-Path -LiteralPath $p) { return [pscustomobject]@{ Folder = 'folded'; Path = $p; Rec = (Read-Json $p) } }
    return $null
}
function Get-PublicDate($At) {
    if ($null -eq $At -or "$At" -eq '') { return $null }
    if ($At -is [datetime]) { return $At.ToUniversalTime().ToString('yyyy-MM-dd') }
    return ([DateTime]::Parse("$At", [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AdjustToUniversal -bor [Globalization.DateTimeStyles]::AssumeUniversal)).ToString('yyyy-MM-dd')
}
$RouteAt = @{}
function Get-RouteAt([string]$Commit) {
    if (-not $RouteAt.ContainsKey($Commit)) {
        $keep = [Console]::OutputEncoding
        [Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
        try { $text = (& git -C $Wt show "${Commit}:rust-prototype/playtest-route.json" | Out-String); $ok = ($LASTEXITCODE -eq 0) }
        finally { [Console]::OutputEncoding = $keep }
        if (-not $ok) { throw "-Publish: the route at $Commit cannot be read (git show in $Wt)" }
        $RouteAt[$Commit] = (ConvertFrom-Json $text)
    }
    return $RouteAt[$Commit]
}
function Invoke-Publish {
    $t = Read-Table
    if (@($t.rows).Count -eq 0) { throw "-Publish: the table has no rows ($(Get-TablePath)); run -Init first" }
    $rows = New-Object System.Collections.ArrayList
    foreach ($r in @($t.rows)) {
        $state = switch ("$($r.state)") { 'reached' { 'reached' } 'bug' { 'bug' } 'owes' { 'owes' } default { 'not-run' } }
        $o = [ordered]@{ id = "$($r.id)"; kind = "$($r.kind)"; state = $state }
        $commit = "$($r.commit)"
        # A check that runs no game (the whole test set, `no-exe`, kind check) names no build: its result (reached, what it owes, the bug it found) is
        # published with the day it ran and no commit; there is no executable it was run on to name.
        $noBuild = ($state -ne 'not-run' -and $r.kind -eq 'check' -and $commit -eq 'no-exe')
        if ($state -eq 'not-run') {
            # A row with no result carries no run facts.
            $o['commit'] = $null
            $o['date'] = $null
        } elseif ($noBuild) {
            $o['commit'] = $null
            $o['date'] = Get-PublicDate $r.at
        } else {
            if ($commit -notmatch '^[0-9a-f]{40}$') { throw "-Publish: row $($r.id) is $state and names no commit ($commit)" }
            if ($r.kind -eq 'leg') { $o['made_start'] = [bool]($r.start_made -or ($state -eq 'reached' -and $r.end_made)) }
            $o['commit'] = $commit
            $o['date'] = Get-PublicDate $r.at
            if ($null -eq $o['date']) { throw "-Publish: row $($r.id) is $state and names no day it was run" }
            if ($r.kind -eq 'leg') {
                # The leg's proofs as they were run: the route at the row's commit. A leg stays reached when the route's proofs for it change after
                # its run (D-1033); -Init then names the change in `proof_older_than`, which is published beside them.
                $ran = @((Get-RouteAt $commit).legs | Where-Object { "$($_.id)" -eq "$($r.id)" })
                if ($ran.Count -ne 1) { throw "-Publish: leg $($r.id) is not in the route at its commit $commit" }
                $o['proofs'] = @($ran[0].proofs)
                if ($r.PSObject.Properties['proof_older_than'] -and "$($r.proof_older_than)") { $o['proof_older_than'] = "$($r.proof_older_than)" }
            }
        }
        if ($state -eq 'bug') {
            $found = Find-RecordAnywhere "$($r.bug)"
            if (-not $found -or -not $found.Rec) { throw "-Publish: row $($r.id) ends in bug $($r.bug), and that record is in no folder of $QueueDir" }
            $o['bug'] = "$($found.Rec.id)"
            $o['cause'] = Get-PublicCause "$($found.Rec.text)"
        }
        if ($state -eq 'owes') { $o['owes'] = Get-PublicCause "$($r.note)" }
        [void]$rows.Add([pscustomobject]$o)
    }
    $doc = [ordered]@{
        about = 'The automatic play test (tools/playtest.ps1, design/PLAYTEST-0.18.0.md): each leg and check of its table, as it stands. Written by playtest.ps1 -Publish; read by tests/readme_facts.rs.'
        published = (Get-Date).ToUniversalTime().ToString('yyyy-MM-dd')
        rows = $rows.ToArray()
    }
    $dest = if ($Out) { $Out } else { Join-Path $Wt 'rust-prototype\playtest-results.json' }
    Save-Json $dest ([pscustomobject]$doc)
    $n = @($rows | Where-Object { $_.state -eq 'reached' }).Count
    Say "published: $n of $($rows.Count) rows reached -> $dest"
}
function Invoke-Status {
    $t = Read-Table
    foreach ($r in @($t.rows)) { Write-Output ("{0,-5} {1,-7} {2,-34} runs {3}  {4}" -f $r.id, $r.kind, (Get-StateText $r), $r.runs, $r.note) }
    foreach ($f in $Folders) {
        $d = Join-Path $QueueDir $f
        $n = if (Test-Path -LiteralPath $d) { @(Get-ChildItem -LiteralPath $d -Filter 'BUG-*.json' -File).Count } else { 0 }
        Write-Output ("queue {0}: {1}" -f $f, $n)
    }
}
function Invoke-Seed {
    if (-not $Leg -or -not $State) { throw '-Seed needs -Leg and -State' }
    $route = Get-Route
    Invoke-Init
    $rr = $route | Where-Object { $_.id -eq $Leg } | Select-Object -First 1
    if (-not $rr) { throw "no leg $Leg in the route" }
    New-Item -ItemType Directory -Force -Path $StatesDir | Out-Null
    $dest = Join-Path $StatesDir "seed-$Leg.json"
    Copy-Item -LiteralPath $State -Destination $dest -Force
    $side = @("$State.made.json", ([IO.Path]::ChangeExtension($State, $null).TrimEnd('.') + '.made.json')) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if ($side) { Copy-Item -LiteralPath $side -Destination "$dest.made.json" -Force }
    $isMade = [bool]($Made -or $side)
    $afterBeat = if ($After) { $After } else { Get-ChainAfter $route $Leg }
    if (-not $afterBeat) { $afterBeat = "$($rr.after)" }
    Use-Table {
        param($t)
        $r = Get-Row $t $Leg
        Set-Prop $r 'start_state' $dest; Set-Prop $r 'start_after' $afterBeat; Set-Prop $r 'start_made' $isMade
        if ($r.state -in 'skipped-over', 'held', 'lost') { Set-Prop $r 'state' 'not-run'; Set-Prop $r 'outside_count' 0 }
    }
    Say "seed $Leg : $dest after ""$afterBeat"" ($(if ($isMade) { 'made' } else { 'real' }))"
}
# Makes the route file's seeds (one for every leg from K03 on) over a new game and puts each in its leg's start. A leg that is reached, or
# whose start is a real one (the end state of the leg before it, start_made false), keeps it: a made start never replaces a real one.
function Invoke-SeedsCommand {
    $route = Get-Route
    Invoke-Init
    $json = Get-Content -Raw -LiteralPath (Get-RoutePath) | ConvertFrom-Json
    $ids = @(); if ($json.PSObject.Properties['seeds']) { $ids = @($json.seeds | ForEach-Object { "$($_.id)" }) }
    if ($Only) { $ids = @($ids | Where-Object { $Only -contains $_ }) }
    if (-not $ids.Count) { Say 'seeds: the route file has no seeds'; return }
    $script:AssetsDir = Get-AssetsDir
    $buildExe = Get-ExePath
    $build = [pscustomobject]@{ exe = $buildExe; assets = $script:AssetsDir; commit = (Get-BuildStamp $buildExe); runsmoke = (Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1') }
    New-Item -ItemType Directory -Force -Path $StatesDir | Out-Null
    $hold = Enter-PcLock -Slot heavy -Job "playtest seeds"
    try {
        foreach ($sid in $ids) {
            $rr = $route | Where-Object { $_.id -eq $sid } | Select-Object -First 1
            if (-not $rr) { Say "seed ${sid}: no leg of that id in the route; not made"; continue }
            $row = @((Read-Table).rows | Where-Object { $_.id -eq $sid })
            if ($row.Count -and ($row[0].state -eq 'reached' -or ($row[0].start_state -and -not $row[0].start_made))) {
                Say "seed ${sid}: not made, the leg keeps its $(if ($row[0].state -eq 'reached') { 'reached state' } else { 'real start ' + $row[0].start_state })"
                continue
            }
            $out = Join-Path $StatesDir "seed-$sid.json"
            $why = Invoke-StateMaker '' $sid $out "seed-$sid" $build
            if ($why) { Say "seed ${sid}: $why"; continue }
            $afterBeat = Get-ChainAfter $route $sid
            if (-not $afterBeat) { $afterBeat = "$($rr.after)" }
            Use-Table {
                param($t)
                $r = Get-Row $t $sid
                if (-not $r) { return }
                Set-Prop $r 'start_state' $out; Set-Prop $r 'start_after' $afterBeat; Set-Prop $r 'start_made' $true
                if ($r.state -in 'skipped-over', 'held', 'lost') { Set-Prop $r 'state' 'not-run'; Set-Prop $r 'outside_count' 0 }
            }
            Say "seed ${sid}: made $out after ""$afterBeat"" (made)"
        }
    } finally { Exit-PcLock $hold }
}
# Every map reachable from the map data: the bedroom, the places FLY and a whiteout reach, and the ferry's ports, then every map a warp or a
# connection of one of them leads into (nothing is listed by hand). The same rule as the tour smoke's own.
function Get-ReachableMaps {
    # The map list of the GAME UNDER TEST: the data folder the build was made with (FR3D_GAME_DATA), not the checked-in data\world.json, which holds the maps
    # of an older import (396 of the 412 the game reaches on 12-08: the tour cut its batches from one list and the game from the other, so every batch
    # after the first that differed was 'another list of maps than the plan' and made no result).
    # With a game data folder named, its world.json is the list and nothing else: missing or unreadable stops here and names the file (no quiet
    # read of the checked-in one). Without one (a dev checkout that runs on its own data folder) the checked-in data\world.json is the game's list.
    if ($env:FR3D_GAME_DATA) {
        $file = Join-Path $env:FR3D_GAME_DATA 'world.json'
        $world = Read-Json $file
        if (-not $world) { throw "the map list of the game under test is missing or unreadable: $file" }
    } else {
        $file = Join-Path $Wt 'rust-prototype\data\world.json'
        $world = Read-Json $file
        if (-not $world) { throw "the map data is missing or unreadable: $file" }
    }
    return Get-TourMapsOf $world
}
# One contact sheet of a map's five pictures (n, e, s, w, top) and its name: three columns, two rows (the sixth tile names the map).
function New-TourSheet([string]$Dir, [string]$MapName, [string]$Out) {
    $views = 'n', 'e', 's', 'w', 'top'
    $files = @($views | ForEach-Object { Join-Path $Dir "tour-$MapName-$_.png" })
    if (@($files | Where-Object { -not (Test-Path -LiteralPath $_) }).Count) { return $false }
    Add-Type -AssemblyName System.Drawing
    $tw = 640; $th = 360
    $bmp = New-Object System.Drawing.Bitmap (3 * $tw), (2 * $th)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Black)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $font = New-Object System.Drawing.Font 'Consolas', 14
    $big = New-Object System.Drawing.Font 'Consolas', 28
    for ($i = 0; $i -lt 5; $i++) {
        $x = ($i % 3) * $tw; $y = [Math]::Floor($i / 3) * $th
        $img = $null
        try { $img = [System.Drawing.Image]::FromFile($files[$i]); $g.DrawImage($img, $x, $y, $tw, $th) } catch { } finally { if ($img) { $img.Dispose() } }
        $g.DrawString("$MapName $($views[$i])", $font, [System.Drawing.Brushes]::Yellow, $x + 6, $y + 4)
    }
    $g.DrawString($MapName, $big, [System.Drawing.Brushes]::White, 2 * $tw + 20, $th + 150)
    New-Item -ItemType Directory -Force -Path (Split-Path $Out -Parent) | Out-Null
    $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Jpeg)
    $g.Dispose(); $bmp.Dispose()
    return $true
}
# Nothing an earlier run in a reused run folder left is read as the next run's: before each run its logs (and any other named files) go aside,
# kept under another name, not deleted. A run refused before the game starts writes none, so without this its lost device, its "placed: <map>"
# line or its end would be the earlier run's (review of #754: the census and warp captures reuse one folder per build).
function Move-OldRunLogs([string]$Dir, [string[]]$Files) {
    if (-not (Test-Path -LiteralPath $Dir)) { return }
    $oldStamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    foreach ($f in $Files) {
        $old = Join-Path $Dir $f
        if (Test-Path -LiteralPath $old) { Move-Item -LiteralPath $old -Destination (Join-Path $Dir ([IO.Path]::GetFileNameWithoutExtension($f) + ".before-$oldStamp" + [IO.Path]::GetExtension($f))) -Force }
    }
}
# The last place the game named in its log before it ended ("ride-smoke placed: <map>"): the place a stuck run was in.
function Get-LastPlaced([string]$Dir) {
    $log = Join-Path $Dir 'ride-smoke.log'
    if (-not (Test-Path -LiteralPath $log)) { return '' }
    $m = @(Select-String -LiteralPath $log -Pattern '^ride-smoke placed: (\S+)' | Select-Object -Last 1)
    if ($m.Count) { return $m[0].Matches[0].Groups[1].Value }
    return ''
}
# A capture run (a tour batch, the census and warp captures) whose game lost its graphics device: the device-lost record with its numbers, at
# the place the game last named. Returns the record and the place, or $null when the run's logs hold no loss. One path for all of them, so the
# tour batch's test (tools/test-playtest.ps1) runs the one the census and warp captures take.
function Add-CaptureLostFault([string]$Dir, [string]$Leg, $Ctx) {
    $lost = @(Get-DeviceLost $Dir)
    if (-not $lost.Count) { return $null }
    $at = Get-LastPlaced $Dir
    $r = Add-Fault (New-LostFault $Dir $lost $at $null $Leg '' '') $Ctx
    return [pscustomobject]@{ record = $r; at = $at; lost = $lost }
}
# A run that ended with no list (the clock, a death) files the place it was in, so one stuck map is a record and not a silent loss. Its caller
# has looked for a lost graphics device first (Add-CaptureLostFault): a loss is never a stuck place.
function Add-StuckPlaceFault([string]$Dir, [string]$Why, $Ctx) {
    $at = Get-LastPlaced $Dir
    if (-not $at) { return '' }
    $f = [pscustomobject]@{ kind = 'look'; signature = "look|tour|$at|stuck"; beat = ''; act = ''; map = $at; cell = $null
        text = "The run ended while the game was at $at (the last place it named): its scenery did not report loaded, or the game died there. $(Get-Oneline $Why 200)"
        log_tail = @(); picture = ''; state_at = $null }
    [void](Add-Fault $f $Ctx)
    return $at
}
# The end of a census or warp capture run that failed: a lost graphics device is the device-lost record and is said as no result; any
# other end files the place the game was stuck in (Add-StuckPlaceFault).
function Add-CaptureEndFault([string]$Dir, [string]$Why, $Ctx, [string]$What) {
    $gone = Add-CaptureLostFault $Dir '' $Ctx
    if ($gone) { Say "${What}: NOT A RESULT, the graphics device was lost ($($gone.record.id), device-lost|gpu, open) at $(if ($gone.at) { $gone.at } else { 'no place named' })"; return }
    $stuck = Add-StuckPlaceFault $Dir $Why $Ctx
    if ($stuck) { Say "${What}: stuck at $stuck (filed)" }
}
function Get-TourPlanDir([string]$Stamp) { Join-Path (Join-Path $PT 'tour') (Get-StampFolder $Stamp) }
# The tour: make the plan (or read the one that is there), then make the batches that have no result, each in its own process.
function Invoke-TourCommand {
    Invoke-Init
    $script:AssetsDir = Get-AssetsDir
    $exe = Get-ExePath
    $stamp = Get-BuildStamp $exe
    $planDir = Get-TourPlanDir $stamp
    # -TourMaps route2,route3: only those maps, one batch each at its index in the game's own list (New-TourPlanOf), in a plan folder of its own
    # beside the whole tour's, which keeps its results.
    if ($script:TourMapsGiven) {
        $TourMaps = @($TourMaps | ForEach-Object { "$_" -split '[,;\s]+' } | Where-Object { $_ })
        if (-not $TourMaps.Count) { throw '-TourMaps names no map' }
        $planDir = $planDir + '-maps-' + ((@($TourMaps) | Sort-Object) -join '+')
    }
    $tourDir = Join-Path $MediaDir 'tour'
    New-Item -ItemType Directory -Force -Path $tourDir | Out-Null
    $reachable = @(Get-ReachableMaps)
    if ($TourMaps) {
        $plan = New-TourPlanOf $planDir $reachable $TourMaps $stamp
        Say "tour: -TourMaps $(@($plan.batches | ForEach-Object { "$($_.maps[0])@$($_.from)" }) -join ', ') of the $($reachable.Count) maps the game reaches"
        $reachable = @($plan.batches | ForEach-Object { "$($_.maps[0])" })
    } else {
        $plan = New-TourPlan $planDir $reachable $TourBatch $stamp
    }
    $todo = @(Get-MissingTourBatches $planDir $plan)
    Say "tour: $($reachable.Count) maps to picture; plan $($plan.plan_id) holds $(@($plan.batches).Count) batches of $($plan.batch_size); $(@($plan.batches).Count - $todo.Count) have a result, $($todo.Count) to make"
    $self = $PSCommandPath
    # A tour that ends says why (it stopped at batch 13 of 33 on 12-07 and said nothing: the line's 20-minute job limit of that day killed the process,
    # and nothing wrote a line). The line below is written however this function is left; a kill of the whole process leaves "tour: started" with no
    # "tour: ended" after it, which is itself the sign.
    Say "tour: started (pid $PID, $(@($todo).Count) batches to make)"
    # No lock held across the tour: each batch's run-smoke takes the heavy slot itself and gives it back, so other jobs run between batches.
    $left = @(Invoke-TourBatches $planDir $plan {
        param($b)
        Say "tour: making $($b.name) ($(@($b.maps).Count) maps from #$($b.from))"
        $job = Start-Job -ScriptBlock { param($self, $exe, $assets, $wt, $planDir, $n) & $self -TourBatchRun -Exe $exe -Assets $assets -Wt $wt -PlanDir $planDir -BatchNo $n } -ArgumentList $self, $exe, $script:AssetsDir, $Wt, $planDir, $b.n
        [void](Wait-Job $job)
        Receive-Job $job -ErrorAction Continue | ForEach-Object { Write-Host $_ }
        Remove-Job $job -Force
        return $null
    })
    # Coverage is this build's own: every result of this plan is read, and a map is covered only when a result of this plan says it was pictured.
    $pictured = New-Object System.Collections.Generic.HashSet[string]
    # The maps of a batch whose game lost its graphics device: not a result (lead 12-08). The batch's result names the device-lost record; no map
    # record is filed for its maps, they are not counted as pictured, and the batch is not made again by itself.
    $lostMaps = New-Object System.Collections.Generic.HashSet[string]
    $lostBatches = @()
    $ctx = @{ leg = 'tour'; commit = $stamp; run_dir = ''; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'tour' }
    $bad = @()
    foreach ($b in @($plan.batches)) {
        $rf = Get-TourResultPath $planDir $b
        if (-not (Test-Path -LiteralPath $rf)) { continue }
        $r = Read-Json $rf
        if (-not $r -or "$($r.plan_id)" -ne "$($plan.plan_id)") { continue }
        foreach ($m in @($r.pictured)) { [void]$pictured.Add("$m") }
        if ("$($r.device_lost)") {
            foreach ($m in @($b.maps)) { [void]$lostMaps.Add("$m") }
            $lostBatches += "$($b.name) ($($r.device_lost); its result $rf)"
            continue
        }
        $failed = @($r.failed | Where-Object { $_ })
        if ($r.game_passed -ne $true -or $failed.Count) {
            $bad += "$($b.name) ($(if ($failed.Count) { "$($failed.Count) map(s) failed: " + ((@($failed | ForEach-Object { "$($_.map)" })) -join ', ') } else { "the game said: $($r.game_message)" }))"
            foreach ($x in $failed) {
                $f = [pscustomobject]@{ kind = 'look'; signature = "look|tour|$($x.map)|failed"; beat = ''; act = ''; map = "$($x.map)"; cell = $null
                    text = "The map tour could not picture $($x.map): $($x.why)"; log_tail = @(); picture = ''; state_at = $null }
                [void](Add-Fault $f $ctx)
            }
            if (-not $failed.Count) {
                $f = [pscustomobject]@{ kind = 'look'; signature = "look|tour|$($b.name)|game-failed"; beat = ''; act = ''; map = ''; cell = $null
                    text = "The tour's batch $($b.name) ended its list but the game's own checks failed: $($r.game_message)"; log_tail = @(); picture = ''; state_at = $null }
                [void](Add-Fault $f $ctx)
            }
        }
    }
    $missing = @($reachable | Where-Object { -not $pictured.Contains("$_") -and -not $lostMaps.Contains("$_") })
    $seenMaps = @($reachable | Where-Object { $pictured.Contains("$_") })
    $lostOnly = @($reachable | Where-Object { $lostMaps.Contains("$_") -and -not $pictured.Contains("$_") })
    if ($lostBatches.Count) { Say "tour: $($lostBatches.Count) batch(es) NOT A RESULT, the graphics device was lost: $($lostBatches -join '; '); $($lostOnly.Count) reachable map(s) of theirs have no picture and are not counted; removing a batch's result hands it in again" }
    if ($bad.Count) { Say "tour: $($bad.Count) batch(es) ended with a failure: $($bad -join '; ')" }
    Say "tour coverage: $($seenMaps.Count) / $($reachable.Count) reachable maps pictured in this build's results; $($left.Count) of $(@($plan.batches).Count) batches have no result$(if ($lostBatches.Count) { '; NOT CLEAN: ' + $lostBatches.Count + ' batch(es) not a result' })$(if ($bad.Count) { '; NOT CLEAN: ' + $bad.Count + ' batch(es) failed' })"
    # A map is a fault only when every batch has had its say; with batches still missing the tour is not finished, and starting it again makes them.
    if ($left.Count) {
        Say "tour: NOT FINISHED, no result yet for: $((@($left | ForEach-Object { $_.name })) -join ', '); start -Tour again to make only those; no no-sheet record is filed"
        return
    }
    foreach ($m in $missing) {
        $f = [pscustomobject]@{ kind = 'look'; signature = "look|tour|$m|no-sheet"; beat = ''; act = ''; map = $m; cell = $null
            text = "The map tour got no picture of $m (it is reachable from the map data) in any result of this build: the map did not load. A missing map is a fault."
            log_tail = @(); picture = ''; state_at = $null }
        $c = @{} + $ctx; $c.source = 'tour'
        [void](Add-Fault $f $c)
        if ($missing.IndexOf($m) -lt 25) { Say "  no sheet: $m" }
    }
    Say "tour: ended, every batch has had its say; $($missing.Count) maps have no sheet"
}
# One batch, in its own process (started by Invoke-TourCommand): the game's tour of the batch's maps, the sheets, the warp-marker
# faults; the batch's result is written LAST, whole, and only when the game itself ended its list (it wrote tour-result.json).
function Invoke-TourBatchChild {
    $plan = Read-Json (Join-Path $PlanDir 'plan.json')
    $b = @($plan.batches) | Where-Object { [int]$_.n -eq $BatchNo } | Select-Object -First 1
    if (-not $b) { throw "tour: no batch $BatchNo in $PlanDir\plan.json" }
    # Two -Tour starts at once: a batch that already has its result is not made again.
    if (-not @(Get-MissingTourBatches $PlanDir $plan | Where-Object { [int]$_.n -eq $BatchNo }).Count) { Say "tour $($b.name): it has a result already; nothing to do"; return }
    $script:AssetsDir = Get-AssetsDir
    $exe = Get-ExePath
    $stamp = Get-BuildStamp $exe
    $rs = Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1'
    $buildDir = Join-Path $RunsDir $stamp.Substring(0, [Math]::Min(12, $stamp.Length))
    $tourDir = Join-Path $MediaDir 'tour'
    $dir = Join-Path $buildDir "$($b.name)"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    # Nothing an earlier try of this batch left is read as this run's: the game's list file and its pictures go first.
    Remove-Item -LiteralPath (Join-Path $dir 'tour-result.json') -Force -ErrorAction SilentlyContinue
    # A fresh log for every start of the batch: a run refused before the game starts must not be read through an earlier try's "placed: <map>" line
    # (Get-LastPlaced would file that map as stuck).
    Move-OldRunLogs $dir @('ride-smoke.log', 'ride-smoke-errors.log', 'ride-smoke-result.json')
    Get-ChildItem -LiteralPath $dir -Filter 'tour-*.png' -File -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    $message = ''
    $env:FR3D_RIDE_SMOKE = 'tourall'; $env:FR3D_TOUR_FROM = "$($b.from)"; $env:FR3D_TOUR_COUNT = "$($plan.batch_size)"
    try {
        if ($env:FR3D_PLAYTEST_STANDIN) {
            # The test's stand-in for the game (tools/test-playtest.ps1), run in the batch's folder as a check's is.
            $null = & $rs -Mode ride-smoke -Arguments (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $env:FR3D_PLAYTEST_STANDIN, '--ride-smoke', '--field-scripts')) -Exe (Get-Command powershell.exe).Source -RunDir $dir -InPlace -StampFrom $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE -TimeoutSeconds 120
        } else {
            & $rs -Mode ride-smoke -Arguments @('--ride-smoke', '--field-scripts') -Exe $exe -Assets $script:AssetsDir -RunDir $buildDir -Name "$($b.name)" -TimeoutSeconds 21600 | Out-Null
        }
    }   # D-707: no time limit on a job; one stuck map is bounded by the game's own per-map frame cap and named, a hung game by this six-hour backstop, which says so in $message
    catch { $message = "$($_.Exception.Message)" }
    finally { Remove-Item Env:FR3D_RIDE_SMOKE, Env:FR3D_TOUR_FROM, Env:FR3D_TOUR_COUNT -ErrorAction SilentlyContinue }
    $resultFile = Join-Path $dir 'tour-result.json'
    # A lost graphics device: a device-lost record with its numbers, at the place the game last named. Not a result (lead 12-08): the batch
    # ends here and its result names the loss, so no start of the tour makes it again by itself (no retries).
    $gone = Add-CaptureLostFault $dir 'tour' @{ leg = 'tour'; commit = $stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'tour' }
    if ($gone) {
        $r = $gone.record; $at = $gone.at
        Save-TourResult $PlanDir $plan $b @{ build = $stamp; run_dir = $dir; game_passed = $false; game_message = (Get-Oneline "$($gone.lost[0])" 300)
            pictured = @(); failed = @(); warp_gaps = @(); sheets = 0; device_lost = "$($r.id)" }
        Say "tour $($b.name): NOT A RESULT, the graphics device was lost ($($r.id), device-lost|gpu, open) at $(if ($at) { $at } else { 'no place named' }); the batch ends here, its result names the loss"
        return
    }
    if (-not (Test-Path -LiteralPath $resultFile)) {
        $at = Add-StuckPlaceFault $dir $message @{ leg = 'tour'; commit = $stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'tour' }
        Say "tour $($b.name): the game ended no list ($(Get-Oneline $message 200)); last place it named: $(if ($at) { $at + ' (filed)' } else { 'none' }); no result is written, a new start makes it again"
        return
    }
    $tr = Get-Content -LiteralPath $resultFile -Raw -Encoding UTF8 | ConvertFrom-Json
    # The game must have toured exactly the batch's maps (the plan and the game cut the list the same way); another list is no result.
    if (((@($tr.visited) | ForEach-Object { "$_" }) -join ',') -ne ((@($b.maps) | ForEach-Object { "$_" }) -join ',')) {
        Say "tour $($b.name): the game visited another list of maps than the plan's batch (game $(@($tr.visited).Count), plan $(@($b.maps).Count)); no result is written"
        return
    }
    $made = 0
    foreach ($mname in @($b.maps)) {
        try { if (New-TourSheet $dir "$mname" (Join-Path $tourDir "$mname.jpg")) { $made++ } } catch { Say "tour: sheet of $mname not made: $($_.Exception.Message)" }
    }
    # D-563 (the owner, 2026-12-07: "the warp point missing door ... make sure the playtest catches it"): the warps of this batch's maps
    # with no door or marker drawn (the same rule as the rooms.rs census test), one world-look record each, the map's sheet as its picture.
    $ctx = @{ leg = 'tour'; commit = $stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'tour' }
    foreach ($g in @($tr.warp_gaps)) {
        if (-not $g.map) { continue }
        $pic = Join-Path $tourDir "$($g.map).jpg"
        $f = [pscustomobject]@{ kind = 'world-look'; signature = "world-look|$($g.map)|warp|$($g.x),$($g.z)"; beat = 'tour warp marker'; act = ''; map = "$($g.map)"; cell = @([int]$g.x, [int]$g.z)
            text = "Warp marker missing on $($g.map) at ($($g.x), $($g.z)): the warp to $($g.to) has no door, mat, stairs, ladder, hole or opening drawn on it."
            log_tail = @(); picture = $(if (Test-Path -LiteralPath $pic) { $pic } else { '' }); state_at = $null }
        [void](Add-Fault $f $ctx)
    }
    Save-TourResult $PlanDir $plan $b @{ build = $stamp; run_dir = $dir; game_passed = ($message -eq ''); game_message = (Get-Oneline $message 300)
        pictured = @($tr.reached); failed = @($tr.failed); warp_gaps = @($tr.warp_gaps); sheets = $made }
    Say "tour $($b.name): result written ($(@($tr.reached).Count) of $(@($b.maps).Count) maps pictured, $made sheets$(if ($message) { '; the game reported a failure' }))"
}
# The census of the world (tools/world_gaps_report.py, once after the import): one world-look record per (map, class, group of touching
# cells), each with its first cell and a hidden capture there. Classes: A walkable under water, D FireRed water drawn as land, E water under
# two seas, F walkable with the game's fall-back ground.
function Invoke-CensusCommand {
    Invoke-Init
    $script:AssetsDir = Get-AssetsDir
    $exe = Get-ExePath
    $stamp = Get-BuildStamp $exe
    $buildDir = Join-Path $RunsDir $stamp.Substring(0, [Math]::Min(12, $stamp.Length))
    $dir = Join-Path $buildDir 'census'
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $py = Join-Path $Wt 'rust-prototype\tools\world_gaps_report.py'
    $json = Join-Path $dir 'world-gaps.json'
    # The same world.json the preflight checked (Get-WorldFile), never the checked-in one behind FR3D_GAME_DATA's back.
    $world = Get-WorldFile $Wt
    $pyOut = ''
    try { $pyOut = & python.exe -I $py --world $world --assets (Join-Path $script:AssetsDir 'assets') --out (Join-Path $dir 'world-gaps.md') --json $json 2>&1 | Out-String } catch { $pyOut = "$($_.Exception.Message)" }
    $rep = if (Test-Path -LiteralPath $json) { Read-Json $json } else { $null }
    if (-not $rep) { Say "census: NOT A RESULT for classes A, D, E, F: $(Get-Oneline "$pyOut" 220)"; Invoke-WarpCensus $exe $stamp $buildDir; return }
    $what = @{ A = 'a cell one walks on whose top surface is water'; D = "FireRed water drawn as land (planks, pier, ship): an invisible wall"; E = 'FireRed water under two or more water surfaces (two kinds of water)'; F = "a cell one walks on drawn with the game's fall-back green ground" }
    $groups = @()
    $skipped = @()
    # world_gaps_report.py writes `census` as every class of CENSUS_CLASSES ('ADEF', each a list of groups) for a map drawn from a Let's Go area,
    # and as {} for any other map (its report['maps'][i] row): {} is "not counted", never "none found". A census that lacks a class is a broken
    # report and stops the census, named (12-09: an empty census read as four empty classes threw "Cannot index into a null array").
    foreach ($mp in $rep.maps.PSObject.Properties) {
        if (@($mp.Value.PSObject.Properties | ForEach-Object { $_.Name }) -notcontains 'census') { throw "census: the report's row of $($mp.Name) has no census (world_gaps_report.py writes one for every map)" }
        $cen = $mp.Value.census
        $has = @($cen.PSObject.Properties | ForEach-Object { $_.Name })
        if (-not $has.Count) { $skipped += $mp.Name; continue }
        foreach ($c in 'A', 'D', 'E', 'F') {
            if ($has -notcontains $c) { throw "census: the report's census of $($mp.Name) has no class $c (it has $($has -join ', ')): world_gaps_report.py census() writes every class" }
            foreach ($g in @($cen.$c)) { $groups += [pscustomobject]@{ map = $mp.Name; cls = $c; x = [int]$g.first[0]; z = [int]$g.first[1]; cells = [int]$g.cells } }
        }
    }
    # Every map not counted is named, so a map that should have been counted cannot pass unseen.
    Say "census: $($skipped.Count) map(s) not counted, their census is {} (not drawn from a Let's Go area): $(($skipped | Sort-Object) -join ', ')"
    Say "census: $(@($groups).Count) groups of touching cells over the outdoor maps"
    $caps = @($groups | Select-Object -First $CensusMax)
    $list = Join-Path $dir 'capture-list.txt'
    Set-Content -Encoding ascii -LiteralPath $list -Value @($caps | ForEach-Object { "census-$($_.map)-$($_.cls)-$($_.x)-$($_.z)|$($_.map)|$($_.x)|$($_.z)" })
    $captured = $false
    if ($caps.Count -and $exe) {
        $rs = Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1'
        $hold = Enter-PcLock -Slot heavy -Job 'playtest census captures'
        try {
            $env:FR3D_RIDE_SMOKE = 'capture'; $env:FR3D_CAPTURE_LIST = $list
            Move-OldRunLogs (Join-Path $buildDir 'census-shots') @('ride-smoke.log', 'ride-smoke-errors.log')
            try { & $rs -Mode ride-smoke -Arguments @('--ride-smoke', '--field-scripts') -Exe $exe -Assets $script:AssetsDir -RunDir $buildDir -Name 'census-shots' -TimeoutSeconds 1200 | Out-Null; $captured = $true }
            catch { Say "census captures: $(Get-Oneline "$($_.Exception.Message)" 200)"; Add-CaptureEndFault (Join-Path $buildDir 'census-shots') $_.Exception.Message @{ leg = 'census'; commit = $stamp; run_dir = ''; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'census' } 'census captures' }
            finally { Remove-Item Env:FR3D_RIDE_SMOKE, Env:FR3D_CAPTURE_LIST -ErrorAction SilentlyContinue }
        } finally { Exit-PcLock $hold }
    }
    $shots = Join-Path $buildDir 'census-shots'
    $ctx = @{ leg = 'census'; commit = $stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'census' }
    $new = 0
    foreach ($g in $groups) {
        $pic = Join-Path $shots "census-$($g.map)-$($g.cls)-$($g.x)-$($g.z).png"
        $f = [pscustomobject]@{ kind = 'world-look'; signature = "world-look|$($g.map)|$($g.cls)|$($g.x),$($g.z)"; beat = "census class $($g.cls)"; act = ''; map = "$($g.map)"; cell = @($g.x, $g.z)
            text = "Class $($g.cls) on $($g.map): $($what[$g.cls]); a group of $($g.cells) touching cell(s), first at ($($g.x), $($g.z))."
            log_tail = @(); picture = $(if (Test-Path -LiteralPath $pic) { $pic } else { '' }); state_at = $null }
        $r = Add-Fault $f $ctx
        if ($r.is_new) { $new++ }
    }
    Say "census: $(@($groups).Count) groups, $new new world-look records, $(@($caps).Count) captures asked for ($(if ($captured) { 'taken' } else { 'not taken' }))"
    Invoke-WarpCensus $exe $stamp $buildDir
}
# The warp-marker census (owner, 2026-12-07: "the warp point missing door"): the field builder's D-563 test in rooms.rs is the ONE rule
# (every warp of a room shows a door, mat, stairs, ladder, hole or opening); this runs it and files one world-look record per warp with
# nothing drawn, with a hidden capture at the cell. tools/warp_gaps_known.json holds today's count; a count that grows fails the run.
function Invoke-WarpCensus($Exe, $Stamp, $BuildDir) {
    $proto = Join-Path $Wt 'rust-prototype'
    $leaf = (Split-Path $Wt -Leaf) -replace '-wt$', '-target'
    $tgt = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $FB $leaf }
    $hold = Enter-PcLock -Slot build -Job 'playtest warp census (cargo test)'
    $out = ''
    try {
        $saved = $env:CARGO_TARGET_DIR; $env:CARGO_TARGET_DIR = $tgt
        Push-Location $proto
        try { $out = (& cargo.exe test --release every_warp_of_a_room_shows_its_marker -- --nocapture 2>&1 | Out-String) } finally { Pop-Location; if ($null -eq $saved) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue } else { $env:CARGO_TARGET_DIR = $saved } }
    } finally { Exit-PcLock $hold }
    $dir = Join-Path $BuildDir 'census'
    Set-Content -Encoding ascii -LiteralPath (Join-Path $dir 'warp-census.txt') -Value $out
    if ($out -match 'test result: ok') { $gaps = @() } else {
        $gaps = @([regex]::Matches($out, '"([a-z0-9_]+) warp at \((-?\d+), (-?\d+)\) to ([a-z0-9_]+)"') | ForEach-Object { [pscustomobject]@{ map = $_.Groups[1].Value; x = [int]$_.Groups[2].Value; z = [int]$_.Groups[3].Value; to = $_.Groups[4].Value } })
        if (-not $gaps.Count -and $out -notmatch 'warps with nothing drawn') { Say 'warp census: the test did not run (no build, or no result); see warp-census.txt'; return }
    }
    Say "warp census: $($gaps.Count) warp(s) with no marker drawn"
    $list = Join-Path $dir 'warp-capture-list.txt'
    Set-Content -Encoding ascii -LiteralPath $list -Value @($gaps | Select-Object -First $CensusMax | ForEach-Object { "warp-$($_.map)-$($_.x)-$($_.z)|$($_.map)|$($_.x)|$($_.z)" })
    if ($gaps.Count -and $Exe) {
        $rs = Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1'
        $hold = Enter-PcLock -Slot heavy -Job 'playtest warp census captures'
        try {
            $env:FR3D_RIDE_SMOKE = 'capture'; $env:FR3D_CAPTURE_LIST = $list
            Move-OldRunLogs (Join-Path $BuildDir 'warp-shots') @('ride-smoke.log', 'ride-smoke-errors.log')
            try { & $rs -Mode ride-smoke -Arguments @('--ride-smoke', '--field-scripts') -Exe $Exe -Assets $script:AssetsDir -RunDir $BuildDir -Name 'warp-shots' -TimeoutSeconds 1200 | Out-Null }
            catch { Say "warp captures: $(Get-Oneline "$($_.Exception.Message)" 200)"; Add-CaptureEndFault (Join-Path $BuildDir 'warp-shots') $_.Exception.Message @{ leg = 'census'; commit = $stamp; run_dir = ''; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'census' } 'warp captures' }
            finally { Remove-Item Env:FR3D_RIDE_SMOKE, Env:FR3D_CAPTURE_LIST -ErrorAction SilentlyContinue }
        } finally { Exit-PcLock $hold }
    }
    $shots = Join-Path $BuildDir 'warp-shots'
    $ctx = @{ leg = 'census'; commit = $Stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = ''; source = 'census' }
    $new = 0
    foreach ($g in $gaps) {
        $pic = Join-Path $shots "warp-$($g.map)-$($g.x)-$($g.z).png"
        $f = [pscustomobject]@{ kind = 'world-look'; signature = "world-look|$($g.map)|warp|$($g.x),$($g.z)"; beat = 'census warp marker'; act = ''; map = "$($g.map)"; cell = @($g.x, $g.z)
            text = "Warp marker missing on $($g.map) at ($($g.x), $($g.z)): the warp to $($g.to) has no door, mat, stairs, ladder, hole or opening drawn on it."
            log_tail = @(); picture = $(if (Test-Path -LiteralPath $pic) { $pic } else { '' }); state_at = $null }
        $r = Add-Fault $f $ctx
        if ($r.is_new) { $new++ }
    }
    $knownFile = Join-Path $Wt 'rust-prototype\tools\warp_gaps_known.json'
    $known = if (Test-Path -LiteralPath $knownFile) { [int](Read-Json $knownFile).count } else { -1 }
    if ($known -lt 0) { Say "warp census: no known count yet (tools/warp_gaps_known.json); today's is $($gaps.Count)" }
    elseif ($gaps.Count -gt $known) { Say "warp census: FAILED, the count grew from $known to $($gaps.Count)"; $script:CensusGrew = $true }
    else { Say "warp census: ok, $($gaps.Count) is not over the known $known" }
    Say "warp census: $new new world-look records"
}
function Invoke-SkipCommand {
    if (-not $Leg) { throw '-Skip needs -Leg' }
    $route = Get-Route
    $script:AssetsDir = Get-AssetsDir
    $buildExe = Get-ExePath
    $build = [pscustomobject]@{ exe = $buildExe; assets = $script:AssetsDir; commit = (Get-BuildStamp $buildExe); runsmoke = (Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1') }
    $hold = Enter-PcLock -Slot heavy -Job "playtest skip $Leg"
    try { Invoke-SkipLeg $Leg $Id $route $build } finally { Exit-PcLock $hold }
}


# ---------------------------------------------------------------- the targeted checks (piece 9)

# The failing checks of a smoke's result file, by name; or the first lines of the failed run's own words.
function Get-FailedNames($Res) {
    $names = @()
    if ($Res -and $Res.PSObject.Properties['checks']) {
        foreach ($c in @($Res.checks)) {
            if ($c -and $c.PSObject.Properties['passed'] -and $c.passed -ne $true) {
                $n = "$(Pick $c @('check', 'name', 'what', 'label') '')"
                $d = "$(Pick $c @('detail') '')"
                $names += $(if ($d) { "$n ($d)" } else { $n })
            }
        }
    }
    return @($names | Where-Object { $_ })
}
function Get-CheckResult([string]$Dir, [string]$Mode) {
    $names = @("$Mode-result.json", 'smoke-result.json')
    $cands = @()
    foreach ($n in $names) {
        $base = [IO.Path]::GetFileNameWithoutExtension($n)
        $cands += @(Get-ChildItem -LiteralPath $Dir -Filter "$base*.json" -File -ErrorAction SilentlyContinue)
    }
    $f = $cands | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($f) { return (Read-Json $f.FullName) }
    return $null
}
# One failed check as a fault of the same record shape a leg's fault has.
function New-CheckFault([string]$CheckId, [string]$Title, [string]$Dir, [string]$Message, $Res, [string[]]$Failed, [string]$Kind) {
    $first = if ($Failed.Count) { ($Failed[0] -replace ' \(.*$', '') } else { $Kind }
    $text = if ($Failed.Count) { "$CheckId ($Title): failed " + ($Failed -join '; ') } else { "$CheckId ($Title): $Message" }
    $pic = ''
    $png = Get-ChildItem -LiteralPath $Dir -Filter '*.png' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($png) { $pic = $png.FullName }
    return [pscustomobject]@{
        kind = 'check-failed'; signature = "check|$CheckId|$(Get-Oneline $first 80)"; text = (Get-Oneline $text 400); map = ''; cell = $null; label = ''; beat = $Title; act = ''
        picture = $pic; state_at = $null; file = $null; line = $null; path = ''; proof = ''; target_map = ''; target_cell = $null; trainer = ''; exit_class = ''
        log_tail = @(Get-Plain $Message)
    }
}
# The pictures and videos of a check's run folder, kept in playtest-media like a leg's (the owner, 2026-12-05: none is ever deleted).
function Save-CheckMedia([string]$CheckId, [string]$Dir, [string]$RecId) {
    $oc = [pscustomobject]@{ job = [pscustomobject]@{ dir = $Dir; leg = $CheckId; run_id = "check-$CheckId" }; beats = @(); ending = $null; progress = $null }
    try { Save-RunMedia $oc $RecId } catch { Say "media of check-$CheckId not kept: $($_.Exception.Message)" }
}
# A paired check's verdict (D-824): each run must have written its own result in this run (the smoke's own pass or fail is not
# the verdict: the stutter smoke's 4 ms rule failed on every run, the base's included); then tools\stutter_paired.py compares
# them and its last line names the rules the after broke. A run with no fresh result is a fault outside the game when its
# message says so, else the game died; a fresh result without its fresh frame and render logs (the game writes them beside it) is
# the game's fault too: the comparison never reads a file of an older run.
function Get-PairedVerdict([string]$Cid, [string]$Title, [string]$Mode, [string]$Dir, $Base, [string]$Message, [datetime]$AfterStarted, $Ctx) {
    $outside = '(?i)OUT OF MEMORY|device was lost|could not start the game|setting up .* failed|another run held|is not in the run|has uncommitted changes|free disk|the run''s files are not there|pc-lock|the result is from build|older than this run|World data error'
    $fresh = { param([string]$Path, [datetime]$Since) (Test-Path -LiteralPath $Path) -and (Get-Item -LiteralPath $Path).LastWriteTime -ge $Since }
    foreach ($run in @(@('base', $Base.dir, $Base.started, $Base.message), @('after', $Dir, $AfterStarted, $Message))) {
        $f = Join-Path $run[1] "$Mode-result.json"
        if (& $fresh $f $run[2]) {
            $stale = @('stutter-frames.csv', 'stutter-render.csv' | Where-Object { -not (& $fresh (Join-Path $run[1] $_) $run[2]) })
            if (-not $stale.Count) { continue }
            $said = "the $($run[0]) run wrote its result but not $($stale -join ' and ') in this run"
            $fault = New-CheckFault $Cid $Title $run[1] $said $null @($said) 'failed'
            $r = Add-Fault $fault $Ctx
            return @{ verdict = "${Cid}: BUG $($r.id) ($($fault.signature))$(if (-not $r.is_new) { ', seen again' })"; record = $r.id; passed = $false; env_fault = $false }
        }
        $said = "the $($run[0]) run wrote no result: $(Get-Oneline "$($run[3])" 200)"
        if ("$($run[3])" -match $outside) { return @{ verdict = "${Cid}: NOT A RESULT, a fault outside the game: $said"; record = ''; passed = $false; env_fault = $true } }
        $fault = New-CheckFault $Cid $Title $run[1] $said $null @() 'game-died'
        $r = Add-Fault $fault $Ctx
        return @{ verdict = "${Cid}: BUG $($r.id) ($($fault.signature))$(if (-not $r.is_new) { ', seen again' })"; record = $r.id; passed = $false; env_fault = $false }
    }
    $tool = Join-Path $Wt 'rust-prototype\tools\stutter_paired.py'
    $python = Get-Command python.exe -ErrorAction SilentlyContinue
    if (-not $python -or -not (Test-Path -LiteralPath $tool)) { return @{ verdict = "${Cid}: NOT A RESULT, the comparison cannot run: $(if (-not $python) { 'no python.exe on PATH' } else { "no $tool" })"; record = ''; passed = $false; env_fault = $true } }
    $ea = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = $null
    $out = @(& $python.Source -I $tool $Base.dir $Dir 2>&1 | ForEach-Object { "$_" })
    $code = $LASTEXITCODE
    $ErrorActionPreference = $ea
    [IO.File]::WriteAllLines((Join-Path $Dir 'paired.txt'), [string[]]$out)
    if ($code -eq 0 -and ($out -contains 'paired check: PASS')) {
        Save-CheckMedia $Cid $Dir ''
        return @{ verdict = "${Cid}: reached ($Mode, paired with the base $($Base.exe): at or below it on every rule)"; record = ''; passed = $true; env_fault = $false }
    }
    $last = @($out | Where-Object { $_ -like 'failed: *' } | Select-Object -Last 1)
    if ($code -ne 1 -or -not $last.Count) { return @{ verdict = "${Cid}: NOT A RESULT, stutter_paired.py ended $code without a verdict: $(Get-Oneline ($out -join ' ') 200)"; record = ''; passed = $false; env_fault = $true } }
    $failed = @($last[0].Substring('failed: '.Length) -split '; ')
    $fault = New-CheckFault $Cid $Title $Dir "paired with the base: $($failed -join '; ')" $null $failed 'failed'
    $fault.log_tail = @($out)
    $r = Add-Fault $fault $Ctx
    Save-CheckMedia $Cid $Dir "$($r.id)"
    return @{ verdict = "${Cid}: BUG $($r.id) ($($fault.signature))$(if (-not $r.is_new) { ', seen again' })"; record = $r.id; passed = $false; env_fault = $false }
}
# Plays ONE check. Returns @{ verdict; record; passed; env_fault }.
function Invoke-OneCheck($Rr, $Build) {
    $raw = $Rr.raw
    $cid = "$($Rr.id)"
    $title = "$(Pick $raw @('title') $cid)"
    $kindOfRun = "$(Pick $raw @('kind_of_run') 'smoke')"
    $stamp = "$($Build.commit)"
    $buildDir = Join-Path $RunsDir $stamp.Substring(0, [Math]::Min(12, $stamp.Length))
    $name = "check-$cid"
    $dir = Join-Path $buildDir $name
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $ctx = @{ leg = $cid; commit = $stamp; run_dir = $dir; state_before = $null; after = ''; start_made = $false; next_beat = '' }
    $failed = @(); $message = ''; $passed = $true; $res = $null; $mode = ''
    if (Test-Dirty $stamp) { return @{ verdict = "${cid}: NOT A RESULT, the build $stamp has uncommitted changes; commit and build again"; record = ''; passed = $false; env_fault = $true } }
    if ($kindOfRun -eq 'cargo-test') {
        # The whole test set under the build slot: each failing test is one record, signature the test's name.
        $log = Join-Path $dir 'cargo-test.log'
        $hold = Enter-PcLock -Slot build -Job "playtest $cid cargo test"
        try {
            $env:TGT = "$(Pick $raw @('target') (Join-Path $FB 'check-target'))"
            $out = & "$env:ProgramFiles\Git\bin\bash.exe" (Join-Path $Wt 'rust-prototype\tools\warm-test.sh') ($Wt -replace '\\', '/') ($log -replace '\\', '/') 2>&1 | Out-String
        } finally { Exit-PcLock $hold }
        $text = if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Raw } else { '' }
        if (-not $text -or $text -notmatch '(?m)^exit \d+') { return @{ verdict = "${cid}: NOT A RESULT, the test run left no verdict in $log"; record = ''; passed = $false; env_fault = $true } }
        $names = @([regex]::Matches($text, '(?m)^test (\S+) \.\.\. FAILED') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
        if ($text -match '(?m)^exit 0') { $passed = $true }
        elseif (-not $names.Count) { $passed = $false; $failed = @('the test run failed to build or ended without a failing test'); $message = (Get-Oneline $text 300) }
        else { $passed = $false }
        $ids = @()
        foreach ($n in $names) {
            $f = New-CheckFault $cid $title $dir "test $n failed" $null @($n) 'test'
            $f.signature = "check|$cid|$n"
            $f.log_tail = @($text -split "`n" | Where-Object { $_ -match [regex]::Escape($n) } | Select-Object -First 40 | ForEach-Object { Get-Plain $_ })
            $ids += (Add-Fault $f $ctx).id
        }
        if (-not $names.Count -and -not $passed) { $ids += (Add-Fault (New-CheckFault $cid $title $dir $message $null $failed 'build') $ctx).id }
        return @{ verdict = $(if ($passed) { "${cid}: reached (the whole test set passed)" } else { "${cid}: BUG $($ids -join ', ')" }); record = ($ids -join ','); passed = $passed; env_fault = $false }
    }
    if ($kindOfRun -eq 'foot-slide') {
        # PR #455's measure as a check: tools/letsgo/foot_slide.py over the made models, one record per played clip over the bound.
        $models = Join-Path (Join-Path "$($Build.assets)" 'assets') 'models'
        $tool = Join-Path $Wt 'rust-prototype\tools\letsgo\foot_slide.py'
        $json = Join-Path $dir 'foot-slide.json'
        if (-not (Test-Path -LiteralPath (Join-Path $models 'slice-models.json'))) { return @{ verdict = "${cid}: NOT A RESULT, the made models are not at $models"; record = ''; passed = $false; env_fault = $true } }
        $hold = Enter-PcLock -Slot heavy -Job "playtest $cid foot slide"
        try { $ea = $ErrorActionPreference; $ErrorActionPreference = 'Continue'; $null = & python.exe -I $tool $models --out $json --md (Join-Path $dir 'foot-slide.md') 2>&1 | Out-String; $ErrorActionPreference = $ea } finally { Exit-PcLock $hold }
        $doc = if (Test-Path -LiteralPath $json) { Read-Json $json } else { $null }
        if (-not $doc) { return @{ verdict = "${cid}: NOT A RESULT, the measure left no foot-slide.json in $dir"; record = ''; passed = $false; env_fault = $true } }
        $bound = [double]$doc.summary.bound_cm
        $over = @()
        foreach ($r in @($doc.rows)) {
            if ("$($r.verdict)" -eq 'unused' -or "$($r.verdict)" -eq 'unmeasured') { continue }
            $eff = $null
            foreach ($k in 'slide_ik', 'slide_after', 'slide_game') { if ($null -eq $eff -and $r.PSObject.Properties[$k] -and $null -ne $r.$k) { $eff = [double]$r.$k } }
            if ($null -ne $eff -and $eff -gt $bound) { $over += [pscustomobject]@{ key = "$($r.key)"; clip = "$($r.clip)"; cm = $eff } }
        }
        $ids = @()
        foreach ($o in $over) {
            $f = New-CheckFault $cid $title $dir ("{0} {1}: the planted foot slides {2} cm over one tile step (the bound is {3})" -f $o.key, $o.clip, $o.cm, $bound) $null @("$($o.key) $($o.clip)") 'slide'
            $f.signature = "check|$cid|$($o.key)|$($o.clip)"
            $ids += (Add-Fault $f $ctx).id
        }
        $okFs = ($over.Count -eq 0)
        return @{ verdict = $(if ($okFs) { "${cid}: reached (no played clip over $bound cm)" } else { "${cid}: BUG $($ids.Count) clip(s) over $bound cm: $($ids -join ', ')" }); record = ($ids -join ','); passed = $okFs; env_fault = $false }
    }
    if ($kindOfRun -eq 'script-run') {
        # A script of the repo's own (the check's `script`, with `script_args`) runs into this check's own folder (-Out): exit 0 and the
        # `makes` file it writes last mean reached; exit 3 is no result; any other exit is one record. Used by C08 (named headless tests)
        # and C11 (one real Setup run). The script runs in its own powershell.exe -File, which gives each parameter one value: a list is
        # one comma-joined value (C08's -Tests).
        $scriptRel = "$(Pick $raw @('script') '')"
        $makesRel = "$(Pick $raw @('makes') '')"
        # A script-run check names both: without them the joined path would be the folder itself, which is there, and exit 0 would pass.
        if (-not $scriptRel -or -not $makesRel) { throw "${cid}: a script-run check needs both script and makes in the route (script '$scriptRel', makes '$makesRel')" }
        $script = Join-Path $Wt $scriptRel
        $makes = Join-Path $dir $makesRel
        if (-not (Test-Path -LiteralPath $script)) { return @{ verdict = "${cid}: NOT A RESULT, the script $script is not in the tree"; record = ''; passed = $false; env_fault = $true } }
        $extra = @(Pick $raw @('script_args') @())
        $hold = Enter-PcLock -Slot heavy -Job "playtest $cid script"
        $logFile = Join-Path $dir 'script.log'
        try {
            $ea = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
            $null = & powershell.exe -NoProfile -File $script -Out $dir @extra *> $logFile
            $code = $LASTEXITCODE
            $ErrorActionPreference = $ea
        } finally { Exit-PcLock $hold }
        $text = if (Test-Path -LiteralPath $logFile) { Get-Content -LiteralPath $logFile -Raw } else { '' }
        if ($code -eq 3) { return @{ verdict = "${cid}: NOT A RESULT, $(Get-Oneline $text 200)"; record = ''; passed = $false; env_fault = $true } }
        $okRun = ($code -eq 0 -and (Test-Path -LiteralPath $makes))
        if ($okRun) { return @{ verdict = "${cid}: reached ($(Split-Path $script -Leaf) passed)"; record = ''; passed = $true; env_fault = $false } }
        $f = New-CheckFault $cid $title $dir "$(Split-Path $script -Leaf) failed (exit $code): $(Get-Oneline $text 300)" $null @() 'script'
        $f.signature = "check|$cid|script"
        $f.log_tail = @($text -split "`n" | Select-Object -Last 40 | ForEach-Object { Get-Plain $_ })
        $id = (Add-Fault $f $ctx).id
        return @{ verdict = "${cid}: BUG $id"; record = "$id"; passed = $false; env_fault = $false }
    }
    $mode = "$(Pick $raw @('mode') '')"
    $argList = @(Pick $raw @('arguments') @("--$mode"))
    $saved = @{}
    $envSet = $raw.PSObject.Properties['env']
    $envMap = if ($envSet -and $raw.env) { $raw.env } else { $null }
    if ($envMap) {
        foreach ($p in $envMap.PSObject.Properties) {
            $saved[$p.Name] = [Environment]::GetEnvironmentVariable($p.Name)
            if ("$($p.Value)" -eq '') { Remove-Item -Path ("Env:" + $p.Name) -ErrorAction SilentlyContinue } else { Set-Item -Path ("Env:" + $p.Name) -Value "$($p.Value)" }
        }
    }
    # Nothing an earlier run of this check left is read as this run's: its logs go aside first (a run refused before the game starts writes none).
    Move-OldRunLogs $dir @("$mode.log", "$mode-errors.log")
    $assetsForRun = "$($Build.assets)"
    # A paired check (D-824, C13): the build players have (-BaseCi, its worktree -BaseWt) walks the same smoke first, on the same assets,
    # with its own data and its own run-smoke (its shaders); the verdict is the pair's (tools\stutter_paired.py), not the smoke's own rule.
    $paired = [bool](Pick $raw @('paired') $false)
    $base = $null
    if ($paired) {
        if (-not $BaseCi -or -not $BaseWt) {
            foreach ($k in $saved.Keys) { if ($null -eq $saved[$k]) { Remove-Item -Path ("Env:" + $k) -ErrorAction SilentlyContinue } else { Set-Item -Path ("Env:" + $k) -Value $saved[$k] } }
            return @{ verdict = "${cid}: NOT A RESULT, a paired check (D-824) needs -BaseCi <the CI exe folder of the build players have> and -BaseWt <its worktree>"; record = ''; passed = $false; env_fault = $true }
        }
        $base = @{ exe = (Join-Path $BaseCi 'firered-native-prototype.exe'); data = (Join-Path $BaseCi 'data'); runsmoke = (Join-Path $BaseWt 'rust-prototype\tools\run-smoke.ps1'); name = "$name-base"; message = '' }
        $base.dir = Join-Path $buildDir $base.name
        foreach ($p in @($base.exe, $base.data, $base.runsmoke)) {
            if (-not (Test-Path -LiteralPath $p)) {
                foreach ($k in $saved.Keys) { if ($null -eq $saved[$k]) { Remove-Item -Path ("Env:" + $k) -ErrorAction SilentlyContinue } else { Set-Item -Path ("Env:" + $k) -Value $saved[$k] } }
                return @{ verdict = "${cid}: NOT A RESULT, the base build has no $p"; record = ''; passed = $false; env_fault = $true }
            }
        }
        $base.started = Get-Date
        $dataNow = [Environment]::GetEnvironmentVariable('FR3D_GAME_DATA')
        $env:FR3D_GAME_DATA = $base.data
        try {
            & $base.runsmoke -Mode $mode -Arguments $argList -Exe $base.exe -Assets $assetsForRun -RunDir $buildDir -Name $base.name -TimeoutSeconds $RunTimeout | Out-Null
        } catch {
            $base.message = "$($_.Exception.Message)"
        } finally {
            if ($null -eq $dataNow) { Remove-Item -Path 'Env:FR3D_GAME_DATA' -ErrorAction SilentlyContinue } else { $env:FR3D_GAME_DATA = $dataNow }
        }
    }
    $afterStarted = Get-Date
    try {
        & $Build.runsmoke -Mode $mode -Arguments $argList -Exe $Build.exe -Assets $assetsForRun -RunDir $buildDir -Name $name -TimeoutSeconds $RunTimeout | Out-Null
    } catch {
        $passed = $false
        $message = "$($_.Exception.Message)"
    } finally {
        foreach ($k in $saved.Keys) { if ($null -eq $saved[$k]) { Remove-Item -Path ("Env:" + $k) -ErrorAction SilentlyContinue } else { Set-Item -Path ("Env:" + $k) -Value $saved[$k] } }
    }
    if ($paired) { return (Get-PairedVerdict $cid $title $mode $dir $base $message $afterStarted $ctx) }
    $res = Get-CheckResult $dir $mode
    if ($passed) { Save-CheckMedia $cid $dir ''; return @{ verdict = "${cid}: reached ($mode)"; record = ''; passed = $true; env_fault = $false } }
    # A reason outside the game: no record (the leg rule).
    # A lost graphics device is a fault with its numbers, before any other reading of the run (the leg rule, lead 12-08).
    $lost = @(Get-DeviceLost $dir)
    if ($lost.Count) {
        $f = New-LostFault $dir $lost '' $null $cid '' ''
        $r = Add-Fault $f $ctx
        Save-CheckMedia $cid $dir "$($r.id)"
        return @{ verdict = "${cid}: NOT A RESULT, the graphics device was lost ($($r.id), device-lost|gpu, open$(if (-not $r.is_new) { ', seen again' })); the check ends here, -Check -Id $cid hands it in again"; record = $r.id; passed = $false; env_fault = $false; lost = $true }
    }
    $outside = '(?i)OUT OF MEMORY|could not start the game|setting up .* failed|another run held|is not in the run|has uncommitted changes|free disk|the run''s files are not there|pc-lock|the result is from build|older than this run|World data error'
    $errLog = Join-Path $dir "$mode-errors.log"
    $worldBad = ((Test-Path -LiteralPath $errLog) -and ((Get-Content -LiteralPath $errLog -Raw) -match 'World data error'))
    if (($message -match $outside) -or $worldBad) { return @{ verdict = "${cid}: NOT A RESULT, a fault outside the game: $(Get-Oneline $message 200)"; record = ''; passed = $false; env_fault = $true } }
    $failed = @(Get-FailedNames $res)
    $kind = if ($res) { 'failed' } else { 'game-died' }
    $f = New-CheckFault $cid $title $dir $message $res $failed $kind
    $r = Add-Fault $f $ctx
    Save-CheckMedia $cid $dir "$($r.id)"
    return @{ verdict = "${cid}: BUG $($r.id) ($($f.signature))$(if (-not $r.is_new) { ', seen again' })"; record = $r.id; passed = $false; env_fault = $false }
}
function Invoke-Check {
    $route = Get-Route
    Invoke-Init
    $ids = @($Id -split '[,;\s]+' | Where-Object { $_ })
    if (-not $ids.Count) { throw '-Check needs -Id C02 (or C02,C13)' }
    # The assets folder is asked for only by a check that plays the game (below): a cargo-test check reads none (a foot-slide check measures the made models in assets/models: it names the folder).
    $build = [pscustomobject]@{ exe = ''; assets = ''; commit = ''; runsmoke = (Join-Path $Wt 'rust-prototype\tools\run-smoke.ps1') }
    foreach ($cid in $ids) {
        $rr = $route | Where-Object { $_.id -eq $cid -and $_.kind -eq 'check' } | Select-Object -First 1
        if (-not $rr) { Say "$cid is not a check of the route"; continue }
        if (-not $rr.written) {
            $owed = "$(Pick $rr.raw @('owed') '')"
            Use-Table { param($t); $r = Get-Row $t $cid; if ($r) { Set-Prop $r 'state' 'not-written'; Set-Prop $r 'note' "owes: $owed" } }
            Say "${cid}: not written, it owes: $owed"
            continue
        }
        $isTest = ("$(Pick $rr.raw @('kind_of_run') 'smoke')" -in 'cargo-test', 'foot-slide', 'script-run')
        if ($isTest) {
            # No game: the commit it ran on is the worktree's own, clean. A dirty worktree is not a result and the row keeps what it had.
            $build.exe = ''
            try { $build.commit = Get-WorktreeCommit }
            catch {
                Say "${cid}: NOT A RESULT, $($_.Exception.Message)"
                continue
            }
            if ("$(Pick $rr.raw @('kind_of_run') 'smoke')" -eq 'foot-slide') { $script:AssetsDir = Get-AssetsDir; $build.assets = $script:AssetsDir }   # it measures the made models in assets/models
        } else {
            $build.exe = (Get-ExePath)
            $script:AssetsDir = Get-AssetsDir
            $build.assets = $script:AssetsDir
            $build.commit = Get-BuildStamp $build.exe
        }
        Use-Table { param($t); $r = Get-Row $t $cid; if ($r) { Set-Prop $r 'state' 'running'; Set-Prop $r 'owner_pid' $PID } }
        $o = $null
        try { $o = Invoke-OneCheck $rr $build }
        catch { $o = @{ verdict = "${cid}: NOT A RESULT, the runner failed: $($_.Exception.Message)"; record = ''; passed = $false; env_fault = $true } }
        Use-Table {
            param($t)
            $r = Get-Row $t $cid
            if (-not $r) { return }
            Set-Prop $r 'owner_pid' 0
            Set-Prop $r 'at' (Get-NowIso)
            Set-Prop $r 'commit' "$($build.commit)"
            if ($o.env_fault) { Set-Prop $r 'state' 'not-run'; Set-Prop $r 'last_error' "$($o.verdict)"; return }
            Set-Prop $r 'runs' ([int]$r.runs + 1)
            if ($o.lost) { Set-Prop $r 'state' 'lost'; Set-Prop $r 'bug' "$($o.record)"; Set-Prop $r 'note' "not a result: the graphics device was lost ($($o.record), open); -Check -Id $cid hands it in again"; return }
            $owed = "$(Pick $rr.raw @('owed') '')"
            if ($o.passed) { Set-Prop $r 'state' $(if ($owed) { 'owes' } else { 'reached' }); Set-Prop $r 'bug' $null; Set-Prop $r 'note' $(if ($owed) { "ran what exists; still owes: $owed" } else { '' }) }
            else { Set-Prop $r 'state' 'bug'; Set-Prop $r 'bug' "$($o.record)" }
        }
        if (-not $o.env_fault -and $o.passed) { Close-OlderRecords "$cid" "$($build.commit)" }
        Say $o.verdict
    }
}

# ---------------------------------------------------------------- dispatch

$cmds = @($Preflight, $Init, $Status, $Round, $Brief, $Take, $Release, $Rerun, $Close, $Prove, $Skip, $Notes, $Publish, $AddRead, $Dedup, $Seed, $Seeds, $Tour, $TourBatchRun, $Census, $Check) | Where-Object { $_ }
if ($cmds.Count -ne 1) {
    Write-Host 'usage: playtest.ps1 one of -Preflight -Init -Status -Round -Brief -Take -Release -Rerun -Close -Prove -Skip -Notes -Publish -AddRead -Dedup -Seed -Seeds -Tour -Census -Check (see the top of this file)'
    exit 2
}
# The checks of each build this command plays a game on run before anything is written: a miss exits 3 with its cause and touches nothing.
if ($Preflight -or $Check -or $Prove -or $Skip -or $Seeds -or $Tour -or $Census -or $Round) {
    $miss = @()
    try { foreach ($b in @(Get-PreflightBuilds)) { $miss += @(Get-BuildMissesOnce $b) } } catch { $miss += "the preflight could not read what it checks: $($_.Exception.Message)" }
    if ($Preflight) { try { $miss += @(Get-LegMisses) } catch { $miss += "the preflight could not read the leg: $($_.Exception.Message)" } }
    if ($miss.Count -and $Preflight) {
        # The line's hand-in check (design/PROCESS-AUDIT-MECHANISMS-2026-12-13.md M1) shows the last five lines: the first miss, then the others.
        Write-Host "FAIL: $($miss[0])"
        $miss | Select-Object -Skip 1 | ForEach-Object { Write-Host "  also: $_" }
        exit 3
    }
    if ($miss.Count) {
        Write-Host "preflight: $($miss.Count) fault(s) outside the game; no round was played and nothing was written:"
        $miss | ForEach-Object { Write-Host "  - $_" }
        exit 3
    }
    if ($Preflight) {
        Write-Host ('preflight ok: the exe, its stamp and --make-state, the assets against the exe''s recipes, the shader of the exe''s commit, the map data (world.json)' + $(if ($Leg) { ", leg $Leg in the route with its start state" } else { '' }))
        exit 0
    }
}
foreach ($d in @($PT, $QueueDir, $StatesDir, $RunsDir)) { if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Force -Path $d | Out-Null } }
foreach ($f in $Folders) { $d = Join-Path $QueueDir $f; if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Force -Path $d | Out-Null } }
try {
if ($Init) { Invoke-Init }
elseif ($Status) { Invoke-Status }
elseif ($Round) { Invoke-Round }
elseif ($Brief) { Invoke-Brief }
elseif ($Take) { Invoke-Take }
elseif ($Release) { Invoke-Release }
elseif ($Rerun) { Invoke-Rerun }
elseif ($Close) { Invoke-Close }
elseif ($Prove) { Invoke-Prove }
elseif ($Skip) { Invoke-SkipCommand }
elseif ($Notes) { Invoke-Notes }
elseif ($Publish) { Invoke-Publish }
elseif ($AddRead) { Invoke-AddRead }
elseif ($Dedup) { Invoke-Dedup }
elseif ($Seed) { Invoke-Seed }
elseif ($Seeds) { Invoke-SeedsCommand }
elseif ($Tour) { Invoke-TourCommand }
elseif ($TourBatchRun) { Invoke-TourBatchChild }
elseif ($Census) { Invoke-CensusCommand }
elseif ($Check) { Invoke-Check }
if ($Round -or $Check -or $Prove -or $Skip -or $Notes -or $Tour) { try { Write-ReadList } catch { Say "read-list not written: $($_.Exception.Message)" } }
} catch {
    Say ("playtest ERROR: " + $_.Exception.Message + ' at ' + $_.ScriptStackTrace.Replace("`n", ' <- '))
    exit 1
}
