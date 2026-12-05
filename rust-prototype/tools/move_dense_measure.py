"""0.26.0 step O4 MEASURE (design MOVES-animation-overhaul.md MO-29, MO-35): the frame cost of dense particles at several counts, and the
default that follows. Run ON THE DEV PC with the build under test; NOT run by CI, never run on a build host.

    python tools/move_dense_measure.py <game exe> <out dir> [--counts 4,8,16,24,32] [--budget-ms 2]

For each count it runs  `<exe> --dense-smoke <out>/n<count> --dense-emitters <count>`  (the smoke of 0.11.0 L7: DENSE PARTICLES off for five
seconds, on with `count` emitters, off again), reads dense-smoke-result.json it writes next to the exe and prints, one row each: the count,
the mean, 95th-percentile and worst frame cost over the plain run, and whether the 8 ms rule (MO-29's hard ceiling) holds. The default is
the largest count whose 95th percentile stays within the budget (2 ms, MO-29) and whose worst frame stays within 8 ms; with none, dense
particles stay off by default (MO-35), which is the state today. It writes measure.json in <out dir>; it changes no setting of the game.
The look-wide table of MO-29 (every move's frame cost) is the hidden `--battle-looks-smoke` run's, which prints the worst twenty.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

HARD_MS = 8.0


def run(exe, out, count):
    exe = Path(exe).resolve()
    folder = out / f'n{count}'
    folder.mkdir(parents=True, exist_ok=True)
    result = exe.parent / 'dense-smoke-result.json'
    if result.exists():
        result.unlink()
    subprocess.run([str(exe), '--dense-smoke', str(folder), '--dense-emitters', str(count)], cwd=exe.parent, check=True, timeout=3600)
    if not result.exists():
        sys.exit(f'{count} emitters: the smoke wrote no dense-smoke-result.json')
    data = json.loads(result.read_text(encoding='utf-8'))
    (folder / 'dense-smoke-result.json').write_text(json.dumps(data, indent=1), encoding='utf-8')
    return data


def row_of(count, data):
    on, off = data.get('on') or {}, data.get('off') or {}
    return {
        'emitters': count,
        'mean_over_plain_ms': data.get('mean_over_plain_ms'),
        'p95_over_plain_ms': (on.get('p95_ms') or 0) - (off.get('p95_ms') or 0),
        'worst_over_plain_ms': data.get('worst_dense_over_plain_worst_ms'),
        'rule_holds': bool(data.get('rule_holds')),
        'usable': bool(data.get('usable')),
        'gpu': data.get('gpu'),
    }


def choose(rows, budget):
    """The largest count whose 95th percentile over the plain run is within `budget` and whose worst is within 8 ms; None for none."""
    ok = [r['emitters'] for r in rows if r['usable'] and r['rule_holds'] and r['p95_over_plain_ms'] <= budget and (r['worst_over_plain_ms'] or 0) <= HARD_MS]
    return max(ok) if ok else None


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('out')
    ap.add_argument('--counts', default='4,8,16,24,32')
    ap.add_argument('--budget-ms', type=float, default=2.0)
    a = ap.parse_args(argv)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    rows = [row_of(n, run(a.exe, out, n)) for n in (int(c) for c in a.counts.split(','))]
    best = choose(rows, a.budget_ms)
    print(f'{"emitters":>8} {"mean":>7} {"p95":>7} {"worst":>7}  rule')
    for r in rows:
        print(f'{r["emitters"]:>8} {r["mean_over_plain_ms"] or 0:>7.2f} {r["p95_over_plain_ms"]:>7.2f} {r["worst_over_plain_ms"] or 0:>7.2f}  {"holds" if r["rule_holds"] else "FAILS"}')
    print('default:', f'dense particles on, up to {best} emitters at once' if best else 'dense particles stay off (MO-35)')
    (out / 'measure.json').write_text(json.dumps({'rows': rows, 'budget_ms': a.budget_ms, 'chosen_count': best}, indent=1), encoding='utf-8')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
