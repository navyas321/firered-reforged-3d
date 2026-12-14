# The tested Setup of a commit's source tree (owner 12-14: a tag must not build the game again).
#
# A release candidate is a run of build.yml started by hand on the branch release/<VERSION>: it builds the Setup stamped with
# the release version itself and publishes nothing. The candidate is what gets tested. When the release tag is pushed (on the
# commit main gets, whose source tree is the candidate's), the tag run asks this script for the newest successful candidate run
# whose head commit has the same tree, downloads that run's Setup file into -Out, and publishes those bytes.
#
#   ./find-tested-setup.ps1 -Repo owner/name -Sha <commit> -Version X.Y.Z [-Out dist]
# Prints "run=<id>" (and the file in -Out) when found, "run=" when no candidate of that tree exists.
# Needs gh with a token that may read Actions (GH_TOKEN).
param(
    [Parameter(Mandatory)] [string] $Repo,
    [Parameter(Mandatory)] [string] $Sha,
    [Parameter(Mandatory)] [string] $Version,
    [string] $Out = ''
)
$ErrorActionPreference = 'Stop'
# JSON is parsed here, not with gh's --jq: Windows PowerShell 5.1 strips the quotes inside a --jq argument.
function Get-Tree([string] $commit) {
    $json = gh api "repos/$Repo/git/commits/$commit"
    if ($LASTEXITCODE) { throw "gh api could not read commit $commit (give the full SHA)" }
    ($json | ConvertFrom-Json).tree.sha
}
$tree = Get-Tree $Sha
$json = gh api "repos/$Repo/actions/workflows/build.yml/runs?event=workflow_dispatch&branch=release/$Version&status=success&per_page=30"
if ($LASTEXITCODE) { throw 'gh api could not list the build runs' }
foreach ($run in ($json | ConvertFrom-Json).workflow_runs) {
    $id, $head = $run.id, $run.head_sha
    if ((Get-Tree $head) -ne $tree) { continue }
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
