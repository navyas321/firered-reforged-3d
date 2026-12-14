# The ONE picture page of a release (LG-22, B4): the Pokemon kinds, people and screens whose files changed, as one
# page 400 px wide with a name under each picture and a first line naming the exe hash and the import. The counts
# (drawn, not empty, on the floor, portraits drawn, the import comparison) are the gate; this page is the evidence
# the planner looks at. No page per gate step, and no look build unless the look code changed.
#
# What is drawn comes from -Kinds and -Screens, and/or from -Since <git ref>: the files changed since that ref decide
# the screens (tools/release_page.py has the table), and an importer change means the kinds whose imported files
# differ between two import manifests (-OldManifest, -NewManifest: a JSON file {"models/x/x.glb": "<sha256>"} or an
# assets folder, by path). The game is only driven through tools/run-smoke.ps1, hidden and silent, under ONE heavy
# lock for the whole page (tools/pc-lock.ps1):
#   kinds    --look-sheet <dir> --only a,b      one picture per kind (-View battle|field), cut to the kind's square
#   -Portraits  --style-sheet <dir> --style-all-portraits   each named kind's portrait (the whole run: 151 kinds)
#   screens  team, bag (team-smoke), service, battle-flow, pad, launcher, menu (style-sheet): their pictures
# Examples:
#   ./tools/release-page.ps1 -Kinds pikachu,muk,red -Screens team -Exe target/release/firered-native-prototype.exe -Assets output
#   ./tools/release-page.ps1 -Since v0.7.6 -OldManifest C:\imports\0.7.6.json -NewManifest C:\imports\now.json -Exe ... -Assets output
#   ./tools/release-page.ps1 -Since v0.7.6 -DryRun        # what would be drawn, nothing started
# Output: -Out (default: fr3d-release-page-<exe hash>.png in the temp folder). Exit 1 if any picture is missing (the page
# is still made, with the gap marked MISSING); a run that ran out of memory says so and is never a pass.
# STATUS: the page part (tools/release_page.py) is tested alone (tools/test_release_page.py, generated pictures); the
# game-driving part of this script has not been run against a game.
param(
    [string[]]$Kinds = @(),
    [string[]]$Screens = @(),
    [string]$Since,
    [string]$OldManifest,
    [string]$NewManifest,
    [string]$Exe,
    [string]$Assets,
    [string]$Out,
    [string]$ImportId,
    [ValidateSet('battle', 'field')][string]$View = 'battle',
    [switch]$Portraits,
    [switch]$Quick,
    [int]$MaxKinds = 24,
    # Say what would be drawn and stop: nothing is started, no lock is taken.
    [switch]$DryRun
)
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $root -Parent
$run = Join-Path $PSScriptRoot 'run-smoke.ps1'
$py = if ($env:FR3D_PYTHON) { $env:FR3D_PYTHON } else { 'python' }
$page = Join-Path $PSScriptRoot 'release_page.py'
$work = Join-Path ([IO.Path]::GetTempPath()) ('fr3d-release-page-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force $work | Out-Null

function Split-List([string[]]$Items) { @($Items | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
function Invoke-Page([string[]]$Words) {
    $ErrorActionPreference = 'Continue'  # PowerShell 5.1 would turn a native program's stderr into an error
    $text = & $py -I $page @Words
    if ($LASTEXITCODE -gt 1) { throw "release_page.py $($Words[0]) failed (exit $LASTEXITCODE): $text" }
    return $text
}

try {
    # 1. What to draw.
    $Kinds = Split-List $Kinds
    $Screens = Split-List $Screens
    $files = Join-Path $work 'changed.txt'
    $changed = @()
    if ($Since) {
        $changed = @(git -C $repo diff --name-only $Since --) + @(git -C $repo ls-files --others --exclude-standard)
        if ($LASTEXITCODE) { throw "release-page.ps1: git could not compare with $Since" }
    }
    Set-Content -Encoding utf8 $files @($changed | Where-Object { $_ })
    $words = @('worklist', '--files', $files, "--kinds=$($Kinds -join ',')", "--screens=$($Screens -join ',')", "--max-kinds=$MaxKinds")
    if ($OldManifest) { $words += @('--old', $OldManifest) }
    if ($NewManifest) { $words += @('--new', $NewManifest) }
    $plan = (Invoke-Page $words) | ConvertFrom-Json
    $kinds = @($plan.kinds)
    $screens = @($plan.screens)
    foreach ($n in @($plan.notes)) { Write-Output "note: $n" }
    Write-Output "kinds ($($kinds.Count)): $($kinds -join ', ')"
    Write-Output "screens ($($screens.Count)): $($screens -join ', ')"
    if (!$kinds.Count -and !$screens.Count) {
        Write-Output $(if ($plan.importer_changed) { 'nothing to draw: the importer changed but its kinds are not known (give -OldManifest and -NewManifest)' } else { 'nothing changed that has a picture: no page' })
        if ($plan.importer_changed) { exit 2 } else { exit 0 }
    }
    $table = (Invoke-Page @('screens')) | ConvertFrom-Json
    foreach ($s in $screens) { if (-not $table.$s) { throw "release-page.ps1: no screen named $s (screens: $(($table.PSObject.Properties.Name) -join ', '))" } }
    if ($DryRun) { Write-Output 'dry run: nothing started'; exit 0 }

    # 2. The build and where its runs go (as run-smoke.ps1 names them).
    if (!$Exe) { $Exe = Join-Path $root 'target/release/firered-native-prototype.exe' }
    if (!$Assets) { $Assets = Join-Path $root 'output' }
    $Exe = (Resolve-Path $Exe).Path
    . (Join-Path $PSScriptRoot 'exe-stamp.ps1')
    $commit = Get-ExeStamp $Exe
    if (-not $commit) { throw "release-page.ps1: the exe $Exe carries no build stamp (built before FR3D-BUILD-STAMP); build it again" }
    if ($commit -match '-dirty-' -and !$Quick) { throw "release-page.ps1: build $commit has uncommitted changes; a release page needs a commit (or use -Quick)" }
    $buildName = Get-StampFolder $commit
    function Get-RunDir([string]$name) { Join-Path (Join-Path (Join-Path $root $(if ($Quick) { 'runs-quick' } else { 'runs' })) $buildName) ($name -replace '[^\w-]+', '_') }
    $exeHash = (Get-FileHash $Exe -Algorithm SHA256).Hash.ToLower().Substring(0, 12)
    $importId = $ImportId
    if (!$importId) { $importId = $plan.import_id }
    if (!$importId -or $importId -eq 'unknown') {
        $models = Join-Path $Assets 'assets/models/slice-models.json'
        $importId = if (Test-Path $models) { 'slice-' + (Get-FileHash $models -Algorithm SHA256).Hash.ToLower().Substring(0, 12) } else { 'unknown' }
    }
    if (!$Out) { $Out = Join-Path ([IO.Path]::GetTempPath()) "fr3d-release-page-$exeHash.png" }

    # 3. The pictures: ONE heavy lock for all the runs below (run-smoke.ps1 shares it), then the page.
    . (Join-Path $PSScriptRoot 'pc-lock.ps1')
    $pcLock = Enter-PcLock -Slot heavy -Job "release page ($($kinds.Count) kinds, $($screens.Count) screens)"
    $sources = @()
    try {
        if ($pcLock.Owned) { Assert-PcPreflight -Path $root -Files @($Exe, (Join-Path $Assets 'assets'), (Join-Path $root 'data')) }
        function Invoke-Pictures([string]$Name, [string]$Mode, [string[]]$Arguments, [int]$Timeout, [string[]]$Clean, [switch]$NoResult) {
            $dir = Get-RunDir $Name
            foreach ($sub in $Clean) { $old = Join-Path $dir $sub; if (Test-Path $old) { Remove-Item -Recurse -Force $old } }
            $how = @{ Mode = $Mode; Name = $Name; Arguments = $Arguments; TimeoutSeconds = $Timeout; Exe = $Exe; Assets = $Assets }
            if ($Quick) { $how.Quick = $true }
            if ($NoResult) { $how.NoResult = $true }
            try {
                $null = & $run @how
                return @{ ok = $true; dir = $dir }
            } catch {
                Write-Host "release-page: $Name FAILED: $($_.Exception.Message)"
                return @{ ok = $false; dir = $dir }
            }
        }
        if ($kinds.Count) {
            $a = @('--look-sheet', 'look-sheet', '--only', ($kinds -join ','))
            $r = Invoke-Pictures 'rp-look' 'look-sheet' $a 1800 @('look-sheet') -NoResult
            if ($r.ok) { $sources += @{ group = 'kinds'; title = 'Pokemon and people'; type = 'look'; dir = (Join-Path $r.dir 'look-sheet'); kinds = $kinds; view = $View } }
            else { $sources += @{ group = 'kinds'; title = 'Pokemon and people'; type = 'missing'; label = 'look sheet run failed' } }
            if ($Portraits) {
                $r = Invoke-Pictures 'rp-portraits' 'style-sheet' @('--style-sheet', 'portraits-all', '--style-all-portraits') 1800 @('portraits-all')
                if ($r.ok) { $sources += @{ group = 'kinds'; type = 'portraits'; dir = (Join-Path $r.dir 'portraits-all/portraits'); kinds = $kinds } }
                else { $sources += @{ group = 'kinds'; type = 'missing'; label = 'portraits run failed' } }
            }
        }
        # One run per mode: team and bag are both team-smoke pictures.
        $done = @{}
        foreach ($s in $screens) {
            $t = $table.$s
            $name = "rp-$($t.mode)"
            if (-not $done.ContainsKey($name)) {
                $done[$name] = Invoke-Pictures $name $t.mode @($t.arguments) 900 @('style-sheet')
            }
            $r = $done[$name]
            if ($r.ok) { $sources += @{ group = 'screens'; title = 'Screens'; columns = 2; aspect = 1.78; type = 'glob'; dir = $r.dir; patterns = @($t.patterns); max = [int]$t.max; label = $s } }
            else { $sources += @{ group = 'screens'; title = 'Screens'; columns = 2; aspect = 1.78; type = 'missing'; label = "$s run failed" } }
        }
    } finally { Exit-PcLock $pcLock }

    $spec = [ordered]@{ exe_hash = $exeHash; import_id = $importId; note = (@($plan.notes) -join '; '); sources = $sources }
    $specFile = Join-Path $work 'spec.json'
    [IO.File]::WriteAllText($specFile, ($spec | ConvertTo-Json -Depth 8), [Text.UTF8Encoding]::new($false))
    $ErrorActionPreference = 'Continue'
    $said = & $py -I $page build --spec $specFile --out $Out
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    Write-Output $said
    Write-Output "release page: $Out"
    exit $(if ($code) { 1 } else { 0 })
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
