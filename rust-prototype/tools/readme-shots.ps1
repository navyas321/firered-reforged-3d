# The README's hero photo (slot 0) and eight pictures, as one job (design README-GRID-REWORK-2026-12-07, item 4): takes every candidate in shots\readme.json
# through take-shots.ps1 (the game's own --capture --shots, hidden), skips the slots that reuse a picture we already have
# (readme-slots.json: reused_from), and writes one contact sheet per slot for the lead to choose from.
#   readme-shots.ps1 -Exe <game build> -Assets <import folder> [-Out <folder>] [-TimeoutSeconds <limit of the one capture run, default 3600>]
# Writes under -Out: pictures\<name>.png, sheets\slot-N.jpg (every candidate of the slot, named; a reused picture and a "nothing yet" note
# included) and readme-index.json {slot, title, caption, how, candidates:[{name, picture, must}], sheet}. A slot whose `how` is not "shots"
# (the battle, slot 3: battle-looks-smoke, its places and leads in readme-slots.json "battle"; the Trainer Card and Setup, slots 9 and 10: their own tools) is not a field still: it comes from reused_from or from its own smoke, and says so on its sheet.
# ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.
param([Parameter(Mandatory)][string]$Exe, [string]$Assets, [string]$Out, [int]$TimeoutSeconds = 3600)
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (-not $Out) { $Out = Join-Path $root 'runs\readme-shots' }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path -LiteralPath $Out).Path
function Read-List([string]$Path) { $p = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json; return @($p | ForEach-Object { $_ }) }
$slots = Read-List (Join-Path $PSScriptRoot 'readme-slots.json')
$shots = Read-List (Join-Path $root 'shots\readme.json')
# A slot marked retake never reuses (a reused picture without the HUD is not reused); every README picture keeps the HUD (window: true in readme.json).
$reused = @($slots | Where-Object { $_.reused_from -and -not $_.retake } | ForEach-Object { [int]$_.slot })
$toTake = @($shots | Where-Object { $reused -notcontains [int]$_.slot })
$pics = Join-Path $Out 'pictures'
if ($toTake.Count) {
    $file = Join-Path $Out 'to-take.json'
    [IO.File]::WriteAllText($file, (ConvertTo-Json -InputObject @($toTake) -Depth 5), (New-Object Text.UTF8Encoding($false)))
    $a = @{ File = $file; Exe = $Exe; Out = $pics; TimeoutSeconds = $TimeoutSeconds }
    if ($Assets) { $a.Assets = $Assets }
    & (Join-Path $PSScriptRoot 'take-shots.ps1') @a | Write-Output
}
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path (Join-Path $Out 'sheets') | Out-Null
$index = @()
foreach ($s in $slots) {
    $n = [int]$s.slot
    $cands = @()
    foreach ($c in @($shots | Where-Object { [int]$_.slot -eq $n })) {
        $pic = Join-Path $pics "$($c.name).png"
        if ($reused -notcontains $n) { $cands += [pscustomobject]@{ name = "$($c.name)"; picture = $pic; must = "$($c.must)" } }
    }
    if ($s.reused_from -and -not $s.retake) { $cands += [pscustomobject]@{ name = 'reused'; picture = (Join-Path (Split-Path $root -Parent) "$($s.reused_from)"); must = 'a picture we already have' } }
    $tw = 640; $th = 360
    $cols = [Math]::Max(1, [Math]::Min(2, $cands.Count)); $rows = [Math]::Max(1, [Math]::Ceiling([Math]::Max(1, $cands.Count) / 2))
    $bmp = New-Object System.Drawing.Bitmap ($cols * $tw), ($rows * $th)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Black)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $font = New-Object System.Drawing.Font 'Consolas', 14
    if (-not $cands.Count) { $g.DrawString("slot $n $($s.title): no candidate yet (comes from $($s.how) or reused_from)", $font, [System.Drawing.Brushes]::Yellow, 10, 10) }
    for ($i = 0; $i -lt $cands.Count; $i++) {
        $x = ($i % 2) * $tw; $y = [Math]::Floor($i / 2) * $th
        $img = $null
        try { $img = [System.Drawing.Image]::FromFile($cands[$i].picture); $g.DrawImage($img, $x, $y, $tw, $th) } catch { $g.DrawString('no picture', $font, [System.Drawing.Brushes]::Red, $x + 10, $y + 40) } finally { if ($img) { $img.Dispose() } }
        $g.DrawString("slot $n $($cands[$i].name)", $font, [System.Drawing.Brushes]::Yellow, $x + 6, $y + 4)
    }
    $sheet = Join-Path $Out "sheets\slot-$n.jpg"
    $bmp.Save($sheet, [System.Drawing.Imaging.ImageFormat]::Jpeg)
    $g.Dispose(); $bmp.Dispose()
    $index += [pscustomobject]@{ slot = $n; title = "$($s.title)"; caption = "$($s.caption)"; how = "$($s.how)"; candidates = @($cands); sheet = $sheet }
}
[IO.File]::WriteAllText((Join-Path $Out 'readme-index.json'), (ConvertTo-Json -InputObject @($index) -Depth 6), (New-Object Text.UTF8Encoding($false)))
Write-Output "readme-shots: $($slots.Count) sheets in $Out\sheets (index: $Out\readme-index.json)"
