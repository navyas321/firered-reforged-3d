# Every kind's portrait (BL-3112): the style sheet's hidden --style-all-portraits draws the portrait of each
# imported Pokemon, six at a time, the way the start menu, the POKeMON screen and the POKeDEX draw them, and
# fails unless every one has its model in it, clear of the picture's edge. Through tools/run-smoke.ps1, so
# hidden and silent, in this build's own run folder. Left in <run folder>/portraits-all/:
#   portraits/NNN-<kind>.png        each final picture (NNN: the kind's place in Pokedex order)
#   portraits/NNN-<kind>-first.png  its first, wide picture (the one the final view is framed from)
#   all-portraits.png               every final picture on one sheet, 13 across, in Pokedex order
#   all-portraits.json              counts, the kinds empty / missing / touching the edge, every framing line
# Needs the imported models (-Assets: a folder with assets/models). Examples:
#   ./tools/portraits-all.ps1 -Exe target/release/firered-native-prototype.exe -Assets output
#   ./tools/portraits-all.ps1 -Quick        # a build with uncommitted changes (results in runs-quick)
#   ./tools/portraits-all.ps1 -NoGpuPreprocessing   # with the GPU PREPROCESSING setting off (BL-3117: the CPU
#                                                     path once drew 142 of 151 portraits empty); run both ways
param(
    [string]$Exe,
    [string]$Assets,
    [string]$Name = 'portraits-all',
    [switch]$Quick,
    [switch]$NoGpuPreprocessing
)
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$run = Join-Path $PSScriptRoot 'run-smoke.ps1'
$how = @{ Mode = 'style-sheet'; Name = $Name; Arguments = @('--style-sheet', 'portraits-all', '--style-all-portraits'); TimeoutSeconds = 1800 }
if ($Exe) { $how.Exe = $Exe }
if ($Assets) { $how.Assets = $Assets }
if ($Quick) { $how.Quick = $true }
if ($NoGpuPreprocessing) {
    $how.Arguments += '--no-gpu-preprocessing'
    if ($Name -eq 'portraits-all') { $how.Name = 'portraits-all-no-gpu-preprocessing' }
}
function Show-Counts([string]$dir) {
    $file = Join-Path $dir 'portraits-all/all-portraits.json'
    if (!(Test-Path $file)) { Write-Output "no all-portraits.json in $dir"; return }
    $j = Get-Content $file -Raw | ConvertFrom-Json
    Write-Output ("portraits: {0} kinds, {1} drawn, {2} empty [{3}], {4} missing [{5}], {6} touching the edge [{7}]" -f
        $j.kinds, $j.drawn, @($j.empty).Count, (@($j.empty) -join ', '), @($j.missing).Count, (@($j.missing) -join ', '),
        @($j.touching_the_edge).Count, (@($j.touching_the_edge) -join ', '))
    Write-Output "pictures: $(Join-Path $dir 'portraits-all')"
}
try {
    $r = & $run @how
} catch {
    $message = $_.Exception.Message
    if ($message -match 'kept: \S+ in (.+)\)$') { Show-Counts $Matches[1] }
    throw
}
Show-Counts $r.run_dir
