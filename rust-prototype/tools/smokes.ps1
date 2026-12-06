# Every smoke of the game, each through tools/run-smoke.ps1 (fresh, stamped results from this build only),
# several at a time, each run in its own folder (runs/<build>/<run>). This is the full gate: before a
# milestone pull request and before every release. CI has no GPU and runs none of them. One line per
# run; the whole run in runs/<build>/smokes-summary.json; exit 1 if any failed. Examples:
#   ./tools/smokes.ps1 -Exe target/release/firered-native-prototype.exe -Assets output
#   ./tools/smokes.ps1 -Parallel 1                                   # one at a time
#   ./tools/smokes.ps1 -Only 'team-smoke','pad-smoke' -Quick         # what tools/quick.ps1 does
# Memory (BL-3133): a game starts only with 6 GB of commit free (it waits, up to 20 minutes); a run that dies
# with 'memory allocation ... failed' in its kept errors log, or with under 2 GB of commit free when it ended, is reported
# OUT OF MEMORY, never as a pass or a smoke failure, and the set exits 1 (exit -1073740791 alone is a failure). Each game holds about 3 GB, so two at a time by default.
# The set is one heavy job under the machine lock (tools/pc-lock.ps1, LG-19).
param(
    [string]$Exe,
    [string]$Assets,
    # How many smokes this set starts at the same time (each is its own hidden game, about 3 GB of commit each).
    # Nothing here caps it at 2: how many games really run at once on the PC is the runner's slot count (2, or
    # FR3D_GAME_SLOTS, see tools/run-smoke.ps1); runs above that count wait for a slot.
    [int]$Parallel = 2,
    # Only these runs (labels as the list below names them); default all.
    [string[]]$Only,
    # The quick gate: the build may have uncommitted changes; results go to runs-quick (run-smoke.ps1).
    [switch]$Quick,
    # Print the run labels and stop (tools/quick.ps1 reads them).
    [switch]$ListLabels
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'verdict.ps1')
$run = Join-Path $PSScriptRoot 'run-smoke.ps1'
$root = Split-Path $PSScriptRoot -Parent
# The battle-flow smoke plays 24 battles; it is split into four parts that
# run side by side. A part plays its cases in order; each case sets up the team it needs.
$flow = @(
    'win,twoturns,catch,mark,catchfull,failcatch,run,failrun',
    'sendin,switch,refused,choose,loseafterswitch,trainer,teamshare,teamsharetrainer',
    'levelup,forget,jump,keep,owed,lose',
    # WS-11c: the low-HP beep in and out of the red, and a status and a stat.
    'red,redend,status,ball'
)
$smokes = @(
    @{ Label = 'check'; Mode = 'check'; NoResult = $true },
    @{ Label = 'smoke'; Mode = 'smoke' },
    @{ Label = 'diagonal-smoke'; Mode = 'diagonal-smoke' },
    @{ Label = 'free-smoke'; Mode = 'free-smoke' },
    @{ Label = 'field-smoke'; Mode = 'field-smoke' },
    @{ Label = 'scene-smoke'; Mode = 'scene-smoke' },
    @{ Label = 'battle-smoke'; Mode = 'battle-smoke' },
    # 0.11.0 L1: every one of the 536 moves plays its look (ML-1): a row, under six seconds, nothing left on the stage.
    @{ Label = 'battle-looks-smoke'; Mode = 'battle-looks-smoke' },
    @{ Label = 'pad-smoke'; Mode = 'pad-smoke' },
    @{ Label = 'grass-smoke'; Mode = 'grass-smoke' },
    @{ Label = 'roam-smoke'; Mode = 'roam-smoke' },
    # The ESCAPE ROPE through the player's own keys (BL-3258): the refusal in a CENTER, then in Mt. Moon the line, the spin, the lift, the warp and the
    # arrival; pictures in the run's folder. The rope is put in the bag by the run (it is sold in the Viridian and Pewter marts, whose
    # clerks the shop smoke walks; this run is about the effect, not the till).
    @{ Label = 'escape-smoke'; Mode = 'roam-smoke'; Arguments = @('--roam-smoke', 'escape') },
    # DIG through the player's own keys (0.13.0 T-6): the START MENU, POKeMON, the first card's DIG entry; in Mt. Moon the Pokemon's scene, the spin, the lift, the warp and the
    # arrival at the cave's door; then in a CENTER FireRed's "Can't use that here.". The move is put on the first Pokemon by the run.
    @{ Label = 'dig-smoke'; Mode = 'roam-smoke'; Arguments = @('--roam-smoke', 'dig') },
    # Fishing through the player's own keys (BL-3256): the START MENU, the BAG, the OLD ROD, USE facing land (FireRed's refusal) and facing the
    # water (the cast, the dots, the bite, the line, the battle from Viridian City's old rod slots); six pictures in the run's folder.
    @{ Label = 'fish-smoke'; Mode = 'roam-smoke'; Arguments = @('--roam-smoke', 'fish') },
    @{ Label = 'battle-flow-smoke 1'; Mode = 'battle-flow-smoke'; Arguments = @('--battle-flow-smoke', '--battle-flow-cases', $flow[0]) },
    @{ Label = 'battle-flow-smoke 2'; Mode = 'battle-flow-smoke'; Arguments = @('--battle-flow-smoke', '--battle-flow-cases', $flow[1]) },
    @{ Label = 'battle-flow-smoke 3'; Mode = 'battle-flow-smoke'; Arguments = @('--battle-flow-smoke', '--battle-flow-cases', $flow[2]) },
    @{ Label = 'battle-flow-smoke 4'; Mode = 'battle-flow-smoke'; Arguments = @('--battle-flow-smoke', '--battle-flow-cases', $flow[3]) },
    @{ Label = 'team-smoke'; Mode = 'team-smoke' },
    # The start menu with no Let's Go models at all, and with one kind missing among five with models.
    @{ Label = 'team-smoke --no-models'; Mode = 'team-smoke'; Arguments = @('--team-smoke', '--no-models') },
    @{ Label = 'team-smoke --hide-model caterpie'; Mode = 'team-smoke'; Arguments = @('--team-smoke', '--hide-model', 'caterpie') },
    # GPU PREPROCESSING off (BL-3117, D-324): a setting that changes the render path gets a smoke with it off. The
    # start menu, POKeDEX and Trainer Card draw their models through the CPU path; 0.7.4 and 0.7.5 drew none.
    @{ Label = 'team-smoke --no-gpu-preprocessing'; Mode = 'team-smoke'; Arguments = @('--team-smoke', '--no-gpu-preprocessing') },
    @{ Label = 'service-smoke'; Mode = 'service-smoke' },
    # CUT (0.12.0): A on Vermilion's tree, YES, the scene, the tree gone and back with the map; a Story game, the service smoke's own stage.
    @{ Label = 'cut-smoke'; Mode = 'service-smoke'; Arguments = @('--service-smoke', '--field-scripts', '--actor-scenes', '--cut-only') },
    # The shops (0.10.0 S-6): a Story game's clerk, BUY and SELL, a full bag, the five-ball net.
    @{ Label = 'shop-smoke'; Mode = 'shop-smoke'; Arguments = @('--shop-smoke', '--field-scripts') },
    # Riding in the field (R6): the card's RIDE and the BICYCLE, real key events, a counted walk, a wild battle, a ledge, FireRed's refusal.
    @{ Label = 'ride-smoke'; Mode = 'ride-smoke'; Arguments = @('--ride-smoke', '--field-scripts') },
    # B-14: a trainer of the Viridian Forest spots the player; the songs asked for at the "!", at the battle and after it (the shop smoke's
    # last stage, run alone and named by itself, so a music fault is never read as the shop's).
    @{ Label = 'trainer-music-smoke'; Mode = 'shop-smoke'; Arguments = @('--shop-smoke', '--field-scripts', '--trainer-music') },
    # The game's own scenes (0.12.0 OS-3): the girl in Cerulean City gives her BULBASAUR once the CASCADEBADGE is held.
    @{ Label = 'own-smoke'; Mode = 'own-smoke'; Arguments = @('--own-smoke', '--field-scripts', '--actor-scenes') },
    # The Pewter Museum's fossil exhibits (0.10.5): the close view opens and closes with FireRed's script.
    @{ Label = 'exhibit-smoke'; Mode = 'exhibit-smoke'; Arguments = @('--exhibit-smoke', '--field-scripts', '--actor-scenes') },
    # The Game Corner's slot machine: the question, a bet, the reels, a win and the case run dry.
    @{ Label = 'slot-smoke'; Mode = 'slot-smoke'; Arguments = @('--slot-smoke', '--field-scripts', '--actor-scenes') },
    # The story smoke's third half (0.13.0 T-1): from MISTY's CASCADEBADGE to the THUNDERBADGE, played as a player plays it. It is a long
    # play (legs of 20 minutes) that starts from a saved state (FR3D_STORY_FROM and FR3D_STORY_AFTER in the environment, see
    # src/story_smoke_thunder.rs), so the full set does not start it: it runs when it is named (-Only 'story-smoke-thunder'), and
    # thunder-run\prove.ps1 plays the legs. A stop is a finding with its cause in the result's stopped_at, and the run exits 1.
    # The frame time of every frame over borders and doors (the owner's "stutter when changing areas"): the slowest frame of each crossing
    # against the average. A measurement of the PC as much as of the game, so the full set does not start it: it runs when named.
    @{ Label = 'stutter-smoke'; Mode = 'stutter-smoke'; Named = $true },
    @{ Label = 'story-smoke-thunder'; Mode = 'story-smoke'; Named = $true; TimeoutSeconds = 1200 },
    # The launcher (BL-3014): a fresh folder, NEW GAME, SAVE, CONTINUE, LOAD GAME, deleting a save.
    @{ Label = 'launcher-smoke'; Mode = 'launcher-smoke' }
)
if ($ListLabels) { $smokes | ForEach-Object { $_.Label }; return }
if ($Only) {
    $unknown = @($Only | Where-Object { $_ -notin $smokes.Label })
    if ($unknown) { throw "smokes.ps1: no run named $($unknown -join ', ') (runs: $($smokes.Label -join ', '))" }
    $smokes = @($smokes | Where-Object { $_.Label -in $Only })
} else {
    # The runs that are only played when named (a long play from a saved state) are not part of the set.
    $smokes = @($smokes | Where-Object { -not $_.Named })
}

