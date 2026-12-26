# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$exe=Join-Path $root 'output/FireRed Native 3D Prototype.exe'
$captures=Join-Path $root 'captures'
New-Item -ItemType Directory -Force $captures | Out-Null
# run-smoke.ps1 runs each smoke in this build's own folder (runs/<build>) and fails it unless this run of
# this build wrote a passing result there; the checked results are copied here under their usual names.
$run=Join-Path $PSScriptRoot 'run-smoke.ps1'
# A build with uncommitted changes counts only for the quick gate: its runs go to runs-quick.
$q = @{}; if (git -C $root status --porcelain -- src shaders app app-base build.rs Cargo.toml Cargo.lock) { $q.Quick = $true }
# The captures below start this build's program hidden. Windows turns Auto HDR on for a new copy of a game at its first picture,
# which switches a sleeping display on: off for this copy's path first (never an installed game's).
$null = & $run -Mode check -AutoHdrOffFor $exe
Push-Location (Join-Path $root 'output')
try {
    $report=& $run -Mode smoke -Exe $exe -Log (Join-Path $captures 'smoke') @q
    Copy-Item $report.result_file smoke-result.json
    $diagonalReport=& $run -Mode diagonal-smoke -Exe $exe -Log (Join-Path $captures 'diagonal-smoke') @q
    Copy-Item $diagonalReport.result_file diagonal-smoke-result.json
    $freeReport=& $run -Mode free-smoke -Exe $exe -Log (Join-Path $captures 'free-smoke') @q
    if (!$freeReport.arbitrary_heading_verified -or !$freeReport.free_movement) {throw 'Free movement replay did not verify continuous controls'}
    Copy-Item $freeReport.result_file free-smoke-result.json
    foreach ($view in @('pallet','free','diagonal','route','home','orbit','dialogue','settings')) {
        $path=Join-Path $captures "$view.png"
        $argsList=@('--capture',('"'+$path+'"'))
        if ($view -eq 'free') {$argsList+='--free-view'}
        if ($view -eq 'diagonal') {$argsList+='--diagonal-view'}
        if ($view -eq 'route') {$argsList+='--route'}
        if ($view -eq 'home') {$argsList+='--interior'}
        if ($view -eq 'orbit') {$argsList+='--orbit'}
        if ($view -eq 'dialogue') {$argsList+='--dialogue'}
        if ($view -eq 'settings') {$argsList+='--settings'}
        $process=Start-Process -FilePath $exe -ArgumentList $argsList -WindowStyle Hidden -PassThru -Wait -RedirectStandardOutput (Join-Path $captures "$view.log") -RedirectStandardError (Join-Path $captures "$view-errors.log")
        if ($process.ExitCode -or !(Test-Path $path)) {throw "Capture failed: $view"}
    }
    Write-Output "Native replay passed ($($report.moves) moves, $($report.dialogues) dialogues). Diagonal replay passed ($($diagonalReport.moves) moves). Free movement replay passed ($($freeReport.moves) moves). Fresh captures in $captures"
} finally {Pop-Location}

