# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$reference=Join-Path $root 'reference/pokefirered'
$revision='037335f4c725d7c9aecdac87066f2002b4bd7e14'
# git writes progress and success messages ("Cloning into", "HEAD is now at") to stderr; under Stop PowerShell turns any stderr line of a native
# command into an error. Each git call runs with errors not stopping, and git's own exit code alone decides.
function Invoke-Git {
    $saved = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & git @args 2>&1 | ForEach-Object { Write-Output "$_" } } finally { $ErrorActionPreference = $saved }
    $script:gitExit = $LASTEXITCODE
}
# A step that asks GitHub is asked again when it fails (a busy server, a dropped line), five times, 5 to 60 s between.
function Invoke-GitAgain {
    foreach ($wait in 5, 10, 20, 40, 60, 0) {
        Invoke-Git @args
        if ($script:gitExit -eq 0 -or $wait -eq 0) { return }
        Write-Output "git failed (exit $script:gitExit); asking again in $wait s"
        Start-Sleep -Seconds $wait
    }
}
if (!(Test-Path $reference)) {
    Invoke-GitAgain clone --filter=blob:none --no-checkout https://github.com/pret/pokefirered.git $reference
    if ($script:gitExit -ne 0) {throw "Reference clone failed (git exit $script:gitExit)"}
}
# The importers read 180 maps plus graphics, so check out the whole pinned tree (a sparse set went stale).
Invoke-GitAgain -C $reference sparse-checkout disable
if ($script:gitExit -ne 0) {throw "Sparse checkout disable failed (git exit $script:gitExit)"}
Invoke-GitAgain -C $reference checkout --detach $revision
if ($script:gitExit -ne 0) {throw "Pinned reference checkout failed (git exit $script:gitExit)"}
