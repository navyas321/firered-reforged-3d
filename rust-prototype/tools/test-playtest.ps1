# Proves tools/playtest.ps1 (the play test runner and its queue) through its real path, with a stand-in program for the
# game, so it needs no game, GPU or ROM (no CI job runs it since D-1069). The runner's own rounds are played in a temporary folder:
#   round 1  K01 in one place, a game stopped on purpose (a timeout) in the other: K01 is reached, the queue holds one
#            game-died record
#   round 2  the same again: K01 stays reached, the game-died record is the SAME file with count 2 (the design's proof of piece 3)
#   round 3  K02 from K01's end state: the stand-in writes a stuck fault; the record, the table (bug) and the skip (a made
#            state, marked, handed to the legs after it)
#   brief    the brief carries the record's facts and the branch
#   prove    the same fault again adds a seen row to the same record and is not fixed; the fault gone, the record is fixed,
#            its leg is reached (the design's proof of piece 5)
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$top = Join-Path ([IO.Path]::GetTempPath()) ("fr3d-playtest-test-" + $PID)
$wt = Join-Path $top 'wt'
$tools = Join-Path $wt 'rust-prototype\tools'
New-Item -ItemType Directory -Force $tools | Out-Null
foreach ($f in 'playtest.ps1', 'run-smoke.ps1', 'run-keep.ps1', 'run-shaders.ps1', 'pc-lock.ps1', 'exe-stamp.ps1', 'tour-plan.ps1') { Copy-Item -Force (Join-Path $here $f) $tools }
$playtest = Join-Path $tools 'playtest.ps1'
@'
{ "legs": [
  { "id": "K01", "start": "NEW GAME", "after": "", "end": "B2", "proofs": ["FLAG_ONE"], "makes": { "flags": ["FLAG_ONE"] } },
  { "id": "K02", "start": "K01", "after": "B2", "end": "C2", "proofs": ["FLAG_TWO"], "makes": { "flags": ["FLAG_TWO"] } },
  { "id": "K03", "start": "K02", "after": "C2", "end": "D1", "proofs": [], "makes": { "flags": [] } },
  { "id": "K04", "start": "K03", "after": "D1", "end": "E1", "proofs": [], "written": false, "makes": { "flags": [] } },
  { "id": "K05", "start": "K04", "after": "E1", "end": "F1", "proofs": [], "makes": { "flags": [] } }
], "seeds": [ { "id": "K05" } ], "checks": [
  { "id": "C01", "title": "a check", "written": true, "mode": "ride-smoke", "arguments": ["--ride-smoke"], "env": { "FR3D_RIDE_SMOKE": "flight" }, "owed": "the rest of it" },
  { "id": "C02", "title": "a check with no smoke", "written": false, "owed": "a smoke that plays it" }
] }
'@ | Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\playtest-route.json')
# The route is a real commit of the test's own tree: the build the runs below carry is that commit, so a reached leg's route at its run's commit is readable (-Init compares
# its proofs with the route as it is now) and unchanged.
& git -C $wt init -q
& git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/playtest-route.json
& git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'the route'
$routeCommit = (& git -C $wt rev-parse HEAD).Trim()
$stub = Join-Path $top 'stand-in.ps1'
@'
$leg = $env:FR3D_STORY_LEG
$dir = (Get-Location).Path
$commit = $env:FR3D_TEST_COMMIT
$started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
if ($args -contains '--make-state') {
    $i = [array]::IndexOf($args, '--make-state')
    # The route form: --make-state <route file>#<leg> --out <path> [--from <state>] [--skipped-leg L --bug ID]
    $out = $args[[array]::IndexOf($args, '--out') + 1]
    if (-not ($args[$i + 1] -match 'playtest-route\.json#K\d+$')) { exit 1 }
    $env0 = if ($env:FR3D_STORY_LEG) { $env:FR3D_STORY_LEG } else { '' }
    Set-Content -Encoding ascii (Join-Path (Get-Location).Path 'make-args.txt') ($args -join ' ')
    Set-Content -Encoding ascii $out '{"made":true,"state":{"map":"m1","position":[1,1]}}'
    Set-Content -Encoding ascii ($out + '.made.json') '{"made_by":"state-maker"}'
    exit 0
}
("from=$($env:FR3D_STORY_FROM);after=$($env:FR3D_STORY_AFTER);act=$($env:FR3D_STORY_ACT);train=$($env:FR3D_STORY_TRAIN_TO);stop=$($env:FR3D_STORY_STOP_AFTER);bt=$($env:RUST_BACKTRACE)") | Set-Content -Encoding ascii (Join-Path $dir 'story-env.txt')
if ($env:FR3D_TEST_GPU_LOST) {
    # The graphics device lost under the game, then the swap chain's panic: the game's watch writes its minute line, the loss and the memory at
    # the loss to its error stream (gpu_watch.rs eprintln), which run-smoke keeps as story-smoke-errors.log.
    [Console]::Error.WriteLine('[gpu] memory at 60000 ms: own 2100 MiB of a budget of 11200 MiB (the adapter''s memory), own 300 MiB of 15800 MiB (shared system memory); game instances running 5')
    # FR3D_TEST_GPU_LOST = the loss's ms (a number), so each loss of a test has its own numbers; 'yes' = 61234.
    $ms = if ("$($env:FR3D_TEST_GPU_LOST)" -match '^\d+$') { "$($env:FR3D_TEST_GPU_LOST)" } else { '61234' }
    [Console]::Error.WriteLine("[gpu] device lost at $ms ms: Unknown: Unexpected error variant (driver implementation is at fault)")
    [Console]::Error.WriteLine("[gpu] memory at the loss, $ms ms: own 2400 MiB of a budget of 11200 MiB (the adapter's memory), own 310 MiB of 15800 MiB (shared system memory); game instances running 6")
    [Console]::Error.WriteLine('thread panicked: Couldn''t get swap chain texture')
    # A frame spike before the loss: it goes into the device-lost record's log tail, never a record of its own.
    Set-Content -Encoding ascii (Join-Path $dir 'story-spikes.json') '[{"map":"m1","ms":900,"frame":12,"cell":[1,1],"beat":"D1"}]'
    Set-Content -Encoding ascii (Join-Path $dir 'story-fault.json') '{"kind":"panic","text":"Couldn''t get swap chain texture","map":"m1","cell":[1,1],"beat":"D1","act":0,"act_text":"Go","signature":"panic|window/mod.rs:270"}'
    if ($leg) {
        # A story leg had reached a beat before the loss (its result, the shape the game writes): a lost run's beats are not the row's.
        $lostRes = [ordered]@{ passed = $false; picture_run = $false; leg = $false; beats = @('D1'); reached = @([ordered]@{ beat = 'D1'; frame = 100; map = 'm1' }); stopped_at = $null; pictures = @(); frames = 300; error = 'device lost'; log = @('lost'); commit = $commit; started = $started }
        (ConvertTo-Json -InputObject $lostRes -Depth 6) | Set-Content -Encoding ascii (Join-Path $dir 'story-smoke-result.json')
    }
    exit 101
}
# A probe (a game the runner stops on purpose): after the loss above, so a probe whose device is lost loses it too.
if ($env:FR3D_PLAYTEST_PROBE) { Set-Content -Encoding ascii (Join-Path $dir 'story-progress.json') ('{"beat":"' + $env:FR3D_TEST_BEAT + '"}'); Start-Sleep -Seconds 60; exit 0 }
if ($env:FR3D_TEST_CUT) {
    # A leg cut by the clock before any beat, in act 2 on cell (4, 4): the first run began on (1, 1) and moved, the second began on the saved cell (4, 4) and did not.
    $actText = 'Go'
    $trainTo = 'null'
    if ($env:FR3D_TEST_TRAIN) {
        # The walker's Train act: the stand-in writes what the walker writes (story_smoke.rs), one "the lead is level N" line per level it reports, in the
        # error stream the run keeps as story-smoke-errors.log. FR3D_TEST_TRAIN = the levels, comma apart (K04's real rounds: 16,17 / 17,18,19 / 19,20 / 20).
        $actText = 'Train(\"route4\", Leader(\"TRAINER_LEADER_MISTY\"), \"cerulean_center\")'
        foreach ($lv in ($env:FR3D_TEST_TRAIN -split ',')) { [Console]::Error.WriteLine("[story-smoke] training on route4: the lead is level $lv") }
        # The level the Train act trains to, as the walker's progress names it (story_watch.rs train_to): MISTY's top, 21.
        $trainTo = '21'
    }
    Set-Content -Encoding ascii (Join-Path $dir 'story-progress.json') ('{"act":2,"act_text":"' + $actText + '","train_to":' + $trainTo + ',"map":"m1","cell":[4,4],"beat":"F1","script_label":"' + $env:FR3D_TEST_LABEL + '"}')
    Set-Content -Encoding ascii (Join-Path $dir 'story-state-leg.json') '{"state":{"map":"m1","position":[4,4]}}'
    $cut = [ordered]@{ passed = $true; picture_run = $false; leg = $true; beats = @('F1'); reached = @(); stopped_at = $null; pictures = @(); frames = 500; error = $null; log = @('cut'); commit = $commit; started = $started }
    (ConvertTo-Json -InputObject $cut -Depth 6) | Set-Content -Encoding ascii (Join-Path $dir 'story-smoke-result.json')
    exit 0
}
$all = @{ K01 = @('B1', 'B2'); K02 = @('C1', 'C2'); K03 = @('D1') }[$leg]
$beats = @($all)
if ($env:FR3D_STORY_AFTER) { $at = [array]::IndexOf($beats, $env:FR3D_STORY_AFTER); if ($at -ge 0) { $beats = @($beats | Select-Object -Skip ($at + 1)) } }
$stop = [array]::IndexOf($beats, $env:FR3D_STORY_STOP_AFTER)
if ($stop -ge 0) { $beats = @($beats | Select-Object -First ($stop + 1)) }
[Console]::Error.WriteLine([char]27 + '[31mERROR' + [char]27 + '[0m bevy_asset::server: Path not found: C:\x\runs\abc\assets\textures/test_ground.png')
$reached = @()
$stopped = $null
$passed = $true
if ($leg -eq 'K02' -and $env:FR3D_TEST_K02 -ne 'good') {
    $beats | Select-Object -First 1 | ForEach-Object { $reached = @() }
    # D-1148: a run stuck after its first beat (the walker's fault, the game's fine): the beat reached, and its state, are left.
    if ($env:FR3D_TEST_K02 -eq 'after-one') {
        $reached = @([ordered]@{ beat = 'C1'; frame = 100; map = 'm1' })
        Set-Content -Encoding ascii (Join-Path $dir 'story-state-01.json') '{"state":{"map":"m1","position":[2,2]}}'
    }
    # D-1148 (the place): a stuck run with the game free (the watcher's own words: script running false, locked false, battle false) leaves the
    # state the game stood in and the progress with its act.
    $stuckText = 'nothing changed for 7200 frames'
    if ($env:FR3D_TEST_K02 -eq 'free-stuck') {
        $stuckText = 'nothing changed in 7200 frames (38 s): map m1 (1, 2), act 4 of 9 (Talk), script running false [M1_EventScript_X], locked false, battle false, last line x'
        Set-Content -Encoding ascii (Join-Path $dir 'story-fault-state.json') '{"state":{"map":"m1","position":[1,2]}}'
        Set-Content -Encoding ascii (Join-Path $dir 'story-progress.json') '{"act":4,"act_text":"Talk","beat":"C1","map":"m1","cell":[1,2],"script_label":"M1_EventScript_X","train_to":null}'
    }
    Set-Content -Encoding ascii (Join-Path $dir 'story-fault.json') ('{"kind":"stuck","text":"' + $stuckText + '","map":"m1","cell":[1,2],"script_label":"M1_EventScript_X","beat":"C1","act":3,"act_text":"Talk","signature":"stuck|m1|OWN_SIG"}')
    $stopped = 'C1: not reached in 57600 frames'
    Set-Content -Encoding ascii (Join-Path $dir 'story-stopped.png') 'not really a picture'
    $passed = $false
} else {
    for ($n = 0; $n -lt $beats.Count; $n++) {
        $reached += [ordered]@{ beat = $beats[$n]; frame = 100 + $n; map = $(if ($leg -eq 'K01') { "m$($n + 1)" } else { 'm1' }) }
        Set-Content -Encoding ascii (Join-Path $dir ('story-{0:D2}.png' -f ($n + 1))) 'not really a picture'
        Set-Content -Encoding ascii (Join-Path $dir ('story-state-{0:D2}.json' -f ($n + 1))) '{"state":{"map":"m1","position":[1,1]}}'
    }
    if ($leg -eq 'K01') { Set-Content -Encoding ascii (Join-Path $dir 'story-spikes.json') '[{"map":"m1","ms":900,"frame":12,"cell":[1,1],"beat":"B1","own_ms":640,"slowest":"letsgo_swap","slowest_ms":702,"cpu_ms":640,"busy_pct":31,"walker_ms":0,"machine":"own 900 MiB of a budget of 11200 MiB; game instances running 1"}]' }
}
$json = [ordered]@{ passed = $passed; picture_run = $false; leg = $false; beats = $beats; reached = $reached; stopped_at = $stopped; pictures = @(); frames = 500; error = $null; log = @('a line'); commit = $commit; started = $started }
(ConvertTo-Json -InputObject $json -Depth 6) | Set-Content -Encoding ascii (Join-Path $dir 'story-smoke-result.json')
exit $(if ($passed) { 0 } else { 1 })
'@ | Set-Content -Encoding ascii $stub
$env:FR3D_PLAYTEST_DIR = Join-Path $top 'playtest'
$env:FR3D_PC_LOCK = Join-Path $top 'pc-heavy.lock'
$env:FR3D_PLAYTEST_STANDIN = $stub
$env:FR3D_PLAYTEST_MEDIA = Join-Path $top 'playtest-media'
# The map names the cause key takes out of a signature: the game data folder's world.json (the game under test's own list).
$gameData = Join-Path $top 'game-data'
New-Item -ItemType Directory -Force $gameData | Out-Null
'{ "maps": [ { "id": "alpha_town" }, { "id": "beta_cave" }, { "id": "gamma_road" }, { "id": "test_map" } ] }' | Set-Content -Encoding ascii (Join-Path $gameData 'world.json')
$env:FR3D_GAME_DATA = $gameData
# The build is what the exe says: the stand-in carries no stamp, so the test makes a file that does (the stamp is made here, never typed).
$goodStamp = $routeCommit
function New-StampFile([string]$Name, [string]$Stamp) {
    $f = Join-Path $top $Name
    [IO.File]::WriteAllBytes($f, [Text.Encoding]::ASCII.GetBytes("padding FR3D-BUILD-STAMP[$Stamp] padding"))
    return $f
}
$goodFile = New-StampFile 'stamp-good.bin' $goodStamp
$dirtyFile = New-StampFile 'stamp-dirty.bin' ($goodStamp + '-dirty-' + $goodStamp.Substring(0, 12))
$env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = $goodFile
$env:FR3D_TEST_COMMIT = $goodStamp
$wrong = @()
function Check([bool]$Ok, [string]$Said) { if (-not $Ok) { $script:wrong += $Said; Write-Output "WRONG: $Said" } else { Write-Output "ok: $Said" } }
function Run-Playtest([string[]]$Args2) {
    # A child process, as the planner starts it: the runner's own parameters bind as they do from a command line.
    $shell = (Get-Command powershell.exe).Source
    $ErrorActionPreference = "Continue"
    # the runner has no default assets folder (find picture-tools-silent-fallback-to-output-smoke): a stand-in game needs none, so a made empty folder is named
    $stAssets = Join-Path $top 'st-assets'; New-Item -ItemType Directory -Force $stAssets | Out-Null
    $out = & $shell -NoProfile -ExecutionPolicy Bypass -File $playtest @Args2 -Assets $stAssets -Wt $wt 2>&1 | Out-String
    Write-Host ("  [playtest " + ($Args2 -join " ") + "]"); Write-Host (($out -split "`n" | ForEach-Object { "    " + $_.TrimEnd() }) -join "`n")
    return $out
}
function Read-Rec([string]$Folder, [string]$RecId) { Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR "queue\$Folder\$RecId.json") | ConvertFrom-Json }
# A backslash eaten by a patch turns the letters t, r and f after it into TAB, CR and FF inside a path (found in review: the default exe path,
# so no stamp was ever read). No tool script holds a control byte but the line ends.
$ctl = @()
foreach ($f in Get-ChildItem $here -Filter '*.ps1') {
    $line = 1
    foreach ($b in [IO.File]::ReadAllBytes($f.FullName)) { if ($b -eq 10) { $line++ } elseif ($b -lt 32 -and $b -ne 13) { $ctl += "$($f.Name):$line (byte $b)"; break } }
}
Check ($ctl.Count -eq 0) "no tool script holds a control byte: $($ctl -join ', ')"
try {
    # Round 1 and 2: K01 and a game stopped on purpose; twice.
    $env:FR3D_TEST_BEAT = 'Beat one'
    $o1 = Run-Playtest @('-Round', '-Only', 'K01', '-Probe', '-ProbeSeconds', '4')
    $t = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k1 = @($t.rows) | Where-Object { $_.id -eq 'K01' }
    Check ($k1.state -eq 'reached') "round 1: K01 is reached (row says $($k1.state))"
    Check (@($t.rows).Count -eq 7) 'the table holds the 5 legs and the 2 checks of the route'
    $died = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'game-died' })
    Check ($died.Count -eq 1 -and [int]$died[0].count -eq 1) "round 1: one game-died record, count 1 ($($died.Count) found)"
    Check ($died.Count -eq 1 -and $died[0].signature -eq 'game-died|clock|K01' -and $died[0].beat -eq 'Beat one') "a death the clock stopped has no beat in its signature ($($died[0].signature))"
    $assets = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'missing-asset' })
    Check ($assets.Count -eq 1 -and $assets[0].signature -eq 'missing-asset|textures/test_ground.png') "one missing-asset record per path ($(@($assets | ForEach-Object { $_.signature }) -join ', '))"
    $env:FR3D_TEST_BEAT = 'Beat two'
    $o2 = Run-Playtest @('-Round', '-Only', 'K01', '-Probe', '-ProbeSeconds', '4')
    $t = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k1 = @($t.rows) | Where-Object { $_.id -eq 'K01' }
    Check ($k1.state -eq 'reached' -and [int]$k1.runs -eq 1) "round 2: K01 stays reached and is not played again (runs $($k1.runs))"
    $files = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | Where-Object { $_.BaseName -eq $died[0].id })
    $died2 = Read-Rec 'open' $died[0].id
    Check ($files.Count -eq 1 -and [int]$died2.count -eq 2 -and @($died2.seen).Count -eq 2) "round 2: the same game-died file, count 2, two seen rows (count $($died2.count))"
    $assets2 = Read-Rec 'open' $assets[0].id
    Check ([int]$assets2.count -eq 1) 'a leg that did not run again adds no row to the missing-asset record'

    # A run whose game log holds a shader or asset loading error is not a played leg (Get-ShaderErrors), except for the lines of a file or model the game
    # could not FIND: those are the missing-asset record's (Get-MissingAssets), one per path. The real functions, taken out of playtest.ps1 by their syntax tree
    # and run over made logs: a missing .glb is no shader fault and is a missing-asset path; a .glb that is there and fails to load, a missing-file-free
    # bevy_render error and a .wgsl that does not compile each ARE shader faults; a missing .wgsl is a missing-asset path.
    $tree = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $here 'playtest.ps1'), [ref]$null, [ref]$null)
    foreach ($fn in 'Get-Plain', 'Get-Oneline', 'Get-ErrorLogs', 'Test-MissingAssetLine', 'Get-MissingAssets', 'Get-ShaderErrors') {
        $def = $tree.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }, $true)
        if (-not $def) { throw "playtest.ps1 has no function $fn" }
        . ([scriptblock]::Create($def.Extent.Text))
    }
    $pats = $tree.Find({ param($n) $n -is [System.Management.Automation.Language.AssignmentStatementAst] -and $n.Left.Extent.Text -eq '$MissingAssetPatterns' }, $true)
    . ([scriptblock]::Create($pats.Extent.Text))
    $esc = [char]27
    $cases = [ordered]@{
        'a missing .glb'                 = @("${esc}[31mERROR${esc}[0m bevy_asset::server: Path not found: C:\x\assets\letsgo\rooms\vermilion_table.glb", 0, 'letsgo/rooms/vermilion_table.glb')
        'a missing .wgsl'                = @("${esc}[31mERROR${esc}[0m bevy_asset::server: Path not found: C:\x\assets\shaders\letsgo_field.wgsl", 0, 'shaders/letsgo_field.wgsl')
        'a .glb that fails to load'      = @("${esc}[31mERROR${esc}[0m bevy_asset::server: Failed to load asset 'letsgo/rooms/vermilion_table.glb' with asset loader 'GltfLoader': invalid JSON", 1, '')
        'a render error'                 = @("${esc}[31mERROR${esc}[0m bevy_render::render_resource::pipeline_cache: failed to create render pipeline", 1, '')
    }
    foreach ($k in $cases.Keys) {
        $dirA = Join-Path $env:TEMP "fr3d-asset-test-$([guid]::NewGuid().ToString('N'))"
        New-Item -ItemType Directory -Force -Path $dirA | Out-Null
        Set-Content -LiteralPath (Join-Path $dirA 'story-smoke-errors.log') -Value $cases[$k][0] -Encoding ascii
        $sh = @(Get-ShaderErrors $dirA); $ma = @(Get-MissingAssets $dirA)
        $want = [int]$cases[$k][1]
        Check ($sh.Count -eq $want -and ($want -eq 1 -or ($ma.Count -eq 1 -and $ma[0].path -eq $cases[$k][2])) -and ($want -eq 0 -or $ma.Count -eq 0)) "${k}: shader faults $($sh.Count) (want $want), missing-asset paths $(@($ma | ForEach-Object { $_.path }) -join ',')"
    }
    $dirB = Join-Path $env:TEMP "fr3d-asset-test-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory -Force -Path $dirB | Out-Null
    Set-Content -LiteralPath (Join-Path $dirB 'story-smoke-errors.log') -Value @('error: redefinition of srgb_decode', '  --> shaders/letsgo_field.wgsl:201:4') -Encoding ascii
    Check (@(Get-ShaderErrors $dirB).Count -eq 1) 'a .wgsl that does not compile is a shader fault'
    $spikeRec = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | Where-Object { (Get-Content -Raw $_.FullName) -match '"signature":\s*"spike\|m1"' })
    Check ($spikeRec.Count -eq 1) 'story-spikes.json is read: one spike record for map m1'
    $spikeText = if ($spikeRec.Count) { "$((Get-Content -Raw $spikeRec[0].FullName | ConvertFrom-Json).text)" } else { '' }
    Check ($spikeText -match "the worst frame on m1 took 900 ms \(frame 12\); the game's own work in it 640 ms: its slowest timed system letsgo_swap 702 ms, the process's CPU 640 ms, the PC 31% busy; machine: .*game instances running 1") "a spike record carries the game's own work in the frame and the numbers it is judged by (T1): $spikeText"
    $t0 = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k4 = @($t0.rows) | Where-Object { $_.id -eq 'K04' }
    Check ($k4.state -eq 'not-run' -and [int]$k4.runs -eq 0) 'a leg whose route row says written false is never played'

    # Round 3: K02 gets K01's end state and the stand-in writes a stuck fault; the skip makes the state after K02.
    $o3 = Run-Playtest @('-Round', '-Only', 'K02')
    $t = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k2 = @($t.rows) | Where-Object { $_.id -eq 'K02' }
    Check ($k2.state -eq 'bug' -and $k2.bug -like 'BUG-*') "round 3: K02 ends in a bug record (row $($k2.state) $($k2.bug))"
    $stuck = Read-Rec 'open' $k2.bug
    Check ($stuck.signature -eq 'stuck|m1|OWN_SIG' -and $stuck.beat -eq 'C1' -and $stuck.next_beat -eq 'C2' -and $stuck.leg -eq 'K02') "the stuck record has its signature, beat, next beat and leg ($($stuck.signature))"
    Check ((Test-Path ([string]$stuck.state_before)) -and $stuck.start_made -eq $false -and $stuck.after -eq 'B2') 'the record keeps the leg''s start state beside it'
    $env0 = Get-Content -Raw (Join-Path (Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Directory | Select-Object -First 1).FullName 'K02_1\story-env.txt')
    Check ($env0 -match 'from=.*K01\.end\.json;after=B2;act=;train=;stop=C2;bt=1') "the game was given K01's end state, the beat it stands after, the end beat and a backtrace ($env0)"
    Check ($k2.end_made -eq $true -and (Test-Path ([string]$k2.end_state))) 'the skip made the state after K02 (made.json beside it)'
    $mk = Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Filter 'make-args.txt' | Select-Object -First 1
    Check ($mk -and (Get-Content -Raw $mk.FullName) -match '--make-state .*playtest-route\.json#K02 --out .* --from .* --skipped-leg K02 --bug BUG-') 'the skip calls the state-maker with route#leg, --out, --from, --skipped-leg and --bug (no recipe file)'
    Check (-not (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR 'states\K02.recipe.json'))) 'no separate recipe file is written'
    $k3 = @($t.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k3.start_made -eq $true -and $k3.start_after -eq 'C2' -and $k3.state -eq 'not-run') 'K03 starts from the made state, marked made, after C2'

    # Pictures: every one a run took is kept in playtest-media, with the record id, and listed in index.json.
    $idx = @(Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_MEDIA 'index.json') | ConvertFrom-Json)
    $stopRow = @($idx | Where-Object { $_.leg -eq 'K02' -and $_.path -like '*story-stopped.png' })
    $beatRow = @($idx | Where-Object { $_.leg -eq 'K01' -and $_.beat -eq 'B1' -and $_.path -like '*story-01.png' })
    Check ($stopRow.Count -ge 1 -and $stopRow[0].record -eq $k2.bug -and $stopRow[0].beat -eq 'C1' -and $stopRow[0].map -eq 'm1' -and (Test-Path $stopRow[0].path) -and $stopRow[0].path -like "*$($k2.bug)*") 'the stopped picture is kept in playtest-media with the record id, beat and map, and listed in index.json'
    Check ($beatRow.Count -ge 1 -and (Test-Path $beatRow[0].path)) 'a beat picture is kept and listed with its beat'
    # Each still carries the map of the moment it was taken (the result lists a map with each beat), not the map the leg ended on: two stills, two maps.
    $b1Row = @($idx | Where-Object { $_.leg -eq 'K01' -and $_.path -like '*story-01.png' })
    $b2Row = @($idx | Where-Object { $_.leg -eq 'K01' -and $_.path -like '*story-02.png' })
    Check ($b1Row.Count -ge 1 -and $b2Row.Count -ge 1 -and $b1Row[0].beat -eq 'B1' -and $b1Row[0].map -eq 'm1' -and $b2Row[0].beat -eq 'B2' -and $b2Row[0].map -eq 'm2') 'a leg''s two beat stills on two maps are listed each with its own map (B1 on m1, B2 on m2)'
    Check (@(Get-ChildItem $env:FR3D_PLAYTEST_MEDIA -Recurse -File -Filter '*.png').Count -ge 3 -and (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR 'runs'))) 'the run folders are still there (the copies are not moves)'
    $looks = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'look' -and $_.signature -eq 'look|K01|sheet-to-read' })
    Check ($looks.Count -eq 1 -and $looks[0].source -eq 'sheet' -and (Test-Path -LiteralPath $looks[0].picture) -and @(Get-ChildItem $env:FR3D_PLAYTEST_MEDIA -Recurse -File -Filter '*ways.jpg').Count -ge 1) "a leg's look sheet (ways.jpg) is made, kept in playtest-media and filed as one look record ($($looks.Count))"
    $rl = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'read-list.json') | ConvertFrom-Json
    $rlSheet = @($rl) | Where-Object { $_.kind -eq 'sheet' -and $_.leg -eq 'K01' }
    $rlStill = @($rl) | Where-Object { $_.kind -eq 'still' -and $_.leg -eq 'K01' -and $_.beat -eq 'B1' }
    Check (@($rlSheet).Count -ge 1 -and (Test-Path -LiteralPath $rlSheet[0].path) -and $rlSheet[0].expect -match 'invisible wall' -and @($rlStill).Count -ge 1 -and $rlStill[0].expect -match 'B1' -and $rlSheet[0].read -eq $false) 'the read list holds a row per look sheet and proof still: path, leg, what should be on screen'

    # The brief.
    $b = Run-Playtest @('-Brief')
    $briefFile = Join-Path $env:FR3D_PLAYTEST_DIR "briefs\$($k2.bug).md"
    $brief = if (Test-Path $briefFile) { Get-Content -Raw $briefFile } else { '' }
    Check ($brief -match "Fix $($k2.bug): stuck at ""C1"" \(leg K02\), map m1 \(1, 2\)\." -and $brief -match 'work/pt-BUG-' -and $brief -match 'origin/release/0\.18\.0' -and $brief -match 'rule for every case' -and $brief -match 'Fable') 'the brief names the fix, the branch, the rule for every case and the read'
    $t2 = Run-Playtest @('-Take', '-Id', $k2.bug, '-By', 'tester')
    Check (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "queue\taken\$($k2.bug).json")) 'handing a record out moves it to taken'

    # Prove: the same fault comes back (a seen row, no second file), then it is gone (fixed).
    $p1 = Run-Playtest @('-Prove', '-Id', $k2.bug, '-Exe', $stub)
    $again = Read-Rec 'taken' $k2.bug
    Check (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "waiting\$($k2.bug).json.notfixed")) 'a NOT FIXED verdict moves the waiting file aside'
    Check ([int]$again.count -eq 2 -and @($again.seen).Count -eq 2 -and $p1 -match 'NOT FIXED') "-Prove: the same signature comes back, a seen row, not fixed ($($p1.Trim().Split([char]10)[-1]))"
    # A proof whose game loses its graphics device is not a result: NOT DECIDED, its wait file ends as .undecided, the leg's row is untouched,
    # and the record is neither fixed nor seen again (lead 12-08, no replay).
    $rowOf = { param($id) $r = @((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq $id }; "$($r.state)|$($r.bug)|$($r.runs)|$((@($r.reached_beats)) -join ',')|$($r.start_state)" }
    $k2Before = & $rowOf 'K02'
    $openBeforeProof = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { $_.Name })
    $env:FR3D_TEST_GPU_LOST = '70500'
    $pL = Run-Playtest @('-Prove', '-Id', $k2.bug, '-Exe', $stub)
    $env:FR3D_TEST_GPU_LOST = $null
    $k2After = & $rowOf 'K02'
    $recAfterLost = Read-Rec 'taken' $k2.bug
    Check ($pL -match "PROVE $($k2.bug): NOT DECIDED, not a result: the graphics device was lost \(BUG-\S+, open\); the proof ends here, -Prove -Id $($k2.bug) hands it in again" -and (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "waiting\$($k2.bug).json.undecided")) -and -not (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "waiting\$($k2.bug).json")) -and $k2After -eq $k2Before -and [int]$recAfterLost.count -eq 2) "a proof that lost its graphics device is NOT DECIDED, its wait file ends as .undecided, the row is untouched ($k2Before -> $k2After), the record is not seen again (count $($recAfterLost.count))"
    # (The proof's device-lost record is set aside, so the leg below files its own.)
    $aside = Join-Path $top 'set-aside'
    New-Item -ItemType Directory -Force -Path $aside | Out-Null
    Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | Where-Object { $openBeforeProof -notcontains $_.Name } | Move-Item -Destination $aside -Force
    $env:FR3D_TEST_K02 = 'good'
    $p2 = Run-Playtest @('-Prove', '-Id', $k2.bug, '-Exe', $stub, '-Pr', '999')
    $fixed = Read-Rec 'fixed' $k2.bug
    Check ($fixed.fix.pr -eq '999' -and $p2 -match 'FIXED') '-Prove: the fault gone, the record is fixed with the pull request'
    $t = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k2 = @($t.rows) | Where-Object { $_.id -eq 'K02' }
    $k3 = @($t.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k2.state -eq 'reached' -and $k2.end_made -eq $false) 'K02 is reached from its real start after the fix'
    Check ($k3.start_made -eq $false -and $k3.state -eq 'not-run') 'K03 now starts from the real state, not the made one'
    # A leg that ran from a made start and was cut by the clock plays again from the real start when the leg before it is reached (12-08, K04):
    # K03 partial from a made start, K02 played again and reached.
    $tp = Join-Path $env:FR3D_PLAYTEST_DIR 'table.json'
    $tc = Get-Content -Raw $tp | ConvertFrom-Json
    $k2c = @($tc.rows) | Where-Object { $_.id -eq 'K02' }
    $k3c = @($tc.rows) | Where-Object { $_.id -eq 'K03' }
    $k2c.state = 'not-run'
    $k3c.state = 'partial'; $k3c.commit = $goodStamp; $k3c.start_made = $true; $k3c.start_state = "$($k2.end_state).made-start"; $k3c.resume_state = "$($k2.end_state).resume"; $k3c.runs = 1
    (ConvertTo-Json -InputObject $tc -Depth 12) | Set-Content -Encoding ascii $tp
    $env:FR3D_TEST_K02 = 'good'
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $tr = Get-Content -Raw $tp | ConvertFrom-Json
    $k2r = @($tr.rows) | Where-Object { $_.id -eq 'K02' }
    $k3r = @($tr.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k2r.state -eq 'reached' -and $k3r.state -eq 'not-run' -and $k3r.start_made -eq $false -and "$($k3r.start_state)" -eq "$($k2r.end_state)" -and -not $k3r.resume_state) "a cut leg from a made start plays again from the real start when the leg before it is reached ($($k3r.state), $($k3r.start_state))"
    # A lost row that ran from a made start stays lost when the leg before it is reached for real, and takes the real start (with no resume), so
    # handing it in again plays it from the real state.
    $tl = Get-Content -Raw $tp | ConvertFrom-Json
    (@($tl.rows) | Where-Object { $_.id -eq 'K02' }).state = 'not-run'
    $k3l = @($tl.rows) | Where-Object { $_.id -eq 'K03' }
    $k3l.state = 'lost'; $k3l.start_made = $true; $k3l.start_state = "$($k2r.end_state).made-start"; $k3l.resume_state = "$($k2r.end_state).resume"
    (ConvertTo-Json -InputObject $tl -Depth 12) | Set-Content -Encoding ascii $tp
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $tl2 = Get-Content -Raw $tp | ConvertFrom-Json
    $k2l = @($tl2.rows) | Where-Object { $_.id -eq 'K02' }
    $k3l2 = @($tl2.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k2l.state -eq 'reached' -and $k3l2.state -eq 'lost' -and $k3l2.start_made -eq $false -and "$($k3l2.start_state)" -eq "$($k2l.end_state)" -and -not $k3l2.resume_state) "a lost row from a made start stays lost and takes the real start when the leg before it is reached ($($k3l2.state), $($k3l2.start_state))"
    [void](Run-Playtest @('-Release', '-Leg', 'K03'))
    # A run in which the graphics device was lost stops on a record of the loss with the game's memory lines, never the panic that follows it and
    # never "outside the game" (lead 12-08: K04 lost it three times, twice with no driver reset).
    $openBefore = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json')
    # K03 starts with known beats of its own (review of #754: empty against empty could never fail), and the lost run reaches D1 before the loss.
    $tk = Get-Content -Raw $tp | ConvertFrom-Json
    (@($tk.rows) | Where-Object { $_.id -eq 'K03' }).reached_beats = @('X1')
    (ConvertTo-Json -InputObject $tk -Depth 12) | Set-Content -Encoding ascii $tp
    $k3Beats = ((@((Get-Content -Raw $tp | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K03' }).reached_beats | ForEach-Object { "$_" }) -join ','
    $env:FR3D_TEST_GPU_LOST = 'yes'
    $g1 = Run-Playtest @('-Round', '-Only', 'K03')
    $env:FR3D_TEST_GPU_LOST = $null
    $tg = Get-Content -Raw $tp | ConvertFrom-Json
    $k3g = @($tg.rows) | Where-Object { $_.id -eq 'K03' }
    $newRecs = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | Where-Object { $openBefore.Name -notcontains $_.Name } | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json })
    $lostRec = @($newRecs | Where-Object { $_.kind -eq 'device-lost' })
    # Not a result (lead 12-08): the row is lost (not a bug, not played again by itself), its record stays open, and the leg's end is made so the legs after it play on.
    $lostTail = if ($lostRec.Count) { @($lostRec[0].log_tail) -join ' | ' } else { '' }
    $tailLines = if ($lostRec.Count) { @($lostRec[0].log_tail | ForEach-Object { "$_".Trim() }) } else { @() }
    $minuteLine = "[gpu] memory at 60000 ms: own 2100 MiB of a budget of 11200 MiB (the adapter's memory), own 300 MiB of 15800 MiB (shared system memory); game instances running 5"
    $lossLine = "[gpu] memory at the loss, 61234 ms: own 2400 MiB of a budget of 11200 MiB (the adapter's memory), own 310 MiB of 15800 MiB (shared system memory); game instances running 6"
    Check ($tailLines -contains $minuteLine -and $tailLines -contains $lossLine) "the device-lost record's log tail holds the minute memory line and the memory at the loss, each whole (tail: $lostTail)"
    $k4g = @($tg.rows) | Where-Object { $_.id -eq 'K04' }
    $k3BeatsAfter = (@($k3g.reached_beats) | ForEach-Object { "$_" }) -join ','
    Check ($k3Beats -eq 'X1' -and $k3BeatsAfter -eq 'X1' -and "$($k4g.start_state)" -eq "$($k3g.end_state)" -and $k4g.start_made -eq $true -and "$($k3g.end_state)" -like '*K03.made.json') "the lost run's beats are not added to the row ($k3Beats -> $k3BeatsAfter), and the next leg starts from the made state after it (K04 from $($k4g.start_state), made $($k4g.start_made))"
    Check ($g1 -match 'K03\.\d+: NOT A RESULT, the graphics device was lost \(BUG-\S+, device-lost\|gpu, open\)' -and $g1 -match 'the leg ends here, -Release -Leg K03 hands it in again' -and $g1 -notmatch 'a fault outside the game' -and $k3g.state -eq 'lost' -and $lostRec.Count -and "$($k3g.bug)" -eq "$($lostRec[0].id)" -and $k3g.end_made -eq $true -and $newRecs.Count -eq 1 -and $lostRec.Count -eq 1 -and "$($lostRec[0].text)" -match 'device lost at 61234 ms' -and $lostTail -match 'memory at the loss, 61234 ms: own 2400 MiB of a budget of 11200 MiB' -and $lostTail -match 'game instances running 6' -and $lostTail -match 'spike: the worst frame on m1 took 900 ms') "a run whose graphics device was lost is not a result: one open record of the loss with the game's memory lines, the row is lost, its end made ($($k3g.state), made end $($k3g.end_made), $(@($newRecs | ForEach-Object { $_.kind }) -join ','); text: $(if ($lostRec.Count) { $lostRec[0].text }); tail: $lostTail)"
    # -Status and -Notes name the lost row as no result with its record, and the notes count it on its own (review of #754).
    $lostText = "NOT A RESULT (the graphics device was lost, $($k3g.bug))"
    $stOut = Run-Playtest @('-Status')
    $stWant = ("{0,-5} {1,-7} {2,-34} runs {3}  {4}" -f $k3g.id, $k3g.kind, $lostText, $k3g.runs, $k3g.note).TrimEnd()
    $stLines = @($stOut -split "`r?`n" | ForEach-Object { $_.TrimEnd() } | Where-Object { $_.StartsWith('K03 ') })
    Check ($stLines.Count -eq 1 -and $stLines[0] -eq $stWant) "-Status shows the lost row as no result with its record ($($stLines -join ' / '); want $stWant)"
    $ntOut = Run-Playtest @('-Notes')
    $ntLines = @($ntOut -split "`r?`n" | ForEach-Object { $_.TrimEnd() })
    $ntRow = "| K03 | $(("$($k3g.end)") -replace '\|', '/') | $lostText |"
    $ntCount = @($ntLines | Where-Object { $_ -match ' not a result \(the graphics device was lost\), of \d+\.$' })
    $lostN = @($tg.rows | Where-Object { $_.state -eq 'lost' }).Count
    Check ($ntLines -contains $ntRow -and $lostN -eq 1 -and $ntCount.Count -eq 1 -and $ntCount[0].EndsWith(", 1 not a result (the graphics device was lost), of $(@($tg.rows).Count).")) "-Notes shows the lost row as no result with its record and counts it on its own ($(@($ntLines | Where-Object { $_ -like '| K03 |*' }) -join ' / '); $($ntCount -join ' / '))"
    # A lost row is not played again by itself (no retries, lead 12-08): the next round leaves it; -Release -Leg hands it in again.
    $g1b = Run-Playtest @('-Round', '-Only', 'K03')
    $k3n = @((Get-Content -Raw $tp | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k3n.state -eq 'lost' -and [int]$k3n.runs -eq [int]$k3g.runs -and $g1b -notmatch 'K03\.\d+:') "a round does not play a lost row again ($($k3n.state), runs $($k3g.runs) -> $($k3n.runs))"
    $null = Run-Playtest @('-Release', '-Leg', 'K03')
    $k3f = @((Get-Content -Raw $tp | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K03' }
    Check ($k3f.state -eq 'not-run') "-Release -Leg hands a lost row in again ($($k3f.state))"
    # A second loss is a seen row with its own loss and memory lines; a loss after the record was closed brings it back open (review 754c).
    $lostId = if ($lostRec.Count) { "$($lostRec[0].id)" } else { '' }
    $again = @{}
    foreach ($round in @(@('second', '72000'), @('after-close', '83000'))) {
        $ms = $round[1]; $round = $round[0]
        $tgr = Get-Content -Raw $tp | ConvertFrom-Json
        (@($tgr.rows) | Where-Object { $_.id -eq 'K03' }).state = 'not-run'
        (ConvertTo-Json -InputObject $tgr -Depth 12) | Set-Content -Encoding ascii $tp
        if ($round -eq 'after-close' -and $lostId) {
            $closedDir = Join-Path $env:FR3D_PLAYTEST_DIR 'queue\closed'
            New-Item -ItemType Directory -Force -Path $closedDir | Out-Null
            Move-Item -Force (Join-Path $env:FR3D_PLAYTEST_DIR "queue\open\$lostId.json") (Join-Path $closedDir "$lostId.json")
        }
        $env:FR3D_TEST_GPU_LOST = $ms
        [void](Run-Playtest @('-Round', '-Only', 'K03'))
        $env:FR3D_TEST_GPU_LOST = $null
        $p = Join-Path $env:FR3D_PLAYTEST_DIR "queue\open\$lostId.json"
        $again[$round] = if ($lostId -and (Test-Path $p)) { Get-Content -Raw $p | ConvertFrom-Json } else { $null }
    }
    $s2 = if ($again['second']) { @($again['second'].seen)[-1] } else { $null }
    Check ($s2 -and [int]$again['second'].count -eq 2 -and "$($s2.text)" -match 'device lost at 72000 ms' -and (@($s2.log_tail) -join ' ') -match 'memory at the loss, 72000 ms: own 2400 MiB' -and "$($again['second'].text)" -match 'device lost at 61234 ms') "a second loss is a seen row with its own loss and memory lines, the record's own text the first loss's ($(if ($s2) { "$($s2.text)" } else { 'no record' }))"
    Check ($again['after-close'] -and [int]$again['after-close'].count -eq 3 -and @($again['after-close'].came_back).Count -eq 1 -and "$(@($again['after-close'].seen)[-1].text)" -match 'device lost at 83000 ms') "a loss after the device-lost record was closed brings it back open ($(if ($again['after-close']) { "count $($again['after-close'].count)" } else { 'not open' }))"
    # C09 (BUG-2636598a): a check that fails after its record was closed comes back open, whatever the kind (the 1.1.0 failure was added to the closed record and stayed hidden).
    Check ((Get-Content -Raw $playtest) -match '\$came = .*-or \(\$found\.Folder -eq ''closed''\)') "a fault of any kind seen again after its record was closed brings it back open (Add-Fault's rule is not only the device loss's)"
    # A probe whose game loses its graphics device is no result either: its verdict names the device-lost record, which gets the probe's seen row.
    $env:FR3D_TEST_GPU_LOST = '88000'
    $prL = Run-Playtest @('-Round', '-Only', 'K01', '-Probe', '-ProbeSeconds', '4')
    $env:FR3D_TEST_GPU_LOST = $null
    $prRec = if ($lostId -and (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "queue\open\$lostId.json"))) { Read-Rec 'open' $lostId } else { $null }
    Check ($lostId -and $prL -match "probe-K01: probe NOT A RESULT, the graphics device was lost \($lostId\); hand the probe in again to run it" -and $prRec -and [int]$prRec.count -eq 4 -and "$(@($prRec.seen)[-1].text)" -match 'device lost at 88000 ms') "a probe that lost its graphics device is not a result and names the device-lost record ($((("$prL" -split [char]10) | Where-Object { $_ -match 'probe' }) -join ' / '); count $(if ($prRec) { $prRec.count }))"
    # (K03 plays on in the blocks below: the record stays open, the row goes back.)
    $tg2 = Get-Content -Raw $tp | ConvertFrom-Json
    (@($tg2.rows) | Where-Object { $_.id -eq 'K03' }).state = 'not-run'
    (ConvertTo-Json -InputObject $tg2 -Depth 12) | Set-Content -Encoding ascii $tp
    # A tour batch whose game loses its graphics device: its result names the device-lost record, its maps are neither pictured nor filed as
    # having no sheet, the coverage line says NOT CLEAN, and the next start of the tour does not make it again (lead 12-08, no replay).
    $tourData = Join-Path $top 'tour-data'
    New-Item -ItemType Directory -Force $tourData | Out-Null
    '{ "maps": [ { "id": "bedroom", "warps": [ { "map": "house" } ] }, { "id": "house", "warps": [ { "map": "bedroom" } ] }, { "id": "far_isle" } ] }' | Set-Content -Encoding ascii (Join-Path $tourData 'world.json')
    $env:FR3D_GAME_DATA = $tourData
    $env:FR3D_TEST_GPU_LOST = '91000'
    $tour1 = Run-Playtest @('-Tour', '-TourBatch', '2')
    $env:FR3D_TEST_GPU_LOST = $null
    $tour2 = Run-Playtest @('-Tour', '-TourBatch', '2')
    $env:FR3D_GAME_DATA = $gameData
    $tourResult = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'tour') -Recurse -Filter 'batch-000.result.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json })
    $noSheet = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { "$($_.signature)" -like 'look|tour|*' })
    Check ($tourResult.Count -eq 1 -and "$($tourResult[0].device_lost)" -match '^BUG-' -and @($tourResult[0].pictured).Count -eq 0 -and $tour1 -match 'tour tour-000: NOT A RESULT, the graphics device was lost \(BUG-\S+, device-lost\|gpu, open\)' -and $tour1 -match 'tour: 1 batch\(es\) NOT A RESULT, the graphics device was lost: tour-000' -and $tour1 -match '2 reachable map\(s\) of theirs have no picture' -and $tour1 -match 'tour coverage: 0 / 2 reachable maps pictured in this build''s results; 0 of 1 batches have no result; NOT CLEAN: 1 batch\(es\) not a result' -and $tour1 -match '0 maps have no sheet' -and $noSheet.Count -eq 0) "a tour batch that lost its graphics device: its result names the record, its two maps are not counted, the tour is NOT CLEAN, no no-sheet record ($(("$tour1" -split [char]10 | Where-Object { $_ -match 'tour' }) -join ' / '))"
    Check ($tour2 -match '1 have a result, 0 to make' -and $tour2 -notmatch 'tour: making tour-000') "the next start of the tour does not make the lost batch again ($((("$tour2" -split [char]10) | Where-Object { $_ -match 'have a result' }) -join ' '))"
    # A fault outside the game twice in a row (a dirty build) holds the row; -Release -Leg frees it.
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = $dirtyFile
    $h1 = Run-Playtest @('-Round', '-Only', 'K03')
    $h2 = Run-Playtest @('-Round', '-Only', 'K03')
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = $goodFile
    $tH = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k3h = @($tH.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($h1 -match 'NOT A RESULT' -and $h2 -match 'HELD' -and $k3h.state -eq 'held') "the same outside fault twice holds the row ($($k3h.state))"
    $h3 = Run-Playtest @('-Release', '-Leg', 'K03')
    $tH2 = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    Check ((@($tH2.rows) | Where-Object { $_.id -eq 'K03' }).state -eq 'not-run') '-Release -Leg frees a held row'
    # D-1033, a leg proven once stays proven: K02 is reached on the build `$routeCommit`; the route's proofs for it then change in a later commit, and -Init must NOT set it back.
    # It keeps state, commit and runs, and a separate field `proof_older_than` names the change; -Publish carries the field; a run's route that cannot be read leaves it reached too.
    $tp0 = Join-Path $env:FR3D_PLAYTEST_DIR 'table.json'
    $routeFile = Join-Path $wt 'rust-prototype\playtest-route.json'
    $routeText = [IO.File]::ReadAllText($routeFile)
    $tt0 = Get-Content -Raw $tp0 | ConvertFrom-Json
    $k2z = @($tt0.rows) | Where-Object { $_.id -eq 'K02' }
    foreach ($kv in @(@('state', 'reached'), @('commit', $routeCommit), @('runs', 2))) {
        if ($k2z.PSObject.Properties[$kv[0]]) { $k2z.($kv[0]) = $kv[1] } else { $k2z | Add-Member -NotePropertyName $kv[0] -NotePropertyValue $kv[1] }
    }
    [IO.File]::WriteAllText($tp0, ($tt0 | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
    [IO.File]::WriteAllText($routeFile, $routeText.Replace('"proofs": ["FLAG_TWO"]', '"proofs": ["FLAG_TWO", "FLAG_TWO_MORE"]'))
    & git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/playtest-route.json
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'K02 asks one more proof'
    $changeCommit = (& git -C $wt rev-parse HEAD).Trim()
    [void](Run-Playtest @('-Init'))
    $k2z1 = @((Get-Content -Raw $tp0 | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    Check ($k2z1.state -eq 'reached' -and "$($k2z1.commit)" -eq $routeCommit -and [int]$k2z1.runs -eq 2) "D-1033: -Init keeps K02 reached with its commit and runs when the route's proofs for it changed ($($k2z1.state) $($k2z1.commit) runs $($k2z1.runs))"
    Check ("$($k2z1.proof_older_than)" -eq $changeCommit -and "$($k2z1.note)" -notmatch 'stale') "D-1033: the separate field proof_older_than names the change commit, the note is not rewritten ($($k2z1.proof_older_than))"
    $pubF = Join-Path $top 'published-d1033.json'
    [void](Run-Playtest @('-Publish', '-Out', $pubF))
    $pubK2 = @((Get-Content -Raw $pubF | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    Check ($pubK2.state -eq 'reached' -and "$($pubK2.commit)" -eq $routeCommit -and "$($pubK2.proof_older_than)" -eq $changeCommit -and (@($pubK2.proofs) -join ',') -eq 'FLAG_TWO') "D-1033: -Publish keeps K02 reached on its commit with the proofs it was run on, and names proof_older_than"
    # the route put back as it was: the proofs match again, and the field goes
    [IO.File]::WriteAllText($routeFile, $routeText)
    & git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/playtest-route.json
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'the route again'
    [void](Run-Playtest @('-Init'))
    $k2z2 = @((Get-Content -Raw $tp0 | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    Check ($k2z2.state -eq 'reached' -and -not "$($k2z2.proof_older_than)") "D-1033: with the proofs equal again the field is cleared and K02 is still reached"
    # a commit whose route cannot be read: still reached, and proof_unchecked says why
    $tt1 = Get-Content -Raw $tp0 | ConvertFrom-Json
    ($tt1.rows | Where-Object { $_.id -eq 'K02' }).commit = ('ab' * 20)
    [IO.File]::WriteAllText($tp0, ($tt1 | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
    [void](Run-Playtest @('-Init'))
    $k2z3 = @((Get-Content -Raw $tp0 | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    Check ($k2z3.state -eq 'reached' -and [int]$k2z3.runs -eq 2 -and "$($k2z3.proof_unchecked)" -match 'cannot be read') "D-1033: a run whose route cannot be read leaves K02 reached and says so in proof_unchecked ($($k2z3.proof_unchecked))"
    # -Rerun -Leg sets a reached leg back to not-run, keeps its start, clears its beats, and says so in the note and the log.
    # The row carries what a played leg leaves (a resume point, a bug, an outside count); -Rerun must clear each of them.
    $tp = Join-Path $env:FR3D_PLAYTEST_DIR 'table.json'
    $tt = Get-Content -Raw $tp | ConvertFrom-Json
    $k2set = @($tt.rows) | Where-Object { $_.id -eq 'K02' }
    foreach ($kv in @(@('resume_state', 'states/K02.resume.json'), @('resume_after', 'beat-3'), @('bug', 'BUG-test0001'), @('outside_count', 2), @('owner_pid', 4242), @('commit', '0123456789abcdef'), @('runs', 3))) {
        if ($k2set.PSObject.Properties[$kv[0]]) { $k2set.($kv[0]) = $kv[1] } else { $k2set | Add-Member -NotePropertyName $kv[0] -NotePropertyValue $kv[1] }
    }
    [IO.File]::WriteAllText($tp, ($tt | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
    $k2before = @((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    $rr = Run-Playtest @('-Rerun', '-Leg', 'K02', '-Reason', 'a newer build')
    $k2after = @((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K02' }
    Check ($k2before.state -eq 'reached' -and $k2after.state -eq 'not-run') "-Rerun -Leg sets a reached leg back to not-run ($($k2before.state) -> $($k2after.state))"
    Check (@($k2after.reached_beats).Count -eq 0 -and "$($k2after.start_state)" -eq "$($k2before.start_state)" -and "$($k2after.note)" -match 'was reached' -and "$($k2after.note)" -match 'a newer build') '-Rerun clears the beats, keeps the start, and says why in the note'
    Check ((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'playtest.log')) -match 'K02 set back to not-run \(was reached') '-Rerun writes playtest.log'
    Check ($null -eq $k2after.resume_state -and $null -eq $k2after.resume_after -and $null -eq $k2after.bug -and [int]$k2after.outside_count -eq 0 -and [int]$k2after.owner_pid -eq 0) "-Rerun clears the resume point, the bug, the owner and the outside count ($($k2after.resume_state) $($k2after.bug) $($k2after.outside_count) $($k2after.owner_pid))"
    Check ("$($k2after.note)" -match 'was reached on 01234567, runs 3') "-Rerun's note names the state, the build and the runs it had ($($k2after.note))"
    # A row that is running now (its owner is a live process: this test) is refused, and left as it was.
    $tt = Get-Content -Raw $tp | ConvertFrom-Json
    $k3set = @($tt.rows) | Where-Object { $_.id -eq 'K03' }
    $k3was = "$($k3set.state)"
    $k3set.state = 'running'
    if ($k3set.PSObject.Properties['owner_pid']) { $k3set.owner_pid = $PID } else { $k3set | Add-Member -NotePropertyName owner_pid -NotePropertyValue $PID }
    [IO.File]::WriteAllText($tp, ($tt | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
    $rrun = Run-Playtest @('-Rerun', '-Leg', 'K03')
    $k3now = @((Get-Content -Raw $tp | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K03' }
    Check ($rrun -match 'K03 is running now' -and $k3now.state -eq 'running') "-Rerun of a running row is refused and leaves it running ($($k3now.state))"
    $tt = Get-Content -Raw $tp | ConvertFrom-Json
    $k3set = @($tt.rows) | Where-Object { $_.id -eq 'K03' }
    $k3set.state = $k3was; $k3set.owner_pid = 0
    [IO.File]::WriteAllText($tp, ($tt | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding $false))
    $rx = Run-Playtest @('-Rerun', '-Leg', 'K99')
    Check ($rx -match 'no row K99') '-Rerun of an unknown leg is refused by name'

    # A leg whose start leg has no beats yet (K18 starts from S03) starts from the nearest written leg's end state and beat (K05 from K03's).
    $r3 = Run-Playtest @('-Round', '-Only', 'K03')
    $tR = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k3r = @($tR.rows) | Where-Object { $_.id -eq 'K03' }
    $k5r = @($tR.rows) | Where-Object { $_.id -eq 'K05' }
    Check ($k3r.state -eq 'reached' -and $k5r.start_state -eq $k3r.end_state -and $k5r.start_after -eq 'D1' -and $k5r.state -eq 'not-run') "K05 starts from K03's end state after D1, past the leg with no beats ($($k5r.start_after))"
    # A reached leg's real end state is never overwritten by a made one.
    $before = $k3r.end_state
    $sk = Run-Playtest @('-Skip', '-Leg', 'K03')
    $tS = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k3s = @($tS.rows) | Where-Object { $_.id -eq 'K03' }
    Check ($sk -match 'not overwritten' -and $k3s.end_state -eq $before -and $k3s.end_made -ne $true) '-Skip of a leg reached from a real state leaves its end state alone'
    # -Seeds never replaces a real start: K05 starts from K03's end (above), so its seed is not made and the row keeps that start.
    $k5real = "$($k5r.start_state)"
    $sk5 = Run-Playtest @('-Seeds')
    $tSk = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k5k = @($tSk.rows) | Where-Object { $_.id -eq 'K05' }
    Check ($k5real -and "$($k5k.start_state)" -eq $k5real -and $k5k.start_made -ne $true -and $sk5 -match ('seed K05: not made, the leg keeps its real start ' + [regex]::Escape($k5real))) "-Seeds leaves a leg's real start alone ($($k5k.start_state), made $($k5k.start_made))"
    # With no start, -Seeds makes the route's seed over a new game and puts it in the leg's start.
    # The row's start is derived from the reached K03's end state at every start of the runner (-Init), so for this check K03 is not reached; the table as it
    # was is put back after it.
    $tableFile = Join-Path $env:FR3D_PLAYTEST_DIR 'table.json'
    $tableKept = Get-Content -Raw $tableFile
    $tNo = $tableKept | ConvertFrom-Json
    $k3n = @($tNo.rows) | Where-Object { $_.id -eq 'K03' }
    $k3n.state = 'not-run'; $k3n.end_state = $null; $k3n.end_after = $null; $k3n.end_made = $false
    $k5n = @($tNo.rows) | Where-Object { $_.id -eq 'K05' }
    $k5n.start_state = $null; $k5n.start_after = $null; $k5n.start_made = $false
    (ConvertTo-Json -InputObject $tNo -Depth 12) | Set-Content -Encoding ascii $tableFile
    $sd = Run-Playtest @('-Seeds')
    $tSd = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k5d = @($tSd.rows) | Where-Object { $_.id -eq 'K05' }
    Check ($k5d.start_made -eq $true -and "$($k5d.start_state)" -like '*seed-K05.json' -and (Test-Path -LiteralPath "$($k5d.start_state)")) "-Seeds made K05's seed state and set it as the leg's start ($($k5d.start_state))"
    Set-Content -Encoding ascii $tableFile $tableKept

    # -AddRead with no -File files the committed read list (playtest-read-faults.json of the worktree).
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\playtest-read-faults.json') '[ {"kind":"stuck","signature":"stuck|test_map|read-one","leg":"K03","beat":"D1","map":"test_map","text":"Known from reading."} ]'
    $ar = Run-Playtest @('-AddRead')
    $readRec = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -eq 'stuck|test_map|read-one' })
    Check ($readRec.Count -eq 1 -and $readRec[0].source -eq 'read') '-AddRead with no -File files the worktree read list as source read'

    # One record per cause: three records filed under their own signatures, two of one cause (a ground texture one map lacks, then another's);
    # -Dedup folds the queue (the test's own copy, in a temporary folder) into two records, the survivor listing both maps with a count of 2, and a fault of that
    # cause filed afterwards through the runner's own filing folds into it too (count 3) instead of making a record.
    $openDir0 = Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open'
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\playtest-read-faults.json') (@(
        '[ {"kind":"missing-asset","signature":"missing-asset|textures/alpha_town_ground.png","leg":"K03","map":"","text":"a"},',
        '  {"kind":"missing-asset","signature":"missing-asset|textures/beta_cave_ground.png","leg":"K03","map":"","text":"b"},',
        '  {"kind":"stuck","signature":"stuck|test_map|cause-other","leg":"K03","map":"test_map","text":"c"} ]') -join "`n")
    [void](Run-Playtest @('-AddRead'))
    $recA = @(Get-ChildItem $openDir0 -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -like 'missing-asset|textures/*_ground.png' -and $_.signature -ne 'missing-asset|textures/test_ground.png' })
    Check ($recA.Count -eq 2) "-AddRead filed two records of the ground-texture cause ($($recA.Count))"
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\playtest-read-faults.json') (@(
        '[ {"kind":"spike","signature":"spike|alpha_town","leg":"K03","map":"alpha_town","text":"s1"},',
        '  {"kind":"spike","signature":"spike|beta_cave","leg":"K03","map":"beta_cave","text":"s2"} ]') -join "`n")
    [void](Run-Playtest @('-AddRead'))
    $dd = Run-Playtest @('-Dedup')
    $spikes = @(Get-ChildItem $openDir0 -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'spike' -and $_.signature -match 'alpha_town|beta_cave' })
    Check ($spikes.Count -eq 2) "-Dedup keeps one spike record per map ($($spikes.Count))"
    $recB = @(Get-ChildItem $openDir0 -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -like 'missing-asset|textures/*_ground.png' -and $_.signature -ne 'missing-asset|textures/test_ground.png' })
    Check ($recB.Count -eq 1 -and $recB[0].count -eq 2 -and @($recB[0].seen).Count -eq 2 -and (@($recB[0].seen | ForEach-Object { $_.signature }) -join ' ') -match 'alpha_town' -and (@($recB[0].seen | ForEach-Object { $_.signature }) -join ' ') -match 'beta_cave') "-Dedup folded the two ground-texture records into one with both maps listed and a count of 2 ($dd)"
    Check (@(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\folded') -Filter 'BUG-*.json').Count -eq 1 -and (@(Get-ChildItem $openDir0 -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -eq 'stuck|test_map|cause-other' }).Count -eq 1)) '-Dedup moved the folded record aside whole and left the other cause alone'
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\playtest-read-faults.json') '[ {"kind":"missing-asset","path":"textures/gamma_road_ground.png","leg":"K03","map":"","text":"d"} ]'
    [void](Run-Playtest @('-AddRead'))
    $recC = @(Get-ChildItem $openDir0 -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -like 'missing-asset|textures/*_ground.png' -and $_.signature -ne 'missing-asset|textures/test_ground.png' })
    Check ($recC.Count -eq 1 -and $recC[0].count -eq 3 -and @($recC[0].seen).Count -eq 3) "a fault of that cause filed later folds into the open record (count $($recC[0].count))"

    # A leg cut by the clock with no beat is a bug only when its game never left the first act; a beat longer than the clock plays on.
    $env:FR3D_TEST_CUT = 'moved'
    $cut1 = Run-Playtest @('-Round', '-Only', 'K05')
    $t5 = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k5c = @($t5.rows) | Where-Object { $_.id -eq 'K05' }
    $timeouts = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'beat-timeout' })
    Check ($k5c.state -eq 'partial' -and $timeouts.Count -eq 0) "a clock-cut leg whose game moved plays on (row $($k5c.state), $($timeouts.Count) beat-timeout records)"
    $env:FR3D_TEST_CUT = 'label'
    $env:FR3D_TEST_LABEL = 'L2'
    $cutL = Run-Playtest @('-Round', '-Only', 'K05')
    $t5L = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k5L = @($t5L.rows) | Where-Object { $_.id -eq 'K05' }
    Check ($k5L.state -eq 'partial') "a clock-cut leg whose map, cell and act stood still but whose script label advanced plays on (row $($k5L.state))"
    # The walker's Train act: a round in which the lead's level rose is progress (K04's real rounds 16 to 17, 17 to 19, 19 to 20); one in which it did not
    # (20 to 20) is the bug, named as a Train round that gained no level. The act, cell and label are the ones the row's last round left.
    $env:FR3D_TEST_CUT = 'label'
    $trainRound = 0
    foreach ($tr in @('16,17', '17,18,19', '19,20')) {
        $env:FR3D_TEST_TRAIN = $tr
        [void](Run-Playtest @('-Round', '-Only', 'K05'))
        $rowT = @((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K05' }
        Check ($rowT.state -eq 'partial') "a Train round in which the lead went $($tr -replace ',', ' to ') is progress, the leg goes on (row $($rowT.state))"
        # K02.2 (12-14): a leg cut in its Train act plays on training to the level the cut run trained to (its progress's train_to), not the rule's own
        # level again (which sent a lead that had lost back to the same fight at the same level). The first Train round resumes a Go cut: none given.
        $trRun = Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Directory -Filter 'K05_*' | Sort-Object LastWriteTime | Select-Object -Last 1
        $trEnv = Get-Content -Raw (Join-Path $trRun.FullName 'story-env.txt')
        $wantTrain = if ($trainRound -eq 0) { 'train=;' } else { 'train=21;' }
        Check ($trEnv -match [regex]::Escape($wantTrain)) "a leg resumed after a $(if ($trainRound -eq 0) { 'Go' } else { 'Train' }) cut is played on with $wantTrain ($($trEnv.Trim()))"
        $trainRound++
    }
    $env:FR3D_TEST_TRAIN = '20'
    [void](Run-Playtest @('-Round', '-Only', 'K05'))
    $rowT = @((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'K05' }
    $trainBug = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open') -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'beat-timeout' -and $_.text -match '^a Train round of .* gained no level \(the lead stayed at level 20\)$' })
    Check ($rowT.state -eq 'bug' -and $trainBug.Count -eq 1) "a Train round in which the lead stayed at level 20 is the bug, named as such (row $($rowT.state), $($trainBug.Count) record)"
    $env:FR3D_TEST_TRAIN = $null
    [void](Run-Playtest @('-Release', '-Leg', 'K05'))
    $env:FR3D_TEST_CUT = 'still'
    $cut2 = Run-Playtest @('-Round', '-Only', 'K05')
    $t5b = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $k5d2 = @($t5b.rows) | Where-Object { $_.id -eq 'K05' }
    Check ($k5d2.state -eq 'bug') "a clock-cut leg resumed at act 2 whose game made no step is the chain driver's stuck (row $($k5d2.state))"
    $k5run = Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Directory -Filter 'K05_*' | Sort-Object LastWriteTime | Select-Object -Last 1
    $k5env = Get-Content -Raw (Join-Path $k5run.FullName 'story-env.txt')
    Check ($k5env -match 'act=2;') "a leg that the clock cut in act 2 is played on with FR3D_STORY_ACT=2, not from its first act ($($k5env.Trim()))"
    $env:FR3D_TEST_CUT = $null
    $env:FR3D_TEST_LABEL = $null

    # D-1033 (12-10, K05 on 6c05e96 resumed from a state the pin build wrote): a resume state belongs to the build that wrote it. A round on another
    # build marks it void by name and plays the leg from its start; a round on the same build keeps it.
    $tpv = Join-Path $env:FR3D_PLAYTEST_DIR 'table.json'
    $statesV = Join-Path $env:FR3D_PLAYTEST_DIR 'states'; New-Item -ItemType Directory -Force $statesV | Out-Null
    $resV = Join-Path $statesV 'K01.resume.json'
    $setPartial = {
        param($commit)
        Set-Content -Encoding ascii $resV '{"state":{"map":"m1","position":[1,1]}}'
        $tv = Get-Content -Raw $tpv | ConvertFrom-Json
        $kv = @($tv.rows) | Where-Object { $_.id -eq 'K01' }
        $kv.state = 'partial'; $kv.resume_state = $resV; $kv.resume_after = 'Beat one'; $kv.commit = $commit; $kv.runs = 1
        (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    }
    $legRow = { param($id) @((Get-Content -Raw $tpv | ConvertFrom-Json).rows) | Where-Object { $_.id -eq $id } }
    $otherBuild = '1' * 40
    & $setPartial $otherBuild
    # Loud void (round 128 lost 11 minutes to a silent one): without -StartFromEarlierState the round stops on its first line and changes nothing.
    $vstop = Run-Playtest @('-Round', '-Only', 'K01')
    $k1s = & $legRow 'K01'
    Check ($vstop -match 'ROUND STOPPED: .*K01' -and (Test-Path $resV) -and -not (Test-Path "$resV.void") -and "$($k1s.state)" -eq 'partial' -and [int]$k1s.runs -eq 1) 'a round whose build would void a resume says ROUND STOPPED, keeps the resume and plays nothing'
    $vo = Run-Playtest @('-Round', '-Only', 'K01', '-StartFromEarlierState')
    $k1v = & $legRow 'K01'
    Check ($vo -match 'leg K01: resume state .*K01\.resume\.json was written by build' -and (Test-Path "$resV.void") -and -not (Test-Path $resV)) "a round on another build marks the resume state void by name ($resV.void)"
    Check ([int]$k1v.runs -eq 2 -and "$($k1v.commit)" -eq $goodStamp) "and plays the leg again from its start on the round's build (runs $($k1v.runs), commit $($k1v.commit))"
    Remove-Item -LiteralPath "$resV.void" -Force
    & $setPartial $goodStamp
    $vs = Run-Playtest @('-Round', '-Only', 'K01')
    Check ($vs -notmatch 'void' -and (Test-Path $resV)) 'a round on the build that wrote the resume state keeps it'
    # A leg refuses to start, by name, when its start state stands on another map than the end of the leg it starts from (where its first act stands).
    $env:FR3D_TEST_K02 = 'good'
    $endV = Join-Path $statesV 'K01.end.json'; Set-Content -Encoding ascii $endV '{"state":{"map":"m1","position":[1,1]}}'
    $wrongV = Join-Path $statesV 'K02.wrongmap.json'; Set-Content -Encoding ascii $wrongV '{"state":{"map":"zz","position":[1,1]}}'
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk1 = @($tv.rows) | Where-Object { $_.id -eq 'K01' }; $kk2 = @($tv.rows) | Where-Object { $_.id -eq 'K02' }
    $kk1.state = 'reached'; $kk1.end_state = $endV; $kk1.resume_state = $null
    $kk2.state = 'not-run'; $kk2.start_state = $wrongV; $kk2.start_after = "$($kk1.end)"; $kk2.start_made = $false; $kk2.resume_state = $null; $kk2.runs = 0
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    $rf = Run-Playtest @('-Round', '-Only', 'K02')
    $k2f = & $legRow 'K02'
    Check ($rf -match 'K02: REFUSED, its start state .*K02\.wrongmap\.json stands on map zz but its first act stands on m1' -and [int]$k2f.runs -eq 0 -and $k2f.state -eq 'not-run') "a leg whose start state stands on another map than its first act is refused by name (runs $($k2f.runs), row $($k2f.state))"
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk2 = @($tv.rows) | Where-Object { $_.id -eq 'K02' }
    $kk2.start_state = $endV
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    $rg = Run-Playtest @('-Round', '-Only', 'K02')
    $k2g = & $legRow 'K02'
    Check ($rg -notmatch 'REFUSED' -and [int]$k2g.runs -eq 1) "a start state on the right map plays (runs $($k2g.runs))"
    # The end state of the leg it starts from is missing: refused by name, not played unchecked.
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk1 = @($tv.rows) | Where-Object { $_.id -eq 'K01' }; $kk2 = @($tv.rows) | Where-Object { $_.id -eq 'K02' }
    $kk1.end_state = (Join-Path $statesV 'K01.gone.json'); $kk2.state = 'not-run'; $kk2.runs = 0; $kk2.start_state = $endV
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    $rm = Run-Playtest @('-Round', '-Only', 'K02')
    $k2m = & $legRow 'K02'
    Check ($rm -match 'K02: REFUSED, the end state of K01, where its first act stands, is missing' -and [int]$k2m.runs -eq 0) 'a leg whose start leg has no end state file is refused by name'
    # A round for one leg leaves another leg's resume state alone, whatever build wrote it.
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk1 = @($tv.rows) | Where-Object { $_.id -eq 'K01' }; $kk1.end_state = $endV
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    & $setPartial $otherBuild
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk1 = @($tv.rows) | Where-Object { $_.id -eq 'K01' }; $kk1.end_state = $endV
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $k1o = & $legRow 'K01'
    Check ((Test-Path $resV) -and $k1o.state -eq 'partial' -and "$($k1o.resume_state)" -eq $resV) "a round for K02 leaves K01's resume state alone (state $($k1o.state))"

    # D-1148 (owner 12-16, "resume the leg from the last place reached"): a run that ends in a fault after a beat keeps that beat's state as the leg's resume
    # (the row is `bug`; -Release -Leg makes it `partial` and the next round plays on from there, after that beat).
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk1 = @($tv.rows) | Where-Object { $_.id -eq 'K01' }; $kk2 = @($tv.rows) | Where-Object { $_.id -eq 'K02' }
    $kk1.state = 'reached'; $kk1.end_state = $endV; $kk1.resume_state = $null
    $kk2.state = 'not-run'; $kk2.runs = 0; $kk2.start_state = $endV; $kk2.start_after = "$($kk1.end)"; $kk2.start_made = $false; $kk2.resume_state = $null; $kk2.resume_after = $null; $kk2.bug = $null; $kk2.reached_beats = @(); $kk2.outside_count = 0
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    $env:FR3D_TEST_K02 = 'after-one'
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $k2s = & $legRow 'K02'
    Check ($k2s.state -eq 'bug' -and "$($k2s.resume_state)" -ne '' -and (Test-Path "$($k2s.resume_state)") -and "$($k2s.resume_after)" -eq 'C1') "a run stuck after a beat keeps the state of that beat as the leg's resume (row $($k2s.state), resume $($k2s.resume_state) after '$($k2s.resume_after)')"
    $env:FR3D_TEST_K02 = 'good'
    [void](Run-Playtest @('-Release', '-Leg', 'K02'))
    $k2p = & $legRow 'K02'
    Check ($k2p.state -eq 'partial' -and "$($k2p.resume_state)" -eq "$($k2s.resume_state)") "-Release -Leg turns the stuck leg into a partial one that holds its resume (row $($k2p.state))"
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $k2r2 = & $legRow 'K02'
    $k2run = Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Directory -Filter 'K02_*' | Sort-Object LastWriteTime | Select-Object -Last 1
    $k2env = Get-Content -Raw (Join-Path $k2run.FullName 'story-env.txt')
    Check ($k2env -match ('from=' + [regex]::Escape("$($k2s.resume_state)") + ';after=C1;') -and $k2r2.state -eq 'reached') "the leg is played on from the last beat's state, after that beat, and reached ($($k2env.Trim()))"
    # D-1148, the place (P02 slowness report fix 2): a run stuck with the game free resumes at the ACT it stood at, from the state it stood in, after
    # the last beat reached before it (here none reached: the beat the run began after).
    $tv = Get-Content -Raw $tpv | ConvertFrom-Json
    $kk2 = @($tv.rows) | Where-Object { $_.id -eq 'K02' }
    $kk2.state = 'not-run'; $kk2.runs = 0; $kk2.start_state = $endV; $kk2.start_after = "$($kk1.end)"; $kk2.start_made = $false; $kk2.resume_state = $null; $kk2.resume_after = $null; $kk2.resume_progress = $null; $kk2.bug = $null; $kk2.reached_beats = @(); $kk2.outside_count = 0
    (ConvertTo-Json -InputObject $tv -Depth 12) | Set-Content -Encoding ascii $tpv
    $env:FR3D_TEST_K02 = 'free-stuck'
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $k2f = & $legRow 'K02'
    Check ($k2f.state -eq 'bug' -and "$($k2f.resume_state)" -ne '' -and (Test-Path "$($k2f.resume_state)") -and "$($k2f.resume_after)" -eq "$($kk1.end)" -and "$($k2f.resume_progress.act)" -eq '4') "a run stuck with the game free keeps the state it stood in and its act as the leg's resume (row $($k2f.state), after '$($k2f.resume_after)', act '$($k2f.resume_progress.act)')"
    $env:FR3D_TEST_K02 = 'good'
    [void](Run-Playtest @('-Release', '-Leg', 'K02'))
    [void](Run-Playtest @('-Round', '-Only', 'K02'))
    $k2run = Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Directory -Filter 'K02_*' | Sort-Object LastWriteTime | Select-Object -Last 1
    $k2env = Get-Content -Raw (Join-Path $k2run.FullName 'story-env.txt')
    Check ($k2env -match [regex]::Escape(";after=$($kk1.end);act=4;")) "the leg is played on at that act ($($k2env.Trim()))"
    # A resume written by another build is kept when the two builds differ in play-test files only, and voided when any other file differs.
    $srcDir = Join-Path $wt 'rust-prototype\src'; New-Item -ItemType Directory -Force $srcDir | Out-Null
    Set-Content -Encoding ascii (Join-Path $srcDir 'story_smoke_x.rs') '// a walker fix'
    & git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/src/story_smoke_x.rs
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'a walker-only change'
    $walkerCommit = (& git -C $wt rev-parse HEAD).Trim()
    Set-Content -Encoding ascii (Join-Path $srcDir 'field_x.rs') '// a game change'
    & git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/src/field_x.rs
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'a game change'
    $gameCommit = (& git -C $wt rev-parse HEAD).Trim()
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = (New-StampFile 'stamp-walker.bin' $walkerCommit)
    & $setPartial $routeCommit
    $vw = Run-Playtest @('-Round', '-Only', 'K01')
    Check ($vw -match 'differ in play-test files only, kept' -and $vw -notmatch 'was written by build .* void' -and -not (Test-Path "$resV.void") -and (Test-Path $resV)) "a resume written by another build is kept when the builds differ in play-test files only"
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = (New-StampFile 'stamp-game.bin' $gameCommit)
    & $setPartial $routeCommit
    $vg = Run-Playtest @('-Round', '-Only', 'K01', '-StartFromEarlierState')
    Check ($vg -match 'was written by build .* void' -and (Test-Path "$resV.void") -and -not (Test-Path $resV)) "and voided when a game file (src/field_x.rs) differs too"
    Remove-Item -LiteralPath "$resV.void" -Force -ErrorAction SilentlyContinue
    & git -C $wt reset -q --hard $routeCommit      # (the game change above is not part of this one)
    # P02 slowness report fix 3: a change in a file the game does not carry (.gitattributes, a provenance record, a tool script) never voids a resume;
    # a change in the game's real data does.
    Set-Content -Encoding ascii (Join-Path $wt '.gitattributes') '* text=auto'
    New-Item -ItemType Directory -Force (Join-Path $wt 'rust-prototype\data') | Out-Null
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\data\provenance.json') '{"a":1}'
    & git -c user.name=t -c user.email=t@example.com -C $wt add .gitattributes rust-prototype/data/provenance.json
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'files the game does not carry'
    $otherCommit = (& git -C $wt rev-parse HEAD).Trim()
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = (New-StampFile 'stamp-other.bin' $otherCommit)
    & $setPartial $routeCommit
    $vo2 = Run-Playtest @('-Round', '-Only', 'K01', '-StartFromEarlierState')
    Check ($vo2 -match 'differ in play-test files only, kept' -and -not (Test-Path "$resV.void") -and (Test-Path $resV)) "a resume is kept when only .gitattributes and data/provenance.json differ"
    Set-Content -Encoding ascii (Join-Path $wt 'rust-prototype\data\world.json') '{"maps":[]}'
    & git -c user.name=t -c user.email=t@example.com -C $wt add rust-prototype/data/world.json
    & git -c user.name=t -c user.email=t@example.com -C $wt commit -q -m 'the game data'
    $dataCommit = (& git -C $wt rev-parse HEAD).Trim()
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = (New-StampFile 'stamp-data.bin' $dataCommit)
    & $setPartial $routeCommit
    $vd = Run-Playtest @('-Round', '-Only', 'K01', '-StartFromEarlierState')
    Check ($vd -match 'was written by build .* void' -and (Test-Path "$resV.void") -and -not (Test-Path $resV)) "and voided when the game's real data (data/world.json) differs"
    Remove-Item -LiteralPath "$resV.void" -Force -ErrorAction SilentlyContinue
    & git -C $wt reset -q --hard $routeCommit
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = $goodFile

    # Checks (piece 9): a fake run-smoke stands in for the game; a check with no smoke says what it owes and is not played.
    @'
param($Mode, $Arguments, $Exe, $Assets, $RunDir, $Name, $Commit, $TimeoutSeconds)
# Refused before the game starts, as run-smoke refuses (no log is written).
if ($env:FR3D_TEST_CHECK -eq 'refused') { throw "${Mode}: another run held the exe copy for 2 minutes" }
$d = Join-Path $RunDir $Name
New-Item -ItemType Directory -Force $d | Out-Null
Set-Content -Encoding ascii (Join-Path $d 'ride-flight-01.png') 'not really a picture'
Set-Content -Encoding ascii (Join-Path $d 'env-seen.txt') ("mode=$Mode;args=$($Arguments -join ' ');flight=$($env:FR3D_RIDE_SMOKE)")
if ($env:FR3D_TEST_CHECK -eq 'lost') {
    # The game's error stream as run-smoke keeps it: the loss and the memory at the loss.
    Set-Content -Encoding ascii (Join-Path $d "$Mode-errors.log") @('[gpu] device lost at 9100 ms: Unknown: Unexpected error variant', '[gpu] memory at the loss, 9100 ms: own 900 MiB of a budget of 11200 MiB (the adapter''s memory), own 50 MiB of 15800 MiB (shared system memory); game instances running 3')
    throw "$Mode failed: exit code 101 (kept: *.failed-1.* in $d)"
}
if ($env:FR3D_TEST_CHECK -eq 'fail') {
    Set-Content -Encoding ascii (Join-Path $d "$Mode-result.json") '{"passed":false,"checks":[{"check":"on the CHARIZARD","detail":"fine","passed":true},{"check":"the pond stops a low flyer","detail":"at Cell(8, 16)","passed":false}]}'
    throw "$Mode failed: the result says it did not pass (kept: *.failed-1.* in $d)"
}
Set-Content -Encoding ascii (Join-Path $d "$Mode-result.json") '{"passed":true,"checks":[{"name":"on the CHARIZARD","passed":true}]}'
'@ | Set-Content -Encoding ascii (Join-Path $tools 'run-smoke.ps1')
    $env:FR3D_TEST_CHECK = 'fail'
    $c1 = Run-Playtest @('-Check', '-Id', 'C01,C02')
    $tC = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $rc1 = @($tC.rows) | Where-Object { $_.id -eq 'C01' }
    $rc2 = @($tC.rows) | Where-Object { $_.id -eq 'C02' }
    Check ($rc2.state -eq 'not-written' -and $c1 -match 'it owes: a smoke that plays it' -and [int]$rc2.runs -eq 0) 'a check with no smoke is not played and says what it owes'
    Check ($rc1.state -eq 'bug' -and $rc1.bug -like 'BUG-*') "a failing check ends in a bug record ($($rc1.state) $($rc1.bug))"
    $cr = Read-Rec 'open' $rc1.bug
    Check ($cr.kind -eq 'check-failed' -and $cr.leg -eq 'C01' -and $cr.signature -eq 'check|C01|the pond stops a low flyer') "the record's signature is the check and its first failing check ($($cr.signature))"
    $seenTxt = Get-Content -Raw (Get-ChildItem $env:FR3D_PLAYTEST_DIR -Recurse -Filter 'env-seen.txt' | Select-Object -First 1).FullName
    Check ($seenTxt -match 'mode=ride-smoke;args=--ride-smoke;flight=flight') "the smoke got its mode, its arguments and its environment ($($seenTxt.Trim()))"
    $c2 = Run-Playtest @('-Check', '-Id', 'C01')
    $cr2 = Read-Rec 'open' $rc1.bug
    Check ([int]$cr2.count -eq 2 -and @($cr2.seen).Count -eq 2) 'the same check failing again is the same record with a seen row'
    $env:FR3D_TEST_CHECK = 'good'
    $c3 = Run-Playtest @('-Prove', '-Id', $rc1.bug, '-Pr', '777')
    $cf = Read-Rec 'fixed' $rc1.bug
    $tC2 = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $rc1b = @($tC2.rows) | Where-Object { $_.id -eq 'C01' }
    Check ($cf.fix.pr -eq '777' -and $c3 -match 'FIXED' -and $rc1b.state -eq 'owes') '-Prove of a check plays the check: it passes, the record is fixed, the row is owes (it still owes its item), not reached'
    Check (@(Get-ChildItem $env:FR3D_PLAYTEST_MEDIA -Recurse -File -Filter '*check-C01*ride-flight-01.png' -ErrorAction SilentlyContinue).Count -ge 1) 'a check keeps its pictures in playtest-media'
    # A pass on a newer build closes the open records of that check filed on older builds of the line, and only those: the wt becomes a
    # git line of two commits A then B; three records of C01 are planted (filed on A and not seen again, filed on A and seen again on B,
    # found by reading with no build), then C01 passes on B.
    $git = @('-c', 'user.name=t', '-c', 'user.email=t@example.com', '-C', $wt)
    & git -C $wt init -q
    & git @git commit -q --allow-empty -m A
    $shaA = (& git -C $wt rev-parse HEAD).Trim()
    & git @git commit -q --allow-empty -m B
    $shaB = (& git -C $wt rev-parse HEAD).Trim()
    $openDir = Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open'
    foreach ($p in @(@('BUG-0ld00001', $shaA, @()), @('BUG-0ld00002', $shaA, @(@{ leg = 'C01'; commit = $shaB; at = 'x'; run_dir = 'x' })), @('BUG-0ld00003', '', @()), @('BUG-0ld00004', $shaA, @()))) {
        $kindOf = if ($p[0] -eq 'BUG-0ld00004') { 'device-lost' } else { 'missing-asset' }
        $o = [ordered]@{ id = $p[0]; kind = $kindOf; signature = "$kindOf|$($p[0])"; leg = 'C01'; commit = $p[1]; seen = @($p[2]); count = 1 }
        [IO.File]::WriteAllText((Join-Path $openDir "$($p[0]).json"), (ConvertTo-Json -InputObject $o -Depth 5))
    }
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = (New-StampFile 'stamp-b.bin' $shaB)
    $c4 = Run-Playtest @('-Check', '-Id', 'C01')
    $closedOld = Read-Rec 'closed' 'BUG-0ld00001'
    Check ($closedOld.closed_reason -match $shaB -and $closedOld.closed_reason -match $shaA) "a pass on the newer build closes the record filed on the older one and names both builds ($($closedOld.closed_reason))"
    Check ((Test-Path (Join-Path $openDir 'BUG-0ld00002.json')) -and (Test-Path (Join-Path $openDir 'BUG-0ld00003.json'))) 'a record the pass saw again, and one with no build, stay open'
    Check (Test-Path (Join-Path $openDir 'BUG-0ld00004.json')) 'a device-lost record filed on the older build stays open when the leg it was first seen on passes (a loss is not that leg''s)'
    # A check whose game loses its graphics device files the device-lost record with that run's loss and memory lines, not a check record.
    $c01RecsBefore = @(Get-ChildItem $openDir -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'check-failed' -and $_.leg -eq 'C01' } | ForEach-Object { "$($_.id):$(@($_.seen).Count)" }) -join ','
    $env:FR3D_TEST_CHECK = 'lost'
    $c5 = Run-Playtest @('-Check', '-Id', 'C01')
    $env:FR3D_TEST_CHECK = 'good'
    $lostOpen = @(Get-ChildItem $openDir -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.signature -eq 'device-lost|gpu' })
    $lastSeen = if ($lostOpen.Count) { @($lostOpen[0].seen)[-1] } else { $null }
    $tC5 = Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json
    $c01 = @($tC5.rows) | Where-Object { $_.id -eq 'C01' }
    Check ($c5 -match 'C01: NOT A RESULT, the graphics device was lost \(BUG-\S+, device-lost\|gpu, open' -and $c5 -match 'the check ends here, -Check -Id C01 hands it in again' -and $c01.state -eq 'lost' -and $lostOpen.Count -and "$($c01.bug)" -eq "$($lostOpen[0].id)" -and $lastSeen -and "$($lastSeen.text)" -match 'device lost at 9100 ms' -and (@($lastSeen.log_tail) -join ' ') -match 'memory at the loss, 9100 ms: own 900 MiB') "a check that lost its graphics device files the device-lost record with its own numbers, and the row is lost, not played again ($($c01.state); $(("$c5" -replace '\s+', ' ').Trim()))"
    $c01RecsAfter = @(Get-ChildItem $openDir -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { $_.kind -eq 'check-failed' -and $_.leg -eq 'C01' } | ForEach-Object { "$($_.id):$(@($_.seen).Count)" }) -join ','
    Check ($c01RecsAfter -eq $c01RecsBefore) "a check that lost its graphics device files no check-failed record and adds no seen row to one ($c01RecsBefore -> $c01RecsAfter)"
    # A run of the check refused before its game starts writes no log: the lost run's logs went aside (Move-OldRunLogs), so its loss is
    # not filed again as this run's (no new seen row, no new record), and the run is a fault outside the game.
    $openBeforeRefused = @(Get-ChildItem $openDir -Filter 'BUG-*.json' | ForEach-Object { $_.Name })
    $lostSeenBefore = if ($lostOpen.Count) { @((Read-Rec 'open' $lostOpen[0].id).seen).Count } else { -1 }
    $env:FR3D_TEST_CHECK = 'refused'
    $c6 = Run-Playtest @('-Check', '-Id', 'C01')
    $env:FR3D_TEST_CHECK = 'good'
    $lostSeenAfter = if ($lostOpen.Count) { @((Read-Rec 'open' $lostOpen[0].id).seen).Count } else { -2 }
    $openAfterRefused = @(Get-ChildItem $openDir -Filter 'BUG-*.json' | ForEach-Object { $_.Name })
    $asideLogs = @(Get-ChildItem $top -Recurse -Filter '*-errors.before-*.log' | Where-Object { (Get-Content -Raw $_.FullName) -match 'device lost at 9100 ms' })
    Check ($lostOpen.Count -and $lostSeenAfter -eq $lostSeenBefore -and ($openAfterRefused -join ',') -eq ($openBeforeRefused -join ',') -and $c6 -match 'C01: NOT A RESULT, a fault outside the game: .*another run held the exe copy' -and $c6 -notmatch 'graphics device was lost' -and $asideLogs.Count -eq 1) "a check refused before its game starts does not file the earlier run's loss again: its log went aside ($($asideLogs.Count) set aside; seen rows $lostSeenBefore -> $lostSeenAfter; $((("$c6" -split [char]10) | Where-Object { $_ -match 'C01:' }) -join ' / '))"
    $notes = Run-Playtest @('-Notes')
    Check ($notes -match '5 legs and 2 checks' -and $notes -match $k2.bug -and $notes -match 'fixed') 'the notes carry the bug list and the table'
    # -Publish: the table and its records become rust-prototype\playtest-results.json (the fact the README test and the 1.0.0 bar read):
    # every row with its state in four words, the build and the day; a bug's cause in one line, with nothing of this PC in it.
    # A leg's proofs are published as run: the route at the row's commit (so the route is committed, and the rows name that commit).
    & git -C $wt add rust-prototype/playtest-route.json
    & git @git commit -q -m 'the route'
    $shaR = (& git -C $wt rev-parse HEAD).Trim()
    $pubDir = Join-Path $top 'pub-playtest'
    New-Item -ItemType Directory -Force (Join-Path $pubDir 'queue\open'), (Join-Path $pubDir 'queue\closed') | Out-Null
    $pubRows = @(
        [ordered]@{ id = 'K01'; kind = 'leg'; state = 'reached'; start_made = $false; end_made = $false; commit = $shaR; at = '2026-12-05T18:14:29Z'; bug = $null; note = '' },
        [ordered]@{ id = 'K02'; kind = 'leg'; state = 'bug'; start_made = $true; end_made = $false; commit = $shaR; at = '2026-12-06T23:59:00Z'; bug = 'BUG-0pub0001'; note = '' },
        [ordered]@{ id = 'K03'; kind = 'leg'; state = 'held'; start_made = $false; end_made = $true; commit = $shaR; at = '2026-12-07T01:00:00Z'; bug = 'BUG-0pub0002'; note = 'held: the same fault outside the game twice' },
        [ordered]@{ id = 'K04'; kind = 'leg'; state = 'partial'; start_made = $false; end_made = $false; commit = $shaR; at = '2026-12-07T02:00:00Z'; bug = $null; note = '' },
        [ordered]@{ id = 'C01'; kind = 'check'; state = 'owes'; start_made = $false; end_made = $false; commit = $shaR; at = '2026-12-07T03:00:00Z'; bug = $null; note = 'ran what exists; still owes: the rest of it' },
        [ordered]@{ id = 'C02'; kind = 'check'; state = 'not-run'; start_made = $false; end_made = $false; commit = 'no-exe'; at = '2026-12-07T04:00:00Z'; bug = 'BUG-0pub0003'; note = '' },
        [ordered]@{ id = 'C03'; kind = 'check'; state = 'reached'; start_made = $false; end_made = $false; commit = 'no-exe'; at = '2026-12-07T05:00:00Z'; bug = $null; note = '' },
        [ordered]@{ id = 'C04'; kind = 'check'; state = 'owes'; start_made = $false; end_made = $false; commit = 'no-exe'; at = '2026-12-07T06:00:00Z'; bug = $null; note = 'ran what exists; still owes: the rest' }
    )
    [IO.File]::WriteAllText((Join-Path $pubDir 'table.json'), (ConvertTo-Json -InputObject ([ordered]@{ version = 1; updated = ''; rows = $pubRows }) -Depth 5))
    $pubText = "C09 failed: the result says it did not pass`r`nat C:\Users\someone\FB\src\rust-prototype\src\x.rs:12 and /c/Users/someone/FB/y.png [free commit at its end: 16.2 GB] (kept: *.failed-1.* in C:\Users\someone\FB\playtest\runs\abc; its files could NOT be copied to C:\someone\FB\runs-failed: Access to the path (C:\x) is denied)"
    [IO.File]::WriteAllText((Join-Path $pubDir 'queue\open\BUG-0pub0001.json'), (ConvertTo-Json -InputObject ([ordered]@{ id = 'BUG-0pub0001'; kind = 'check-failed'; leg = 'K02'; text = $pubText }) -Depth 5))
    [IO.File]::WriteAllText((Join-Path $pubDir 'queue\closed\BUG-0pub0002.json'), (ConvertTo-Json -InputObject ([ordered]@{ id = 'BUG-0pub0002'; kind = 'panic'; leg = 'K03'; text = 'device lost' }) -Depth 5))
    $keepPub = $env:FR3D_PLAYTEST_DIR
    $env:FR3D_PLAYTEST_DIR = $pubDir
    $pubOut = Run-Playtest @('-Publish')
    $env:FR3D_PLAYTEST_DIR = $keepPub
    $pubFile = Join-Path $wt 'rust-prototype\playtest-results.json'
    $pubRaw = if (Test-Path -LiteralPath $pubFile) { [IO.File]::ReadAllText($pubFile) } else { '' }
    $pub = if ($pubRaw) { $pubRaw | ConvertFrom-Json } else { $null }
    $pr = @{}; if ($pub) { foreach ($x in @($pub.rows)) { $pr["$($x.id)"] = $x } }
    Check (((@($pub.rows) | ForEach-Object { "$($_.id)=$($_.state)" }) -join ' ') -eq 'K01=reached K02=bug K03=not-run K04=not-run C01=owes C02=not-run C03=reached C04=owes') "-Publish writes every row in the table's order with its state in four words; held and partial are no result ($((@($pub.rows) | ForEach-Object { "$($_.id)=$($_.state)" }) -join ' '))"
    Check ($pr['K01'].commit -eq $shaR -and $pr['K01'].date -eq '2026-12-05' -and $pr['K01'].made_start -eq $false -and $pr['K02'].made_start -eq $true) 'a result row carries the commit of its exe, the day of its run, and whether its leg started from a made state'
    Check ((@($pr['K01'].proofs) -join ',') -eq 'FLAG_ONE' -and (@($pr['K02'].proofs) -join ',') -eq 'FLAG_TWO' -and -not $pr['C01'].PSObject.Properties['proofs']) "a leg with a result carries its proofs as the route at its commit has them; a check has none ($(@($pr['K01'].proofs) -join ','))"
    Check ($null -eq $pr['C02'].commit -and $null -eq $pr['C02'].date -and $null -eq $pr['K03'].commit -and -not $pr['K03'].PSObject.Properties['bug'] -and -not $pr['K03'].PSObject.Properties['made_start'] -and -not $pr['K03'].PSObject.Properties['proofs']) 'a row with no result carries no build, no day, no bug, no made start and no proofs'
    Check ($null -eq $pr['C03'].commit -and $pr['C03'].date -eq '2026-12-07' -and $null -eq $pr['C04'].commit -and $pr['C04'].date -eq '2026-12-07' -and $pr['C04'].owes -like 'ran what exists*') 'a check that runs no game (no-exe) publishes its result with the day it ran and no commit'
    Check ($pr['K02'].bug -eq 'BUG-0pub0001' -and $pr['K02'].cause -eq 'C09 failed: the result says it did not pass at x.rs:12 and y.png') "a bug carries its record and its cause in one line, its paths cut to the file name and run-smoke's notes on the PC left out ($($pr['K02'].cause))"
    Check ($pr['C01'].owes -eq 'ran what exists; still owes: the rest of it') 'a check that owes says what it owes'
    Check ($pubRaw -and $pubRaw -notmatch '(?i)[a-z]:\\|/c/|someone|Users') 'the published file holds no path of the PC that ran it'
    # -Preflight: a fault outside the game stops the round with its cause, exit 3, and writes nothing (no table, no record, no log).
    # The exe's build is a commit of a worktree; the recipes it carries are that commit's (the worktree's file moved on after it: not read).
    $pfDir = Join-Path $top 'pf-playtest'
    $pfWt = Join-Path $top 'pf-wt'; $pfAssets = Join-Path $top 'pf-assets'; $pfData = Join-Path $top 'pf-data'; $pfNoData = Join-Path $top 'pf-no-data'
    New-Item -ItemType Directory -Force (Join-Path $pfWt 'installer\recipes\g1'), (Join-Path $pfWt 'tools'), (Join-Path $pfWt 'rust-prototype'), (Join-Path $pfAssets 'assets\grp'), $pfData, $pfNoData | Out-Null
    # D-1039: the table is the join of installer\recipes at the exe's commit (that commit's own tools\join_recipes.py): row files, no joined file.
    $pfRows = Join-Path $pfWt 'installer\recipes'
    '{"_comment":"fixture","groups":["g1"]}' | Set-Content -Encoding ascii (Join-Path $pfRows '_order.json')
    '{"group":"g1","folder":"assets/grp"}' | Set-Content -Encoding ascii (Join-Path $pfRows 'g1\_group.json')
    '{"id":"r1","was":1,"at":0}' | Set-Content -Encoding ascii (Join-Path $pfRows 'g1\r1.json')
    '{"id":"r2","was":2,"gains":"GAINS-TWO","at":1}' | Set-Content -Encoding ascii (Join-Path $pfRows 'g1\r2.json')
    '{"id":"r3","was":3,"at":2}' | Set-Content -Encoding ascii (Join-Path $pfRows 'g1\r3.json')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\..\tools\join_recipes.py') -Destination (Join-Path $pfWt 'tools\join_recipes.py')
    '{ "legs": [ { "id": "L1", "start": "NEW GAME", "after": "", "end": "B", "proofs": [], "makes": { "flags": [] } }, { "id": "L2", "start": "L1", "after": "B", "end": "C", "proofs": [], "makes": { "flags": [] } } ], "checks": [ { "id": "C09", "title": "the made models measured", "written": true, "kind_of_run": "foot-slide" } ] }' | Set-Content -Encoding ascii (Join-Path $pfWt 'rust-prototype\playtest-route.json')
    $pfGit = @('-c', 'user.name=t', '-c', 'user.email=t@example.com', '-C', $pfWt)
    & git -C $pfWt init -q
    & git -C $pfWt add installer/recipes tools/join_recipes.py rust-prototype/playtest-route.json
    & git @pfGit commit -q -m 'the build'
    $pfSha = (& git -C $pfWt rev-parse HEAD).Trim()
    # After the build: the worktree's table gains a row the exe does not carry.
    '{"id":"r4","was":4,"gains":"GAINS-FOUR","at":3}' | Set-Content -Encoding ascii (Join-Path $pfRows 'g1\r4.json')
    & git -C $pfWt add installer/recipes/g1/r4.json
    # The map data the runner reads is FR3D_GAME_DATA's (the worktree has no checked-in data at all).
    '{"maps":[]}' | Set-Content -Encoding ascii (Join-Path $pfData 'world.json')
    $pfNote = Join-Path $pfAssets 'assets\grp\import.json'
    '[{"group":"g1","recipe":1,"rows":["r1"]}]' | Set-Content -Encoding ascii $pfNote
    $pfExe = Join-Path $top 'pf-game.exe'
    [IO.File]::WriteAllBytes($pfExe, [Text.Encoding]::ASCII.GetBytes("padding FR3D-BUILD-STAMP[$pfSha] padding --make-state padding"))
    $keepDir = $env:FR3D_PLAYTEST_DIR; $keepStand = $env:FR3D_PLAYTEST_STANDIN; $keepData = $env:FR3D_GAME_DATA
    $env:FR3D_PLAYTEST_DIR = $pfDir; $env:FR3D_PLAYTEST_STANDIN = $null; $env:FR3D_GAME_DATA = $pfData
    $shellPf = (Get-Command powershell.exe).Source
    $pfOut1 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Round -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    $pfCode1 = $LASTEXITCODE
    Check ($pfCode1 -eq 3 -and $pfOut1 -match 'GAINS-TWO' -and $pfOut1 -notmatch 'GAINS-FOUR' -and -not (Test-Path -LiteralPath $pfDir)) "a round on assets that lack a gain of the exe's own recipes stops with exit 3, names that gain (not one the worktree added after the build) and writes nothing (exit $pfCode1)"
    # The game's rule: a row the import lacks with no gains (r3) says nothing.
    '[{"group":"g1","recipe":2,"rows":[]}]' | Set-Content -Encoding ascii $pfNote
    # The shader the game reads beside the exe is the exe's own: the file beside the exe (tools/run-shaders.ps1 rule 1) is the exe's.
    $pfShaderDir = Join-Path $top 'shaders'
    New-Item -ItemType Directory -Force $pfShaderDir | Out-Null
    'struct U { a: vec4<f32> };' | Set-Content -Encoding ascii (Join-Path $pfShaderDir 'letsgo_field.wgsl')
    $pfOut2 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 0 -and $pfOut2 -match 'preflight ok: .*shader of the exe''s commit') "-Preflight (one line, 'preflight ok: <what was checked>') passes on a clean exe with --make-state, an import that lacks only a row with no gains, and FR3D_GAME_DATA's map data ($($pfOut2.Trim()))"
    $env:FR3D_GAME_DATA = $pfNoData
    $pfOut3 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 3 -and $pfOut3 -match '(?m)^FAIL: ' -and $pfOut3 -match [regex]::Escape((Join-Path $pfNoData 'world.json'))) "-Preflight says 'FAIL: <the miss>' and FR3D_GAME_DATA on a folder with no world.json is a miss that names the file the runner reads"
    $env:FR3D_GAME_DATA = $pfData
    # A shader that is not the exe's commit's (no file beside the exe, and the tree here is no repository holding that commit): FAIL, named.
    Move-Item -LiteralPath (Join-Path $pfShaderDir 'letsgo_field.wgsl') -Destination (Join-Path $top 'letsgo_field.wgsl.moved')
    $pfOutSh = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 3 -and $pfOutSh -match '(?m)^FAIL: ' -and $pfOutSh -match 'letsgo_field\.wgsl') "-Preflight with no shader of the exe's commit is FAIL, exit 3, naming the shader ($(("$pfOutSh" -replace '\s+', ' ').Trim()))"
    Move-Item -LiteralPath (Join-Path $top 'letsgo_field.wgsl.moved') -Destination (Join-Path $pfShaderDir 'letsgo_field.wgsl')
    # -Leg: a leg that starts a new game is ok; one that starts from a leg with no state on disk, and one the route lacks, are FAIL; nothing was written.
    $pfOutL1 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Leg L1 -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 0 -and $pfOutL1 -match 'preflight ok: .*leg L1') "-Preflight -Leg of a leg that starts a new game is ok ($(("$pfOutL1" -replace '\s+', ' ').Trim()))"
    $pfOutL2 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Leg L2 -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 3 -and $pfOutL2 -match '(?m)^FAIL: leg L2 starts from L1 and has no start state') "-Preflight -Leg of a leg whose start state is not on disk is FAIL, exit 3 ($(("$pfOutL2" -replace '\s+', ' ').Trim()))"
    $pfOutLeg = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Preflight -Leg NOPE -Exe $pfExe -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($LASTEXITCODE -eq 3 -and $pfOutLeg -match '(?m)^FAIL: .*has no leg NOPE' -and -not (Test-Path -LiteralPath $pfDir)) "-Preflight -Leg of a leg the route lacks is FAIL, exit 3, and writes nothing ($(("$pfOutLeg" -replace '\s+', ' ').Trim()))"
    # A run that plays no build of its own is not stopped: a check of the made models (no exe), a round with no -Exe (waiting proofs only).
    $pfOut4 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Check -Id C09 -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    $pfCode4 = $LASTEXITCODE
    Check ($pfCode4 -ne 3 -and $pfOut4 -notmatch 'preflight:' -and $pfOut4 -match 'C09') "a check that runs no game is not refused by the preflight (exit $pfCode4)"
    # A check that runs no game names the code it ran on: the worktree's own clean commit (never an exe's stamp, never 'no-exe'); uncommitted changes are refused.
    # The worktree's row file r4.json was added (staged) after the build commit above: it is dirty here.
    Check ($pfOut4 -match 'C09: NOT A RESULT, the worktree .* has uncommitted changes' -and $pfOut4 -match 'r4\.json') "a check that runs no game is refused on a worktree with uncommitted changes, naming the file ($(("$pfOut4" -replace '\s+', ' ').Trim()))"
    $pfRow4 = @((Get-Content -Raw (Join-Path $pfDir 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'C09' }
    Check (-not $pfRow4 -or "$($pfRow4.commit)" -ne 'no-exe') "the refused check wrote no 'no-exe' commit on its row"
    & git @pfGit commit -q -m 'the recipes moved on'
    $pfHead = (& git -C $pfWt rev-parse HEAD).Trim()
    $null = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Check -Id C09 -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    $pfRow4b = @((Get-Content -Raw (Join-Path $pfDir 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'C09' }
    Check ($pfRow4b -and "$($pfRow4b.commit)" -eq $pfHead -and $pfHead -ne $pfSha) "a check that runs no game records the worktree's clean commit on its row, not an exe's stamp or no-exe ($($pfRow4b.commit) vs $pfHead)"
    # -Prove of a record of that check (it runs no game either): the same commit rule. A dirty worktree decides nothing, and the record stays where it is.
    $pfOpen = Join-Path $pfDir 'queue\open'
    New-Item -ItemType Directory -Force $pfOpen | Out-Null
    $pfRecPath = Join-Path $pfOpen 'BUG-0pf0c090.json'
    '{"id":"BUG-0pf0c090","leg":"C09","kind":"check-failed","signature":"check|C09|the made models measured","count":1,"commit":"' + $pfHead + '","text":"planted"}' | Set-Content -Encoding ascii $pfRecPath
    Add-Content -Encoding ascii (Join-Path $pfRows 'g1\r4.json') ' '
    $pfProveDirty = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Prove -Id BUG-0pf0c090 -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($pfProveDirty -match 'PROVE BUG-0pf0c090: NOT DECIDED, the worktree .* has uncommitted changes' -and (Test-Path -LiteralPath $pfRecPath)) "-Prove of a record of a check that runs no game is NOT DECIDED on a worktree with uncommitted changes, the record stays open ($(("$pfProveDirty" -replace '\s+', ' ').Trim()))"
    & git -C $pfWt checkout -q -- installer/recipes/g1/r4.json
    $pfProveNoAssets = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Prove -Id BUG-0pf0c090 -Wt $pfWt 2>&1 | Out-String
    $pfProveNoCode = $LASTEXITCODE
    # A foot-slide check measures the made models in the assets folder: with none named it stops by name (it is not a check that reads no assets), the record stays open.
    Check ($pfProveNoAssets -match 'no assets folder named' -and $pfProveNoAssets -match 'PLAY_INSTALL' -and $pfProveNoCode -eq 1 -and $pfProveNoAssets -notmatch 'PROVE BUG-0pf0c090: (FIXED|NOT FIXED)' -and (Test-Path -LiteralPath $pfRecPath)) "-Prove of a record of a foot-slide check, with no -Assets, stops by name and the record stays open (exit $pfProveNoCode)"
    $pfProveClean = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Prove -Id BUG-0pf0c090 -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    Check ($pfProveClean -match 'PROVE BUG-0pf0c090' -and $pfProveClean -notmatch 'uncommitted') "-Prove of that record on a clean worktree runs the check and is not refused ($(("$pfProveClean" -replace '\s+', ' ').Trim()))"
    $pfOut5 = & $shellPf -NoProfile -ExecutionPolicy Bypass -File $playtest -Round -Wt $pfWt -Assets $pfAssets 2>&1 | Out-String
    $pfCode5 = $LASTEXITCODE
    Check ($pfCode5 -ne 3 -and $pfOut5 -notmatch 'preflight:') "a round with no -Exe (waiting proofs only) is not refused by the preflight (exit $pfCode5)"
    $env:FR3D_PLAYTEST_DIR = $keepDir; $env:FR3D_PLAYTEST_STANDIN = $keepStand; $env:FR3D_GAME_DATA = $keepData

    # -Census reads world_gaps_report.py's json (12-09: the tour's census threw "Cannot index into a null array" on a map whose census is {}).
    # A stand-in report program in the tree writes the report's own rows: census {} for a map not drawn from Let's Go, every class 'ADEF'
    # for one that is. The groups become world-look records; a census missing a class stops the run, named. -CensusMax 0: no captures.
    @'
import json, sys
out = sys.argv[sys.argv.index('--json') + 1]
json.dump(json.loads(open(sys.argv[0][:-3] + '.rows.json').read()), open(out, 'w'))
'@ | Set-Content -Encoding ascii (Join-Path $tools 'world_gaps_report.py')
    $rows = Join-Path $tools 'world_gaps_report.rows.json'
    '{"maps": {"beta_cave": {"census": {}}, "alpha_town": {"census": {"A": [{"first": [3, 4], "cells": 2, "tiles": [[3, 4], [4, 4]]}], "D": [], "E": [], "F": [{"first": [7, 1], "cells": 1, "tiles": [[7, 1]]}]}}}}' | Set-Content -Encoding ascii $rows
    $cOut = Run-Playtest @('-Census', '-CensusMax', '0')
    $recs = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'queue') -Recurse -Filter 'BUG-*.json' | ForEach-Object { Get-Content -Raw $_.FullName | ConvertFrom-Json } | Where-Object { "$($_.signature)" -match '^world-look\|(alpha_town|beta_cave)\|' })
    $sigs = @($recs | ForEach-Object { "$($_.signature)" } | Sort-Object)
    Check ($cOut -match 'census: 1 map\(s\) not counted, their census is \{\} \(not drawn from a Let''s Go area\): beta_cave') "-Census names each map it does not count and why"
    Check ($cOut -match 'census: 2 groups of touching cells' -and ($sigs -join ';') -eq 'world-look|alpha_town|A|3,4;world-look|alpha_town|F|7,1') "-Census files one world-look record per group of a counted map and none for a map whose census is {} ($($sigs -join ';'))"
    '{"maps": {"alpha_town": {"census": {"A": [], "D": [], "F": []}}}}' | Set-Content -Encoding ascii $rows
    $cOut2 = Run-Playtest @('-Census', '-CensusMax', '0')
    Check ($cOut2 -match 'census of alpha_town has no class E') "-Census stops, naming the map and the class, on a census that lacks a class"
    # A paired check (C13, D-824): the base build walks the stutter smoke first with its own data and its own run-smoke, then the build;
    # the verdict is tools\stutter_paired.py's, and the smoke's own failure (its 4 ms rule fails every run) is not the verdict. A fake
    # run-smoke writes the smoke's three files from the numbers in FR3D_GAME_DATA's stutter-test.json, then fails as the real smoke does.
    $fakeStutter = @'
param($Mode, $Arguments, $Exe, $Assets, $RunDir, $Name, $Commit, $TimeoutSeconds)
$d = Join-Path $RunDir $Name
New-Item -ItemType Directory -Force $d | Out-Null
$spec = Get-Content -Raw (Join-Path $env:FR3D_GAME_DATA 'stutter-test.json') | ConvertFrom-Json
Set-Content -Encoding ascii (Join-Path $d 'seen.txt') ("data=$($env:FR3D_GAME_DATA);exe=$Exe;smoke=$PSCommandPath")
$cross = @(); $i = 0
foreach ($w in @(@('pallet', 'route1'), @('route1', 'pallet'))) { $cross += [ordered]@{ label = "$($w[0])->$($w[1])"; from = $w[0]; to = $w[1]; slowest_ms = [double]$spec.slowest[$i] }; $i++ }
$res = [ordered]@{ passed = $false; average_ms = [double]$spec.avg; crossings = $cross; checks = @([ordered]@{ check = 'the whole route was walked'; passed = $true; detail = '' }, [ordered]@{ check = 'within 4 ms'; passed = $false; detail = 'over' }) }
(ConvertTo-Json -InputObject $res -Depth 5) | Set-Content -Encoding ascii (Join-Path $d "$Mode-result.json")
$rows = @('t_s,ms,dark'); $t = 0.0
foreach ($run in @($spec.dark)) { foreach ($k in @(0) + @(1) * [int][Math]::Round([double]$run / 0.1) + @(0)) { $rows += ('{0:F4},8.0,{1}' -f $t, $k); $t += 0.1 } }
$rows | Set-Content -Encoding ascii (Join-Path $d 'stutter-frames.csv')
$r = @('t_s,assets,total_ms'); foreach ($x in @($spec.render)) { $r += ('0.1,0.0,{0:F3}' -f [double]$x) }
$r | Set-Content -Encoding ascii (Join-Path $d 'stutter-render.csv')
throw "$Mode failed: the result says it did not pass (kept: *.failed-1.* in $d)"
'@
    $prWt = Join-Path $top 'paired-wt'; $prBaseWt = Join-Path $top 'paired-base-wt'; $prBaseCi = Join-Path $top 'paired-base-ci'; $prData = Join-Path $top 'paired-data'
    New-Item -ItemType Directory -Force (Join-Path $prWt 'rust-prototype\tools'), (Join-Path $prBaseWt 'rust-prototype\tools'), (Join-Path $prBaseCi 'data'), $prData | Out-Null
    foreach ($f in 'playtest.ps1', 'pc-lock.ps1', 'exe-stamp.ps1', 'run-shaders.ps1', 'tour-plan.ps1', 'stutter_paired.py') { Copy-Item -Force (Join-Path $here $f) (Join-Path $prWt 'rust-prototype\tools') }
    $fakeStutter | Set-Content -Encoding ascii (Join-Path $prWt 'rust-prototype\tools\run-smoke.ps1')
    $fakeStutter | Set-Content -Encoding ascii (Join-Path $prBaseWt 'rust-prototype\tools\run-smoke.ps1')
    '{ "legs": [], "checks": [ { "id": "C03", "title": "the stutter, paired", "written": true, "mode": "stutter-smoke", "arguments": ["--stutter-smoke"], "env": {}, "paired": true }, { "id": "C04", "title": "on an install copy", "written": true, "mode": "ride-smoke", "arguments": ["--ride-smoke"], "env": {}, "needs_assets": true } ] }' | Set-Content -Encoding ascii (Join-Path $prWt 'rust-prototype\playtest-route.json')
    'not really an exe' | Set-Content -Encoding ascii (Join-Path $prBaseCi 'firered-native-prototype.exe')
    foreach ($dd in @((Join-Path $prBaseCi 'data'), $prData)) { '{ "maps": [] }' | Set-Content -Encoding ascii (Join-Path $dd 'world.json') }
    '{ "slowest": [60.0, 90.0], "avg": 8.0, "render": [10.0, 250.0], "dark": [0.5] }' | Set-Content -Encoding ascii (Join-Path $prBaseCi 'data\stutter-test.json')
    $prAssets = Join-Path $top 'paired-assets'; New-Item -ItemType Directory -Force $prAssets | Out-Null   # no default assets folder: a made empty one (the stand-in smoke reads none)
    $env:FR3D_PLAYTEST_DIR = Join-Path $top 'paired-playtest'; $env:FR3D_GAME_DATA = $prData
    $shellPr = (Get-Command powershell.exe).Source
    $prRun = { param([string[]]$More) & $shellPr -NoProfile -ExecutionPolicy Bypass -File (Join-Path $prWt 'rust-prototype\tools\playtest.ps1') -Check -Id C03 -Wt $prWt -Assets $prAssets @More 2>&1 | Out-String }
    $prRow = { (@((Get-Content -Raw (Join-Path $env:FR3D_PLAYTEST_DIR 'table.json') | ConvertFrom-Json).rows) | Where-Object { $_.id -eq 'C03' }) }
    $po1 = & $prRun @()
    Check ($po1 -match 'NOT A RESULT, a paired check \(D-824\) needs -BaseCi' -and (& $prRow).state -eq 'not-run') "a paired check without a base is no result and names -BaseCi ($((& $prRow).state))"
    '{ "slowest": [55.0, 90.0], "avg": 7.9, "render": [10.0, 250.0], "dark": [0.5] }' | Set-Content -Encoding ascii (Join-Path $prData 'stutter-test.json')
    $po2 = & $prRun @('-BaseCi', $prBaseCi, '-BaseWt', $prBaseWt)
    $c03 = & $prRow
    $runDirs = @(Get-ChildItem (Join-Path $env:FR3D_PLAYTEST_DIR 'runs') -Recurse -Directory -Filter 'check-C03*')
    $seenBase = Get-Content -Raw (Join-Path (@($runDirs | Where-Object { $_.Name -eq 'check-C03-base' })[0].FullName) 'seen.txt')
    $seenAfter = Get-Content -Raw (Join-Path (@($runDirs | Where-Object { $_.Name -eq 'check-C03' })[0].FullName) 'seen.txt')
    Check ($c03.state -eq 'reached' -and $po2 -match 'C03: reached \(stutter-smoke, paired with the base') "the build at or below the base on every rule is reached, though the smoke itself failed its own rule ($($c03.state))"
    Check ($seenBase -match [regex]::Escape("data=$prBaseCi\data;exe=$prBaseCi\firered-native-prototype.exe;smoke=$prBaseWt\rust-prototype\tools\run-smoke.ps1") -and $seenAfter -match [regex]::Escape("data=$prData;")) "the base ran with its own data, exe and run-smoke, the build with its own ($($seenBase.Trim()) | $($seenAfter.Trim()))"
    Check (Test-Path (Join-Path (@($runDirs | Where-Object { $_.Name -eq 'check-C03' })[0].FullName) 'paired.txt')) 'the pair''s comparison is kept beside the run (paired.txt)'
    '{ "slowest": [55.0, 95.0], "avg": 7.9, "render": [10.0, 250.0, 260.0], "dark": [0.5] }' | Set-Content -Encoding ascii (Join-Path $prData 'stutter-test.json')
    $po3 = & $prRun @('-BaseCi', $prBaseCi, '-BaseWt', $prBaseWt)
    $c03b = & $prRow
    $rec3 = if ($c03b.bug) { Read-Rec 'open' $c03b.bug } else { $null }
    Check ($c03b.state -eq 'bug' -and $rec3.signature -eq 'check|C03|slowest crossing' -and $rec3.text -match 'render frames over 200 ms') "a build above the base is a bug record named by the first rule it broke, all of them in its text ($($rec3.signature))"
    # -Prove of that record on a build that breaks another rule: not fixed (the check failed), the record stays open.
    '{ "slowest": [55.0, 90.0], "avg": 9.0, "render": [10.0, 250.0], "dark": [0.5] }' | Set-Content -Encoding ascii (Join-Path $prData 'stutter-test.json')
    $po4 = & $shellPr -NoProfile -ExecutionPolicy Bypass -File (Join-Path $prWt 'rust-prototype\tools\playtest.ps1') -Prove -Id $c03b.bug -Wt $prWt -Assets $prAssets -BaseCi $prBaseCi -BaseWt $prBaseWt 2>&1 | Out-String
    Check ($po4 -match 'NOT FIXED, the check failed with another fault' -and (Test-Path (Join-Path $env:FR3D_PLAYTEST_DIR "queue\open\$($c03b.bug).json"))) "-Prove of a check record is not fixed when the check fails with another fault ($(($po4 -split "`n" | Where-Object { $_ -match 'PROVE' }) -join ' '))"
} finally {
    $env:FR3D_GAME_DATA = $null
    $env:FR3D_PLAYTEST_STANDIN = $null
    $env:FR3D_PLAYTEST_STANDIN_STAMP_FILE = $null
    $env:FR3D_TEST_K02 = $null
    $env:FR3D_TEST_CHECK = $null
}
# find media-index-silent-wipe (read-781): Save-RunMedia keeps an index.json it cannot read. The real function and the helpers it uses are read out of playtest.ps1 and run
# against a folder of their own: a good index gains the run's row after the earlier ones; an unreadable one, a half-written one and an empty one stop the save by
# name and stay byte for byte as they were; a missing one starts a new index.
$smSrc = [IO.File]::ReadAllText((Join-Path $here 'playtest.ps1'))
foreach ($fn in 'Get-Utf8', 'Get-NowIso', 'Save-Json', 'Pick', 'Save-RunMedia') {
    $mm = [regex]::Match($smSrc, '(?ms)^function ' + [regex]::Escape($fn) + ' ?[\(\{].*?^\}')
    if (-not $mm.Success) { $mm = [regex]::Match($smSrc, '(?m)^function ' + [regex]::Escape($fn) + ' .*$') }
    if (-not $mm.Success) { throw "function $fn not found in playtest.ps1" }
    . ([scriptblock]::Create($mm.Value))
}
$smTop = Join-Path $top 'media-index'
$PT = Join-Path $smTop 'pt'; $MediaDir = Join-Path $smTop 'media'
New-Item -ItemType Directory -Force $PT, $MediaDir | Out-Null
$smRun = Join-Path $smTop 'run'; New-Item -ItemType Directory -Force $smRun | Out-Null
[IO.File]::WriteAllBytes((Join-Path $smRun 'story-1.png'), [byte[]](1, 2, 3))
$smOc = [pscustomobject]@{ job = [pscustomobject]@{ dir = $smRun; leg = 'K01'; run_id = 'r1' }; beats = @('B1'); ending = $null; progress = $null }
$smIdx = Join-Path $MediaDir 'index.json'
function Try-Save { try { Save-RunMedia $smOc 'rec1'; return '' } catch { return "$($_.Exception.Message)" } }
$msg = Try-Save
$rows1 = Get-Content -Raw $smIdx | ConvertFrom-Json
Check ($msg -eq '' -and @($rows1).Count -eq 1 -and @($rows1)[0].record -eq 'rec1') 'media index: no index yet starts one with the run row'
$msg = Try-Save
$rows2 = Get-Content -Raw $smIdx | ConvertFrom-Json
Check ($msg -eq '' -and @($rows2).Count -eq 2) 'media index: a good index gains the run row after the earlier one'
foreach ($bad in @(@('half-written', '[ { "leg": "K01", "path": "x" ,'), @('not json', 'this is not json'), @('empty', ''), @('whitespace-only', "  `r`n "), @('a bare null', 'null'), @('object, not a list', '{}'), @('string, not a list', '"abc"'), @('number, not a list', '5'))) {
    [IO.File]::WriteAllText($smIdx, $bad[1], (New-Object Text.UTF8Encoding($false)))
    $before = (Get-FileHash $smIdx -Algorithm SHA256).Hash
    $msg = Try-Save
    Check ($msg -match 'index.json cannot be read' -and (Get-FileHash $smIdx -Algorithm SHA256).Hash -eq $before) "media index: a $($bad[0]) index stops the save by name and is kept as it was"
}
[IO.File]::WriteAllText($smIdx, '[]', (New-Object Text.UTF8Encoding($false)))
$msg = Try-Save
Check ($msg -eq '' -and @(Get-Content -Raw $smIdx | ConvertFrom-Json).Count -eq 1) 'media index: an index that is an empty list is a good index'
# (WaitOne(0) is a try, not a wait; WaitOne() has no limit.) No fixed wait on a lock: the table and the exe-copy mutexes are waited for without a limit (a dead holder's mutex is abandoned, so it is released).
$ptText = Get-Content -Raw (Join-Path $PSScriptRoot 'playtest.ps1')
$rsText = Get-Content -Raw (Join-Path $PSScriptRoot 'run-smoke.ps1')
Check ($ptText -notmatch 'WaitOne\((?!\s*0?\s*\))' -and $rsText -notmatch 'WaitOne\((?!\s*0?\s*\))') 'no mutex is waited for with a time limit'
# row playtest-gate-held-until-first-life-sign: a round starts its second job only after the first game's first life sign (story-progress.json written
# after the job began), not after a pause by the clock. The real function is read out of playtest.ps1 and run on made jobs: it returns at the life sign
# while the job still runs; a file older than the job's start is no sign; a job that ends without a sign leaves the wait with false.
$lsm = [regex]::Match($smSrc, '(?ms)^function Wait-FirstLifeSign ?[\(\{].*?^\}')
if (-not $lsm.Success) { throw 'function Wait-FirstLifeSign not found in playtest.ps1' }
. ([scriptblock]::Create($lsm.Value))
$lsDir = Join-Path $top 'life-sign'
New-Item -ItemType Directory -Force $lsDir | Out-Null
$lsFile = Join-Path $lsDir 'story-progress.json'
[IO.File]::WriteAllText($lsFile, '{"beat":"old"}', (New-Object Text.UTF8Encoding($false)))
(Get-Item $lsFile).LastWriteTimeUtc = [datetime]::UtcNow.AddMinutes(-5)
$lsSince = Get-Date
$lsJob = Start-Job -ScriptBlock { param($f) Start-Sleep -Seconds 2; [IO.File]::WriteAllText($f, '{"beat":"new"}'); Start-Sleep -Seconds 30 } -ArgumentList $lsFile   # fg-wait-ok: a made job, stopped below
$lsGot = Wait-FirstLifeSign $lsJob $lsDir $lsSince
Check ($lsGot -eq $true -and $lsJob.State -eq 'Running' -and (Get-Content -Raw $lsFile) -match 'new') 'life sign: the wait returns at the first life sign written after the job began, with the job still running (the old file was no sign)'
Stop-Job $lsJob; Remove-Job $lsJob -Force
(Get-Item $lsFile).LastWriteTimeUtc = [datetime]::UtcNow.AddMinutes(-5)
$lsSince2 = Get-Date
$lsJob2 = Start-Job -ScriptBlock { Start-Sleep -Seconds 1 }   # fg-wait-ok: a made job that ends by itself
$lsGot2 = Wait-FirstLifeSign $lsJob2 $lsDir $lsSince2
Check ($lsGot2 -eq $false -and $lsJob2.State -ne 'Running') 'life sign: a job that ends without a life sign leaves the wait with false, an older file is no sign'
Remove-Job $lsJob2 -Force
$lsSrc = [IO.File]::ReadAllText((Join-Path $here 'playtest.ps1'))
Check ($lsSrc -notmatch 'Start-Sleep -Seconds 8' -and $lsSrc -notmatch 'Assert-PcPreflight -Path \$PT -WaitMinutes 1') 'life sign: the 8 s pause and the one-minute preflight between job starts are gone'
Check ($lsSrc -match 'Wait-FirstLifeSign \$prev\.job') 'life sign: the round waits for the first job''s life sign before it starts the next'

# No default assets folder (find picture-tools-silent-fallback-to-output-smoke, 12-10): every mode that reads an assets folder stops by name, before a game starts,
# when none is named; the old default (tail-wt's output-smoke) had building boxes with no roof height and the game panicked at models.rs:1968.
$naShell = (Get-Command powershell.exe).Source
$naOpen = Join-Path $env:FR3D_PLAYTEST_DIR 'queue\open'; New-Item -ItemType Directory -Force $naOpen | Out-Null
'{"id":"BUG-0na0c010","leg":"C01","kind":"check-failed","signature":"check|C01|a check","count":1,"commit":"","text":"planted"}' | Set-Content -Encoding ascii (Join-Path $naOpen 'BUG-0na0c010.json')
$naExe = Join-Path $top 'na-game.exe'; Set-Content -Encoding ascii $naExe 'not a game: only its name is read before the stop'
$naCases = @(
    @{ name = '-Round'; args = @('-Round', '-Only', 'K01', '-Exe', $naExe) },
    @{ name = '-Preflight'; args = @('-Preflight', '-Exe', (Join-Path $top 'no-such-game.exe')) },
    @{ name = '-Check'; args = @('-Check', '-Id', 'C01', '-Exe', $naExe) },
    @{ name = '-Seeds'; args = @('-Seeds') },
    @{ name = '-Tour'; args = @('-Tour') },
    @{ name = '-Census'; args = @('-Census') },
    @{ name = '-Skip'; args = @('-Skip', '-Id', 'K01') },
    @{ name = '-Prove'; args = @('-Prove', '-Id', 'BUG-0na0c010') }
)
foreach ($c in $naCases) {
    $naA = $c.args
    $naOut = & $naShell -NoProfile -ExecutionPolicy Bypass -File $playtest @naA -Wt $wt 2>&1 | Out-String
    $naCode = $LASTEXITCODE
    Check ($naCode -eq 3 -and $naOut -match 'no assets folder named' -and $naOut -match 'PLAY_INSTALL' -and $naOut -match '-Assets') "no -Assets: $($c.name) stops by name, says which folder to name, and starts no game (exit $naCode)"
}
# A run that never reads assets is not refused for lacking -Assets: a -Round -NoLegs (no game, no exe) ends as it does WITH an assets folder: exit 0 and the line 'round: nothing to play' (both runs are checked for exactly those two things).
$nxWt = Join-Path $top 'na-wt'
New-Item -ItemType Directory -Force (Join-Path $nxWt 'rust-prototype') | Out-Null
'{ "legs": [], "checks": [ { "id": "C09", "title": "the made models measured", "written": true, "kind_of_run": "foot-slide" } ] }' | Set-Content -Encoding ascii (Join-Path $nxWt 'rust-prototype\playtest-route.json')
& git -C $nxWt init -q
& git -C $nxWt add rust-prototype/playtest-route.json
& git -C $nxWt -c user.name=t -c user.email=t@example.invalid commit -q -m 'the build'
$nxAssets = Join-Path $top 'na-assets'
New-Item -ItemType Directory -Force $nxAssets | Out-Null
$nxOut = & $naShell -NoProfile -ExecutionPolicy Bypass -File $playtest -Round -NoLegs -Wt $nxWt 2>&1 | Out-String
$nxCode = $LASTEXITCODE
$nxWith = & $naShell -NoProfile -ExecutionPolicy Bypass -File $playtest -Round -NoLegs -Wt $nxWt -Assets $nxAssets 2>&1 | Out-String
$nxWithCode = $LASTEXITCODE
Check ($nxCode -eq 0 -and $nxWithCode -eq 0 -and $nxOut -notmatch 'no assets folder named' -and $nxOut -match 'round: nothing to play' -and $nxWith -match 'round: nothing to play') "no -Assets: -Round -NoLegs plays nothing, is not refused and ends with exit 0 as it does with an assets folder (exit $nxCode and $nxWithCode)"
# The cargo-test check path reads no assets and is not run here (it takes the real build slot): both of its sites keep the cargo-test-only exception, foot-slide is not in it.
$ctSrc = [IO.File]::ReadAllText((Join-Path $here 'playtest.ps1'))
$ctAst = [System.Management.Automation.Language.Parser]::ParseInput($ctSrc, [ref]$null, [ref]$null)
function Count-AssetsAsks([string]$fn) {
    $f = $ctAst.Find({ param($a) $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $fn }, $true)
    if (-not $f) { return -1 }
    @($f.FindAll({ param($a) $a -is [System.Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Get-AssetsDir' }, $true)).Count
}
# Each site asks for the folder only where it is needed, counted in the function's own syntax tree: -Prove (Invoke-ProveCheck) asks once, -Check (Invoke-Check) twice
# (the foot-slide branch of the no-game path, and the game path). An ask added anywhere else in either function changes the count and fails here.
Check ((Count-AssetsAsks 'Invoke-ProveCheck') -eq 1 -and (Count-AssetsAsks 'Invoke-Check') -eq 2) 'no -Assets: the -Prove and -Check sites ask for the assets folder only where a foot-slide or game run needs it (syntax-tree counts 1 and 2)'
Check (([regex]::Matches($ctSrc, '-ne ''foot-slide''\) \{ "[$]Assets" \} else \{ Get-AssetsDir \}')).Count -eq 1 -and $ctSrc -match '''foot-slide''\) \{ [$]script:AssetsDir = Get-AssetsDir') 'no -Assets: only a cargo-test check is exempt from the assets folder at both sites (-Prove and -Check); a foot-slide check asks for it'
# A foot-slide check measures the made models in the assets folder: -Check and -Prove with none named stop by name (only a cargo-test check reads no assets).
$fsOut = & $naShell -NoProfile -ExecutionPolicy Bypass -File $playtest -Check -Id C09 -Wt $nxWt 2>&1 | Out-String
$fsCode = $LASTEXITCODE
Check ($fsCode -eq 1 -and $fsOut -match 'no assets folder named' -and $fsOut -match 'PLAY_INSTALL') "no -Assets: -Check of a foot-slide check stops by name (exit $fsCode)"
# A waiting proof saved with an empty assets field (an old file) is not played on a made-up folder: the round that picks it up stops by name (exit 1).
$waWt = Join-Path $top 'wa-wt'
New-Item -ItemType Directory -Force (Join-Path $waWt 'rust-prototype') | Out-Null
'{ "legs": [ { "id": "L01", "title": "a leg", "written": true, "kind": "leg", "end": "E1" } ], "checks": [] }' | Set-Content -Encoding ascii (Join-Path $waWt 'rust-prototype\playtest-route.json')
& git -C $waWt init -q
& git -C $waWt add rust-prototype/playtest-route.json
& git -C $waWt -c user.name=t -c user.email=t@example.invalid commit -q -m 'the build'
'{"id":"BUG-0wa0c011","leg":"L01","kind":"stuck","signature":"stuck|L01|E1","count":1,"commit":"","text":"planted"}' | Set-Content -Encoding ascii (Join-Path $naOpen 'BUG-0wa0c011.json')
$waDir = Join-Path $env:FR3D_PLAYTEST_DIR 'waiting'
New-Item -ItemType Directory -Force $waDir | Out-Null
'{"id":"BUG-0wa0c011","exe":"' + ($naExe.Replace([string][char]92, '/')) + '","wt":"' + ($waWt.Replace([string][char]92, '/')) + '","assets":"","pr":"","queued":"2026-12-10T00:00:00Z","resume_state":"","resume_after":"","reached_seen":[]}' | Set-Content -Encoding ascii (Join-Path $waDir 'BUG-0wa0c011.json')
$waOut = & $naShell -NoProfile -ExecutionPolicy Bypass -File $playtest -Round -Wt $waWt 2>&1 | Out-String
$waCode = $LASTEXITCODE
Check ($waCode -eq 1 -and $waOut -match 'no assets folder named' -and $waOut -match 'PLAY_INSTALL') "no -Assets: a round that picks up a waiting proof saved with an empty assets field stops by name and starts no game (exit ${waCode}: $(("$waOut" -replace '\s+', ' ').Trim()))"
Remove-Item -LiteralPath (Join-Path $waDir 'BUG-0wa0c011.json') -Force
$naSrc = [IO.File]::ReadAllText((Join-Path $here 'playtest.ps1'))
Check ($naSrc -notmatch 'DefaultAssets' -and $naSrc -notmatch 'output-smoke\x27\)') 'no -Assets: playtest.ps1 holds no default assets folder (tail-wt output-smoke is gone)'

if ($wrong.Count) { Write-Output ("test-playtest FAILED: " + ($wrong -join '; ')); exit 1 }
Write-Output 'test-playtest: all passed'
# The last child run (the waiting-proof round) leaves its exit code in $LASTEXITCODE: the verdict is the checks above.
exit 0
