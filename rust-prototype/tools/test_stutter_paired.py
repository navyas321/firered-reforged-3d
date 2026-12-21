# Proves tools/stutter_paired.py (check C13's paired rule, D-824) on run folders written in the stutter smoke's own formats: the
# frame log's and the render log's column names are read from src/stutter_smoke.rs (the lines that write them), so a renamed or
# moved column in the game fails here. Each rule is broken on its own and named; the same walk at or below the base passes.
# usage: python -I tools/test_stutter_paired.py   (CI; exit 1 on any wrong)
import json
import os
import re
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stutter_paired  # noqa: E402

SRC = open(os.path.join(HERE, '..', 'src', 'stutter_smoke.rs'), encoding='utf-8').read()
FRAMES_HEADER = re.search(r'let mut csv = String::from\("(t_s,ms,[^"\\]*)\\n"\)', SRC).group(1).split(',')
RENDER_SETS = re.findall(r'"([a-z_]+)"', re.search(r'const RENDER_SETS: \[&str; \d+\] = \[([^\]]*)\]', SRC).group(1))
RENDER_HEADER = ['t_s', 'gap_ms'] + RENDER_SETS + ['total_ms']
WALK = [('pallet', 'route1'), ('route1', 'pallet'), ('viridian', 'viridian_center'), ('viridian_center', 'viridian')]
wrong = []


def check(ok, said):
    print(('ok: ' if ok else 'WRONG: ') + said)
    if not ok:
        wrong.append(said)


def write_run(folder, slowest, avg, render_totals, dark_runs, walked=True, walk=WALK, bike=()):
    """A run folder as the stutter smoke writes it: the result, the frame log (dark runs of the given lengths in seconds, 0.1 s a
    frame) and the render log (one frame per total)."""
    os.makedirs(folder)
    crossings = [{'label': '%s->%s' % w, 'from': w[0], 'to': w[1], 'slowest_ms': ms} for w, ms in zip(walk, slowest)]
    crossings += [{'label': label, 'from': a, 'to': b, 'slowest_ms': ms} for label, a, b, ms in bike]
    result = {'passed': False, 'average_ms': avg, 'crossings': crossings,
              'checks': [{'check': 'the whole route was walked', 'passed': walked, 'detail': ''}]}
    json.dump(result, open(os.path.join(folder, 'stutter-smoke-result.json'), 'w', encoding='utf-8'))
    rows, t = [], 0.0
    for run in dark_runs:
        for dark in [0] + [1] * int(round(run / 0.1)) + [0]:
            row = {k: '0' for k in FRAMES_HEADER}
            row.update({'t_s': '%.4f' % t, 'ms': '8.0', 'map': 'pallet', 'dark': str(dark)})
            rows.append(row)
            t += 0.1
    with open(os.path.join(folder, 'stutter-frames.csv'), 'w', encoding='utf-8') as f:
        f.write(','.join(FRAMES_HEADER) + '\n')
        for row in rows:
            f.write(','.join(row[k] for k in FRAMES_HEADER) + '\n')
    with open(os.path.join(folder, 'stutter-render.csv'), 'w', encoding='utf-8') as f:
        f.write(','.join(RENDER_HEADER) + '\n')
        for i, total in enumerate(render_totals):
            row = {k: '0.000' for k in RENDER_HEADER}
            row.update({'t_s': '%.4f' % (i * 0.1), 'total_ms': '%.3f' % total})
            f.write(','.join(row[k] for k in RENDER_HEADER) + '\n')


def verdict(base_args, after_args):
    top = tempfile.mkdtemp(prefix='fr3d-stutter-paired-')
    try:
        write_run(os.path.join(top, 'base'), **base_args)
        write_run(os.path.join(top, 'after'), **after_args)
        return stutter_paired.compare(stutter_paired.read_run(os.path.join(top, 'base')), stutter_paired.read_run(os.path.join(top, 'after')))
    finally:
        shutil.rmtree(top)


