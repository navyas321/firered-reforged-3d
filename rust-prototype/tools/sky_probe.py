"""Counts the pixels below the horizon through which one sees out of the world (the build session's review, M2; design
WORLD-reads-as-it-plays WR-9), in a folder of world shots (src/world_shots.rs).

usage: sky_probe.py <shots.json> <folder> [--probe]

The horizon of each picture comes from its shot's pitch: the camera looks down at `pitch` radians with a vertical field of
view of 60 degrees, so the horizon is at y = H/2 - (H/2) / tan(30 deg) * tan(pitch) (above the picture for a steep
shot: then every row counts). Rows from two pixels below it count, in two bands:
- near: rows whose line of sight meets the player's ground level within NEAR tiles of the eye (the eye stands
  boom * sin(pitch) + 1.15 over the player). Sky here is a hole through the world (a slit, a missing ground): must be 0.
- far: the rows between the horizon and the near band. Sky here is past the end of what the game draws (the border fill
  reaches 8 tiles beyond the maps in view, S2); the sky dome and the haze cover it in play.

--probe: pictures taken with `--sky-probe`. Wherever the game draws nothing of the world the picture is pure magenta
(the clear colour; the sky dome hidden; no fog, bloom or edge smoothing), and no ground, water, fence or other light
thing is magenta: a pixel counts when it is within 60 of (255, 0, 255). Exact.

Without --probe (ordinary pictures, for shots taken before the probe existed): a pixel counts when it is within 12 of
the clear colour (137, 201, 225) or of the haze colour the distant sky dome takes (170, 214, 235). The water near the
player is a deeper, greener blue and white fences and sand are far from both; very distant ground fogged almost to the
haze can be counted, so this is a check of the probe, not a replacement.
"""
import json
import math
import os
import sys

FOV = math.radians(60)
MAGENTA = (255, 0, 255)
SKY = [(137, 201, 225), (170, 214, 235)]


def horizon(h, pitch):
    return h / 2 - (h / 2) / math.tan(FOV / 2) * math.tan(pitch)


NEAR = 12.0  # tiles


def near_row(h, pitch, boom):
    """The first row whose line of sight meets the ground within NEAR tiles of the eye."""
    eye = boom * math.sin(pitch) + 1.15
    dep = math.atan2(eye, NEAR)  # the depression of that line of sight
    f = (h / 2) / math.tan(FOV / 2)
    return h / 2 + f * math.tan(dep - pitch) if dep - pitch < math.pi / 2 - 0.01 else -1e9


def count(path, pitch, probe, boom=4.6):
    import numpy as np
    from PIL import Image
    a = np.asarray(Image.open(path).convert('RGB'), dtype=np.int32)
    h = a.shape[0]
    top = max(0, int(math.floor(horizon(h, pitch))) + 2)
    near = min(h, max(top, int(math.ceil(near_row(h, pitch, boom)))))
    refs, r = ([MAGENTA], 60) if probe else (SKY, 12)
    hit = np.zeros(a.shape[:2], dtype=bool)
    for ref in refs:
        hit |= ((a - np.array(ref)) ** 2).sum(axis=2) <= r * r
    return int(hit[near:].sum()), int(hit[top:near].sum())


def main(argv):
    shots = json.load(open(argv[1], encoding='utf-8'))
    folder = argv[2]
    probe = '--probe' in argv
    out = {}
    for s in shots:
        f = os.path.join(folder, s['name'] + '.png')
        if os.path.exists(f):
            out[s['name']] = count(f, s['pitch'], probe, s.get('boom') or 4.6)
    print('    near      far  shot')
    for k, (n, fa) in out.items():
        print(f'{n:8d} {fa:8d}  {k}')
    print(json.dumps(out))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
