"""The walked cells a house we placed hides from play's camera (Let's Go's houses stand higher than FireRed's roof cells): each is closed
where FireRed needs no way through it. What stays hidden is what the story or the way needs."""
import numpy as np

LOOK = 1.15      # cells above the floor: the point the camera looks at, hidden with it is all of RED but his cap
NEAR = ((1, 0), (-1, 0), (0, 1), (0, -1))


def hidden(houses, walked, height, pitch):
    """The cells of `walked` whose line to the camera (`pitch` degrees down, from the south) meets one of `houses` (triangles, (n, 3, 3)).
    `height`: (x, z) -> the floor's height there."""
    if not houses:
        return set()
    t = np.concatenate(houses)
    ray = np.array([0.0, np.sin(np.radians(pitch)), np.cos(np.radians(pitch))])
    e1, e2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    pv = np.cross(ray, e2)
    det = (e1 * pv).sum(1)
    ok = np.abs(det) > 1e-9
    inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
    out = set()
    for x, z in walked:
        tv = np.array([x + 0.5, height(x, z) + LOOK, z + 0.5]) - t[:, 0]
        u = (tv * pv).sum(1) * inv
        qv = np.cross(tv, e1)
        v = (qv @ ray) * inv
        far = (e2 * qv).sum(1) * inv
        if (ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (far > 0)).any():
            out.add((x, z))
    return out


def needed(zone, layers):
    """The cells FireRed needs walked: every warp, person, item, stand, sign, trigger and named cell, the cells a script walks over, a door and
    the cell before it."""
    out = set()
    for door in zone.get('doors', []):
        out |= {(x, z + d) for x, z in door.get('cells', []) for d in (0, 1)}
    out |= {tuple(s['cell']) for s in zone.get('spots', [])}
    for layer in layers:
        out |= {tuple(c) for c in layer.get('cells', {}).values()}
        out |= {tuple(c) for c in layer.get('stands', []) + layer.get('open', [])}
        out |= {tuple(a['cell']) for a in layer.get('acts', [])}
        out |= {tuple(c) for row in layer.get('triggers', []) + layer.get('gates', []) for c in row.get('cells', [])}
        out |= {(x, z) for x0, z0, x1, z1 in layer.get('named', []) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
        for walk in layer.get('walks', []):
            for end in walk.get('ends', []):
                (ax, az), (bx, bz) = end.get('from', end.get('to')), end.get('to', end.get('from'))
                out |= {(x, z) for x in range(min(ax, bx), max(ax, bx) + 1) for z in range(min(az, bz), max(az, bz) + 1)}
    return out


def _parts(walked):
    """{cell: the number of the piece of `walked` it lies in}."""
    out = {}
    for start in walked:
        if start in out:
            continue
        out[start], todo = start, [start]
        while todo:
            x, z = todo.pop()
            for dx, dz in NEAR:
                c = (x + dx, z + dz)
                if c in walked and c not in out:
                    out[c] = start
                    todo.append(c)
    return out


def closed(cells, hid, need):
    """Those of `hid` to close on the rows `cells`, one at a time from the south: not one of `need` nor on the map's edge, none that parts two
    needed or edge cells that were joined, none that takes a needed cell its last side to be faced from."""
    walked = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c in '.~'}
    edge = {(x, z) for x, z in walked if x in (0, len(cells[z]) - 1) or z in (0, len(cells) - 1)}
    anchors = (need | edge) & walked
    sides = lambda c, ground: [n for n in ((c[0] + dx, c[1] + dz) for dx, dz in NEAR) if n in ground]
    joined = _parts(walked)
    out = set()
    for c in sorted(hid, key=lambda c: (-c[1], c[0])):
        if c not in walked or c in need or c in edge:
            continue
        left = walked - {c}
        if any(sides(n, walked) and not sides(n, left) for n in need if abs(n[0] - c[0]) + abs(n[1] - c[1]) == 1):
            continue
        now = _parts(left)
        groups = {}
        for a in anchors - {c}:
            groups.setdefault(joined[a], set()).add(now[a])
        if any(len(found) > 1 for found in groups.values()):
            continue
        walked, joined = left, now
        out.add(c)
    return out