check(len(FRAMES_HEADER) > 5 and 'dark' in FRAMES_HEADER and 't_s' in FRAMES_HEADER, 'the frame log columns are read from stutter_smoke.rs (%d)' % len(FRAMES_HEADER))
check('assets' in RENDER_SETS and len(RENDER_SETS) == 13, 'the render log sets are read from stutter_smoke.rs (%s)' % ','.join(RENDER_SETS))
base = dict(slowest=[60.0, 40.0, 30.0, 90.0], avg=8.0, render_totals=[10.0, 250.0, 12.0], dark_runs=[0.5, 0.3])
ok, lines, failed = verdict(base, dict(base))
check(ok and not failed, 'the same walk with the same numbers passes (at or below on all four)')
ok, _, failed = verdict(base, dict(base, slowest=[55.0, 30.0, 20.0, 80.0], avg=7.5, render_totals=[10.0, 12.0], dark_runs=[0.2]))
check(ok, 'a walk below the base on every rule passes')
ok, _, failed = verdict(base, dict(base, slowest=[60.0, 40.0, 30.0, 90.5]))
check(not ok and failed == ['slowest crossing'], 'a slowest crossing above the base fails by name (%s)' % failed)
ok, _, failed = verdict(base, dict(base, render_totals=[10.0, 250.0, 201.0]))
check(not ok and failed == ['render frames over 200 ms'], 'one more render frame over 200 ms fails by name (%s)' % failed)
ok, _, failed = verdict(base, dict(base, dark_runs=[0.6, 0.3]))
check(not ok and failed == ['darkest way through'], 'a longer dark way through a door fails by name (%s)' % failed)
ok, _, failed = verdict(base, dict(base, avg=8.01))
check(not ok and failed == ['average frame'], 'an average frame above the base fails by name (%s)' % failed)
ok, _, failed = verdict(base, dict(base, walked=False))
check(not ok and failed == ['the after did not walk its whole route'], 'an after that did not walk the whole route fails by name (%s)' % failed)
ok, _, failed = verdict(base, dict(base, walk=[WALK[1], WALK[0], WALK[2], WALK[3]]))
check(not ok and failed == ['the two runs did not cross the same borders in the same order'], 'a different walk is not compared (%s)' % failed)
ok, lines, _ = verdict(base, dict(base, dark_runs=[]))
check(ok and any(l.startswith('darkest way through: after 0.00s, base 0.50s') for l in lines), 'an after with no dark frame at all has no darkness to compare above the base')
# The bicycle crossings (C13 gap, 12-21): the base's old script cannot make them, so they are not paired; each is told for the after alone.
BIKE = [('route17->route18 bicycle #1', 'route17', 'route18', 90.0), ('route1->viridian bicycle #1', 'route1', 'viridian', 120.0)]
ok, lines, failed = verdict(base, dict(base, bike=BIKE))
check(ok and not failed, 'bicycle crossings the base cannot make are not a different walk, and under 200 ms they pass (%s)' % failed)
check(sum(1 for l in lines if l.startswith('bicycle crossing')) == 2 and any('route17->route18 bicycle #1 (route17>route18): after 90.0 ms, limit 200.0 ms' in l for l in lines), 'the verdict prints each bicycle crossing with its limit')
ok, _, failed = verdict(base, dict(base, bike=[BIKE[0], ('route1->viridian bicycle #1', 'route1', 'viridian', 200.5)]))
check(not ok and failed == ['bicycle crossing route1->viridian bicycle #1'], 'a bicycle crossing over the 200 ms limit fails by name (%s)' % failed)
ok, _, failed = verdict(dict(base, bike=BIKE), dict(base, bike=[BIKE[0], ('route1->viridian bicycle #1', 'route1', 'viridian', 121.0)]))
check(not ok and failed == ['bicycle crossing route1->viridian bicycle #1'], 'where the base has the same bicycle crossing the after must be at or below it (%s)' % failed)
ok, _, failed = verdict(base, dict(base, bike=BIKE, walked=False))
check(not ok and failed == ['the after did not walk its whole route'], 'a bicycle walk that did not finish is told as an unfinished route (%s)' % failed)
if wrong:
    print('%d wrong' % len(wrong))
    sys.exit(1)
print('all right')
