# One verdict line per tool (audit W1): the last line a tool prints, `VERDICT <tool>: PASS|FAIL - <what ran>[ - first failure: <line>]`, so a builder
# that runs a long job in the background reads one line, not the log. Dot-source it: . (Join-Path $PSScriptRoot 'verdict.ps1')
function Get-VerdictLine([string]$Tool, [bool]$Failed, [string]$What, [string]$First) {
    $word = if ($Failed) { 'FAIL' } else { 'PASS' }
    $line = "VERDICT ${Tool}: $word - $What"
    if ($Failed -and $First) { $line += ' - first failure: ' + (($First -replace '\s+', ' ').Trim()) }
    if ($line.Length -gt 400) { $line = $line.Substring(0, 400) + '...' }
    $line
}
