# A tour is a list of batches, and running it means "make the ones that are missing" (design PROCESS-NOSLOTS, T5).
#
# The plan is a file: FB\playtest\tour\<build>\plan.json holds the list of maps and the batches they are cut into. Each
# batch is its own short job (its own process, its own game) and writes ONE result file when it is done,
# batch-NNN.result.json, whole and final (written beside it, then renamed into place: a reader never sees half a file).
# A batch with a result is never run again; a tour that was stopped, or whose machine went to sleep, and is started again
# runs only the batches with no result. Nothing is "resumed": there is no state but these files.
#
# A batch's result is the game's own: it is written only when the game itself wrote the batch's tour-result.json (the game
# ended its list). A batch whose game died, ran out of memory or the clock, or lost the graphics device wrote none, so
# it has no result and a restart makes it again.
# Dot-sourced by playtest.ps1 and tools/test-tour-plan.ps1. ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.

function Get-TourPlanId([string[]]$Maps, [int]$BatchSize) {
    $sha = [Security.Cryptography.SHA1]::Create()
    try {
        $bytes = [Text.Encoding]::ASCII.GetBytes("$BatchSize|" + ($Maps -join ','))
        return (($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) -join '').Substring(0, 16)
    } finally { $sha.Dispose() }
}

# The plan for these maps, cut into batches of $BatchSize. A plan file that is already there for the same maps and size is
# kept as it is (its results stay valid); another list or size writes a new plan with a new id, and the results of the old
# id are not counted.
function New-TourPlan([string]$PlanDir, [string[]]$Maps, [int]$BatchSize, [string]$Build) {
    if ($BatchSize -lt 1) { throw 'a tour batch holds at least one map' }
    $planFile = Join-Path $PlanDir 'plan.json'
    $id = Get-TourPlanId $Maps $BatchSize
    if (Test-Path -LiteralPath $planFile) {
        try {
            $old = Get-Content -LiteralPath $planFile -Raw -Encoding UTF8 | ConvertFrom-Json
            if ("$($old.plan_id)" -eq $id) { return $old }
        } catch { }
    }
    $batches = @()
    $n = 0
    for ($from = 0; $from -lt $Maps.Count; $from += $BatchSize) {
        $batches += [pscustomobject]@{ n = $n; name = ('tour-{0:D3}' -f $n); from = $from; maps = @($Maps | Select-Object -Skip $from -First $BatchSize) }
        $n++
    }
    $plan = [pscustomobject]@{ plan_id = $id; build = $Build; batch_size = $BatchSize; maps_total = $Maps.Count; batches = $batches }
    Write-TourFile $planFile $plan
    return $plan
}

# Every map the game's tour reaches, from the game's world.json (already read): the bedroom, the places FLY and a whiteout reach, and the
# ferry's ports, then every map a warp or a connection of one of them leads into (nothing is listed by hand). The same rule as the tour
# smoke's own; sorted in byte order as the game sorts its list (ride_smoke.rs: seen.sort()), which its FR3D_TOUR_FROM cut indexes.
function Get-TourMapsOf($World) {
    $byId = @{}
    foreach ($m in @($World.maps)) { $byId["$($m.id)"] = $m }
    $seen = New-Object System.Collections.Generic.List[string]
    $has = @{}
    $roots = @('bedroom')
    foreach ($r in @($World.respawns)) { $roots += "$($r.map)"; $roots += "$($r.fly_map)" }
    $roots += @($byId.Keys | Where-Object { $_ -like '*_harbor' })
    foreach ($r in $roots) { if ($r -and $byId.ContainsKey($r) -and -not $has.ContainsKey($r)) { $has[$r] = $true; $seen.Add($r) } }
    for ($i = 0; $i -lt $seen.Count; $i++) {
        $m = $byId[$seen[$i]]
        $next = @(@($m.warps) | ForEach-Object { "$($_.map)" }) + @(@($m.connections) | ForEach-Object { "$($_.map)" })
        foreach ($n in $next) { if ($n -and $byId.ContainsKey($n) -and -not $has.ContainsKey($n)) { $has[$n] = $true; $seen.Add($n) } }
    }
    $sorted = [string[]]$seen.ToArray()
    [Array]::Sort($sorted, [StringComparer]::Ordinal)
    return $sorted
}

