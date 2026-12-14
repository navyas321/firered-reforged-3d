# Proves a tour is a list of batches and that running it makes only the missing ones (tools/tour-plan.ps1; design T5).
# No game, GPU or ROM: the batch runner here is a stand-in that writes (or does not write) a result as a batch's own process does.
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tour-plan.ps1')
$top = Join-Path ([IO.Path]::GetTempPath()) ("fr3d-tour-plan-test-" + $PID)
$wrong = @()
function Check([bool]$Ok, [string]$Said) { if (-not $Ok) { $script:wrong += $Said; Write-Output "WRONG: $Said" } else { Write-Output "ok: $Said" } }
try {
    $maps = @(1..7 | ForEach-Object { 'map_{0:D2}' -f $_ })
    $dir = Join-Path $top 'build-a'
    $plan = New-TourPlan $dir $maps 3 'stamp-made-by-the-test'
    Check (@($plan.batches).Count -eq 3 -and @($plan.batches[2].maps).Count -eq 1 -and $plan.batches[1].from -eq 3) 'seven maps in batches of three: 3, 3 and 1, each with its first index'
    Check ((@($plan.batches | ForEach-Object { $_.maps }) -join ',') -eq ($maps -join ',')) 'the batches hold every map once, in order'
    Check (@(Get-MissingTourBatches $dir $plan).Count -eq 3) 'a new plan has every batch missing'

    # First start: batch 1's game dies and writes nothing; the others write their results.
    $ran = New-Object System.Collections.Generic.List[string]
    $left = @(Invoke-TourBatches $dir $plan { param($b); $ran.Add($b.name); if ([int]$b.n -eq 1) { return $null }; return @{ passed = $true } })
    Check ($ran.Count -eq 3 -and $left.Count -eq 1 -and $left[0].name -eq 'tour-001') 'the first start tries three batches; the one that wrote nothing is the only one left'

    # The restart makes only that one, and a result already written is never made again.
    $before = (Get-Item (Get-TourResultPath $dir $plan.batches[0])).LastWriteTimeUtc
    $ran.Clear()
    $left = @(Invoke-TourBatches $dir $plan { param($b); $ran.Add($b.name); return @{ passed = $true } })
    Check ($ran.Count -eq 1 -and $ran[0] -eq 'tour-001' -and $left.Count -eq 0) 'the restart runs only the batch with no result'
    Check ((Get-Item (Get-TourResultPath $dir $plan.batches[0])).LastWriteTimeUtc -eq $before) 'a result that was written is not touched again'
    $ran.Clear()
    $left = @(Invoke-TourBatches $dir $plan { param($b); $ran.Add($b.name) })
    Check ($ran.Count -eq 0 -and $left.Count -eq 0) 'a finished tour started again makes nothing'

    # A batch's own process may write its result itself (Save-TourResult); the driver then counts it.
    $dir2 = Join-Path $top 'build-b'
    $plan2 = New-TourPlan $dir2 $maps 4 'stamp-two'
    $left = @(Invoke-TourBatches $dir2 $plan2 { param($b); Save-TourResult $dir2 $plan2 $b @{ passed = $true }; return $null })
    $r1 = Get-Content -Raw (Get-TourResultPath $dir2 $plan2.batches[1]) | ConvertFrom-Json
    Check ($left.Count -eq 0 -and $r1.plan_id -eq $plan2.plan_id -and [int]$r1.batch -eq 1 -and @($r1.maps).Count -eq 3) 'a batch that writes its own result: it is final, with the plan, the batch and its maps in it'
    Check (-not (Get-ChildItem $dir2 -Filter '*.tmp')) 'no half-written file is left beside the results'

    # The same maps and size give the same plan back; other maps or another size give a new plan whose results do not count.
    $again = New-TourPlan $dir $maps 3 'stamp-made-by-the-test'
    Check ($again.plan_id -eq $plan.plan_id) 'the same maps and size read the plan that is there'
    $other = New-TourPlan $dir $maps 2 'stamp-made-by-the-test'
    Check ($other.plan_id -ne $plan.plan_id -and @(Get-MissingTourBatches $dir $other).Count -eq @($other.batches).Count) 'another batch size is a new plan: the old results are not counted'
    # -TourMaps, on the game's real map list (data\world.json, made by tools\make_data.ps1 before this test in CI; missing stops the test):
    # the list is the tour's own walk (Get-TourMapsOf, the rule ride_smoke.rs's tour uses), and each named map's batch starts at that map's
    # index in it, so the cut ride_smoke.rs makes (Step::TourAll: skip(from).take(1)) is exactly that map, in the list's order whatever
    # order the maps were named in. A name the list lacks stops it, and so does a name in other letter case.
    $worldFile = Join-Path (Split-Path $PSScriptRoot -Parent) 'data\world.json'
    if (-not (Test-Path -LiteralPath $worldFile)) { throw "the game's map data is not there: $worldFile (run tools\make_data.ps1)" }
    $all = @(Get-TourMapsOf ([IO.File]::ReadAllText($worldFile, [Text.Encoding]::UTF8) | ConvertFrom-Json))
    $i2, $i3 = [Array]::IndexOf([string[]]$all, 'route2'), [Array]::IndexOf([string[]]$all, 'route3')
    Check ($i2 -ge 0 -and $i3 -ge 0) "the tour's walk of world.json reaches route2 (at $i2) and route3 (at $i3) of $($all.Count) maps"
    $dir3 = Join-Path $top 'build-maps'
    $named = New-TourPlanOf $dir3 $all @('route3', 'route2') 'stamp-maps'
    $froms = @($named.batches | ForEach-Object { "$($_.maps -join ',')@$($_.from)" }) -join ';'
    Check ($froms -eq "route2@$i2;route3@$i3") "each named map is one batch starting at its own index in the game's list, in the list's order ($froms)"
    $names = @($named.batches | ForEach-Object { $_.name }) -join ';'
    Check ($names -eq 'maps-route2;maps-route3') "a named map's batch has its own name, never the whole tour's tour-NNN run folder ($names)"
    $cuts = @($named.batches | ForEach-Object { (@($all | Select-Object -Skip ([int]$_.from) -First ([int]$named.batch_size)) -join ',') + '=' + ($_.maps -join ',') })
    Check (($cuts -join ';') -eq 'route2=route2;route3=route3') "the list cut at each batch's from, one map long, is that batch's map ($($cuts -join ';'))"
    $planTime = (Get-Item (Join-Path $dir3 'plan.json')).LastWriteTimeUtc
    $back = New-TourPlanOf $dir3 $all @('route2', 'route3') 'stamp-maps-again'
    Check ($back.plan_id -eq $named.plan_id -and $back.build -eq 'stamp-maps' -and (Get-Item (Join-Path $dir3 'plan.json')).LastWriteTimeUtc -eq $planTime) 'the same maps named again read the plan that is there (not written again)'
    $moved = @($all | Select-Object -Skip 1)
    Check ((New-TourPlanOf $dir3 $moved @('route2', 'route3') 'stamp-maps').plan_id -ne $named.plan_id) 'a game whose list moved the maps is a new plan'
    foreach ($bad in @('route99', 'Route2')) {
        $refused = $false
        try { [void](New-TourPlanOf $dir3 $all @('route3', $bad) 'stamp-maps') } catch { $refused = "$($_.Exception.Message)" -clike "*$bad*" }
        Check $refused "a map the game lacks ($bad) is named and stops the plan"
    }
    Set-Content -Encoding ascii (Join-Path $dir3 'plan.json') '{ "plan_id": '
    $broken = $false
    try { [void](New-TourPlanOf $dir3 $all @('route2') 'stamp-maps') } catch { $broken = "$($_.Exception.Message)" -like '*cannot be read*' }
    Check $broken 'a plan file that cannot be read stops the plan, named'
    # A result file that is not whole counts as no result.
    Set-Content -Encoding ascii (Get-TourResultPath $dir2 $plan2.batches[0]) '{ "plan_id": '
    Check (@(Get-MissingTourBatches $dir2 $plan2).Count -eq 1) 'a result file that is cut off is no result'
} finally {
    if (Test-Path $top) { Remove-Item -Recurse -Force $top }
}
if ($wrong.Count) { Write-Output ('test-tour-plan FAILED: ' + ($wrong -join '; ')); exit 1 }
Write-Output 'test-tour-plan: a tour stopped half way and started again makes only the missing batches'
