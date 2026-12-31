"""One whom Let's Go's own room camera cannot show: a person or creature of FireRed's, more than half hidden behind the room's own
wall from every cell he is spoken to or seen from (BUG-5e1a7c31, D-2123). The game never raises a camera Let's Go measured, so the
view rises by a box of its own, while RED stands on those cells; nobody hidden, nothing changes: RED passing behind a wall top there is
Let's Go's own look.

`bodies`: the layer's (layers/asked.py): who is drawn and the cells he is asked from."""
import math

import numpy as np

from world import sightline

SHARE = 0.5      # of the points of his body's box, inside the picture with nothing of the room's model between
BODY = {'person': (0.5, 1.45), 'creature': (0.6, 0.8)}      # width and height in cells: RED's size, and a low creature's
FOV = 34.5      # the game's picture, degrees high
ASPECT = 16 / 9


def rig_of(box):
    """(degrees down, boom) of a camera row, from the point it looks at."""
    y, z = box['eye'][1] - box['look'][0], box['eye'][2] - box['look'][1]
    return math.degrees(math.atan2(y, z)), math.hypot(y, z)


def raised(box, pitch):
    """`box`'s eye at `pitch` degrees down, the same way from the point it looks at."""
    boom, p = rig_of(box)[1], math.radians(pitch)
    return [0.0, round(box['look'][0] + boom * math.sin(p), 3), round(box['look'][1] + boom * math.cos(p), 3)]


def body_points(feet, kind):
    wide, high = BODY[kind]
    x, y, z = feet
    return np.array([(x + wide * a, y + high * b, z) for a in (-0.45, -0.22, 0.0, 0.22, 0.45) for b in (0.1, 0.3, 0.5, 0.7, 0.9)])


def share(eye, look, points, triangles):
    """How much of `points` is inside the picture of `eye` looking at `look` with none of `triangles` between."""
    ahead = (look - eye) / np.linalg.norm(look - eye)
    right = np.cross(ahead, (0.0, 1.0, 0.0))
    right = right / np.linalg.norm(right)
    up = np.cross(right, ahead)
    d = points - eye
    depth = d @ ahead
    tall = math.tan(math.radians(FOV / 2))
    framed = (depth > 0.1) & (np.abs(d @ up) <= depth * tall) & (np.abs(d @ right) <= depth * tall * ASPECT)
    if len(triangles):
        lo, hi = np.minimum(points.min(0), eye) - 1e-3, np.maximum(points.max(0), eye) + 1e-3
        t = triangles[((triangles.max(1) >= lo) & (triangles.min(1) <= hi)).all(1)]
        way = eye - points
        e1, e2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        pv = np.cross(way[:, None, :], e2[None, :, :])
        det = (e1[None] * pv).sum(2)
        ok = np.abs(det) > 1e-12
        inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        tv = points[:, None, :] - t[None, :, 0]
        u = (tv * pv).sum(2) * inv
        qv = np.cross(tv, e1[None])
        v = (qv * way[:, None, :]).sum(2) * inv
        far = (qv * e2[None]).sum(2) * inv
        framed &= ~(ok & (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9) & (far > 0.02) & (far < 1)).any(1)
    return float(framed.mean())


def seen_from(box, cell, heights, points, triangles, pitch=None):
    """The share of `points` seen while RED stands on `cell`, under the camera row `box` (its eye raised to `pitch` where said)."""
    feet = np.array(sightline.feet_of(cell, heights))
    eye = feet + np.array(box['eye'] if pitch is None else raised(box, pitch))
    return share(eye, feet + np.array([0.0, box['look'][0], box['look'][1]]), points, triangles)


def across(people, walked):
    """The cells one of `people` (their cells) is spoken to from over a counter: two straight off, the cell between not walked."""
    return {(x + 2 * dx, z + 2 * dz) for x, z in people for dx, dz in ((0, 1), (0, -1), (1, 0), (-1, 0))
            if (x + dx, z + dz) not in walked and (x + 2 * dx, z + 2 * dz) in walked}


