# Which build is this game file? Only the game says: build.rs puts the stamp into the exe (FR3D_COMMIT) and
# src/smoke_report.rs keeps it in the file as one text, FR3D-BUILD-STAMP[<stamp>]. This reads that text out of the
# file, without starting the game (no window, no process). No script works a stamp out of a worktree, takes one as
# an argument or compares one with another after a run: a build is what its own exe says it is.
# Dot-sourced by run-smoke.ps1 and playtest.ps1. ASCII only: Windows PowerShell 5.1 reads scripts as cp1252.

# The stamp of a game exe, or '' when the file holds none (a build from before the stamp).
function Get-ExeStamp([string]$Path) {
    if (-not $Path -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Get-ExeStamp: no such file: $Path" }
    $enc = [Text.Encoding]::GetEncoding(28591)
    $rx = [regex]'FR3D-BUILD-STAMP\[([0-9A-Za-z._-]{1,120})\]'
    $fs = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    try {
        $buf = New-Object byte[] (8MB)
        $carry = ''
        while (($n = $fs.Read($buf, 0, $buf.Length)) -gt 0) {
            $text = $carry + $enc.GetString($buf, 0, $n)
            $m = $rx.Match($text)
            if ($m.Success) { return $m.Groups[1].Value }
            # A text cut by the chunk's end is finished by the next chunk.
            $carry = $text.Substring([Math]::Max(0, $text.Length - 160))
        }
    } finally { $fs.Dispose() }
    return ''
}

# The name of a build's run folder: the first 12 characters of its stamp, then the changes hash of a dirty one.
function Get-StampFolder([string]$Stamp) {
    $name = $Stamp.Substring(0, [Math]::Min(12, $Stamp.Length))
    if ($Stamp -match '-dirty-(\w+)$') { $name += '-' + $Matches[1] }
    return $name
}
