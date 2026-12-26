# The record book of faults: one JSON file a record in FB\playtest (FB = the folder that holds the worktrees;
# FR3D_PLAYTEST_DIR changes it). A record's folder IS its state (queue\open|taken|fixed|closed\BUG-xxxxxxxx.json); moving
# the file is the only change. No folder is ever removed by this tool. The walked play test that once ran from this file is gone.
#
# Commands (one per call):
#   -Close -Id BUG-x -Reason t   a record moves to closed (the published known problems it alone named are taken out)
#   -AddRead -File <json>        files faults known from reading (source "read"): a list of {kind, signature, leg, beat,
#                                map, text, picture}; a later hit merges into them
#   -Dedup                       folds the open queue once: records of one cause become one record (the oldest) with a seen list
#                                of every map and a count; the others move to queue\folded\ (nothing is removed). See Get-CauseKey.
#   -Seed -Leg K13 -State <file> [-After beat] [-Made]   registers a start state for a leg of playtest-route.json
# -Wt <worktree> names whose route and known-faults list are read; without it, the tree this file stands in.
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
param(
    [switch]$Close, [switch]$AddRead, [switch]$Dedup, [switch]$Seed,
    [string]$Id = '', [string]$Reason = '', [string]$File = '', [string]$Leg = '', [string]$State = '', [string]$After = '', [switch]$Made,
    [string]$Wt = ''
)
$ErrorActionPreference = 'Stop'
$OwnRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if (-not $Wt) { $Wt = $OwnRoot }
$Wt = [IO.Path]::GetFullPath($Wt)
$FB = Split-Path $OwnRoot -Parent
$PT = if ($env:FR3D_PLAYTEST_DIR) { $env:FR3D_PLAYTEST_DIR } else { Join-Path $FB 'playtest' }
$QueueDir = Join-Path $PT 'queue'
$StatesDir = Join-Path $PT 'states'
$Folders = @('open', 'taken', 'fixed', 'closed')
$script:RouteMemo = $null
$RouteAt = @{}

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
function Get-CleanStamp([string]$Stamp) { return ($Stamp -replace '-dirty-.*$', '') }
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
        commit = "$($Ctx.commit)"; run_dir = "$($Ctx.run_dir)"; replay = ''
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
    if (-not $File) { throw '-AddRead needs -File <json>' }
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
                commit = ''; run_dir = ''; replay = ''; seen = @(); count = 0; source = 'read'; created = (Get-NowIso)
            })
            Save-Json (Join-Path (Join-Path $QueueDir 'open') "$recId.json") $rec
            Say "$recId filed from reading: $sig"
        } else {
            $r = Add-Fault $f @{ leg = "$(Pick $e @('leg') '')"; commit = ''; run_dir = ''; source = 'read' }
            Say "$($r.id) filed from reading: $($r.signature)"
        }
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

# ---------------------------------------------------------------- dispatch

if (@(@($Close, $AddRead, $Dedup, $Seed) | Where-Object { $_ }).Count -ne 1) {
    Write-Host 'usage: playtest.ps1 one of -Close -AddRead -Dedup -Seed (see the top of this file)'
    exit 2
}
foreach ($d in @($PT, $QueueDir, $StatesDir)) { if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Force -Path $d | Out-Null } }
foreach ($f in $Folders) { $d = Join-Path $QueueDir $f; if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Force -Path $d | Out-Null } }
try {
    if ($Close) { Invoke-Close }
    elseif ($AddRead) { Invoke-AddRead }
    elseif ($Dedup) { Invoke-Dedup }
    elseif ($Seed) { Invoke-Seed }
} catch {
    Say ("playtest ERROR: " + $_.Exception.Message + ' at ' + $_.ScriptStackTrace.Replace("`n", ' <- '))
    exit 1
}
