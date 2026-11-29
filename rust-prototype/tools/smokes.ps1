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
$failed = 0
foreach ($how in $smokes) {
    if ($Exe) { $how.Exe = $Exe }
    if ($Assets) { $how.Assets = $Assets }
    $label = (@($how.Mode) + @($how.Arguments | Where-Object { $_ -ne "--$($how.Mode)" })) -join ' '
    $t0 = Get-Date
    try {
        $r = & $run @how
        $line = "$label passed"
        if ($r -and $r.checks) { $line += ' ' + @($r.checks | Where-Object { $_.passed }).Count + ' / ' + @($r.checks).Count }
        if ($r) { $line += ' (' + $r.commit + ')' }
        # Each run's pictures, kept apart (the next run of the same smoke deletes them from the run folder).
        if ($r -and $r.pictures) {
            $keep = Join-Path (Join-Path $r.run_dir 'pictures') ($label -replace '[^\w-]+', '_')
            New-Item -ItemType Directory -Force $keep | Out-Null
            foreach ($pic in $r.pictures) { Copy-Item -ErrorAction SilentlyContinue (Join-Path $r.run_dir $pic) $keep }
        }
    } catch {
        $line = "$label FAILED: $($_.Exception.Message)"
        $failed++
    }
    Write-Output ($line + ' [' + [int]((Get-Date) - $t0).TotalSeconds + ' s]')
}
Write-Output "smokes failed: $failed"
if ($failed) { exit 1 }
