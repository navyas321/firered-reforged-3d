# Runs one smoke of the game, hidden and silent, and fails unless this very run of this build wrote a
# passing result in this run's own folder.
#
# The folder is runs/<build> under this worktree, named by the stamp the exe itself carries (build.rs puts it in
# the file; tools/exe-stamp.ps1 reads it without starting the game), so nothing from another build can be in it.
# The stamp is never worked out from a worktree, typed or compared after the run: the exe says which build it is,
# and the runner writes that into the result ("build_stamp"): the exe is copied in, the worktree's own data/
# and shaders/ are linked or copied in, the imported pictures, models and music are linked from -Assets.
# Folders of this worktree's earlier builds are removed (tools/run-keep.ps1). The result is only ever read from this folder.
# A FAILED run's logs and result are also copied to runs-failed/<build>-<stamp> beside runs/, which no run removes; the error says where.
#
# The smoke's result file and pictures are deleted first. Then each of these fails the run, whatever else
# the file says: a non-zero exit code, no result file in the run's folder, a file older than the run, a
# "started" before the run began, "passed" not true.
# A build with uncommitted changes (a "-dirty-<hash>" stamp) is refused unless -Quick is given: -Quick is
# the quick gate before a commit (tools/quick.ps1). Its runs go to runs-quick/<build>, marked as quick-gate
# results; nothing there counts for the full gate, a milestone or a release, which need a clean stamp.
# -Name puts the run in its own folder under the build's (runs/<build>/<name>), so runs can go in parallel.
# Returns the result (with result_file, run_dir, quick_gate, slot_waited_s, slot and slots added). Examples:
#   ./tools/run-smoke.ps1 -Mode team-smoke -Exe target/release/firered-native-prototype.exe
#   ./tools/run-smoke.ps1 -Mode check -Arguments '--check' -NoResult
param(
    [Parameter(Mandatory)][string]$Mode,
    [string]$Exe,
    [string[]]$Arguments,
    [string]$Assets,
    [string]$Log,
    [switch]$NoResult,
    # The quick gate: a dirty stamp is accepted and the run goes to runs-quick.
    [switch]$Quick,
    # This run's own folder under the build's folder.
    [string]$Name,
    # A CHECK TIME, not a limit (owner 12-07, no time limits on PC jobs; D-707, R29; BUG-ff525c1d: C04 was stopped at 1800 s while the game was busy at step 55 and filed
    # as game-died): past it one line says so and the run goes on. The run is stopped only when it is quiet (no file in its folder written for -StallSeconds) AND
    # its process tree used no CPU for -CpuWindowSeconds, as tools\run-watch.sh does.
    [int]$TimeoutSeconds = 600,
    [int]$StallSeconds = 900,
    [int]$CpuWindowSeconds = 300,
    # The game's first life sign: the name of a file the game writes in the run's folder while it lives (the play test's story-progress.json). With it,
    # the clock of -TimeoutSeconds starts when that file has been written by this run (its time is not before the start), not when the process starts: a
    # game that starts slowly on a loaded PC is not timed for its start. A game that ends before writing it ends the wait as ever.
    [string]$ClockFromFile = '',
    # Tests only: run -Exe where it is, with this folder as the run's folder.
    [string]$RunDir,
    [switch]$InPlace,
    # The checks of the first seconds, alone (the line's hand-in check, design/PROCESS-AUDIT-MECHANISMS-2026-12-13.md M1): the arguments name a test mode, the exe is there
    # with a clean stamp, the shader is the exe's commit's, the assets folder and the data folder are there. Starts no game, takes no lock, writes nothing.
    # Prints 'preflight ok: <what was checked>' and exits 0, or 'FAIL: <the first miss>' and exits 3.
    [switch]$Preflight,
    # Where a failed run's files are kept (default runs-failed beside runs; with -InPlace, nowhere unless this is given: tests).
    [string]$FailedRoot = '',
    # Tests only, with -InPlace (the stand-in program carries no stamp): the file the stamp is read from.
    [string]$StampFrom,
    # Tests only: the pause after a start in milliseconds (the default is four seconds, none with -InPlace).
    [int]$StartGapMs = -1,
    # Builds from before the stamp (finding when something broke): the exe holds none, the run folder is named
    # "unstamped"; the result is still deleted first and must be newer than the run, but it carries no start time to check.
    [switch]$Unstamped,
    # Leave Windows' Auto HDR alone for this run's copy of the game (a measurement that wants it on).
    [switch]$KeepAutoHdr,
    # Tests only: turn Auto HDR off for this program path, print the stored value, and stop.
    [string]$AutoHdrOffFor,
    # Tests only: forget the preference again as the end of a run does, and stop.
    [string]$AutoHdrForget,
    # Tests only: print the game count this text would give as FR3D_GAME_SLOTS (2 when it is not 1 to 8), and stop.
    [string]$SlotCountFor
)
# The two windows of the stop, for the tools' own tests (test-playtest.ps1's stopped game): a caller that names neither may set them here.
if ($env:FR3D_SMOKE_STALL_SECONDS -and -not $PSBoundParameters.ContainsKey('StallSeconds')) { $StallSeconds = [int]$env:FR3D_SMOKE_STALL_SECONDS }
if ($env:FR3D_SMOKE_CPU_SECONDS -and -not $PSBoundParameters.ContainsKey('CpuWindowSeconds')) { $CpuWindowSeconds = [int]$env:FR3D_SMOKE_CPU_SECONDS }
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'run-keep.ps1')
. (Join-Path $PSScriptRoot 'run-shaders.ps1')