def of_room(cameras, cells, heights, bodies, triangles, log=lambda line: None, people=()):
    """The camera rows to add to a room's `cameras` so that each of `bodies` hidden from every cell he is asked from is seen from them:
    one for each such body, over those cells and a step ahead of them (sightline.led), at the least angle that shows him from each. The
    step a box is led by takes no cell one of `people` is spoken to from over a counter (BUG-5e1a7c7f: the Center's NURSE lost her head
    to the view raised for one behind the wall beside her)."""
    triangles = np.array(triangles, float).reshape(-1, 3, 3)
    walked = set(sightline.walked_of(cells))
    kept = across([tuple(p) for p in people], walked)
    out = []
    for body in bodies:
        x, z = body['cell']
        # (from a cell one is spoken to over a counter the room's own camera stands: Let's Go's picture of that talk)
        asked = [tuple(c) for c in body['ask'] if tuple(c) in walked and tuple(c) not in kept and sightline.taken(cameras, tuple(c))]
        points = body_points((x + 0.5, heights[z][x] / 100 if heights else 0.0, z + 0.5), body['kind'])
        if not asked or any(seen_from(sightline.taken(cameras, c), c, heights, points, triangles) >= SHARE for c in asked):
            continue
        wanted = []
        for c in asked:
            box = sightline.taken(cameras, c)
            first = math.floor(rig_of(box)[0]) + 1
            found = next((p for p in range(first, sightline.STEEPEST + 1) if seen_from(box, c, heights, points, triangles, p) >= SHARE), None)
            if found is not None:
                wanted.append((c, found, box))
        if not wanted:
            log('no camera shows the one at %s from where he is asked' % (body['cell'],))
            continue
        box, pitch = wanted[0][2], max(p for _, p, _ in wanted)
        xs, zs = [c[0] for c, _, _ in wanted], [c[1] for c, _, _ in wanted]
        row = {'box': [min(xs), min(zs), max(xs) + 1, max(zs) + 1], 'eye': raised(box, pitch), 'look': list(box['look']), 'fov': box['fov']}
        led = sightline.led(row, walked)
        for x, z in sorted(kept):
            x0, z0, x1, z1 = led['box']
            if not (x0 <= x < x1 and z0 <= z < z1):
                continue
            # the box ends at that cell, on the side that keeps most of the cells he is asked from
            cuts = [[x0, z + 1, x1, z1], [x + 1, z0, x1, z1], [x0, z0, x, z1], [x0, z0, x1, z]]      # north first: the led step goes
            holds = lambda b: sum(b[0] <= c[0] < b[2] and b[1] <= c[1] < b[3] for c, _, _ in wanted)
            best = max((b for b in cuts if b[2] > b[0] and b[3] > b[1]), key=holds, default=None)
            if best is None or not holds(best):
                led = None
                break
            led = dict(led, box=best)
        if led is None:
            log('the one at %s is asked from beside a counter alone: the room\'s own camera stays' % (body['cell'],))
            continue
        out.append(led)
    return out


def raised_rows(cameras):
    """The rows of `cameras` that are a raised view of ours: inside another row's box, its look, lens and distance from the point looked
    at, looking down more steeply. The maker makes them again from Let's Go's own rows each time: read as cameras of the room, an
    earlier row stood for ever and a changed rule never reached a made world (BUG-5e1a7c7f)."""
    out = []
    for c in cameras:
        for o in cameras:
            if o is c or c.get('north') or o.get('north'):
                continue
            a, b = c['box'], o['box']
            if (b[0] <= a[0] and b[1] <= a[1] and b[2] >= a[2] and b[3] >= a[3] and c['look'] == o['look'] and c['fov'] == o['fov']
                    and c['eye'][0] == 0 and abs(rig_of(c)[1] - rig_of(o)[1]) < 0.01 and rig_of(c)[0] > rig_of(o)[0] + 0.5):
                out.append(c)
                break
    return out
