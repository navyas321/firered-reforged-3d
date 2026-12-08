# Proves a tour is a list of batches and that running it makes only the missing ones (tools/tour-plan.ps1; design T5).
# No game, GPU or ROM: the batch runner here is a stand-in that writes (or does not write) a result as a batch's own process does.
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
    # A result file that is not whole counts as no result.
    Set-Content -Encoding ascii (Get-TourResultPath $dir2 $plan2.batches[0]) '{ "plan_id": '
    Check (@(Get-MissingTourBatches $dir2 $plan2).Count -eq 1) 'a result file that is cut off is no result'
} finally {
    if (Test-Path $top) { Remove-Item -Recurse -Force $top }
}
if ($wrong.Count) { Write-Output ('test-tour-plan FAILED: ' + ($wrong -join '; ')); exit 1 }
Write-Output 'test-tour-plan: a tour stopped half way and started again makes only the missing batches'
