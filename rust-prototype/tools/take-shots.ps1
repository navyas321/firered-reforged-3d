# Takes a design's stills from its shots file: the game's own `--capture <dir> --shots <file>` (src/world_shots.rs), hidden, through
# tools/run-smoke.ps1 (heavy slot, no window). A shots file is data: a list of {name, map, x, z, look, pitch, wait, must}; `must` is what the
# picture must show, held against the picture by whoever reads it. No tour is compiled into the game per look.
#   take-shots.ps1 -File shots\look19-route24-ledges.json -Exe <exe> -Assets <import folder> [-Out <folder>]
# Writes <Out>\shots-index.json: one row per shot (name, map, cell, facing, must, picture) and says which pictures are missing.
# -IndexOnly: only the index, from the pictures already in -Out (no game is started).
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
param(
    [Parameter(Mandatory)][string]$File,
    [string]$Exe,
    [string]$Assets,
    [string]$Out,
    [switch]$IndexOnly,
    [int]$TimeoutSeconds = 2700
)
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$File = (Resolve-Path -LiteralPath $File).Path
$parsed = Get-Content -LiteralPath $File -Raw -Encoding UTF8 | ConvertFrom-Json
# Windows PowerShell 5.1 hands a JSON list over as ONE object: piping it unrolls it into its shots.
$shots = @($parsed | ForEach-Object { $_ })
if (-not $shots.Count) { throw "take-shots: $File holds no shot" }
$base = [IO.Path]::GetFileNameWithoutExtension($File)
if (-not $Out) { $Out = Join-Path $root "runs\shots\$base" }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path -LiteralPath $Out).Path
if (-not $IndexOnly) {
    if (-not $Exe) { throw 'take-shots: -Exe <the game build> is needed' }
    # The pictures of an earlier try are never taken for this one's.
    foreach ($s in $shots) { Remove-Item -LiteralPath (Join-Path $Out "$($s.name).png") -Force -ErrorAction SilentlyContinue }
    $args2 = @{ Mode = 'capture'; NoResult = $true; Arguments = @('--capture', $Out, '--shots', $File); Exe = $Exe; TimeoutSeconds = $TimeoutSeconds; Name = "shots-$base" }
    if ($Assets) { $args2.Assets = $Assets }
    & (Join-Path $PSScriptRoot 'run-smoke.ps1') @args2 | Out-Null
}
$rows = @(); $missing = @()
foreach ($s in $shots) {
    $pic = Join-Path $Out "$($s.name).png"
    if (-not (Test-Path -LiteralPath $pic)) { $missing += "$($s.name)" }
    $rows += [pscustomobject]@{ name = "$($s.name)"; map = "$($s.map)"; cell = @($s.x, $s.z); facing = $s.look; must = "$($s.must)"; picture = $(if (Test-Path -LiteralPath $pic) { $pic } else { '' }) }
}
$index = Join-Path $Out 'shots-index.json'
[IO.File]::WriteAllText($index, (ConvertTo-Json -InputObject @($rows) -Depth 5), (New-Object Text.UTF8Encoding($false)))
Write-Output "take-shots: $($shots.Count - $missing.Count) of $($shots.Count) pictures in $Out (index: $index)"
if ($missing.Count) { throw "take-shots: no picture for: $($missing -join ', ')" }
