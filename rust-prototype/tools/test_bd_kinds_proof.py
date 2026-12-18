"""D-1166 P4: the BD kinds proof plays many kinds in one game (tools/bd-kinds-proof.ps1 -PerGame) and keeps its report.

A fake runner stands for run-smoke.ps1 (the script's -Runner): it writes the result file a game would and throws as run-smoke does when a kind fails.
No game is started."""
import json
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.environ.get('BD_KINDS_SCRIPT') or os.path.join(HERE, 'bd-kinds-proof.ps1')
POWERSHELL = shutil.which('powershell') or shutil.which('pwsh')

FAKE = r'''
param([string]$Mode, [string]$Exe, [string[]]$Arguments, [string]$Assets, [string]$Name, [switch]$Quick)
$plan = Get-Content -LiteralPath $env:FAKE_PLAN -Raw | ConvertFrom-Json
$i = [array]::IndexOf($Arguments, '--battle-looks-foe')
$foe = $Arguments[$i + 1]
Add-Content -LiteralPath $env:FAKE_LOG -Value $foe
$keys = $foe.Split(',')
$dir = Join-Path $env:FAKE_DIR $Name
New-Item -ItemType Directory -Force $dir | Out-Null
$res = @(); $died = $false
foreach ($k in $keys) {
    if (@($plan.die_always) -contains $k.ToLower()) { $died = $true; break }
    if ($plan.die_at -and $k -ieq $plan.die_at -and $keys.Count -gt 1) { $died = $true; break }
    $bad = @($plan.fail) -contains $k.ToLower()
    $res += [pscustomobject]@{ key = $k; dex = 0; pass = (-not $bad); note = "note $k"; reasons = $(if ($bad) { @("${k}: broken") } else { @() }) }
}
$anyBad = @($res | Where-Object { -not $_.pass }).Count -gt 0
$json = [pscustomobject]@{ passed = ((-not $died) -and (-not $anyBad)); kind_proof = [pscustomobject]@{ results = $res } }
$file = Join-Path $dir 'battle-looks-smoke-result.json'
if ($res.Count) { $json | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $file }
if ($res.Count) { Set-Content -LiteralPath (Join-Path $dir ('kind-' + $keys[0] + '.png')) 'x' }
if ($json.passed) { $json | Add-Member -NotePropertyName result_file -NotePropertyValue $file; return $json }
throw "battle-looks-smoke failed: exit code 1; the result says it did not pass [free commit at its end: 9 GB] (kept: *.failed-20261218-1.* in $dir)"
'''


@unittest.skipUnless(POWERSHELL, 'no PowerShell')
class KindsProof(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='kindsproof')
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        models = os.path.join(self.tmp, 'install', 'assets', 'models')
        os.makedirs(models)
        self.entries = [{'key': k, 'dex': d, 'bd_key': k} for d, k in ((152, 'chikorita'), (153, 'bayleef'), (154, 'meganium'))]
        with open(os.path.join(models, 'slice-models.json'), 'w', encoding='utf8') as f:
            json.dump(self.entries, f)
        self.fake = os.path.join(self.tmp, 'fake-run-smoke.ps1')
        with open(self.fake, 'w', encoding='ascii') as f:
            f.write(FAKE)

    def run_proof(self, plan, per_game, kinds=3):
        plan_file = os.path.join(self.tmp, 'plan.json')
        with open(plan_file, 'w') as f:
            json.dump(plan, f)
        log = os.path.join(self.tmp, 'calls.txt')
        open(log, 'w').close()
        report = os.path.join(self.tmp, 'report.txt')
        env = dict(os.environ, FAKE_PLAN=plan_file, FAKE_LOG=log, FAKE_DIR=os.path.join(self.tmp, 'runs'), FR3D_PC_LOCK=os.path.join(self.tmp, 'lock'))
        only = ','.join(e['key'] for e in self.entries[:kinds])
        cmd = [POWERSHELL, '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', SCRIPT, '-Install', os.path.join(self.tmp, 'install'), '-Exe', 'x.exe',
               '-Only', only, '-Report', report, '-PerGame', str(per_game), '-Runner', self.fake]
        p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=300)
        with open(log) as f:
            calls = [l.strip() for l in f if l.strip()]
        lines = open(report, encoding='utf-8-sig').read().splitlines() if os.path.exists(report) else []
        return p, calls, lines

    def test_a_failing_kind_and_a_passing_one_make_two_report_lines(self):
        p, calls, lines = self.run_proof({'fail': ['bayleef']}, 20, kinds=2)
        self.assertEqual(calls, ['CHIKORITA,BAYLEEF'], p.stderr)
        self.assertIn('PASS 152 chikorita: note CHIKORITA', lines)
        self.assertIn('FAIL 153 bayleef: BAYLEEF: broken', lines)
        self.assertIn('kinds: 1 passed, 1 failed of 2', lines)
        self.assertEqual(p.returncode, 1)

    def test_a_game_that_dies_leaves_the_rest_to_run_alone(self):
        p, calls, lines = self.run_proof({'die_at': 'bayleef'}, 20)
        self.assertEqual(calls, ['CHIKORITA,BAYLEEF,MEGANIUM', 'BAYLEEF', 'MEGANIUM'], p.stderr)
        self.assertIn('kinds: 3 passed, 0 failed of 3', lines)
        self.assertEqual(p.returncode, 0)

    def test_a_kind_that_dies_alone_is_named_and_hides_no_other(self):
        p, calls, lines = self.run_proof({'die_always': ['bayleef']}, 20)
        self.assertEqual(calls, ['CHIKORITA,BAYLEEF,MEGANIUM', 'BAYLEEF', 'MEGANIUM'], p.stderr)
        fail = [l for l in lines if l.startswith('FAIL 153 bayleef: no result (the game ended in kind CHIKORITA)')]
        self.assertEqual(len(fail), 1, lines)
        self.assertIn('PASS 154 meganium: note MEGANIUM', lines)
        self.assertIn('kinds: 2 passed, 1 failed of 3', lines)
        self.assertEqual(p.returncode, 1)

    def test_one_kind_a_game_is_todays_call(self):
        p, calls, lines = self.run_proof({}, 1, kinds=2)
        self.assertEqual(calls, ['CHIKORITA', 'BAYLEEF'], p.stderr)
        self.assertIn('kinds: 2 passed, 0 failed of 2', lines)
        self.assertEqual(p.returncode, 0)

    def test_batches_split_the_kinds(self):
        p, calls, lines = self.run_proof({}, 2)
        self.assertEqual(calls, ['CHIKORITA,BAYLEEF', 'MEGANIUM'], p.stderr)


if __name__ == '__main__':
    unittest.main()
