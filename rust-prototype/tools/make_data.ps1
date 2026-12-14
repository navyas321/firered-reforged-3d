# The ONE step that makes the game's data from the pinned decomp (no ROM): fetch the pinned pret/pokefirered and Showdown, run every
# importer, check the battle reference vectors, run the Modern importer. GitHub's workflow calls it with -InPlace; a builder's PC calls it
# without, and gets a folder named by a hash of its inputs, so every build folder reads the data GitHub would make at that commit.
#
#   tools\make_data.ps1 -InPlace      makes rust-prototype\data in this tree (GitHub). With GITHUB_ENV set, also sets FR3D_GAME_DATA to it.
#   tools\make_data.ps1 [-Store dir]  makes <Store>\<hash>\data once and reuses it afterwards (a PC). <Store> defaults to $env:FR3D_DATA_STORE, else
#                                     the folder "game-data" beside this tree's folder. The hash is taken over the two pinned decomp revisions
#                                     (fetch-reference.ps1, fetch-modern.ps1) and every tracked file of this tree outside src\ and tests\: any change to a generator makes a new folder. The last output line is FR3D_GAME_DATA=<folder>.
# The game's build (build.rs) and its tests read FR3D_GAME_DATA; unset, they read rust-prototype\data. ASCII only.
#   tools\make_data.ps1 -Preflight   (with or without -InPlace/-Store) the checks of its first seconds, alone: python and Pillow run, every importer script of the steps below and the two
#                                     fetch scripts are there, a reference checkout that is already there has no changes, the store's folder is where the hash would put it. Fetches,
#                                     imports and writes nothing. 'preflight ok: <what was checked>' and exit 0, or 'FAIL: <the first miss>' and exit 3.
param([switch]$InPlace, [string]$Store = '', [switch]$Preflight)
$ErrorActionPreference = 'Stop'
$proto = Split-Path $PSScriptRoot -Parent
$steps = 'world', 'art', 'actors', 'field', 'core', 'encounters', 'battle', 'intro', 'shops', 'trainer_tower', 'easy_chat', 'braille'

