$ErrorActionPreference = 'Stop'
# BL-3039 (D-148, D-231, D-233): Modern's numbers come from Pokemon Showdown's base data (MIT) at one pinned commit,
# an approved source; only the files the importer reads are checked out (import_modern.py's PINNED: the base data
# and, since MA-1, Let's Go's and Brilliant Diamond's learn lists and the rule sets their moves inherit through), and
# import_modern.py checks each one's SHA-256 before it reads it.
$root = Split-Path $PSScriptRoot -Parent
$reference = Join-Path $root 'reference/pokemon-showdown'
$revision = '51d66c4096cbc62343fd76d075810e5bf269a8d1'
if (!(Test-Path $reference)) {
    git clone --filter=blob:none --no-checkout https://github.com/smogon/pokemon-showdown.git $reference
    if ($LASTEXITCODE) { throw 'Showdown clone failed' }
}
git -C $reference sparse-checkout set --no-cone /data/moves.ts /data/pokedex.ts /data/typechart.ts /data/mods/gen7letsgo/learnsets.ts /data/mods/gen7letsgo/moves.ts /data/mods/gen8bdsp/learnsets.ts /data/mods/gen8bdsp/moves.ts /data/mods/gen8/moves.ts /data/mods/gen7/moves.ts
if ($LASTEXITCODE) { throw 'Showdown sparse checkout failed' }
git -C $reference checkout --detach $revision
if ($LASTEXITCODE) { throw 'Pinned Showdown checkout failed' }
