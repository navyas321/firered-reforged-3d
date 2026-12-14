# What run-smoke.ps1 does with the run folders of earlier builds, and where a FAILED run's evidence goes (row failed-run-files-kept-across-builds).
# runs/<build> holds one folder per build and a run of another build removes the earlier ones; the 12-10 run that grew to 30 GB and lost its
# graphics device lost its errors log that way. A failed run's files are therefore copied, as they are, to runs-failed/<build>-<stamp>[-<name>]
# beside runs/, which nothing here removes (clean.py owns removal; no size or age rule here). Dot-sourced by run-smoke.ps1 and by
# test-run-smoke.ps1. ASCII only.

# Removes every folder of $Runs except the one of the build being run. A link inside one is removed as a link (rmdir does not go into the
# folder it points to). A folder still there after rmdir (a file in use: rmdir says so and still exits 0) stays for the next run and is named in a
# warning with rmdir's own words; it never fails a run. A missing $Runs has nothing to remove.
function Remove-EarlierBuilds {
    [CmdletBinding()] param([string]$Runs, [string]$Keep)
    if (-not (Test-Path -LiteralPath $Runs)) { return }
    foreach ($old in @(Get-ChildItem -LiteralPath $Runs -Directory | Where-Object { $_.Name -ne $Keep })) {
        $said = @(cmd /c "rmdir /s /q `"$($old.FullName)`" 2>&1")
        if (Test-Path -LiteralPath $old.FullName) { Write-Warning "the run folder of an earlier build stays ($($old.FullName)): $($said -join ' ')" }
    }
    $global:LASTEXITCODE = 0   # the script's own exit code is not rmdir's: a folder that stayed is the warning above, not a failed run
}

# Copies the files of a failed run into <KeepRoot>\<Build>-<Stamp>[-<Name>] and returns that folder; a file that does not exist is named in a warning.
function Save-FailedRun {
    [CmdletBinding()] param([string[]]$Files, [string]$KeepRoot, [string]$Build, [string]$Stamp, [string]$Name)
    $dest = Join-Path $KeepRoot ($Build + '-' + $Stamp + $(if ($Name) { '-' + ($Name -replace '[^\w-]+', '_') } else { '' }))
    New-Item -ItemType Directory $dest | Out-Null   # no -Force: a folder of the same name (two runs of one build in one second) is an error, named by PowerShell, and nothing is overwritten
    foreach ($f in @($Files | Where-Object { $_ })) {
        if (Test-Path -LiteralPath $f) { Copy-Item -Force -LiteralPath $f -Destination (Join-Path $dest (Split-Path $f -Leaf)) }
        else { Write-Warning "failed run: $f does not exist, so it is not kept in $dest" }
    }
    return $dest
}
