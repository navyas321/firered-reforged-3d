# ASCII only. D-1164, the kinds half: every kind 152 to 386 of an install made with Brilliant Diamond's files is shown in a wild battle
# (the game's battle-looks smoke, `--battle-looks-kind`): its model must be drawn from Brilliant Diamond's files (models\bd0NNN\), never
# FireRed's picture standing in for it; one still of each. The forms of those kinds (entries of the install's models list that name a
# form_of) are checked for their file only (a form is no wild foe). The moves half is Fixer 4's (reports of fixer4-runs\bd-moves-looks.md).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\bd-kinds-proof.ps1 -Install <install folder, with assets\models> -Exe <the game's exe> [-Only chikorita,ho_oh] [-Report <file>] [-PerGame 20]
#
# D-1166 P4: one game plays -PerGame kinds in turn (default 20; --battle-looks-foe takes a comma list) and writes one result per kind (kind_proof.results);
# -PerGame 1 is one game per kind, as before. A kind with no result (the game died before it) is run again alone, so one bad kind hides no other.
# Each run is one game under the rounds' machine lock (FR3D_PC_LOCK = FB\pc-heavy-playtest.lock unless already set), through tools\run-smoke.ps1
# (-Quick: a build with uncommitted changes is accepted for a trial; a clean build is the real run). Pictures are copied to <Report folder>\bd-kinds-<stamp>\.
# Writes the report (kinds passed / failed, the forms, every failure named) and exits 1 when anything failed.
param(
    [Parameter(Mandatory)][string]$Install,
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Only,
    [string]$Report = '',
    [switch]$Quick,
    [switch]$Check,
    [int]$PerGame = 20,
    [string]$Runner = ''
)
$ErrorActionPreference = 'Stop'
if ($PerGame -lt 1) { throw '-PerGame is at least 1' }
$root = Split-Path $PSScriptRoot -Parent
$fb = if ($env:FR3D_FB) { $env:FR3D_FB } else { (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path }
$list = Join-Path $Install 'assets\models\slice-models.json'
if (!(Test-Path -LiteralPath $list)) { throw "no models list at $list" }
$entries = Get-Content -LiteralPath $list -Raw -Encoding UTF8 | ConvertFrom-Json
$kinds = @($entries | Where-Object { $_.dex -ge 152 -and $_.dex -le 386 -and -not $_.form_of -and -not $_.mega_of -and $_.PSObject.Properties['bd_key'] } | Sort-Object { [int]$_.dex })
$forms = @($entries | Where-Object { ($_.form_of -or $_.mega_of) -and $_.source -eq 'bdsp' })
if ($Only) { $Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ }) }   # -File hands 'a,b' over as one string
if ($Only) { $kinds = @($kinds | Where-Object { $Only -contains $_.key }) }
if (-not $Report) { $Report = Join-Path $fb ('reports\bd-kinds-' + (Get-Date -Format 'yyyyMMdd-HHmm') + '.txt') }
$stamp = [IO.Path]::GetFileNameWithoutExtension($Report)
$shots = Join-Path (Split-Path $Report -Parent) $stamp
if ($Check) {
    Write-Output "CHECK ONLY: $($kinds.Count) kinds 152-386 with a Brilliant Diamond model, $($forms.Count) bdsp forms; report $Report; $PerGame kinds a game"
    Write-Output ("first: " + (($kinds | Select-Object -First 5 | ForEach-Object { "$($_.dex) $($_.key)" }) -join ', '))
    exit 0
}
if (-not $env:FR3D_PC_LOCK) { $env:FR3D_PC_LOCK = Join-Path $fb 'pc-heavy-playtest.lock' }
New-Item -ItemType Directory -Force $shots | Out-Null
$run = if ($Runner) { $Runner } else { Join-Path $PSScriptRoot 'run-smoke.ps1' }