if ($Preflight) {
    $miss = @()
    $py = Get-Command python -ErrorAction SilentlyContinue
    if (-not $py) { $miss += 'python is not on the PATH' }
    else {
        $null = & python -I -c 'import PIL' 2>&1
        if ($LASTEXITCODE -ne 0) { $miss += 'python has no Pillow (import PIL fails)' }
    }
    foreach ($f in @($steps | ForEach-Object { "tools\import_$_.py" }) + 'tools\check_battle_source.py', 'tools\import_modern.py', 'tools\fetch-reference.ps1', 'tools\fetch-modern.ps1') {
        if (-not (Test-Path -LiteralPath (Join-Path $proto $f) -PathType Leaf)) { $miss += "$f is not in $proto" }
    }
    foreach ($r in 'pokefirered', 'pokemon-showdown') {
        $dir = Join-Path $proto "reference\$r"
        if (Test-Path -LiteralPath $dir) {
            $dirty = @(& git -C $dir status --porcelain 2>&1)
            if ($LASTEXITCODE -ne 0) { $miss += "reference\$r is not a git checkout ($($dirty[0]))" }
            elseif ($dirty.Count) { $miss += "reference\$r has $($dirty.Count) changed or untracked paths (first: $($dirty[0])): the data would not be what GitHub makes" }
        }
    }
    if (-not $InPlace) {
        $pfRepo = (& git -C $proto rev-parse --show-toplevel 2>$null)
        if ($LASTEXITCODE -ne 0 -or -not $pfRepo) { $miss += "$proto is not in a git repository (the data's hash is taken over its tracked files)" }
        else {
            $pfStore = if ($Store) { $Store } elseif ($env:FR3D_DATA_STORE) { $env:FR3D_DATA_STORE } else { Join-Path (Split-Path -Parent ($pfRepo -replace '/', '\')) 'game-data' }
            if (-not (Test-Path -LiteralPath (Split-Path -Parent $pfStore))) { $miss += "the folder for the data store $pfStore is not there: its parent does not exist" }
        }
    }
    if ($miss.Count) {
        Write-Host "FAIL: $($miss[0])"
        $miss | Select-Object -Skip 1 | ForEach-Object { Write-Host "  also: $_" }
        exit 3
    }
    Write-Host "preflight ok: python and Pillow, the $($steps.Count) importer scripts and check_battle_source.py and import_modern.py, the two fetch scripts, the reference checkouts there have no changes$(if (-not $InPlace) { ', the data store folder can be made' })"
    exit 0
}

# The pinned reference checkouts (pret/pokefirered, Showdown) of a tree: cloned when missing, checked out at the pins its fetch scripts name.
function Invoke-Fetch([string]$root) {
    & "$root\tools\fetch-reference.ps1"
    & "$root\tools\fetch-modern.ps1"
}

# -Fetched: the reference checkouts the importers read are already at their pins (a stage reads the tree's own, linked, see below).
function Invoke-Make([string]$root, [switch]$Fetched) {
    Push-Location $root
    try {
        if (-not $Fetched) { Invoke-Fetch $root }
        # A reference checkout with changes would make data CI cannot make: refused, never cached.
        foreach ($r in 'pokefirered', 'pokemon-showdown') {
            $dirty = @(git -C (Join-Path $root "reference\$r") status --porcelain)
            if ($dirty.Count) { throw "reference\$r has $($dirty.Count) changed or untracked paths (first: $($dirty[0])); the data would not be what GitHub makes" }
        }
        foreach ($step in $steps) {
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
# Exactly what the stage below is made of: every tracked file outside src, app-base/src and tests (the compiled-in move-sounds.json and the like included).
$tracked = @(git -C $proto ls-files | Where-Object { $_ -notlike 'src/*' -and $_ -notlike 'app-base/src/*' -and $_ -notlike 'tests/*' } | Sort-Object)
$lines = @(foreach ($f in $tracked) { "$f " + (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $proto $f)).Hash.ToLower() })
# The tools the importers run on: a different python, Pillow or gcc can make different data from the same files, so they are part of the hash.
function Get-ToolLine($name, [scriptblock]$ask) { try { $v = @(& $ask 2>$null | Select-Object -First 1); "tool $name " + $(if ($v.Count -and $v[0]) { "$($v[0])" } else { 'none' }) } catch { "tool $name none" } }
$lines += Get-ToolLine 'python' { python -I --version }
$lines += Get-ToolLine 'pillow' { python -I -c 'import PIL; print(PIL.__version__)' }
# The gcc the importers run is the one at this path (import_field.py calls it by it), not whichever gcc the shell's PATH finds first: a PATH with MSYS2 first
# (a builder's env file) and one without (new-wt.ps1's) must hash the same tree the same.
$lines += Get-ToolLine 'gcc' { & 'C:/msys64/mingw64/bin/gcc.exe' --version }
$bytes = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))
$h = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)) -replace '-', '').ToLower().Substring(0, 16)
$out = Join-Path $Store $h
# A folder is a made one when its manifest is there and every file the manifest lists is there at its size (not just world.json: a half-copied or
# cleaned folder is made again).
function Test-Made($dir) {
    $mf = Join-Path $dir 'manifest.json'
    if (-not (Test-Path -LiteralPath $mf) -or -not (Test-Path -LiteralPath "$dir\data\world.json")) { return $false }
    try { $m = Get-Content -LiteralPath $mf -Raw | ConvertFrom-Json } catch { return $false }
    foreach ($f in @($m.files)) {
        $item = Get-Item -LiteralPath (Join-Path "$dir\data" $f.file) -ErrorAction SilentlyContinue
        if (-not $item -or $item.Length -ne $f.bytes) { return $false }
    }
    return $true
}
if (Test-Made $out) { "FR3D_GAME_DATA=$out\data"; return }

# A work folder links this tree's reference checkouts (junctions, see the stage below). Each link is removed by itself first (the link, never
# the checkout it points at: Windows PowerShell's Remove-Item -Recurse can walk into a junction and empty the tree's checkout), then the plain
# folder goes. A work folder of an older make_data holds real copies and no links: the plain removal takes it.
function Remove-Work([string]$dir) {
    if (-not (Test-Path -LiteralPath $dir)) { return }
    foreach ($r in 'pokefirered', 'pokemon-showdown') {
        $link = Join-Path $dir "rust-prototype\reference\$r"
        # GetAttributes reads the link itself, never its target (a broken junction is still found). Only "not there" is let through (an older
        # work folder without that checkout); any other failure throws here, before the recursive removal below could walk through the link.
        # (Not [IO.Directory]::Exists: it returns false on any error, an access denied included.)
        $a = $null
        try { $a = [IO.File]::GetAttributes($link) } catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { }
        if ($null -ne $a -and ($a -band [IO.FileAttributes]::ReparsePoint)) { [IO.Directory]::Delete($link, $false) }
    }
    Remove-Item -LiteralPath $dir -Recurse -Force
}

