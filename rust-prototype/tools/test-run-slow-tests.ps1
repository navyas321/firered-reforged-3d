# Proves tools/run-slow-tests.ps1 puts a failing test's whole cargo output in the log, so a rustc error block is never cut off (#705: three
# E0597 were lost past the last 25 lines), and prints one compile failure in full only once. No compiler: a stand-in cargo plays the runs.
# A script that has no -Preflight says so (the line's hand-in check, M1): a script without [CmdletBinding()] takes an unknown switch into $args and would run the whole job.
if ($args -contains '-Preflight') { Write-Host "FAIL: $($MyInvocation.MyCommand.Name) has no -Preflight: hand it in with -NoPreflight '<reason>'"; exit 3 }
$ErrorActionPreference = 'Stop'
$top = Join-Path ([IO.Path]::GetTempPath()) ("fr3d-slow-tests-test-" + $PID)
$wrong = @()
function Check([bool]$Ok, [string]$Said) { if (-not $Ok) { $script:wrong += $Said; Write-Output "WRONG: $Said" } else { Write-Output "ok: $Said" } }
try {
    New-Item -ItemType Directory -Force -Path $top | Out-Null
    # The stand-in: a test whose name starts "broken" fails to compile with two E0597 blocks followed by 40 more lines (as rustc's
    # warnings and cargo's own lines follow them), "other" fails to compile with a different error, "panics" compiles and fails with its
    # own panic (each ending, as cargo does, with the same "error: test failed" line), every other test passes.
    $cargo = Join-Path $top 'cargo.ps1'
    Set-Content -LiteralPath $cargo -Encoding ascii -Value @'
$name = $args[([array]::IndexOf($args, '--exact')) + 1]
if ($name -like 'broken*') {
    'error[E0597]: `held` does not live long enough'
    '  --> src/battle.rs:120:9'
    '    |'
    '120 |         &held'
    '    |         ^^^^^ borrowed value does not live long enough'
    'error[E0597]: `team` does not live long enough'
    '  --> src/battle.rs:131:13'
    1..40 | ForEach-Object { "warning: unused variable: ``x$_``" }
    'error: could not compile `firered-native-prototype` (bin "firered-native-prototype" test) due to 2 previous errors'
    exit 101
}
if ($name -like 'other*') {
    'error[E0308]: mismatched types'
    '  --> src/field.rs:7:5'
    1..40 | ForEach-Object { "warning: unused import: ``y$_``" }
    'error: could not compile `firered-native-prototype` (bin "firered-native-prototype" test) due to 1 previous error'
    exit 101
}
if ($name -like 'panics*') {
    'running 1 test'
    "thread '$name' panicked at src/battle.rs:9:5:"
    "the panic of $name"
    1..30 | ForEach-Object { "printed by $name, line $_" }
    "test $name ... FAILED"
    'test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out'
    'error: test failed, to rerun pass `--bin firered-native-prototype`'
    exit 101
}
"running 1 test"
"test $name ... ok"
"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
exit 0
'@
    $list = Join-Path $top 'slow-tests.txt'
    Set-Content -LiteralPath $list -Encoding ascii -Value @('# a comment', 'bin broken_one', 'lib passes_one', 'bin broken_two', 'bin other_one', 'bin panics_one', 'bin panics_two')
    $out = @(& (Join-Path $PSScriptRoot 'run-slow-tests.ps1') -List $list -Cargo $cargo | ForEach-Object { "$_" })
    $code = $LASTEXITCODE
    $text = $out -join "`n"
    Check ($code -eq 1) 'a failing list exits 1'
    $tail = @($out[([array]::IndexOf($out, 'FAILED:') + 1)..($out.Count - 1)])
    Check (($tail -join ',') -eq 'bin broken_one,bin broken_two,bin other_one,bin panics_one,bin panics_two') 'FAILED names the five failing tests and not the passing one'
    Check ($text.Contains("--- the whole cargo output of bin broken_one (48 lines, exit 101):")) 'the first compile failure is printed whole, with its line count and exit'
    Check ($text.Contains("  --> src/battle.rs:120:9`n    |`n120 |         &held`n    |         ^^^^^ borrowed value does not live long enough")) 'the first E0597 block is in the log, though 43 lines of its output follow it'
    Check (([regex]::Matches($text, [regex]::Escape('src/battle.rs:120:9'))).Count -eq 1) 'the same compile failure is printed in full once'
    Check ($text.Contains("(the same compile errors as 'bin broken_one' above, whose whole cargo output is printed there; its last 25 lines:)")) 'the second test with those errors names the test that printed them'
    Check ($text.Contains("--- the whole cargo output of bin other_one (43 lines, exit 101):") -and $text.Contains('  --> src/field.rs:7:5')) 'a different failure is printed whole too'
    Check ($text.Contains("--- the whole cargo output of bin panics_one (36 lines, exit 101):") -and $text.Contains("--- the whole cargo output of bin panics_two (36 lines, exit 101):")) 'two tests that compiled and failed are each printed whole, though both end with the same error line'
    Check ($text.Contains("the panic of panics_one") -and $text.Contains("the panic of panics_two") -and -not $text.Contains("the same compile errors as 'bin panics_one'")) 'the second panic is in the log, not pointed back to the first'
    Check ($text.Contains("test passes_one ... ok") -and -not $text.Contains('--- the whole cargo output of lib passes_one')) 'a passing test shows only its last lines'
} finally {
    Remove-Item -LiteralPath $top -Recurse -Force -ErrorAction SilentlyContinue
}
if ($wrong.Count) { Write-Output "$($wrong.Count) WRONG"; exit 1 }
Write-Output 'run-slow-tests: every check ok'
# The runner's own exit 1 above is in $LASTEXITCODE, which a pwsh step would take as this script's: say 0.
exit 0
