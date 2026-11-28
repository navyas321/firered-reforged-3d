$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$reference=Join-Path $root 'reference/pokefirered'
$revision='037335f4c725d7c9aecdac87066f2002b4bd7e14'
if (!(Test-Path $reference)) {
    git clone --filter=blob:none --no-checkout https://github.com/pret/pokefirered.git $reference
    if ($LASTEXITCODE) {throw 'Reference clone failed'}
}
# The importers read 180 maps plus graphics, so check out the whole pinned tree (a sparse set went stale).
git -C $reference sparse-checkout disable
if ($LASTEXITCODE) {throw 'Sparse checkout disable failed'}
git -C $reference checkout --detach $revision
if ($LASTEXITCODE) {throw 'Pinned reference checkout failed'}
