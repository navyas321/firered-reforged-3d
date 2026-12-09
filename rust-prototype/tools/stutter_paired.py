# Check C13's rule (D-824, lead 12-09): the stutter smoke's walk is judged as a PAIR, never against a fixed number. The smoke's own
# 4 ms rule failed on every run, the base's included, and a stored base swung 63 to 137 ms on its slowest crossing between runs, so
# the build under test (the after) and the build players have (the base) walk the same route back to back on the same PC, and the
# after passes when it is at or below the base on each of:
#   - the slowest crossing (stutter-smoke-result.json `crossings[].slowest_ms`);
#   - the render-world frames over 200 ms (stutter-render.csv `total_ms`, the whole render frame; the frames whose prepare-assets
#     stage alone passed 200 ms, `assets`, are told beside it);
#   - the darkest way through a door (the longest run of fully dark frames, stutter-frames.csv `dark`);
#   - the average frame (`average_ms`).
# Both runs must have walked the whole route and crossed the same borders in the same order.
# usage: python stutter_paired.py <base run folder> <after run folder>   (exit 0 pass, 1 fail; every crossing side by side; a failure's
# last line is `failed: <rule>; <rule>`)
# The same rule as the merge trains' paired stutter step.
import csv
import json
import os
import sys

RENDER_FRAME_MS = 200.0


def read_run(folder):
    r = json.load(open(os.path.join(folder, 'stutter-smoke-result.json'), encoding='utf-8'))
    cross = [(c['from'], c['to'], float(c['slowest_ms'])) for c in r['crossings']]
    rows = list(csv.DictReader(open(os.path.join(folder, 'stutter-render.csv'), encoding='utf-8')))
    over = sum(1 for x in rows if float(x['total_ms']) > RENDER_FRAME_MS)
    over_assets = sum(1 for x in rows if float(x['assets']) > RENDER_FRAME_MS)
    frames = list(csv.DictReader(open(os.path.join(folder, 'stutter-frames.csv'), encoding='utf-8')))
    dark, began = [], None
    for f in frames:
        is_dark = f['dark'] in ('1', 'true', 'True')
        if is_dark and began is None:
            began = float(f['t_s'])
        if not is_dark and began is not None:
            dark.append(float(f['t_s']) - began)
            began = None
    if began is not None:
        dark.append(float(frames[-1]['t_s']) - began)
    walked = [c for c in r['checks'] if c.get('check') == 'the whole route was walked']
    return dict(cross=cross, over=over, over_assets=over_assets, dark=dark, avg=float(r['average_ms']), walked=bool(walked and walked[0]['passed']))


def compare(base, after):
    """(passed, lines, failed rule names) for two runs read by read_run."""
    lines = ['%-3s %-40s %9s %9s' % ('#', 'crossing', 'base ms', 'after ms')]
    for i in range(max(len(base['cross']), len(after['cross']))):
        b = base['cross'][i] if i < len(base['cross']) else None
        a = after['cross'][i] if i < len(after['cross']) else None
        name = '%s>%s' % ((a or b)[0], (a or b)[1])
        lines.append('%-3d %-40s %9s %9s' % (i, name, '%.1f' % b[2] if b else '-', '%.1f' % a[2] if a else '-'))
    lines.append('render frames over 200 ms (whole frame): base %d, after %d; of them, prepare-assets alone over 200 ms: base %d, after %d' % (
        base['over'], after['over'], base['over_assets'], after['over_assets']))
    lines.append('darkness of each way through (s): base %s; after %s' % (' '.join('%.2f' % x for x in base['dark']), ' '.join('%.2f' % x for x in after['dark'])))
    failed = []
    for side, run in (('base', base), ('after', after)):
        if not run['walked']:
            failed.append('the %s did not walk its whole route' % side)
    if [(c[0], c[1]) for c in base['cross']] != [(c[0], c[1]) for c in after['cross']]:
        failed.append('the two runs did not cross the same borders in the same order')
    if failed:
        return False, lines + failed, failed
    # A run with no dark frame has no way through in the dark: its darkest is none at all.
    rules = [
        ('slowest crossing', max(c[2] for c in after['cross']), max(c[2] for c in base['cross']), 'ms'),
        ('render frames over 200 ms', after['over'], base['over'], ''),
        ('darkest way through', max(after['dark']) if after['dark'] else 0.0, max(base['dark']) if base['dark'] else 0.0, 's'),
        ('average frame', after['avg'], base['avg'], 'ms'),
    ]
    for name, a, b, unit in rules:
        good = a <= b
        if not good:
            failed.append(name)
        shown = lambda v: ('%.2f' % v) if isinstance(v, float) else str(v)
        lines.append('%s: after %s%s, base %s%s: %s' % (name, shown(a), unit, shown(b), unit, 'at or below' if good else 'ABOVE'))
    return not failed, lines, failed


def main(argv):
    if len(argv) != 3:
        print('usage: stutter_paired.py <base run folder> <after run folder>')
        return 2
    ok, lines, failed = compare(read_run(argv[1]), read_run(argv[2]))
    print('base  %s' % argv[1])
    print('after %s' % argv[2])
    for line in lines:
        print(line)
    print('paired check: %s' % ('PASS' if ok else 'FAIL'))
    if failed:
        # The last line names every rule broken, in order (tools/playtest.ps1 files C13's record by the first).
        print('failed: %s' % '; '.join(failed))
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv))
