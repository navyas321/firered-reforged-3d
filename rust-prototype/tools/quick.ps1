# The quick gate, before every commit (design PROCESS-faster-development.md, P-3, P-11, P-12): the checks
# that the uncommitted changes need, in about two minutes, on the development build.
#   1. The wording and licence checks (always).
#   2. If game code or data changed: the core check, the library tests and the game's unit tests, and the
#      development build of the game.
#   3. Only the smokes that the changed files map to (tools/smoke-map.json; a file with no row runs the map's
#      default set), several at a time, through tools/smokes.ps1 -Quick. Smokes listed there as release_only are
#      skipped and named. Results go to runs-quick/<build> and never count for the full gate.
# The full gate (tools/smokes.ps1 on the release build of a commit) runs before a milestone pull request
# and before a release. Exit 1 if anything failed. Examples:
#   ./tools/quick.ps1
#   ./tools/quick.ps1 -Base fork/next/0.6.0     # everything not yet pushed, plus the working tree
#   ./tools/quick.ps1 -List                     # what would run, without running it
param(
    # Compare with this commit instead of HEAD (changed files = committed since it + the working tree).
    [string]$Base = 'HEAD',
    [string]$Assets,
    [int]$Parallel = 2,
    [switch]$List
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'verdict.ps1')
$root = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $root -Parent
$t0 = Get-Date
# A native program's stderr (cargo's warnings) is not an error: only its exit code is. Returns its lines.
function Invoke-Native([scriptblock]$command) {
    $ErrorActionPreference = 'Continue'
    & $command 2>&1 | ForEach-Object { "$_" }
}
function Step([string]$what) { Write-Output ('[{0,4} s] {1}' -f [int]((Get-Date) - $t0).TotalSeconds, $what) }

# The changed files, from the repository root, with forward slashes.
$changed = @(git -C $repo diff --name-only $Base --) + @(git -C $repo ls-files --others --exclude-standard)
if ($LASTEXITCODE) { throw "quick.ps1: git could not compare with $Base" }
$changed = @($changed | Where-Object { $_ } | Sort-Object -Unique)
if (!$changed) { Step "nothing changed since $Base"; exit 0 }

# The game maps the change touches (audit T1: tools/code_map.py --touched): a picture tour runs on these only, read from FR3D_TOUR_MAPS.
$tourMaps = @(& python -I (Join-Path $PSScriptRoot 'code_map.py') --touched @changed --base $Base 2>$null | Where-Object { $_ })
$env:FR3D_TOUR_MAPS = $tourMaps -join ','
Step "tour maps: $(if ($tourMaps) { $tourMaps -join ', ' } else { 'none (no picture tour needed)' })"

# Which smokes: every rule a file matches adds its smokes; a file no rule matches means all of them.
$map = Get-Content (Join-Path $PSScriptRoot 'smoke-map.json') -Raw | ConvertFrom-Json
$all = $false
$names = @()
$unmapped = @()
foreach ($file in $changed) {
    $hit = $false
    foreach ($rule in $map.rules) {
        if (@($rule.paths | Where-Object { $file -like $_ })) { $hit = $true; $names += @($rule.smokes) }
    }
    if (!$hit) {
        # No row: the default set, if the map has one; every smoke otherwise.
        $unmapped += $file
        if ($map.default) { $names += @($map.default) } else { $all = $true }
    }
}
$labels = @(& (Join-Path $PSScriptRoot 'smokes.ps1') -ListLabels)
$wanted = if ($all) { $labels } else { @($labels | Where-Object { $l = $_; @($names | Where-Object { $l -eq $_ -or $l.StartsWith("$_ ") }).Count }) }
$skipped = @($wanted | Where-Object { $l = $_; @($map.release_only | Where-Object { $l -eq $_ -or $l.StartsWith("$_ ") }).Count })
$wanted = @($wanted | Where-Object { $_ -notin $skipped })
$code = @($changed | Where-Object { $_ -like 'rust-prototype/src/*' -or $_ -like 'rust-prototype/shaders/*' -or $_ -like 'rust-prototype/data/*' -or $_ -in 'rust-prototype/Cargo.toml', 'rust-prototype/Cargo.lock', 'rust-prototype/build.rs' }).Count -gt 0
$needBuild = $code -or $wanted.Count -gt 0