# The build's stamp, worked out once: an edit made while the runs go cannot change what they are judged against.
$commit = & $run -Mode check -PrintCommit
if ($commit -match '-dirty-' -and !$Quick) { throw "smokes.ps1: build $commit has uncommitted changes; the full gate needs a commit (or use -Quick)" }
# The files the check run reads from the ROM import (BL-3133): a folder that lacks them is a set-up fault, said
# before any game starts (2026-11-30: a linked assets folder had been emptied and 'check' failed on it).
if ($Assets) {
    $missing = @('battle/charmander.png', 'battle/squirtle.png', 'music/pallet.wav', 'music/route1.wav', 'textures/roof.png') |
        Where-Object { -not (Test-Path (Join-Path (Join-Path $Assets 'assets') $_)) }
    if ($missing) { throw "smokes.ps1: $Assets\assets lacks $($missing -join ', ') (Setup's import of the ROM puts them there)" }
}
function Get-FreeCommitGB { [Math]::Round((Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory / 1MB, 1) }
# The machine lock (LG-19, tools/pc-lock.ps1): a smoke SET is one heavy job, taken once for the whole set (the runs it
# starts share it through FR3D_PC_LOCK_HELD). Under tools/quick.ps1, which already holds it, this shares it too. The disk
# and the exe are checked here; the commit wait stays per start, below.
. (Join-Path $PSScriptRoot 'pc-lock.ps1')
$pcLock = Enter-PcLock -Slot heavy -Job "smoke set ($(if ($Only) { $Only -join ', ' } else { 'all' }))"
if ($pcLock.Owned) {
    try { Assert-PcPreflight -Path $root -MinCommitGB 0 -Files @($(if ($Exe) { $Exe } else { Join-Path $root 'target/release/firered-native-prototype.exe' })) } catch { Exit-PcLock $pcLock; throw "smokes.ps1: $($_.Exception.Message)" }
}
try {
# One job per run, at most $Parallel at a time. A job returns what happened instead of throwing.
$job = {
    param($run, $how)
    try {
        $r = & $run @how
        @{ ok = $true; r = $r }
    } catch {
        @{ ok = $false; message = $_.Exception.Message }
    }
}
$failed = 0
$firstFailure = $null   # the first line that says a smoke failed: the verdict line names it
$oom = 0
$rows = @()
$runDir = $null
$pending = [System.Collections.Queue]::new()
foreach ($s in $smokes) { $pending.Enqueue($s) }
$running = @()
$t00 = Get-Date
while ($pending.Count -or $running) {
    while ($pending.Count -and $running.Count -lt [Math]::Max(1, $Parallel)) {
        $s = $pending.Dequeue()
        $how = @{ Mode = $s.Mode; Name = $s.Label; Commit = $commit }
        if ($s.Arguments) { $how.Arguments = $s.Arguments }
        if ($s.TimeoutSeconds) { $how.TimeoutSeconds = $s.TimeoutSeconds }
        if ($s.NoResult) { $how.NoResult = $true }
        if ($Exe) { $how.Exe = (Resolve-Path $Exe).Path }
        if ($Assets) { $how.Assets = (Resolve-Path $Assets).Path }
        if ($Quick) { $how.Quick = $true }
        $waitedFor = Get-Date
        while ((Get-FreeCommitGB) -lt 6 -and ((Get-Date) - $waitedFor).TotalMinutes -lt 20) { Start-Sleep -Seconds 10 }
        $free = Get-FreeCommitGB
        if ($free -lt 6) { Write-Output "$($s.Label) NOT STARTED: out of memory (free commit $free GB after 20 minutes)"; $oom++; continue }
        $running += @{ s = $s; t0 = Get-Date; free = $free; job = Start-Job -ScriptBlock $job -ArgumentList $run, $how }
    }
    # Every run left in the queue may have been NOT STARTED: then there is nothing to wait for.
    if (-not $running) { continue }
    $done = Wait-Job -Any ($running | ForEach-Object { $_.job })
    $entry = $running | Where-Object { $_.job.Id -eq $done.Id }
    $running = @($running | Where-Object { $_.job.Id -ne $done.Id })
    $out = Receive-Job $done -ErrorAction SilentlyContinue | Select-Object -Last 1
    Remove-Job $done -Force
    $s = $entry.s
    $row = [ordered]@{ run = $s.Label; mode = $s.Mode; arguments = @($s.Arguments); passed = $false; exit_code = $null; commit = $null; started = $null; checks_passed = $null; checks = $null; result = $null; folder = $null; message = ''; quick_gate = [bool]$Quick }
    if ($out -and $out.ok) {
        $r = $out.r
        $row.passed = $true
        $row.exit_code = 0
        $line = "$($s.Label) passed"
        if ($r -and $r.checks) {
            $row.checks_passed = @($r.checks | Where-Object { $_.passed }).Count
            $row.checks = @($r.checks).Count
            $line += ' ' + $row.checks_passed + ' / ' + $row.checks
        }
        if ($r) {
            $runDir = Split-Path $r.run_dir -Parent
            $row.commit = $r.commit
            $row.started = $r.started
            $row.slot_waited_s = $r.slot_waited_s
            if ($r.slot_waited_s -gt 0) { $line += ", waited $($r.slot_waited_s) s for a slot" }
            $row.device_lost_retries = [int]$r.device_lost_retries
            if ($r.device_lost_retries -gt 0) { $line += ', started again once after the graphics device was lost at start (BL-3081)' }
            $row.folder = Split-Path $r.run_dir -Leaf
            $row.result = $row.folder + '/' + (Split-Path $r.result_file -Leaf)
            $line += ' (' + $r.commit + ')'
        }
    } else {
        $row.message = if ($out) { $out.message } else { 'the job returned nothing' }
        if ($row.message -match 'exit code (-?\d+)') { $row.exit_code = [int]$Matches[1] }
        $kept = if ($row.message -match 'kept: \*\.(failed-[\d-]+)\.\* in (.+?)\)') { Get-ChildItem $Matches[2] -Filter "*errors.$($Matches[1])*" -ErrorAction SilentlyContinue | Select-Object -First 1 } else { $null }
        # Out of memory only with the allocation line in the kept errors log, or with free commit under 2 GB when the run
        # ended (run-smoke.ps1 says it in the message). Exit -1073740791 alone is a game abort: a failure.
        $endGb = if ($row.message -match 'free commit at its end: ([\d.]+) GB') { [double]$Matches[1] } else { Get-FreeCommitGB }
        $allocFailed = ($kept -and (Select-String -Path $kept.FullName -Pattern 'memory allocation of \d+ bytes failed' -Quiet)) -or $endGb -lt 2
        if ($allocFailed) {
            $line = "$($s.Label) OUT OF MEMORY (not a smoke result; free commit $($entry.free) GB at its start, $(Get-FreeCommitGB) GB now): $($row.message)"
            $row.out_of_memory = $true
            $oom++
            if (!$firstFailure) { $firstFailure = $line }
        } else {
            $line = "$($s.Label) FAILED: $($row.message)"
            $failed++
            if (!$firstFailure) { $firstFailure = $line }
        }
    }
    $row.seconds = [int]((Get-Date) - $entry.t0).TotalSeconds
    $rows += [pscustomobject]$row
    Write-Output ($line + ' [' + $row.seconds + ' s]')
}
# The battle-flow parts together must play every case the game knows, each once: a case cannot drop out
# of the split silently. Checked when all the parts ran.
$flowCases = $null
$flowRows = @($rows | Where-Object { $_.mode -eq 'battle-flow-smoke' })
if ($flowRows.Count -eq $flow.Count) {
    $played = @()
    $known = @()
    foreach ($row in $flowRows) {
        if (!$row.result -or !$runDir) { continue }
        $res = Get-Content (Join-Path $runDir $row.result) -Raw | ConvertFrom-Json
        $played += @($res.cases | ForEach-Object { $_.case })
        $known = @($res.all_cases)
    }
    if ($played.Count -and $known.Count) {
        $flowCases = @($known | Where-Object { $_ -in $played })
        $missing = @($known | Where-Object { $_ -notin $played })
        $twice = @($played | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { $_.Name })
        $unknown = @($played | Where-Object { $_ -notin $known })
        if ($missing -or $twice -or $unknown) {
            $failed++
            if (!$firstFailure) { $firstFailure = 'battle-flow cases do not play every case once' }
            Write-Output "battle-flow cases FAILED: missing [$($missing -join ', ')], twice [$($twice -join ', ')], unknown [$($unknown -join ', ')]"
        } else {
            Write-Output "battle-flow cases: all $($known.Count) played once ($($known -join ', '))"
        }
    }
}
# The whole run in one file beside the run folders: what was expected, and one row per run, in list order.
if (!$runDir) {
    $runs = Join-Path $root $(if ($Quick) { 'runs-quick' } else { 'runs' })
    $runDir = (Get-ChildItem $runs -Directory | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
}
$order = @($smokes.Label)
$summary = [ordered]@{
    expected = $order
    runs = @($rows | Sort-Object { $order.IndexOf($_.run) })
    failed = $failed
    battle_flow_cases = $flowCases
    parallel = $Parallel
    quick_gate = [bool]$Quick
    seconds = [int]((Get-Date) - $t00).TotalSeconds
    finished = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
}
# UTF-8 without a byte-order mark (Set-Content -Encoding utf8 adds one in Windows PowerShell).
$file = Join-Path $runDir 'smokes-summary.json'
[IO.File]::WriteAllText($file, ($summary | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
Write-Output "out of memory (not smoke results): $oom"
Write-Output "smokes failed: $failed of $($smokes.Count) in $($summary.seconds) s, $Parallel at a time (summary: $file)"
} finally { Exit-PcLock $pcLock }
# One verdict line, the last thing the tool prints: what a builder reads, with the first failure (the rest is in the summary file).
Write-Output (Get-VerdictLine 'smokes' ($failed -or $oom) "$failed of $($smokes.Count) failed" $firstFailure)
if ($failed -or $oom) { exit 1 }
