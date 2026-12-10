# The release gate (row release-gate-launches-the-built-game, D-925): before a release publishes, the game BUILT FOR THAT RELEASE is
# started once on the proof copy, through the play-test tools (never the exe by hand), visits the fixed short list of
# tools\release-gate.json (a house, a route, a cave, a town, one battle that draws both battlers), and the gate fails on any error
# line of the game's log (tools\release_gate_scan.py is the rule, no list of errors allowed) or any still not made. A failure stops
# the publish and names the first error. The stills are kept for one picture read; the gate does not wait for it.
#
# WHAT THIS PROVES, plainly: the built GAME (this exe, its shaders and data) draws and loads on an imported copy. It does NOT prove
# Setup's own import: the copy was imported by an earlier Setup. That stays proven by the owner install after the release.
#
# usage: release-gate.ps1 -Exe <the release's game exe (CI's game-exe)> -Wt <worktree at the exe's head> -Assets <proof copy game folder> -Release <version>
#        [-Config <json>] [-Media <folder>]
# The game's data is FR3D_GAME_DATA (the folder the exe was built with), set by the caller as shader-proof-job.ps1 does.
# Exit codes: 0 the gate passed; 41 the gate FAILED (an error line, a missing still, a battle or tour that did not pass: the last
# line printed before the summary is "GATE FAILED: <first fault>"); 42 the gate could not run (preflight refused, no exe, the tour or
# the battle did not end: "GATE NOT RUN: <why>"). The cut never retries either (a retry is for a network step, not a fault).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
param(
    [Parameter(Mandatory = $true)][string]$Exe, [Parameter(Mandatory = $true)][string]$Wt, [Parameter(Mandatory = $true)][string]$Assets,
    [Parameter(Mandatory = $true)][string]$Release, [string]$Config = '', [string]$Media = ''
)
$ErrorActionPreference = 'Stop'
$Tools = $PSScriptRoot
$Wt = [IO.Path]::GetFullPath($Wt)
$FB = Split-Path $Wt -Parent
if (-not $Config) { $Config = Join-Path $Tools 'release-gate.json' }
if (-not $Media) { $Media = if ($env:FR3D_PLAYTEST_MEDIA) { $env:FR3D_PLAYTEST_MEDIA } else { Join-Path $FB 'playtest-media' } }
$PT = if ($env:FR3D_PLAYTEST_DIR) { $env:FR3D_PLAYTEST_DIR } else { Join-Path $FB 'playtest' }
function Say([string]$t) { Write-Output "gate: $t" }
function Stop-NotRun([string]$why) { Write-Output "GATE NOT RUN: $why"; exit 42 }
function Stop-Failed([string]$line) { Write-Output $line; exit 41 }

