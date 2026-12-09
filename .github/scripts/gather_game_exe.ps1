# The game exe a check built in release, gathered for the builders into ..\ci-exe (run from rust-prototype, after the release build):
# the exe, the MinGW DLLs it starts with, the data/*.json it was built from (made from the decomp, no ROM: what Setup ships beside
# the game) and its shader, in shaders/ as the tree has it. No assets folder: the game takes an assets folder beside its exe over any
# other, so one here would hide the assets a run is given. No imported pictures, models or music: a run goes through
# tools/run-smoke.ps1 -Exe, which puts the exe in its run folder with the assets it is given. ci-exe.json says which pull request,
# head and built commit (a pull request's check builds its merge with the base; the exe's own stamp names that commit).
# The DLLs and data come from where tools/build.ps1 takes them for the game's output folder.
# Called by build.yml (a push, a tag, a run by hand) and game-exe.yml (a pull request with the label game-exe). ASCII only.
param([Parameter(Mandatory = $true)][string]$Version, [string]$Pr = '', [Parameter(Mandatory = $true)][string]$HeadSha)
$ErrorActionPreference = 'Stop'
$dir = (New-Item -ItemType Directory -Force ../ci-exe).FullName
Copy-Item target/release/firered-native-prototype.exe $dir
foreach ($dll in 'libgcc_s_seh-1.dll', 'libstdc++-6.dll', 'libwinpthread-1.dll') { Copy-Item "C:/msys64/mingw64/bin/$dll" $dir }
New-Item -ItemType Directory -Force "$dir/data", "$dir/shaders" | Out-Null
Copy-Item data/*.json "$dir/data"
# The one shader the game reads (tools/build.ps1 copies the same file by name).
Copy-Item shaders/letsgo_field.wgsl "$dir/shaders"
# The files the game cannot start without (installer/make_payload.py checks the same).
foreach ($need in 'world.json', 'battle_all.json', 'intro.json', 'shops.json') { if (-not (Test-Path "$dir/data/$need")) { throw "the game exe's data lacks $need" } }
. ./tools/exe-stamp.ps1
$stamp = Get-ExeStamp "$dir/firered-native-prototype.exe"
# The checkout is the one commit this check builds (GITHUB_SHA), so a clean build's stamp is exactly it ('unknown', '-dirty-' or another commit is not).
if ($stamp -ne $env:GITHUB_SHA) { throw "the game exe's stamp is '$stamp', not the commit this check built ($env:GITHUB_SHA)" }
[ordered]@{ pr = "$Pr"; head_sha = $HeadSha; built_sha = $env:GITHUB_SHA; stamp = $stamp; run_id = $env:GITHUB_RUN_ID; version = $Version; profile = 'release' } |
    ConvertTo-Json | Set-Content -Encoding ascii "$dir/ci-exe.json"
Get-Content "$dir/ci-exe.json"
