# Which letsgo_field.wgsl a run puts beside the game (row picture-run-uses-the-exes-own-shaders). The game reads that one file at run
# time (src/letsgo_material.rs: assets/shaders/letsgo_field.wgsl); the uniform it describes is built by the exe, so the two must come from
# the same commit. On 12-10 a line exe ran with the shader of the worktree whose tools started it (#984's, one vec4 longer): about 28,000
# wgpu validation errors, a memory climb to 30 GB and a lost device. Dot-sourced by run-smoke.ps1 and test-run-smoke.ps1. ASCII only.
#
# Resolve-RunShader returns the file to copy, or throws by name BEFORE the game starts (only when the commit's shader cannot be read):
#  1. the exe's own file beside it (<exe folder>\shaders\letsgo_field.wgsl: fetch-ci-exe.ps1 puts it there) when there is one;
#  2. else an exe built from this tree's working state (a -dirty- stamp, or unstamped): this tree's file;
#  3. else the exe's commit (its stamp): this tree's file when it is the same text as that commit's, read with git; when it is not, the
#     run uses that commit's own text (written to a file in the temp folder, named by the commit) and says so; when the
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
        # Owner 12-17: the run does not stop here any more. The commit's own text is already in hand: the run uses it (a file of its own in
        # the temp folder, named by the commit, so a build folder that is built again never keeps a stale shader beside its exe) and says so.
        $short = $Commit.Substring(0, [Math]::Min(12, $Commit.Length))
        $use = Join-Path ([IO.Path]::GetTempPath()) "fr3d-shader-$short-letsgo_field.wgsl"
        [IO.File]::WriteAllText($use, ($want.TrimEnd() + "`n"), (New-Object Text.UTF8Encoding($false)))
        Write-Host "shader: this tree's letsgo_field.wgsl is not the one of the exe's commit $short; the run uses that commit's own ($use)"
        return $use
    }
    return $tree
}