New-Item -ItemType Directory -Force $Store | Out-Null
# One maker at a time per hash.
$lock = "$out.lock"
$waited = 0
while ($true) {
    try { New-Item -ItemType Directory -Path $lock -ErrorAction Stop | Out-Null; $PID | Set-Content -LiteralPath "$lock\pid" -Encoding ascii; break } catch {
        # A lock whose maker is gone is broken: its pid names no process, or it has no pid file and is a minute old (its maker died between
        # making the folder and writing the pid). Two waiters must not both break it, and the loser must not remove a lock the winner has made
        # since: the lock is MOVED to a name of this process's own (one move wins, the other fails and waits), and only then deleted.
        $pidFile = "$lock\pid"
        $owner = if (Test-Path -LiteralPath $pidFile) { [int](Get-Content -LiteralPath $pidFile -TotalCount 1 -ErrorAction SilentlyContinue) } else { 0 }
        $old = (Test-Path -LiteralPath $lock) -and ((Get-Date) - (Get-Item -LiteralPath $lock).LastWriteTime).TotalSeconds -gt 60
        $dead = if ($owner) { -not (Get-Process -Id $owner -ErrorAction SilentlyContinue) } else { $old }
        if ($dead) {
            $moved = "$lock.dead.$PID"
            try { Rename-Item -LiteralPath $lock -NewName (Split-Path -Leaf $moved) -ErrorAction Stop; Remove-Item -LiteralPath $moved -Recurse -Force -ErrorAction SilentlyContinue } catch { }
            continue
        }
        Start-Sleep -Seconds 5; $waited += 5
    }
    if (Test-Made $out) { "FR3D_GAME_DATA=$out\data"; return }
    if ($waited -gt 2400) { throw "the lock $lock was held for 40 minutes; remove it if its maker is gone" }
}
try {
    # Another maker may have finished while this one waited for the lock.
    if (Test-Made $out) { "FR3D_GAME_DATA=$out\data"; return }
    # A folder that is there but not a made one (cleaned in part, or the manifest lost) is made again.
    if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
    $work = "$out.work"
    Remove-Work $work
    $stage = Join-Path $work 'rust-prototype'
    New-Item -ItemType Directory -Force $stage | Out-Null
    # A private copy of the tracked files outside src and tests (what the hash is taken over). The reference checkouts are NOT copied (about
    # 10,000 files, minutes of disk per hash, several makers at once, d716h 12-07): this tree's own are put at their pins first (the fetch
    # scripts are this tree's, so the same pins the stage would fetch) and the stage reads them in place, through a junction each.
    foreach ($f in @(git -C $proto ls-files | Where-Object { $_ -notlike 'src/*' -and $_ -notlike 'app-base/src/*' -and $_ -notlike 'tests/*' })) {
        $to = Join-Path $stage $f
        New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath (Join-Path $proto $f) -Destination $to
    }
    Invoke-Fetch $proto
    New-Item -ItemType Directory -Force (Join-Path $stage 'reference') | Out-Null
    foreach ($r in 'pokefirered', 'pokemon-showdown') {
        New-Item -ItemType Junction -Path (Join-Path $stage "reference\$r") -Target (Join-Path $proto "reference\$r") | Out-Null
    }
    New-Item -ItemType Directory -Force (Join-Path $stage 'data') | Out-Null
    Invoke-Make $stage -Fetched
    $new = "$out.new"
    if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force }
    New-Item -ItemType Directory -Force $new | Out-Null
    Copy-Item -LiteralPath (Join-Path $stage 'data') -Destination (Join-Path $new 'data') -Recurse
    $files = @(Get-ChildItem -LiteralPath "$new\data" -Recurse -File)
    $rows = foreach ($f in $files) { [ordered]@{ file = $f.FullName.Substring("$new\data\".Length); bytes = $f.Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLower() } }
    [ordered]@{ inputsHash = $h; made = (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'); fileCount = $files.Count; inputs = $tracked.Count; files = @($rows) } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$new\manifest.json" -Encoding ascii
    Rename-Item -LiteralPath $new -NewName $h
    Remove-Work $work
} finally {
    Remove-Item -LiteralPath $lock -Recurse -Force -ErrorAction SilentlyContinue
}
"FR3D_GAME_DATA=$out\data"
