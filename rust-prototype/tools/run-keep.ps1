# What run-smoke.ps1 does with the run folders of earlier builds, and where a FAILED run's evidence goes (row failed-run-files-kept-across-builds).
# runs/<build> holds one folder per build and a run of another build removes the earlier ones; the 12-10 run that grew to 30 GB and lost its
# graphics device lost its errors log that way. A failed run's files are therefore copied, as they are, to runs-failed/<build>-<stamp>[-<name>]
# beside runs/, which nothing here removes (clean.py owns removal; no size or age rule here). Dot-sourced by run-smoke.ps1 and by
# test-run-smoke.ps1. ASCII only.

# Removes every folder of $Runs except the one of the build being run. A link inside one is removed as a link (rmdir does not go into the
# folder it points to); a folder still in use stays for the next run. It never fails a run.
function Remove-EarlierBuilds([string]$Runs, [string]$Keep) {
    foreach ($old in @(Get-ChildItem $Runs -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne $Keep })) {
        try { cmd /c "rmdir /s /q `"$($old.FullName)`" 2>nul" | Out-Null } catch {}
    }
    $global:LASTEXITCODE = 0
}

# Copies the files of a failed run (those that exist) into <KeepRoot>\<Build>-<Stamp>[-<Name>] and returns that folder.
function Save-FailedRun([string[]]$Files, [string]$KeepRoot, [string]$Build, [string]$Stamp, [string]$Name) {
    $dest = Join-Path $KeepRoot ($Build + '-' + $Stamp + $(if ($Name) { '-' + ($Name -replace '[^\w-]+', '_') } else { '' }))
    New-Item -ItemType Directory $dest | Out-Null   # no -Force: a folder of the same name (two runs of one build in one second) is an error, named by PowerShell, and nothing is overwritten
    foreach ($f in @($Files | Where-Object { $_ -and (Test-Path -LiteralPath $_) })) {
        Copy-Item -Force -LiteralPath $f -Destination (Join-Path $dest (Split-Path $f -Leaf))
    }
    return $dest
}