# A hidden test game must not switch the display to HDR. Windows applies Auto HDR to every new copy of the
# game at its first picture (it keeps one preference per program path for the signed-in user), and that
# switch turns a sleeping display on for about 25 seconds. Found on 2026-11-29: the System log had a
# Kernel-Power 566 and a Display 4125 event at every hidden start, 180 in three hours, and none for a copy
# with the preference off. This turns it off for one program path: a run's own copy, never an installed
# game, whose Auto HDR stays the player's choice. Other fields of the preference are kept.
function Set-AutoHdrOff([string]$Path) {
    $prefs = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
    # A PC that has never stored such a preference has no key yet: without one the first start would still
    # switch the display.
    if (!(Test-Path $prefs)) { New-Item -Path $prefs -Force | Out-Null }
    $old = [string](Get-ItemProperty -Path $prefs -Name $Path -ErrorAction SilentlyContinue).$Path
    $new = if ($old -match 'AutoHDREnable=\d+;') { $old -replace 'AutoHDREnable=\d+;', 'AutoHDREnable=2096;' } else { $old + 'AutoHDREnable=2096;' }
    if ($new -ne $old) { New-ItemProperty -Path $prefs -Name $Path -Value $new -PropertyType String -Force | Out-Null }
    return $new
}
# When the run's game has ended its entry goes again, so the list does not grow by one per run (Windows had
# made 1009 for test copies). Only an entry that holds nothing but this switch: one with other fields stays.
function Remove-AutoHdrOff([string]$Path) {
    $prefs = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
    if (!(Test-Path $prefs)) { return }
    $now = [string](Get-ItemProperty -Path $prefs -Name $Path -ErrorAction SilentlyContinue).$Path
    if ($now -eq 'AutoHDREnable=2096;') { Remove-ItemProperty -Path $prefs -Name $Path -ErrorAction SilentlyContinue }
}
if ($AutoHdrOffFor) { Set-AutoHdrOff $AutoHdrOffFor; return }
if ($AutoHdrForget) { Remove-AutoHdrOff $AutoHdrForget; return }

# How many games may run at once on this PC: 2, unless the environment variable FR3D_GAME_SLOTS holds a whole
# number from 1 to 8 (an experiment that raises the count step by step; the variable is read by every run, so
# runs that share one value share one count). Anything else, or no variable, is 2.
function Get-GameSlotCount([string]$Text) {
    $t = if ($null -eq $Text) { '' } else { $Text.Trim() }
    if ($t -match '^[0-9]{1,3}$') {
        $n = [int]$t
        if ($n -ge 1 -and $n -le 8) { return $n }
    }
    return 2
}
if ($PSBoundParameters.ContainsKey('SlotCountFor')) { Get-GameSlotCount $SlotCountFor; return }

