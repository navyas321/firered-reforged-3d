# Which letsgo_field.wgsl a run puts beside the game (row picture-run-uses-the-exes-own-shaders). The game reads that one file at run
# time (src/letsgo_material.rs: assets/shaders/letsgo_field.wgsl); the uniform it describes is built by the exe, so the two must come from
# the same commit. On 12-10 a line exe ran with the shader of the worktree whose tools started it (#984's, one vec4 longer): about 28,000
# wgpu validation errors, a memory climb to 30 GB and a lost device. Dot-sourced by run-smoke.ps1 and test-run-smoke.ps1. ASCII only.
#
# Resolve-RunShader returns the file to copy, or throws by name BEFORE the game starts:
#  1. the exe's own file beside it (<exe folder>\shaders\letsgo_field.wgsl: fetch-ci-exe.ps1 puts it there) when there is one;
#  2. else an exe built from this tree's working state (a -dirty- stamp, or unstamped): this tree's file;
#  3. else the exe's commit (its stamp): this tree's file must be the same text as that commit's, read with git; when it is not, or the
#     commit cannot be read, the run stops and says so.
function Resolve-RunShader([string]$Exe, [string]$Commit, [string]$Root) {
    $own = Join-Path (Split-Path $Exe -Parent) 'shaders\letsgo_field.wgsl'
    if (Test-Path -LiteralPath $own) { return $own }
    $tree = Join-Path $Root 'shaders\letsgo_field.wgsl'
    if ($Commit -match '-dirty-' -or $Commit -eq 'unstamped') { return $tree }
    # (Windows PowerShell 5.1 turns a native command's stderr into a terminating error under 'Stop': a failed git read is ours to name.)
    $was = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $theirs = & git -C $Root show "${Commit}:./shaders/letsgo_field.wgsl" 2>$null; $code = $LASTEXITCODE } finally { $ErrorActionPreference = $was }
    # a failed read is answered here (the throw below); it must not leave git's exit code as the caller's (a script ends with the last native exit code)
    $global:LASTEXITCODE = 0
    if ($code -ne 0) {
        throw "the exe $Exe is of commit $Commit and has no shaders folder beside it, and that commit's letsgo_field.wgsl cannot be read from this repository: fetch it again with orch-tools\fetch-ci-exe.ps1 (it brings the exe's own shader)"
    }
    $mine = (Get-Content -Raw -LiteralPath $tree) -replace "`r`n", "`n"
    $want = ($theirs -join "`n") -replace "`r`n", "`n"
    if ($mine.TrimEnd() -ne $want.TrimEnd()) {
        throw "the shader of this tree ($tree) is not the one the exe $Exe was built with (commit $Commit): the game would draw with a uniform of another size; run it from a tree at that commit, or from a folder fetch-ci-exe.ps1 made (its shaders folder is used)"
    }
    return $tree
}
