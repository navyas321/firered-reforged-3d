# ASCII only. D-1164, the kinds half: every kind 152 to 386 of an install made with Brilliant Diamond's files is shown in a wild battle
# (the game's battle-looks smoke, `--battle-looks-kind`): its model must be drawn from Brilliant Diamond's files (models\bd0NNN\), never
# FireRed's picture standing in for it; one still of each. The forms of those kinds (entries of the install's models list that name a
# form_of) are checked for their file only (a form is no wild foe). The moves half is Fixer 4's (reports of fixer4-runs\bd-moves-looks.md).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\bd-kinds-proof.ps1 -Install <install folder, with assets\models> -Exe <the game's exe> [-Only chikorita,ho_oh] [-Report <file>]
#
# Each run is one game under the rounds' machine lock (FR3D_PC_LOCK = FB\pc-heavy-playtest.lock unless already set), through tools\run-smoke.ps1
# (-Quick: a build with uncommitted changes is accepted for a trial; a clean build is the real run). Pictures are copied to <Report folder>\bd-kinds-<stamp>\.
# Writes the report (kinds passed / failed, the forms, every failure named) and exits 1 when anything failed.
param(
    [Parameter(Mandatory)][string]$Install,
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Only,
    [string]$Report = '',
    [switch]$Quick,
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$fb = 'C:\Users\navya\Downloads\workspace\firered-build'
$list = Join-Path $Install 'assets\models\slice-models.json'
if (!(Test-Path -LiteralPath $list)) { throw "no models list at $list" }
$entries = Get-Content -LiteralPath $list -Raw -Encoding UTF8 | ConvertFrom-Json
$kinds = @($entries | Where-Object { $_.dex -ge 152 -and $_.dex -le 386 -and -not $_.form_of -and -not $_.mega_of -and $_.PSObject.Properties['bd_key'] } | Sort-Object { [int]$_.dex })
$forms = @($entries | Where-Object { ($_.form_of -or $_.mega_of) -and $_.source -eq 'bdsp' })
if ($Only) { $kinds = @($kinds | Where-Object { $Only -contains $_.key }) }
if (-not $Report) { $Report = Join-Path $fb ('reports\bd-kinds-' + (Get-Date -Format 'yyyyMMdd-HHmm') + '.txt') }
$stamp = [IO.Path]::GetFileNameWithoutExtension($Report)
$shots = Join-Path (Split-Path $Report -Parent) $stamp
if ($Check) {
    Write-Output "CHECK ONLY: $($kinds.Count) kinds 152-386 with a Brilliant Diamond model, $($forms.Count) bdsp forms; report $Report"
    Write-Output ("first: " + (($kinds | Select-Object -First 5 | ForEach-Object { "$($_.dex) $($_.key)" }) -join ', '))
    exit 0
}
if (-not $env:FR3D_PC_LOCK) { $env:FR3D_PC_LOCK = Join-Path $fb 'pc-heavy-playtest.lock' }
New-Item -ItemType Directory -Force $shots | Out-Null
$run = Join-Path $PSScriptRoot 'run-smoke.ps1'
$t0 = Get-Date
$lines = @("BD kinds proof $($t0.ToString('yyyy-MM-dd HH:mm:ss')); install $Install; exe $Exe; $($kinds.Count) kinds, $($forms.Count) forms")
$pass = 0; $fail = @()
foreach ($k in $kinds) {
    $name = 'kind-' + $k.key
    try {
        $smokeArgs = @('--battle-looks-smoke', '--battle-looks-kind', '--battle-looks-foe', $k.key.ToUpper())
        $p = @{ Mode = 'battle-looks-smoke'; Exe = $Exe; Arguments = $smokeArgs; Assets = $Install; Name = $name }
        if ($Quick) { $p.Quick = $true }
        $r = & $run @p
        $note = ($r.kind_proof.notes | Out-String).Trim()
        Get-ChildItem -LiteralPath (Split-Path $r.result_file -Parent) -Filter 'kind-*.png' -ErrorAction SilentlyContinue | Copy-Item -Destination $shots -Force
        $pass++
        $lines += "PASS $($k.dex) $($k.key): $note"
    } catch {
        $fail += $k.key
        $lines += "FAIL $($k.dex) $($k.key): $(($_.Exception.Message -replace '\s+', ' '))"
    }
}
$missing = @()
foreach ($f in $forms) { if (!(Test-Path -LiteralPath (Join-Path $Install ('assets\' + $f.file)))) { $missing += $f.key } }
$lines += "kinds: $pass passed, $($fail.Count) failed of $($kinds.Count)"
$lines += "forms: $($forms.Count - $missing.Count) files present, $($missing.Count) missing$(if ($missing) { ': ' + ($missing -join ', ') })"
$lines += "pictures: $shots"
$lines += "minutes: $([math]::Round(((Get-Date) - $t0).TotalMinutes, 1))"
$lines | Set-Content -LiteralPath $Report -Encoding UTF8
$lines | Select-Object -Last 6
exit $(if ($fail.Count -or $missing.Count) { 1 } else { 0 })