try {
    if (-not (Test-Path -LiteralPath $Exe)) { Stop-NotRun "the game exe is not at $Exe" }
    if (-not (Test-Path -LiteralPath $Assets)) { Stop-NotRun "the proof copy is not at $Assets" }
    $cfg = Get-Content -LiteralPath $Config -Raw -Encoding UTF8 | ConvertFrom-Json
    $maps = @($cfg.tour_maps)
    $py = (Get-Command python -ErrorAction Stop).Source
    $pt = Join-Path $Tools 'playtest.ps1'
    $rs = Join-Path $Tools 'run-smoke.ps1'
    $scan = Join-Path $Tools 'release_gate_scan.py'
    $start = Get-Date
    Say "release ${Release}: exe $Exe, proof copy $Assets, tour $($maps -join ',') and the $($cfg.battle.case) battle"

    # 1. the checks every play-test run makes first: a clean build stamp, a copy that lacks nothing the exe's own recipes add.
    $pre = & powershell -NoProfile -ExecutionPolicy Bypass -File $pt -Preflight -Exe $Exe -Wt $Wt -Assets $Assets *>&1
    $pre | ForEach-Object { Write-Output "gate: preflight: $_" }
    if ($LASTEXITCODE) { Stop-NotRun "the play-test preflight refused (exit $LASTEXITCODE): $((($pre | Select-Object -Last 1) | Out-String).Trim())" }

    # 2. the tour: one game per batch, each batch writes its result whole when the game ended its list.
    $tour = & powershell -NoProfile -ExecutionPolicy Bypass -File $pt -Tour -TourMaps ($maps -join ',') -Exe $Exe -Wt $Wt -Assets $Assets *>&1
    $tour | ForEach-Object { Write-Output "gate: tour: $_" }
    if (-not ($tour -match 'tour: ended')) { Stop-NotRun 'the tour did not reach its "tour: ended" line' }
    $results = @(Get-ChildItem -LiteralPath (Join-Path $PT 'tour') -Recurse -File -Filter 'batch-*.result.json' -ErrorAction SilentlyContinue |
        Where-Object { $_.LastWriteTime -ge $start } | ForEach-Object { Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8 | ConvertFrom-Json })
    $logs = @(); $stills = @(); $got = @{}
    foreach ($r in $results) {
        if ($r.game_passed -ne $true -or @($r.failed).Count) { Stop-Failed "GATE FAILED: tour batch $($r.name) did not pass: $((@($r.failed) | ForEach-Object { "$_" }) -join '; ')" }
        foreach ($m in @($r.pictured)) { $got["$m"] = $r.run_dir }
        $logs += @(Get-ChildItem -LiteralPath $r.run_dir -File -Filter '*-errors.log' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    }
    foreach ($m in $maps) {
        if (-not $got.ContainsKey($m)) { Stop-Failed "GATE FAILED: still tour map $m was not pictured by any batch of this run" }
        $stills += (Join-Path $got[$m] "tour-$m-top.png")
    }

    # 3. the battle: one case of the battle-flow smoke, hidden, through the one runner.
    $name = 'release-gate-battle'
    $res = & $rs -Mode $cfg.battle.smoke -Exe $Exe -Assets $Assets -Arguments @("--$($cfg.battle.smoke)", '--battle-flow-cases', "$($cfg.battle.case)") -Name $name -TimeoutSeconds ([int]$cfg.battle.timeout_seconds)
    if (-not $res -or -not $res.run_dir) { Stop-NotRun 'the battle run gave no result' }
    $runDir = "$($res.run_dir)"
    Say "battle run $runDir"
    $logs += @(Get-ChildItem -LiteralPath $runDir -File -Filter '*-errors.log' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    $bpics = @(Get-ChildItem -LiteralPath $runDir -File -Filter "battle-flow-$($cfg.battle.case)-*.png" -ErrorAction SilentlyContinue)
    if (-not $bpics.Count) { Stop-Failed "GATE FAILED: still no picture of the $($cfg.battle.case) battle (battle-flow-$($cfg.battle.case)-*.png) in $runDir" }
    $stills += @($bpics | ForEach-Object { $_.FullName })

    # 4. the rule: the first error line of any log, or a still not made, is the failure.
    $a = @('-I', $scan); foreach ($l in $logs) { $a += @('--log', $l) }; foreach ($s in $stills) { $a += @('--still', $s) }
    $verdict = & $py @a
    $code = $LASTEXITCODE
    $verdict | ForEach-Object { Write-Output $_ }

    # 5. the stills are kept under the release's name and listed for the picture read (playtest-media\index.json -> read-list.json); no wait.
    $dest = Join-Path $Media ("release-" + ($Release -replace '[^\w.-]+', '_'))
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $rows = @()
    foreach ($s in $stills) {
        if (-not (Test-Path -LiteralPath $s)) { continue }
        $to = Join-Path $dest ([IO.Path]::GetFileName($s)); Copy-Item -LiteralPath $s -Destination $to -Force
        $mp = ''; if ($to -match 'tour-(.+)-top[.]png$') { $mp = $Matches[1] }
        $rows += [ordered]@{ leg = "release-$Release"; beat = ''; map = $mp; run = (Split-Path (Split-Path $s -Parent) -Leaf); record = ''; path = $to; at = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') }
    }
    $idxFile = Join-Path $Media 'index.json'
    $cur = @(); if (Test-Path -LiteralPath $idxFile) { $cur = @(Get-Content -LiteralPath $idxFile -Raw -Encoding UTF8 | ConvertFrom-Json) }
    $keep = @($cur | Where-Object { "$($_.leg)" -ne "release-$Release" })
    (ConvertTo-Json -InputObject (@($keep) + @($rows)) -Depth 6) | Set-Content -LiteralPath $idxFile -Encoding UTF8
    $tmpNotes = Join-Path $dest 'notes.md'
    & powershell -NoProfile -ExecutionPolicy Bypass -File $pt -Notes -Out $tmpNotes *>&1 | Out-Null   # -Notes ends by writing read-list.json from the media index
    Say "$($stills.Count) stills kept in $dest and listed in $(Join-Path $PT 'read-list.json')"
    if ($code -ne 0) { exit 41 }
    Write-Output "gate: passed in $([int]((Get-Date) - $start).TotalMinutes) minutes"
    exit 0
} catch {
    Stop-NotRun "the gate itself stopped: $($_.Exception.Message)"
}