# One game for these kinds. Returns @{ Results = the game's kind_proof.results (key, dex, pass, note, reasons) that it wrote; Message = why the run
# failed ('' when it passed); Dir = the run's folder }. A game that finds a kind wanting ends with an error (run-smoke throws), but its result file is kept:
# the results are read from it, so one failing kind hides no other.
function Invoke-KindsGame([string[]]$Keys, [string]$Name) {
    $smokeArgs = @('--battle-looks-smoke', '--battle-looks-kind', '--battle-looks-foe', (($Keys | ForEach-Object { $_.ToUpper() }) -join ','))
    $p = @{ Mode = 'battle-looks-smoke'; Exe = $Exe; Arguments = $smokeArgs; Assets = $Install; Name = $Name }
    if ($Quick) { $p.Quick = $true }
    $message = ''; $dir = ''; $json = $null
    try {
        $r = & $run @p
        $dir = Split-Path $r.result_file -Parent
        $json = $r
    } catch {
        $message = ($_.Exception.Message -replace '\s+', ' ')
        if ($message -match 'kept: \*\.failed-[0-9-]+\.\* in ([^;)]+)') {
            $dir = $Matches[1].Trim()
            $file = Get-ChildItem -LiteralPath $dir -Filter '*result*.json' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch 'failed' } | Select-Object -First 1
            if ($file) { try { $json = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json } catch { $json = $null } }
        }
    }
    $results = @()
    if ($json -and $json.kind_proof) {
        if ($json.kind_proof.results) { $results = @($json.kind_proof.results) }
        elseif ($json.kind_proof.notes -and $Keys.Count -eq 1) {
            # an older game: one kind, its note, its failures
            $reasons = @($json.failures | Where-Object { $_ })
            $results = @([pscustomobject]@{ key = $Keys[0]; pass = ($reasons.Count -eq 0); note = (($json.kind_proof.notes | Out-String).Trim()); reasons = $reasons })
        }
    }
    if ($dir) { Get-ChildItem -LiteralPath $dir -Filter 'kind-*.png' -ErrorAction SilentlyContinue | Copy-Item -Destination $shots -Force }
    return @{ Results = $results; Message = $message; Dir = $dir }
}

$t0 = Get-Date
$lines = @("BD kinds proof $($t0.ToString('yyyy-MM-dd HH:mm:ss')); install $Install; exe $Exe; $($kinds.Count) kinds, $($forms.Count) forms")
$pass = 0; $fail = @()
$byKey = @{}
for ($i = 0; $i -lt $kinds.Count; $i += $PerGame) {
    $batch = @($kinds[$i..([math]::Min($i + $PerGame, $kinds.Count) - 1)])
    $g = Invoke-KindsGame ($batch | ForEach-Object { $_.key }) ('kinds-' + $batch[0].key + '-' + $batch.Count)
    $got = @{}
    foreach ($r in $g.Results) { $got[([string]$r.key).ToLower()] = $r }
    $lastPlayed = if ($g.Results.Count) { [string]($g.Results | Select-Object -Last 1).key } else { 'none' }
    foreach ($k in $batch) {
        $r = $got[$k.key.ToLower()]
        if ($r) { $byKey[$k.key] = $r; continue }
        if ($batch.Count -gt 1) {
            # no result: the game ended before this kind. Run it alone (today's path), so one bad kind hides no other.
            $one = Invoke-KindsGame @($k.key) ('kind-' + $k.key)
            $r1 = @($one.Results | Where-Object { ([string]$_.key).ToLower() -eq $k.key.ToLower() }) | Select-Object -First 1
            if ($r1) { $byKey[$k.key] = $r1; continue }
            $why = if ($one.Message) { $one.Message } else { $g.Message }
            $byKey[$k.key] = [pscustomobject]@{ key = $k.key; pass = $false; note = ''; reasons = @("no result (the game ended in kind $lastPlayed): $why") }
        } else {
            $byKey[$k.key] = [pscustomobject]@{ key = $k.key; pass = $false; note = ''; reasons = @($g.Message) }
        }
    }
}
foreach ($k in $kinds) {
    $r = $byKey[$k.key]
    if ($r.pass -eq $true) { $pass++; $lines += "PASS $($k.dex) $($k.key): $($r.note)" }
    else { $fail += $k.key; $lines += "FAIL $($k.dex) $($k.key): $((@($r.reasons) -join '; ') -replace '\s+', ' ')" }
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
