# The tested Setup of a commit's source tree (owner 12-14: a tag must not build the game again).
#
# A release candidate is a run of build.yml started by hand on the branch release/<VERSION>: it builds the Setup stamped with
# the release version itself and publishes nothing. The candidate is what gets tested. When the release tag is pushed (on the
# commit main gets), the tag run asks this script for the newest successful candidate run whose head commit differs from the tag's
# commit only in files that never go into Setup ($NeverInSetup below), downloads that run's Setup file into -Out, and publishes
# those bytes. (The README, its pictures and the support page go onto main by hand at any time: owner 12-22.)
#
#   ./find-tested-setup.ps1 -Repo owner/name -Sha <commit> -Version X.Y.Z [-Out dist]
# Prints "run=<id>" (and the file in -Out) when found, "run=" when no candidate of those files exists.
# Needs gh with a token that may read Actions (GH_TOKEN).
param(
    [Parameter(Mandatory)] [string] $Repo,
    [Parameter(Mandatory)] [string] $Sha,
    [Parameter(Mandatory)] [string] $Version,
    [string] $Out = ''
)
$ErrorActionPreference = 'Stop'
# Paths that the Setup build never reads or packs (installer/make_payload.py, the build scripts): the pages a person reads on
# GitHub. The programs' tests read the README, no program does. A path not named here counts as going into Setup.
$NeverInSetup = '^(docs/.*|README\.md|SUPPORT\.md|\.github/release/NOTES(-NEXT)?\.md|\.github/ISSUE_TEMPLATE/.*)$'
# JSON is parsed here, not with gh's --jq: Windows PowerShell 5.1 strips the quotes inside a --jq argument.
function Get-Tree([string] $commit) {
    $json = gh api "repos/$Repo/git/commits/$commit"
    if ($LASTEXITCODE) { throw "gh api could not read commit $commit (give the full SHA)" }
    ($json | ConvertFrom-Json).tree.sha
}
# The files of a commit's tree that can go into Setup, one "path mode sha" each, sorted.
function Get-Packed([string] $tree) {
    $json = gh api "repos/$Repo/git/trees/$($tree)?recursive=1"
    if ($LASTEXITCODE) { throw "gh api could not read tree $tree" }
    $read = $json | ConvertFrom-Json
    if ($read.truncated) { throw "tree $tree is too large to read whole" }
    ($read.tree | Where-Object { $_.type -ne 'tree' -and $_.path -cnotmatch $NeverInSetup } |
        ForEach-Object { "$($_.path) $($_.mode) $($_.sha)" } | Sort-Object -CaseSensitive) -join "`n"
}
$tree = Get-Tree $Sha
$packed = $null
$json = gh api "repos/$Repo/actions/workflows/build.yml/runs?event=workflow_dispatch&branch=release/$Version&status=success&per_page=30"
if ($LASTEXITCODE) { throw 'gh api could not list the build runs' }
foreach ($run in ($json | ConvertFrom-Json).workflow_runs) {
    $id, $head = $run.id, $run.head_sha
    $other = Get-Tree $head
    if ($other -ne $tree) {
        if ($null -eq $packed) { $packed = Get-Packed $tree }
        if ((Get-Packed $other) -cne $packed) { continue }
    }
    if ($Out) {
        New-Item -ItemType Directory -Force $Out | Out-Null
        gh run download $id --repo $Repo --name FireRed-Reforged-3D-Setup --dir $Out
        if ($LASTEXITCODE) { throw "gh run download $id failed (its artifact may have expired)" }
    }
    "run=$id"
    "head=$head"
    exit 0
}
"run="
