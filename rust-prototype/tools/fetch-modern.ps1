# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
# BL-3039 (D-148, D-231, D-233): Modern's numbers come from Pokemon Showdown's base data (MIT) at one pinned commit,
# an approved source; only the files the importer reads are checked out (import_modern.py's PINNED: the base data
# and, since MA-1, Let's Go's and Brilliant Diamond's learn lists and the rule sets their moves inherit through), and
# import_modern.py checks each one's SHA-256 before it reads it.
$root = Split-Path $PSScriptRoot -Parent
$reference = Join-Path $root 'reference/pokemon-showdown'
$revision = '51d66c4096cbc62343fd76d075810e5bf269a8d1'
# A step that asks GitHub is asked again when it fails (a busy server, a dropped line), five times, 5 to 60 s between.
function Invoke-Again([scriptblock] $step, [string] $failed) {
    foreach ($wait in 5, 10, 20, 40, 60, 0) {
        & $step
        if (-not $LASTEXITCODE) { return }
        if ($wait -eq 0) { throw $failed }
        Write-Host "$failed (git exit $LASTEXITCODE); asking again in $wait s"
        Start-Sleep -Seconds $wait
    }
}
if (!(Test-Path $reference)) {
    Invoke-Again { git clone --filter=blob:none --no-checkout https://github.com/smogon/pokemon-showdown.git $reference } 'Showdown clone failed'
}
# The paths are read from import_modern.py's PINNED table (its 'data/...': 'sha256' lines), so the two cannot drift.
$pinned = @(Select-String -Path (Join-Path $PSScriptRoot 'import_modern.py') -Pattern "^\s*'(data/[^']+)':\s*'[0-9a-f]{64}'" |
    ForEach-Object { '/' + $_.Matches[0].Groups[1].Value })
if ($pinned.Count -lt 3) { throw "fetch-modern.ps1: found only $($pinned.Count) pinned paths in import_modern.py" }
# Showdown's own LICENSE (MIT) travels with Modern's tables in the game's licences (make_payload.py).
$pinned += '/LICENSE'
Invoke-Again { git -C $reference sparse-checkout set --no-cone @pinned } 'Showdown sparse checkout failed'
Invoke-Again { git -C $reference checkout -q --detach $revision } 'Pinned Showdown checkout failed'
