# The ONE step that makes the game's data from the pinned decomp (no ROM): fetch the pinned pret/pokefirered and Showdown, run every
# importer, check the battle reference vectors, run the Modern importer. GitHub's workflow calls it with -InPlace; a builder's PC calls it
# without, and gets a folder named by a hash of its inputs, so every build folder reads the data GitHub would make at that commit.
#
#   tools\make_data.ps1 -InPlace      makes rust-prototype\data in this tree (GitHub). With GITHUB_ENV set, also sets FR3D_GAME_DATA to it.
#   tools\make_data.ps1 [-Store dir]  makes <Store>\<hash>\data once and reuses it afterwards (a PC). <Store> defaults to $env:FR3D_DATA_STORE, else
#                                     the folder "game-data" beside this tree's folder. The hash is taken over the two pinned decomp revisions
#                                     (fetch-reference.ps1, fetch-modern.ps1) and every tracked file of this tree outside src\ and tests\: any change to a generator makes a new folder. The last output line is FR3D_GAME_DATA=<folder>.
# The game's build (build.rs) and its tests read FR3D_GAME_DATA; unset, they read rust-prototype\data. ASCII only.
param([switch]$InPlace, [string]$Store = '')
$ErrorActionPreference = 'Stop'
$proto = Split-Path $PSScriptRoot -Parent

function Invoke-Make([string]$root) {
    Push-Location $root
    try {
        & "$root\tools\fetch-reference.ps1"
        & "$root\tools\fetch-modern.ps1"
        # A reference checkout with changes would make data CI cannot make: refused, never cached.
        foreach ($r in 'pokefirered', 'pokemon-showdown') {
            $dirty = @(git -C (Join-Path $root "reference\$r") status --porcelain)
            if ($dirty.Count) { throw "reference\$r has $($dirty.Count) changed or untracked paths (first: $($dirty[0])); the data would not be what GitHub makes" }
        }
        foreach ($step in 'world', 'art', 'actors', 'field', 'core', 'encounters', 'battle', 'intro', 'shops', 'trainer_tower', 'easy_chat') {
            python "tools/import_$step.py"
            if ($LASTEXITCODE) { throw "import_$step failed" }
        }
        python tools/check_battle_source.py
        if ($LASTEXITCODE) { throw 'battle reference vectors failed' }
        # Every FireRed move and kind must have its Showdown row, and each file its pinned hash.
        python -I tools/import_modern.py
        if ($LASTEXITCODE) { throw 'import_modern failed' }
    } finally { Pop-Location }
}

if ($InPlace) {
    Invoke-Make $proto
    $data = Join-Path $proto 'data'
    "FR3D_GAME_DATA=$data"
    if ($env:GITHUB_ENV) { "FR3D_GAME_DATA=$data" | Out-File -FilePath $env:GITHUB_ENV -Encoding ascii -Append }
    return
}

# The hash of the inputs.
$repo = (git -C $proto rev-parse --show-toplevel) -replace '/', '\'
if (-not $Store) { $Store = $env:FR3D_DATA_STORE }
if (-not $Store) { $Store = Join-Path (Split-Path -Parent $repo) 'game-data' }
# Exactly what the stage below is made of: every tracked file outside src and tests (the compiled-in move-sounds.json and the like included).
$tracked = @(git -C $proto ls-files | Where-Object { $_ -notlike 'src/*' -and $_ -notlike 'tests/*' } | Sort-Object)
$lines = foreach ($f in $tracked) { "$f " + (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $proto $f)).Hash.ToLower() }
$bytes = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))
$h = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)) -replace '-', '').ToLower().Substring(0, 16)
$out = Join-Path $Store $h
if (Test-Path -LiteralPath "$out\data\world.json") { "FR3D_GAME_DATA=$out\data"; return }

New-Item -ItemType Directory -Force $Store | Out-Null
# One maker at a time per hash.
$lock = "$out.lock"
$waited = 0
while ($true) {
    try { New-Item -ItemType Directory -Path $lock -ErrorAction Stop | Out-Null; $PID | Set-Content -LiteralPath "$lock\pid" -Encoding ascii; break } catch {
        # A lock whose maker is gone is broken.
        $owner = if (Test-Path -LiteralPath "$lock\pid") { [int](Get-Content -LiteralPath "$lock\pid" -TotalCount 1) } else { 0 }
        if ($owner -and -not (Get-Process -Id $owner -ErrorAction SilentlyContinue)) { Remove-Item -LiteralPath $lock -Recurse -Force -ErrorAction SilentlyContinue; continue }
        Start-Sleep -Seconds 5; $waited += 5
    }
    if (Test-Path -LiteralPath "$out\data\world.json") { "FR3D_GAME_DATA=$out\data"; return }
    if ($waited -gt 2400) { throw "the lock $lock was held for 40 minutes; remove it if its maker is gone" }
}
try {
    # Another maker may have finished while this one waited for the lock.
    if (Test-Path -LiteralPath "$out\data\world.json") { "FR3D_GAME_DATA=$out\data"; return }
    $work = "$out.work"
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    $stage = Join-Path $work 'rust-prototype'
    New-Item -ItemType Directory -Force $stage | Out-Null
    # A private copy of what the importers read: the tracked files outside src and tests, and the reference checkouts when this tree has them.
    foreach ($f in @(git -C $proto ls-files | Where-Object { $_ -notlike 'src/*' -and $_ -notlike 'tests/*' })) {
        $to = Join-Path $stage $f
        New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath (Join-Path $proto $f) -Destination $to
    }
    foreach ($r in 'pokefirered', 'pokemon-showdown') {
        if (Test-Path -LiteralPath (Join-Path $proto "reference\$r")) {
            New-Item -ItemType Directory -Force (Join-Path $stage 'reference') | Out-Null
            Copy-Item -LiteralPath (Join-Path $proto "reference\$r") -Destination (Join-Path $stage 'reference') -Recurse
        }
    }
    New-Item -ItemType Directory -Force (Join-Path $stage 'data') | Out-Null
    Invoke-Make $stage
    $new = "$out.new"
    if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force }
    New-Item -ItemType Directory -Force $new | Out-Null
    Copy-Item -LiteralPath (Join-Path $stage 'data') -Destination (Join-Path $new 'data') -Recurse
    $files = @(Get-ChildItem -LiteralPath "$new\data" -Recurse -File)
    $rows = foreach ($f in $files) { [ordered]@{ file = $f.FullName.Substring("$new\data\".Length); bytes = $f.Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLower() } }
    [ordered]@{ inputsHash = $h; made = (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'); fileCount = $files.Count; inputs = $tracked.Count; files = @($rows) } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$new\manifest.json" -Encoding ascii
    Rename-Item -LiteralPath $new -NewName $h
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
} finally {
    Remove-Item -LiteralPath $lock -Recurse -Force -ErrorAction SilentlyContinue
}
"FR3D_GAME_DATA=$out\data"