# The plan for a few NAMED maps of the game's whole list ($All, in the game's own order): one batch per map, its `from` the
# map's index in $All, so the game's cut (ride_smoke.rs Step::TourAll: skip(from).take(count), count 1) is exactly that map.
# The id is made from each map with its index: a game whose list moved a map is a new plan. A name not in $All stops here.
function New-TourPlanOf([string]$PlanDir, [string[]]$All, [string[]]$Named, [string]$Build) {
    $unknown = @($Named | Where-Object { $All -cnotcontains $_ })
    if ($unknown.Count) { throw "-TourMaps names no map of the game under test: $($unknown -join ', ')" }
    $picked = @($All | Where-Object { $Named -ccontains $_ })
    $at = @($picked | ForEach-Object { "$_@$([Array]::IndexOf([string[]]$All, "$_"))" })
    $planFile = Join-Path $PlanDir 'plan.json'
    $id = Get-TourPlanId $at 1
    if (Test-Path -LiteralPath $planFile) {
        try { $old = Get-Content -LiteralPath $planFile -Raw -Encoding UTF8 | ConvertFrom-Json }
        catch { throw "the tour plan $planFile cannot be read: $($_.Exception.Message)" }
        if ("$($old.plan_id)" -eq $id) { return $old }
    }
    $batches = @()
    $n = 0
    foreach ($m in $picked) {
        # Its own name (maps-<map>), never the whole tour's tour-NNN: a batch's run folder is named by it, so the two tours never share one.
        $batches += [pscustomobject]@{ n = $n; name = "maps-$m"; from = [Array]::IndexOf([string[]]$All, "$m"); maps = @("$m") }
        $n++
    }
    $plan = [pscustomobject]@{ plan_id = $id; build = $Build; batch_size = 1; maps_total = $picked.Count; batches = $batches }
    Write-TourFile $planFile $plan
    return $plan
}

# Whole into a file beside it, then renamed over its place.
function Write-TourFile([string]$Path, $Object) {
    $dir = Split-Path $Path -Parent
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $tmp = "$Path.$([guid]::NewGuid().ToString('N')).tmp"
    [IO.File]::WriteAllText($tmp, (ConvertTo-Json -InputObject $Object -Depth 8), (New-Object Text.UTF8Encoding($false)))
    if (Test-Path -LiteralPath $Path) { [IO.File]::Replace($tmp, $Path, [NullString]::Value) } else { [IO.File]::Move($tmp, $Path) }
}

function Get-TourResultPath([string]$PlanDir, $Batch) { Join-Path $PlanDir ('batch-{0:D3}.result.json' -f [int]$Batch.n) }

# The batches of this plan that have no result (a result of another plan id does not count).
function Get-MissingTourBatches([string]$PlanDir, $Plan) {
    $missing = @()
    foreach ($b in @($Plan.batches)) {
        $file = Get-TourResultPath $PlanDir $b
        $have = $false
        if (Test-Path -LiteralPath $file) {
            try { $r = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json; $have = ("$($r.plan_id)" -eq "$($Plan.plan_id)" -and [int]$r.batch -eq [int]$b.n) } catch { $have = $false }
        }
        if (-not $have) { $missing += $b }
    }
    return $missing
}

# Writes a batch's result, whole and final (the plan's id and the batch's number are put in; $Result is a hashtable).
function Save-TourResult([string]$PlanDir, $Plan, $Batch, $Result) {
    $out = [ordered]@{ plan_id = "$($Plan.plan_id)"; batch = [int]$Batch.n; name = "$($Batch.name)"; maps = @($Batch.maps); written = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') }
    foreach ($p in $Result.GetEnumerator()) { $out[$p.Key] = $p.Value }
    Write-TourFile (Get-TourResultPath $PlanDir $Batch) $out
}

# Makes the missing batches, one after the other. $Run is called with the batch; it either writes the batch's result itself
# (Save-TourResult, as the batch's own process does) or returns it (a hashtable) to be written here, or returns $null when the batch made none.
# Returns the batches that still have no result.
function Invoke-TourBatches([string]$PlanDir, $Plan, [scriptblock]$Run) {
    foreach ($b in @(Get-MissingTourBatches $PlanDir $Plan)) {
        $r = & $Run $b
        if ($r -is [System.Collections.IDictionary]) { Save-TourResult $PlanDir $Plan $b $r }
    }
    return @(Get-MissingTourBatches $PlanDir $Plan)
}