Step "$($changed.Count) changed file(s) since $Base"
if ($unmapped) { Step "no row in smoke-map.json, so $(if ($all) { 'every smoke' } else { 'the default set' }): $($unmapped -join ', ')" }
Step "smokes: $(if ($wanted) { $wanted -join ', ' } else { 'none' })"
if ($skipped) { Step "skipped, release build only (tools/smokes.ps1 runs them): $($skipped -join ', ')" }
if ($List) { exit 0 }

# The machine lock (LG-19, tools/pc-lock.ps1): the quick gate is one heavy job (tools/smokes.ps1, started below, shares
# the slot), and its cargo runs are a compile, one at a time across all sessions (the build slot).
. (Join-Path $PSScriptRoot 'pc-lock.ps1')
$pcLock = Enter-PcLock -Slot heavy -Job "quick gate ($($changed.Count) changed files)"
try {
$failed = @()
Push-Location $repo
try {
    $out = Invoke-Native { python .github/scripts/check_wording.py }
    if ($LASTEXITCODE) { $failed += 'wording check'; $out }
    $out = Invoke-Native { python .github/scripts/check_licence.py }
    if ($LASTEXITCODE) { $failed += 'licence check'; $out }
} finally { Pop-Location }
Step "wording and licence checks $(if ($failed) { 'FAILED' } else { 'passed' })"

$exe = $null
if ($needBuild) {
    if (!$env:RUSTUP_HOME) { $env:RUSTUP_HOME = Join-Path $PSScriptRoot 'rustup' }
    if (!$env:CARGO_HOME) { $env:CARGO_HOME = Join-Path $PSScriptRoot 'cargo' }
    $env:PATH = "$env:CARGO_HOME\bin;C:\msys64\mingw64\bin;$env:PATH"
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
    $buildLock = Enter-PcLock -Slot build -Job 'quick gate: cargo'
    Push-Location $root
    try {
        if ($code) {
            # The game-free parts, as CI runs them (no renderer).
            $out = Invoke-Native { cargo run -q --bin firered-core-check --no-default-features --locked }
            if ($LASTEXITCODE) { $failed += 'core check'; $out | Select-Object -Last 20 }
            $out = Invoke-Native { cargo test -q --lib --no-default-features --locked }
            if ($LASTEXITCODE) { $failed += 'library tests'; $out | Select-Object -Last 40 }
            $out | Select-String -Pattern '^test result' | ForEach-Object { "         library: $_" }
            Step 'core check and library tests done'
        }
        # The game, then its unit tests (all of them, not only the ones CI picks).
        $out = Invoke-Native { cargo build -q --locked --bin firered-native-prototype }
        $out | Select-String -Pattern '^(warning|error)' | ForEach-Object { "         $_" }
        if ($LASTEXITCODE) { $failed += 'development build'; $out | Select-Object -Last 40 } else { $exe = Join-Path $target 'debug/firered-native-prototype.exe' }
        Step "development build $(if ($exe) { 'done' } else { 'FAILED' })"
        if ($code -and $exe) {
            $out = Invoke-Native { cargo test -q --locked --bin firered-native-prototype }
            if ($LASTEXITCODE) { $failed += 'game unit tests'; $out | Select-Object -Last 40 }
            $out | Select-String -Pattern '^test result' | ForEach-Object { "         game: $_" }
            Step 'game unit tests done'
        }
    } finally { Pop-Location; Exit-PcLock $buildLock }
}

if ($wanted -and $exe) {
    $how = @{ Only = $wanted; Quick = $true; Exe = $exe; Parallel = $Parallel }
    if ($Assets) { $how.Assets = $Assets }
    $smokeLines = @(& (Join-Path $PSScriptRoot 'smokes.ps1') @how | ForEach-Object { "         $_" })
    $smokeLines
    if ($LASTEXITCODE) { $failed += 'smokes'; $firstFailure = ($smokeLines | Where-Object { $_ -match 'VERDICT smokes: FAIL' } | Select-Object -First 1) -replace '^\s*VERDICT smokes: FAIL - ', '' }
}
$seconds = [int]((Get-Date) - $t0).TotalSeconds
if ($failed) {
    Write-Output "quick gate FAILED in $seconds s: $($failed -join ', ')"
    Write-Output (Get-VerdictLine 'quick' $true "failed in $seconds s: $($failed -join ', ')" $firstFailure)
    exit 1
}
Write-Output "quick gate passed in $seconds s$(if ($skipped) { " (not run, release build only: $($skipped -join ', '))" })"
Write-Output (Get-VerdictLine 'quick' $false "passed in $seconds s" $null)
} finally { Exit-PcLock $pcLock }
