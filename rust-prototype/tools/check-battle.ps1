# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$exe=Join-Path $root 'output/FireRed Native 3D Prototype.exe'
$captures=Join-Path $root 'captures'
New-Item -ItemType Directory -Force $captures | Out-Null
# run-smoke.ps1 fails a smoke unless this run of this build wrote a passing result.
$run=Join-Path $PSScriptRoot 'run-smoke.ps1'
# A build with uncommitted changes counts only for the quick gate: its runs go to runs-quick.
$q = @{}; if (git -C $root status --porcelain -- src shaders app app-base build.rs Cargo.toml Cargo.lock) { $q.Quick = $true }
# The captures below start this build's program hidden. Windows turns Auto HDR on for a new copy of a game at its first picture,
# which switches a sleeping display on: off for this copy's path first (never an installed game's).
$null = & $run -Mode check -AutoHdrOffFor $exe
foreach ($mode in @('smoke','diagonal-smoke','free-smoke','battle-smoke')) {
    & $run -Mode $mode -Exe $exe -Log (Join-Path $captures "$mode-battle-build") @q | Out-Null
}
foreach ($view in @('battle','battle-turns','battle-win','battle-loss','settings')) {
    $path=Join-Path $captures "battle-build-$view.png"
    $argsList=@('--capture',('"'+$path+'"'),"--$view")
    $process=Start-Process -FilePath $exe -ArgumentList $argsList -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput (Join-Path $captures "$view-battle-build.log") -RedirectStandardError (Join-Path $captures "$view-battle-build-errors.log")
    if ($process.ExitCode -or !(Test-Path $path)) {throw "Capture failed: $view"}
}
Write-Output 'Four native input replays passed; five fresh battle/settings captures produced. Audio forced silent.'
