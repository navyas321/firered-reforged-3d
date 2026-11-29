# Every smoke of the game, each through tools/run-smoke.ps1 (fresh, stamped results from this build only).
# This is the set that runs on this PC before a merge that touches movement, maps, scripts, battles or
# screens, and before every release: CI has no GPU and runs none of them. One line per smoke; exit 1 if
# any failed. Example:
#   ./tools/smokes.ps1 -Exe target/release/firered-native-prototype.exe -Assets output
param([string]$Exe, [string]$Assets)
$ErrorActionPreference = 'Stop'
$run = Join-Path $PSScriptRoot 'run-smoke.ps1'
$smokes = @(
    @{ Mode = 'check'; NoResult = $true },
    @{ Mode = 'smoke' },
    @{ Mode = 'diagonal-smoke' },
    @{ Mode = 'free-smoke' },
    @{ Mode = 'field-smoke' },
    @{ Mode = 'scene-smoke' },
    @{ Mode = 'battle-smoke' },
    @{ Mode = 'pad-smoke' },
    @{ Mode = 'grass-smoke' },
    @{ Mode = 'roam-smoke' },
    @{ Mode = 'battle-flow-smoke' },
    @{ Mode = 'team-smoke' },
    # The start menu with no Let's Go models at all, and with one kind missing among five with models.
    @{ Mode = 'team-smoke'; Arguments = @('--team-smoke', '--no-models') },
    @{ Mode = 'team-smoke'; Arguments = @('--team-smoke', '--hide-model', 'caterpie') },
    @{ Mode = 'service-smoke' }
)
# A run's name: the mode and any arguments beyond its own flag.
function Get-Label($how) {
    $mode = $how.Mode
    (@($mode) + @($how.Arguments | Where-Object { $_ -ne "--$mode" })) -join ' '
}
$failed = 0
$rows = @()
$runDir = $null
foreach ($how in $smokes) {
    if ($Exe) { $how.Exe = $Exe }
    if ($Assets) { $how.Assets = $Assets }
    $label = Get-Label $how
    $name = $label -replace '[^\w-]+', '_'
    $row = [ordered]@{ run = $label; mode = $how.Mode; arguments = @($how.Arguments); passed = $false; exit_code = $null; commit = $null; started = $null; checks_passed = $null; checks = $null; result = $null; message = '' }
    $t0 = Get-Date
    try {
        $r = & $run @how
        $row.passed = $true
        $row.exit_code = 0
        $line = "$label passed"
        if ($r -and $r.checks) {
            $row.checks_passed = @($r.checks | Where-Object { $_.passed }).Count
            $row.checks = @($r.checks).Count
            $line += ' ' + $row.checks_passed + ' / ' + $row.checks
        }
        if ($r) {
            $runDir = $r.run_dir
            $row.commit = $r.commit
            $row.started = $r.started
            $line += ' (' + $r.commit + ')'
            # Each run's result under its own name: runs of the same smoke share one result file.
            $keepResults = Join-Path $r.run_dir 'results'
            New-Item -ItemType Directory -Force $keepResults | Out-Null
            Copy-Item $r.result_file (Join-Path $keepResults "$name.json")
            $row.result = "results/$name.json"
        }
        # Each run's pictures, kept apart (the next run of the same smoke deletes them from the run folder).
        if ($r -and $r.pictures) {
            $keep = Join-Path (Join-Path $r.run_dir 'pictures') $name
            New-Item -ItemType Directory -Force $keep | Out-Null
            foreach ($pic in $r.pictures) { Copy-Item -ErrorAction SilentlyContinue (Join-Path $r.run_dir $pic) $keep }
        }
    } catch {
        $row.message = $_.Exception.Message
        if ($row.message -match 'exit code (-?\d+)') { $row.exit_code = [int]$Matches[1] }
        $line = "$label FAILED: $($row.message)"
        $failed++
    }
    $row.seconds = [int]((Get-Date) - $t0).TotalSeconds
    $rows += [pscustomobject]$row
    Write-Output ($line + ' [' + $row.seconds + ' s]')
}
# The whole run in one file beside the results: what was expected, and one row per run.
if (!$runDir) { $runDir = (Get-ChildItem (Join-Path (Split-Path $PSScriptRoot -Parent) 'runs') -Directory | Sort-Object LastWriteTime | Select-Object -Last 1).FullName }
$summary = [ordered]@{
    expected = @($smokes | ForEach-Object { Get-Label $_ })
    runs = $rows
    failed = $failed
    finished = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
}
$summary | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $runDir 'smokes-summary.json')
Write-Output "smokes failed: $failed (summary: $(Join-Path $runDir 'smokes-summary.json'))"
if ($failed) { exit 1 }
