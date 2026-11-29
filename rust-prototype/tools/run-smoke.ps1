# Runs one smoke of the game, hidden and silent, and fails unless this very run of this build wrote a
# passing result in this run's own folder.
#
# The folder is runs/<build> under this worktree, named by the build's commit stamp (build.rs), so nothing
# from another worktree or an earlier build can be in it: the exe is copied in, the worktree's own data/
# and shaders/ are linked or copied in, the imported pictures, models and music are linked from -Assets.
# Folders of this worktree's earlier builds are removed. The result is only ever read from this folder.
#
# The smoke's result file and pictures are deleted first. Then each of these fails the run, whatever else
# the file says: a non-zero exit code, no result file in the run's folder, a file older than the run, a
# "started" before the run began, a "commit" that is not this build's, "passed" not true.
# Returns the result (with result_file and run_dir added). Examples:
#   ./tools/run-smoke.ps1 -Mode team-smoke -Exe target/release/firered-native-prototype.exe
#   ./tools/run-smoke.ps1 -Mode check -Arguments '--check' -NoResult
param(
    [Parameter(Mandatory)][string]$Mode,
    [string]$Exe,
    [string[]]$Arguments,
    [string]$Assets,
    [string]$Commit,
    [string]$Log,
    [switch]$NoResult,
    [int]$TimeoutSeconds = 600,
    # Tests only: run -Exe where it is, with this folder as the run's folder.
    [string]$RunDir,
    [switch]$InPlace,
    # Builds from before the commit stamp (finding when something broke): the result is still deleted
    # first and must be newer than the run, but it carries no commit or start time to check.
    [switch]$Unstamped
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent

# The commit the game is stamped with when built now: as build.rs works it out, from the same files.
function Get-BuildCommit([string]$repo) {
    $paths = @('src', 'shaders', 'build.rs', 'Cargo.toml', 'Cargo.lock')
    $head = git -C $repo rev-parse HEAD
    if ($LASTEXITCODE -or !$head) { return 'unknown' }
    git -C $repo -c core.safecrlf=false diff --quiet HEAD -- @paths
    if (!$LASTEXITCODE) { return $head }
    $diff = Join-Path ([IO.Path]::GetTempPath()) ("fr3d-build-diff-" + $PID + ".txt")
    git -C $repo -c core.safecrlf=false diff HEAD "--output=$diff" -- @paths
    $hash = git hash-object $diff
    Remove-Item -Force $diff
    return "$head-dirty-$($hash.Substring(0, 12))"
}

function New-Link([string]$path, [string]$target) {
    if (!(Test-Path $path)) { New-Item -ItemType Junction -Path $path -Target $target | Out-Null }
}

if (!$Commit) { $Commit = Get-BuildCommit $root }
if (!$Arguments) { $Arguments = @("--$Mode") }
# A controller on this PC (a real one, or a streaming host's virtual one) must not change a test's
# result: every smoke but the controller smoke runs with controllers ignored.
if ($Mode -ne 'pad-smoke' -and !$InPlace) { $Arguments += '--ignore-controllers' }
if (!$Exe) { $Exe = Join-Path $root 'target/release/firered-native-prototype.exe' }
if (!$Assets) { $Assets = Join-Path $root 'output' }
$Exe = (Resolve-Path $Exe).Path

if ($InPlace) {
    if (!$RunDir) { throw '-InPlace needs -RunDir' }
    $dir = $RunDir
    $game = $Exe
} else {
    # runs/<first 12 of the commit>[-<changes hash>]: one folder per build of this worktree.
    $name = $Commit.Substring(0, [Math]::Min(12, $Commit.Length))
    if ($Commit -match '-dirty-(\w+)$') { $name += '-' + $Matches[1] }
    $runs = Join-Path $root 'runs'
    $dir = if ($RunDir) { $RunDir } else { Join-Path $runs $name }
    New-Item -ItemType Directory -Force $dir | Out-Null
    if (!$RunDir) {
        Get-ChildItem $runs -Directory | Where-Object { $_.Name -ne $name } | ForEach-Object {
            Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $_.FullName  # a folder still in use stays
        }
    }
    $game = Join-Path $dir 'game.exe'
    $have = Get-Item $game -ErrorAction SilentlyContinue
    $want = Get-Item $Exe
    if (!$have -or $have.Length -ne $want.Length -or $have.LastWriteTimeUtc -ne $want.LastWriteTimeUtc) {
        Copy-Item -Force $Exe $game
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
}

$names = @{ 'smoke' = 'smoke-result.json'; 'diagonal-smoke' = 'smoke-result.json'; 'free-smoke' = 'smoke-result.json' }
$pictures = @{ 'team-smoke' = 'team-*.png'; 'service-smoke' = 'service-*.png'; 'battle-flow-smoke' = 'battle-flow-*.png'; 'pad-smoke' = 'pad-smoke-*.png'; 'smoke' = 'smoke-grid-*.png'; 'diagonal-smoke' = 'smoke-diagonal-*.png'; 'free-smoke' = 'smoke-free-*.png' }
$Result = $null
if (!$NoResult) {
    $Result = Join-Path $dir $(if ($names.ContainsKey($Mode)) { $names[$Mode] } else { "$Mode-result.json" })
    Remove-Item -Force -ErrorAction SilentlyContinue $Result
}
if ($pictures.ContainsKey($Mode)) { Get-ChildItem $dir -Filter $pictures[$Mode] | Remove-Item -Force }

$quoted = $Arguments | ForEach-Object { if ($_ -match '\s' -and $_ -notmatch '^".*"$') { '"' + $_ + '"' } else { $_ } }
$start = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$startTime = Get-Date
$how = @{ FilePath = $game; ArgumentList = $quoted; WorkingDirectory = $dir; WindowStyle = 'Hidden'; PassThru = $true }
if ($Log) { $how.RedirectStandardOutput = "$Log.log"; $how.RedirectStandardError = "$Log-errors.log" }
$p = Start-Process @how
$null = $p.Handle  # keeps the exit code readable after the process ends
if (!$p.WaitForExit($TimeoutSeconds * 1000)) {
    $p.Kill()
    throw "${Mode}: no end after $TimeoutSeconds s (stopped)"
}

$fail = @()
if ($p.ExitCode) { $fail += "exit code $($p.ExitCode)" }
$r = $null
if (!$NoResult) {
    if (!(Test-Path $Result)) {
        $fail += "no result file from this run in $dir"
    } else {
        if ((Get-Item $Result).LastWriteTime -lt $startTime) { $fail += 'the result file is older than this run' }
        $r = Get-Content $Result -Raw | ConvertFrom-Json
        if (!$Unstamped) {
            if (!$r.started -or [int64]$r.started -lt $start) { $fail += "the result's run started at $($r.started), this run at $start" }
            if ($r.commit -ne $Commit) { $fail += "the result is from build $($r.commit), this build is $Commit" }
        }
        if ($r.passed -ne $true) { $fail += 'the result says it did not pass' }
    }
}
if ($fail) { throw "${Mode} failed: $($fail -join '; ')" }
if ($r) {
    $r | Add-Member -NotePropertyName result_file -NotePropertyValue $Result
    $r | Add-Member -NotePropertyName run_dir -NotePropertyValue $dir
}
$r