function New-Link([string]$path, [string]$target) {
    $item = Get-Item -Force -ErrorAction SilentlyContinue $path
    # A link an earlier run made to another folder (another -Assets) is pointed at this run's: the link alone
    # is removed (Directory.Delete without recursion removes a junction, never its target's files).
    if ($item -and $item.LinkType -eq 'Junction') {
        $was = ([string](@($item.Target)[0])) -replace '^\\\\\?\?\\', ''
        if ($was.TrimEnd('\') -ne ([string]$target).TrimEnd('\')) { [System.IO.Directory]::Delete($path, $false); $item = $null }
    }
    if (!$item) { New-Item -ItemType Junction -Path $path -Target $target | Out-Null }
}

if (!$Arguments) { $Arguments = @("--$Mode") }
# A game started without a test flag is an ordinary game: a visible window, fullscreen if its settings say
# so, with sound. That happened on 2026-11-29 (-Arguments '--pad-prompts' alone replaced '--launcher-smoke').
# The owner streams this PC, so the runner refuses: -Arguments replaces the mode's own flag and must name it.
# Keep this list equal to TEST_FLAGS in src/main.rs, plus --check (no window), --make-state (piece 4's state-maker, no window; add it to TEST_FLAGS there) and every --battle... flag.
$testFlags = @('--capture', '--pad-smoke', '--motion-probe', '--grass-smoke', '--roam-smoke', '--model-sheet',
    '--model-load-probe', '--look-sheet', '--style-sheet', '--bot', '--smoke', '--diagonal-smoke', '--free-smoke',
    '--field-smoke', '--scene-smoke', '--team-smoke', '--service-smoke', '--shop-smoke', '--battle-flow-smoke', '--launcher-smoke', '--story-smoke', '--choice-smoke', '--bill-smoke', '--reel', '--own-smoke', '--pc-smoke', '--exhibit-smoke', '--ride-smoke', '--slot-smoke', '--dense-smoke', '--stutter-smoke', '--report-smoke', '--long-run', '--make-state', '--check')
# (-InPlace is the runner's own test with a stand-in program, tools/test-run-smoke.ps1: no game is started.)
# A flag must be a whole argument: `powershell -File run-smoke.ps1 -Arguments a,b` hands over ONE string 'a,b', and the
# game, not knowing '--battle-flow-smoke,refused', opened as a plain hidden game for a whole run (2026-12-04, #432).
if (!$InPlace -and !($Arguments | Where-Object { $testFlags -contains $_ -or $_ -match '^--battle[a-z0-9-]*$' })) {
    if ($Preflight) { Write-Host "FAIL: ${Mode}: -Arguments names no test mode ($($Arguments -join ' '))"; exit 3 }
    throw "${Mode}: -Arguments names no test mode ($($Arguments -join ' ')). It replaces '--$Mode', so add that flag; without one the game would open as an ordinary, visible game."
}
if (!$InPlace -and $Arguments -contains '--fullscreen') { if ($Preflight) { Write-Host "FAIL: ${Mode}: --fullscreen shows the window; the runner never starts one."; exit 3 }; throw "${Mode}: --fullscreen shows the window; the runner never starts one." }
# A controller on this PC (a real one, or a streaming host's virtual one) must not change a test's
# result: every smoke but the controller smoke runs with controllers ignored.
if ($Mode -ne 'pad-smoke' -and !$InPlace) { $Arguments += '--ignore-controllers' }
if (!$InPlace) {
    # A test run must not depend on the screen: with the default present mode a hidden window's frames
    # are held to the display, and with the screen off or a stream's display in use they dropped to four a
    # second (2026-11-29: one battle case took 31.6 s, and 6.5 s with this switch). P-15.
    if ($Arguments -notcontains '--no-vsync') { $Arguments += '--no-vsync' }
    # And at the frame rate the smokes were written for: they count frames, and uncapped (300 to 400 a
    # second) a wait of a few frames stopped outlasting a step.
    if ($Arguments -notcontains '--max-fps') { $Arguments += @('--max-fps', '240') }
    # Nor on chance: without a seed each run's new game draws from the clock, so a battle case could fail
    # on a miss or a critical hit once in a while. A soak with other seeds passes its own --seed.
    if ($Arguments -notcontains '--seed') { $Arguments += @('--seed', '20261129') }
}
if ($Preflight) {
    $pfExe = if ($Exe) { $Exe } else { Join-Path $root 'target/release/firered-native-prototype.exe' }
    $pfAssets = if ($Assets) { $Assets } else { Join-Path $root 'output' }
    $miss = @()
    if (-not (Test-Path -LiteralPath $pfExe -PathType Leaf)) { $miss += "${Mode}: no exe at $pfExe" }
    else {
        . (Join-Path $PSScriptRoot 'exe-stamp.ps1')
        $pfStamp = Get-ExeStamp $pfExe
        if (-not $pfStamp -and -not $Unstamped) { $miss += "${Mode}: the exe $pfExe carries no build stamp (built before FR3D-BUILD-STAMP); build it again, or -Unstamped for an old build" }
        elseif ($pfStamp -match '-dirty-' -and -not $Quick) { $miss += "${Mode}: build $pfStamp has uncommitted changes; it counts only for the quick gate (-Quick)" }
        else {
            try {
                $pfShader = Resolve-RunShader $pfExe $(if ($pfStamp) { $pfStamp } else { 'unstamped' }) $root
                if (-not (Test-Path -LiteralPath $pfShader)) { $miss += "${Mode}: the shader file $pfShader is not there" }
            } catch { $miss += "${Mode}: $($_.Exception.Message)" }
        }
    }
    if (-not (Test-Path -LiteralPath (Join-Path $pfAssets 'assets') -PathType Container)) { $miss += "${Mode}: the assets folder $(Join-Path $pfAssets 'assets') is not there: give -Assets <an import>" }
    # The run's own check (Assert-PcPreflight below) names this folder, whatever FR3D_GAME_DATA says.
    if (-not (Test-Path -LiteralPath (Join-Path $root 'data'))) { $miss += "${Mode}: the data folder $(Join-Path $root 'data') is not there (make it with tools\make_data.ps1)" }
    if ($miss.Count) {
        Write-Host "FAIL: $($miss[0])"
        $miss | Select-Object -Skip 1 | ForEach-Object { Write-Host "  also: $_" }
        exit 3
    }
    Write-Host "preflight ok: ${Mode}: the arguments name a test mode, the exe $pfExe and its stamp, the shader of the exe's commit, the assets folder, the data folder"
    exit 0
}
if (!$Exe) { $Exe = Join-Path $root 'target/release/firered-native-prototype.exe' }
if (!$Assets) { $Assets = Join-Path $root 'output' }
$Exe = (Resolve-Path $Exe).Path

# Which build this is: what the exe itself says (tools/exe-stamp.ps1).
. (Join-Path $PSScriptRoot 'exe-stamp.ps1')
$Commit = Get-ExeStamp $(if ($InPlace -and $StampFrom) { $StampFrom } else { $Exe })
if (!$Commit) {
    if (!$Unstamped) { throw "${Mode}: the exe $Exe carries no build stamp (built before FR3D-BUILD-STAMP); build it again, or -Unstamped for an old build" }
    $Commit = 'unstamped'
}
if ($Commit -match '-dirty-' -and !$Quick) {
    throw "${Mode}: build $Commit has uncommitted changes; it counts only for the quick gate (-Quick). Commit, rebuild and run again."
}
# The shader the game reads beside the exe is the exe's own (tools/run-shaders.ps1); a run whose shader is of another commit stops here, before any game starts.
$shaderFile = $null
if (!$InPlace) { try { $shaderFile = Resolve-RunShader $Exe $Commit $root } catch { throw "${Mode}: $($_.Exception.Message)" } }

# The machine lock (LG-19, tools/pc-lock.ps1): a run is a heavy job and takes the heavy slot, waiting while another
# session's smoke set, import or Setup test holds it. Inside a set (tools/smokes.ps1 holds the slot and its jobs
# inherit FR3D_PC_LOCK_HELD) this run shares it. A single run checks free commit, free disk and its files first.
# -InPlace is the runner's own test with a stand-in program: no lock.
. (Join-Path $PSScriptRoot 'pc-lock.ps1')
$pcLock = $null
if (!$InPlace) {
    $pcLock = Enter-PcLock -Slot heavy -Job "run-smoke $Mode ($Exe)"
    if ($pcLock.Owned) {
        try { Assert-PcPreflight -Path $root -Files @($Exe, (Join-Path $Assets 'assets'), (Join-Path $root 'data')) } catch { Exit-PcLock $pcLock; throw "${Mode}: $($_.Exception.Message)" }
    }
}
try {
if ($InPlace) {
    if (!$RunDir) { throw '-InPlace needs -RunDir' }
    $dir = $RunDir
    $game = $Exe
    $buildName = Split-Path $RunDir -Leaf      # a run in place has no build folder of its own: its run folder names it
} else {
    # runs/<first 12 of the stamp>[-<changes hash>]: one folder per build.
    $buildName = Get-StampFolder $Commit
    $runs = Join-Path $root $(if ($Quick) { 'runs-quick' } else { 'runs' })
    $buildDir = if ($RunDir) { $RunDir } else { Join-Path $runs $buildName }
    $dir = if ($Name) { Join-Path $buildDir ($Name -replace '[^\w-]+', '_') } else { $buildDir }
    New-Item -ItemType Directory -Force $dir | Out-Null
    # One copy of the exe per build folder; a named run's folder links to that copy (the exe is ~180 MB).
    # Runs started side by side (tools/smokes.ps1) take turns here, one process at a time: the marker file,
    # the removal of earlier builds' folders and the exe are all shared between them. (2026-11-29: three
    # runs starting in a new build folder removed the old one at the same moment, outside the lock, and one
    # of them failed with "The system cannot find the file specified" before its game had started.)
    $copy = Join-Path $buildDir 'game.exe'
    $game = Join-Path $dir 'game.exe'
    $lock = [System.Threading.Mutex]::new($false, 'Local\fr3d-run-smoke-exe')
    try {
        $owned = $false
        # No time limit: a run holds this only to copy the exe and tidy the build folders, and a run that dies releases it (an abandoned mutex is ours).
        try { $owned = $lock.WaitOne() } catch [System.Threading.AbandonedMutexException] { $owned = $true }
        if ($Quick) {
            $marker = Join-Path $buildDir 'QUICK-GATE-ONLY.txt'
            if (!(Test-Path $marker)) {
                'Quick-gate results (tools/quick.ps1): not valid for the full gate, a milestone or a release.' |
                    Set-Content -Encoding ascii $marker
            }
        }
        if (!$RunDir) {
            # Housekeeping: it never fails a run. rmdir removes a link to data or assets as a link (it does
            # not go into the folder the link points to); a folder still in use stays for the next run.
            Remove-EarlierBuilds $runs $buildName
        }
        $want = Get-Item $Exe
        $have = Get-Item $copy -ErrorAction SilentlyContinue
        if (!$have -or $have.Length -ne $want.Length -or $have.LastWriteTimeUtc -ne $want.LastWriteTimeUtc) {
            Copy-Item -Force $Exe $copy
        }
        if ($game -ne $copy) {
            $linked = Get-Item $game -ErrorAction SilentlyContinue
            $now = Get-Item $copy
            if (!$linked -or $linked.Length -ne $now.Length -or $linked.LastWriteTimeUtc -ne $now.LastWriteTimeUtc) {
                Remove-Item -Force -ErrorAction SilentlyContinue $game
                New-Item -ItemType HardLink -Path $game -Target $copy | Out-Null
            }
        }
        if (!(Test-Path $game)) { throw "${Mode}: the game's exe is not in the run's folder after setting it up ($game)" }
    } catch {
        # Say which run and which folder: "file not found" alone does not tell a set-up fault from the game's.
        throw "${Mode}: setting up $dir failed: $($_.Exception.Message)"
    } finally {
        if ($owned) { $lock.ReleaseMutex() }
        $lock.Dispose()
    }
    foreach ($dll in Get-ChildItem $Assets -Filter '*.dll') { Copy-Item -Force $dll.FullName $dir }
    if (Test-Path (Join-Path $Assets 'config.ini')) { Copy-Item -Force (Join-Path $Assets 'config.ini') $dir }
    New-Link (Join-Path $dir 'data') (Join-Path $root 'data')
    $assetDir = Join-Path $dir 'assets'
    New-Item -ItemType Directory -Force $assetDir | Out-Null
    foreach ($sub in Get-ChildItem (Join-Path $Assets 'assets') -Directory | Where-Object { $_.Name -ne 'shaders' }) {
        New-Link (Join-Path $assetDir $sub.Name) $sub.FullName
    }
    $shaders = Join-Path $assetDir 'shaders'
    New-Item -ItemType Directory -Force $shaders | Out-Null
    Copy-Item -Force (Join-Path $root 'shaders/*.wgsl') $shaders
    Copy-Item -Force $shaderFile (Join-Path $shaders 'letsgo_field.wgsl')
}

$names = @{ 'smoke' = 'smoke-result.json'; 'diagonal-smoke' = 'smoke-result.json'; 'free-smoke' = 'smoke-result.json' }
$pictures = @{ 'team-smoke' = 'team-*.png'; 'service-smoke' = 'service-*.png'; 'shop-smoke' = 'shop-*.png'; 'ride-smoke' = 'ride-*.png'; 'stutter-smoke' = 'stutter-*.png'; 'choice-smoke' = 'choice-*.png'; 'slot-smoke' = 'slots-*.png'; 'bill-smoke' = 'bill-*.png'; 'pc-smoke' = 'pc-*.png'; 'exhibit-smoke' = 'exhibit-*.png'; 'own-smoke' = 'own-*.png'; 'battle-flow-smoke' = 'battle-flow-*.png'; 'battle-looks-smoke' = 'looks-*.png'; 'pad-smoke' = 'pad-smoke-*.png'; 'smoke' = 'smoke-grid-*.png'; 'diagonal-smoke' = 'smoke-diagonal-*.png'; 'free-smoke' = 'smoke-free-*.png' }
$Result = $null
if (!$NoResult) {
    $Result = Join-Path $dir $(if ($names.ContainsKey($Mode)) { $names[$Mode] } else { "$Mode-result.json" })
    Remove-Item -Force -ErrorAction SilentlyContinue $Result
}
if ($pictures.ContainsKey($Mode)) { Get-ChildItem $dir -Filter $pictures[$Mode] | Remove-Item -Force }

$quoted = $Arguments | ForEach-Object { if ($_ -match '\s' -and $_ -notmatch '^".*"$') { '"' + $_ + '"' } else { $_ } }

# At most two games at once on this PC unless FR3D_GAME_SLOTS says otherwise (LG-19; it was three before), whoever
# starts them (tools/smokes.ps1, a single run, a loop, two sessions' gates side by side). A game reserves far
# more memory than it uses; on 2026-11-29 seven at once from two sessions ran the PC out of it and one crashed
# ("memory allocation of 1048576 bytes failed").
# A run takes one of the named slots (2 by default; FR3D_GAME_SLOTS = 1 to 8 for an experiment, see
# Get-GameSlotCount; the names fr3d-game-slot-1 and -2 are the same with or without the variable, the higher
# ones continue the numbers) before it starts its game. A slot is a named mutex, so it frees itself if the
# run is killed. A run waits for a slot as long as it takes: there is no time limit and it never starts without one
# (a run that went ahead after ten minutes let many games start at once on 2026-12-08 and they ran the PC out of memory).
# The result carries the slot taken (slot, 1 or more) and the count (slots) beside slot_waited_s.
$slotCount = Get-GameSlotCount $env:FR3D_GAME_SLOTS
$slotNumber = 0
$slot = $null
$slotWaited = 0
$waitFrom = Get-Date
while (!$slot) {
    for ($i = 1; $i -le $slotCount -and !$slot; $i++) {
        $m = [System.Threading.Mutex]::new($false, "Local\fr3d-game-slot-$i")
        $got = $false
        try { $got = $m.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $got = $true }
        if ($got) { $slot = $m; $slotNumber = $i } else { $m.Dispose() }
    }
    if ($slot) { break }
    Start-Sleep -Milliseconds 250  # fg-wait-ok: waits for a slot to free, with no limit and no going ahead (the slot is the memory gate)
}
$slotWaited = [int]((Get-Date) - $waitFrom).TotalSeconds

# CPU time (100 ns units, kernel + user) of the process tree under a process id, for the stop rule of the wait below.
function Get-TreeCpu([int]$RootId) {
    $all = @(Get-CimInstance Win32_Process)
    $ids = @($RootId)
    $n = 0
    while ($n -ne $ids.Count) {
        $n = $ids.Count
        $ids = @($all | Where-Object { $ids -contains [int]$_.ProcessId -or $ids -contains [int]$_.ParentProcessId } | ForEach-Object { [int]$_.ProcessId } | Sort-Object -Unique)
    }
    $sum = ($all | Where-Object { $ids -contains [int]$_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum
    return [int64]$sum
}

# The graphics device is sometimes lost when the card is busy (BL-3081; the errors log says when). A test run then
# ends at once with exit code 3 and the line "BL-3081: device lost at N ms; ended (test run)". That run FAILS like any
# other and is never started again here (lead, 12-08, gpu-device-lost-under-load: a loss is a fault with its evidence,
# and nothing retries past it): its logs, with the game's memory lines, are the run's own, where the play test reads them.
try {
    $start = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $startTime = Get-Date
    $how = @{ FilePath = $game; ArgumentList = $quoted; WorkingDirectory = $dir; WindowStyle = 'Hidden'; PassThru = $true }
    # What the game printed is kept for every run, in the run's own folder unless -Log names another place:
    # a run that fails once in thirty leaves its reason behind.
    if (!$Log) { $Log = Join-Path $dir $Mode }
    $how.RedirectStandardOutput = "$Log.log"
    $how.RedirectStandardError = "$Log-errors.log"
    # No two games start within four seconds of each other. On 2026-11-29 a game died in its first two
    # seconds (a wgpu error at Texture::create_view, then "Couldn't get swap chain texture") at the very
    # moment the graphics driver logged an exception (System log, nvlddmkm 13 and 153), each time when games
    # had been started close together. With a gap of a second and a half it still happened seven times that
    # day, three in one set (BL-3081); the gap is four seconds now. Until the cause is known, starts take
    # turns through one named lock, held for that long after each start.
    # A run waits for its turn as long as it takes (each start holds the lock for the gap only): it never starts without the lock.
    # Auto HDR off for this run's own copy (never with -InPlace, which runs a program where it is). A failure
    # to store the preference never fails a run.
    if (!$InPlace -and !$KeepAutoHdr) { try { $null = Set-AutoHdrOff $game } catch { } }
    $gate = [System.Threading.Mutex]::new($false, 'Local\fr3d-game-start')
    $gateOwned = $false
    try {
        try { $gateOwned = $gate.WaitOne() } catch [System.Threading.AbandonedMutexException] { $gateOwned = $true }
        try { $p = Start-Process @how } catch { throw "${Mode}: could not start the game ($game): $($_.Exception.Message)" }
        # Read at once: a process that has ended before its handle is first read gives no exit code, and a
        # game that loses the graphics device ends within a second or two, inside the pause below (found by
        # the build session: such runs showed "no result file" and never their exit code).
        $null = $p.Handle
        $gap = if ($StartGapMs -ge 0) { $StartGapMs } elseif ($InPlace) { 0 } else { 4000 }
        if ($gap) { Start-Sleep -Milliseconds $gap }  # fg-wait-ok: four seconds at most
    } finally {
        if ($gateOwned) { $gate.ReleaseMutex() }
        $gate.Dispose()
    }
    # A team-smoke is frame-locked (a fixed 1/60 s clock per frame): the game's own frame guard names a stuck step, so wall time never
    # decides it. Another mode, or a team-smoke asked for a limit, keeps its seconds.
    # The game's guard only ends a game that still runs. A game that has written Rust's allocation-failure line is in its abort: it is over
    # even while Windows still holds the process (12-08: two team-smokes sat 'not responding' for two hours after the PC ran out of memory,
    # an abort Windows never finished). That line, read as the game writes it, ends the wait; the tree is stopped. (A lost graphics device
    # ends a test run by itself, exit code 3: gpu_watch.)
    $noClock = $Mode -eq 'team-smoke' -and -not $PSBoundParameters.ContainsKey('TimeoutSeconds')
    # -ClockFromFile: the seconds below are counted from the game's first life sign (a file this run has written), not from its start. A game that
    # ends first leaves this wait, and the wait for its end below finds it ended.
    if ($ClockFromFile -and -not $noClock) {
        $lifeFile = Join-Path $dir $ClockFromFile
        $since = $startTime.ToUniversalTime()
        while (!$p.WaitForExit(200)) {
            if ((Test-Path -LiteralPath $lifeFile) -and (Get-Item -LiteralPath $lifeFile).LastWriteTimeUtc -ge $since) { break }
        }
    }
    if ($noClock) {
        while (!$p.WaitForExit(15000)) {
            $dead = if (Test-Path "$Log-errors.log") { Select-String -Path "$Log-errors.log" -Pattern 'memory allocation of \d+ bytes failed' | Select-Object -First 1 }
            if ($dead) {
                & taskkill.exe /T /F /PID $p.Id | Out-Null
                $p.WaitForExit()
                break
            }
        }
    }
    else {
        $checkAt = (Get-Date).AddSeconds($TimeoutSeconds)
        $said = $false
        $cpuBase = Get-TreeCpu $p.Id
        $cpuAt = Get-Date
        $idle = $false
        $tick = [Math]::Min(15000, [Math]::Max(200, [int]($CpuWindowSeconds * 500)))
        while (!$p.WaitForExit($tick)) {
            if ((Get-Date) -ge $cpuAt.AddSeconds($CpuWindowSeconds)) {
                $now = Get-TreeCpu $p.Id
                $idle = ($now - $cpuBase) -lt 10000000      # under 1 s of CPU in the window (100 ns units)
                $cpuBase = $now
                $cpuAt = Get-Date
            }
            if ((Get-Date) -lt $checkAt) { continue }
            if (!$said) {
                $said = $true
                $line = "run-smoke $(Get-Date -Format 'MM-dd HH:mm'): ${Mode} ($Name) is past its check time of $TimeoutSeconds s and goes on (stopped only when quiet for $StallSeconds s and no CPU for $CpuWindowSeconds s)"
                Write-Host $line
                try { Add-Content -LiteralPath (Join-Path $dir 'past-check-time.txt') -Value $line } catch { }
            }
            $newest = Get-ChildItem -LiteralPath $dir -Recurse -Depth 1 -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
            $quiet = (-not $newest) -or (((Get-Date) - $newest.LastWriteTime).TotalSeconds -ge $StallSeconds)
            if ($quiet -and $idle) {
                & taskkill.exe /T /F /PID $p.Id | Out-Null
                $p.WaitForExit()
                throw "${Mode}: no end after $TimeoutSeconds s, quiet for $StallSeconds s and no CPU (stopped)"
            }
        }
    }
} finally {
    if ($slot) { $slot.ReleaseMutex(); $slot.Dispose() }
    if (!$InPlace -and !$KeepAutoHdr -and $game) { try { Remove-AutoHdrOff $game } catch { } }
}

$commitAtEnd = Get-PcFreeCommitGB
$fail = @()
if ($p.ExitCode) { $fail += "exit code $($p.ExitCode)" }
if ($p.ExitCode -eq 3 -and (Test-Path "$Log-errors.log") -and [bool](Select-String -Path "$Log-errors.log" -SimpleMatch 'BL-3081: device lost at' -Quiet)) { $fail += 'the graphics device was lost (BL-3081; when, is in the errors log): a fault, not started again' }
$r = $null
if (!$NoResult) {
    if (!(Test-Path $Result)) {
        $fail += "no result file from this run in $dir"
    } else {
        if ((Get-Item $Result).LastWriteTime -lt $startTime) { $fail += 'the result file is older than this run' }
        $r = Get-Content $Result -Raw | ConvertFrom-Json
        if (!$Unstamped) {
            if (!$r.started -or [int64]$r.started -lt $start) { $fail += "the result's run started at $($r.started), this run at $start" }
        }
        if ($r.passed -ne $true) { $fail += 'the result says it did not pass' }
    }
}
if ($fail) {
    # A rerun writes the logs anew: keep what the failed run printed, and its result, under the time it failed.
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $copyFailed = ''
    foreach ($f in @("$Log.log", "$Log-errors.log", $Result) | Where-Object { $_ -and (Test-Path $_) }) {
        $kept = [IO.Path]::Combine((Split-Path $f -Parent), ([IO.Path]::GetFileNameWithoutExtension($f) + ".failed-$stamp" + [IO.Path]::GetExtension($f)))
        try { Copy-Item -Force $f $kept } catch { $copyFailed += "; the run's file $f could NOT be kept as $kept ($($_.Exception.Message))" }
    }
    # The same files (and the game's crash log) where the next build's run does not remove them: named by build and stamp.
    $keptAlso = ''
    $keepRoot = if ($FailedRoot) { $FailedRoot } elseif (!$InPlace) { Join-Path $root 'runs-failed' } else { '' }      # -InPlace (tests) keeps nowhere unless told
    if ($keepRoot) {
        try {
            $keepDir = Save-FailedRun @("$Log.log", "$Log-errors.log", $Result, (Join-Path $dir 'crash-log.txt')) $keepRoot $buildName $stamp $Name
            $keptAlso = "; and in $keepDir"
        } catch { $keptAlso = "; its files could NOT be copied to ${keepRoot}: $($_.Exception.Message)" }   # the run's own failure is still the error thrown below
    }
    # OUT OF MEMORY (LG-19, #73's rule) only when the kept errors log holds the allocation line, or free commit when the
    # game ended was under 2 GB. Exit -1073740791 (0xC0000409) alone is any abort of the game (a panic that aborts, a
    # failed assertion): that is a FAILED run, its log kept.
    $memory = ((Test-Path "$Log-errors.log") -and [bool](Select-String -Path "$Log-errors.log" -Pattern 'memory allocation of \d+ bytes failed' -Quiet)) -or $commitAtEnd -lt 2
    $said = if ($memory) { 'OUT OF MEMORY, not a result' } else { 'failed' }
    throw "${Mode} ${said}: $($fail -join '; ') [free commit at its end: $commitAtEnd GB] (kept: *.failed-$stamp.* in $dir$keptAlso$copyFailed)"
}
if ($r) {
    $r | Add-Member -NotePropertyName result_file -NotePropertyValue $Result
    $r | Add-Member -NotePropertyName run_dir -NotePropertyValue $dir
    # The build, as the exe said it before it ran.
    $r | Add-Member -NotePropertyName build_stamp -NotePropertyValue $Commit -Force
    $r | Add-Member -NotePropertyName quick_gate -NotePropertyValue ([bool]$Quick)
    # How long this run waited for a game slot (another set was running), which slot it took (1 or more: a run
    # never starts without one) and how many slots there were (2, or FR3D_GAME_SLOTS): an experiment can prove
    # from the runs how many games really ran together.
    $r | Add-Member -NotePropertyName slot_waited_s -NotePropertyValue $slotWaited
    $r | Add-Member -NotePropertyName slot -NotePropertyValue $slotNumber
    $r | Add-Member -NotePropertyName slots -NotePropertyValue $slotCount
    # The same numbers in the result file itself, so a later read of the file sees which slot the run had (the object above
    # lives only as long as its caller). The game's own text is kept as it is.
    try {
        $text = [IO.File]::ReadAllText($Result)
        $at = $text.LastIndexOf('}')
        $parts = @()
        # The slot taken and the slot count (a file that already has them keeps its own).
        if ($text -notmatch '"slots"') { $parts += '"slot":' + $slotNumber; $parts += '"slots":' + $slotCount }
        # And the build the exe said it was, so a result file names its build on its own.
        if ($text -notmatch '"build_stamp"') { $parts += '"build_stamp":"' + $Commit + '"' }
        if ($at -gt 0 -and $parts.Count) {
            $head = $text.Substring(0, $at).TrimEnd()
            $comma = if ($head.EndsWith('{')) { '' } else { ',' }
            [IO.File]::WriteAllText($Result, $head + $comma + ($parts -join ',') + '}' + $text.Substring($at + 1))
        }
    } catch { throw "${Mode}: could not add the slot and build stamp to ${Result}: $($_.Exception.Message)" }
}
$r
} finally { if ($pcLock) { Exit-PcLock $pcLock } }
