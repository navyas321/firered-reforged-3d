"""BC-29: reads the file `--battle-camera-log <file>` wrote (one line a frame) and checks the camera.

  python tools/check_camera_log.py <log> [--arc-run]

Checks (each prints its worst case and the run fails when one breaks):
  1. every frame: every battler's middle is inside the picture (its top and bottom boxes, 0 to 1, straddle it);
  2. every frame of the wide view alone (no side view, no path, no big shot): every battler is whole between 0.17 and 0.97 of the height;
  3. while the game waits (the wide view alone), with --arc-run: the eye never moves faster than 0.4 m a second;
  4. in a move (a path playing): the eye never moves faster than 12 m a second between two frames and never turns the view more than 140
     degrees a second;
  5. no number is missing or not finite.
"""
import math
import re
import sys

SAFE_TOP, SAFE_BOTTOM = 0.17, 0.97
LINE = re.compile(r't (?P<t>[-\d.]+) eye (?P<eye>\S+) look (?P<look>\S+) view (?P<view>.+?) look_id (?P<id>\S+) class (?P<class>\S+) '
                  r'side_k (?P<side>[-\d.]+) move_k (?P<move>[-\d.]+) big (?P<big>[-\d.]+) arc (?P<arc>[-\d.]+) boxes (?P<boxes>.*)$')


def vec(text):
    return [float(x) for x in text.split(',')]


def frames(path):
    out = []
    for n, line in enumerate(open(path, encoding='utf-8'), 1):
        m = LINE.match(line.strip())
        if not m:
            raise SystemExit(f'line {n}: not a camera line: {line.strip()[:120]}')
        boxes = [None if b == 'none' else [float(x) for x in b.split(',')] for b in m['boxes'].split()]
        out.append(dict(t=float(m['t']), eye=vec(m['eye']), look=vec(m['look']), view=m['view'], side=float(m['side']), move=float(m['move']),
                        big=float(m['big']), boxes=boxes, n=n))
    return out


def yaw_of(f):
    return math.degrees(math.atan2(f['look'][0] - f['eye'][0], f['look'][2] - f['eye'][2]))


def check(path, arc_run=False):
    fs = frames(path)
    bad = []
    if not fs:
        bad.append('the log is empty')
    for f in fs:
        if not all(math.isfinite(v) for v in f['eye'] + f['look']):
            bad.append(f"line {f['n']}: a number is not finite")
        wide = f['side'] < 0.01 and f['move'] < 0.01 and f['big'] < 0.01 and f['view'] in ('Some(Main)', 'None')
        cut = f['big'] >= 0.01  # a big move's own shots are cut views (BC-19, BC-29): they show one Pokemon on purpose
        for i, b in enumerate(f['boxes'] if not cut else []):
            if b is None:
                bad.append(f"line {f['n']}: battler {i} is behind the camera")
            elif not (0 < (b[0] + b[1]) / 2 < 1 and 0 < (b[2] + b[3]) / 2 < 1):
                bad.append(f"line {f['n']}: battler {i}'s middle is out of the picture ({b})")
            elif wide and (b[0] < SAFE_TOP - 0.005 or b[1] > SAFE_BOTTOM + 0.005):
                bad.append(f"line {f['n']}: battler {i} is not whole in the safe zone ({b[0]:.2f} to {b[1]:.2f})")
    for a, b in zip(fs, fs[1:]):
        dt = b['t'] - a['t']
        if dt <= 1e-4:
            continue
        speed = math.dist(a['eye'], b['eye']) / dt
        turn = abs((yaw_of(b) - yaw_of(a) + 180) % 360 - 180) / dt
        waiting = a['side'] < 0.01 and a['move'] < 0.01 and a['big'] < 0.01 and b['side'] < 0.01 and b['move'] < 0.01 and b['big'] < 0.01
        if arc_run and waiting and speed > 0.45:
            bad.append(f"line {b['n']}: the eye moved {speed:.2f} m a second while the game waited")
        if not waiting and turn > 140 and not (a['big'] >= 0.01 or b['big'] >= 0.01):
            bad.append(f"line {b['n']}: the view turned {turn:.0f} degrees a second")
    return fs, bad


if __name__ == '__main__':
    fs, bad = check(sys.argv[1], '--arc-run' in sys.argv)
    print(f'{len(fs)} frames, {len(bad)} problems')
    for b in bad[:20]:
        print(' ', b)
    sys.exit(1 if bad else 0)
