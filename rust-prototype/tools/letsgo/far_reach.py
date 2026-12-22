"""F4 of the far land design (BUG-7ea60fd9, reports/design-piers-farland-1222.md): a late pass, after every pass that changes a map's files. Each outdoor map's
height file gains `land_reach` ({side: [[tiles past the edge, height there]] for each row (west, east) or column (north, south)}, only the sides with land past them)
and `lawn` ({file, material}: the grass picture the map's own ground wears most). The game's far ground starts where the model's land ends and wears that lawn."""
import glb_stage
import json
import math
import os
import struct

import scenery_kinds
import stand_in
import world_fit

OUTDOOR = ('MAP_TYPE_TOWN', 'MAP_TYPE_CITY', 'MAP_TYPE_ROUTE', 'MAP_TYPE_OCEAN_ROUTE')
STEP = 0.25      # tiles: how finely the reach is measured
FAR = 64         # tiles: no model's land goes further


def _up(t):
    """The height of an up-facing triangle's plane as a function, or None for a wall or a face that looks down."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    if length == 0 or abs(ny) / length < 0.65:
        return None
    return lambda x, z: ay - (nx * (x - ax) + nz * (z - az)) / ny


def _inside(t, x, z):
    signs = [(t[(i + 1) % 3][0] - t[i][0]) * (z - t[i][2]) - (t[(i + 1) % 3][2] - t[i][2]) * (x - t[i][0]) for i in range(3)]
    return all(s >= -1e-6 for s in signs) or all(s <= 1e-6 for s in signs)


def worn(path, material):
    """The lawn as the game asks for it: the file, the material's name, its number in the file, and how often its picture runs in a tile."""
    with open(path, 'rb') as f:
        head = f.read(20)
        js = json.loads(f.read(struct.unpack('<I', head[12:16])[0]))
    index = next(i for i, m in enumerate(js.get('materials', [])) if m.get('name', '').split('|')[0] == material)      # (the triangle reader trims the name at its '|')
    rates = []
    for mat, pos, uv in stand_in.glb_faces(path):
        if mat.split('|')[0] != material.split('|')[0]:
            continue
        for a, b in ((0, 1), (1, 2), (2, 0)):
            run = ((pos[a][0] - pos[b][0]) ** 2 + (pos[a][2] - pos[b][2]) ** 2) ** 0.5
            if run > 0.25:
                rates.append(((uv[a][0] - uv[b][0]) ** 2 + (uv[a][1] - uv[b][1]) ** 2) ** 0.5 / run)
    rates.sort()
    return dict(file=os.path.basename(path), material=material, index=index, rate=round(rates[len(rates) // 2], 4) if rates else 1.0)


def measure(files, w, h):
    """(land_reach, lawn) of the written scene files of a map w x h cells."""
    past, lawn = [], {}
    folder = {os.path.basename(f): os.path.dirname(f) for f in files}
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            name = (mat or '').split('|')[0]
            made = name.startswith('sevii_floor')
            if not (made or scenery_kinds.is_ground(name)):
                continue
            top = _up(t)
            if top is None:
                continue
            if 'grass' in name:
                area = abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2
                key = (os.path.basename(f), mat)
                lawn[key] = lawn.get(key, 0.0) + area
            if min(v[0] for v in t) < -0.5 or max(v[0] for v in t) > w - 0.5 or min(v[2] for v in t) < -0.5 or max(v[2] for v in t) > h - 0.5:
                past.append((t, top))

    # each triangle under the whole tiles its box touches, so a sample asks only those near it (every triangle for every sample took minutes a map)
    near = {}
    for t, top in past:
        for i in range(math.floor(min(v[0] for v in t)), math.floor(max(v[0] for v in t)) + 1):
            for k in range(math.floor(min(v[2] for v in t)), math.floor(max(v[2] for v in t)) + 1):
                near.setdefault((i, k), []).append((t, top))

    def along(x0, z0, dx, dz):
        reach, height = 0.0, None
        for k in range(int(FAR / STEP)):
            d = (k + 0.5) * STEP
            x, z = x0 + dx * d, z0 + dz * d
            got = [top(x, z) for t, top in near.get((math.floor(x), math.floor(z)), ()) if _inside(t, x, z)]
            if not got:
                break
            reach, height = (k + 1) * STEP, max(got)
        return [reach, round(height, 3) if height is not None else None]
    sides = dict(west=[along(-0.5, z, -1, 0) for z in range(h)], east=[along(w - 0.5, z, 1, 0) for z in range(h)],
                 north=[along(x, -0.5, 0, -1) for x in range(w)], south=[along(x, h - 0.5, 0, 1) for x in range(w)])
    reach = {side: rows for side, rows in sides.items() if any(r for r, _ in rows)}
    best = max(lawn, key=lawn.get) if lawn else None
    return reach, worn(os.path.join(folder[best[0]], best[0]), best[1]) if best else None


def run(out, mids, maps_, log=print):
    """The pass over `mids` (None: every map of the folder): each outdoor map with land past an edge."""
    listing = os.path.join(out, 'scenery.json')
    if not os.path.exists(listing):
        return
    with open(listing, encoding='utf-8') as f:
        manifest = json.load(f)
    for mid, entry in manifest.items():
        hpath = os.path.join(out, mid + '_height.json')
        fm = maps_.get(mid)
        if (mids is not None and mid not in mids) or fm is None or fm.get('map_type') not in OUTDOOR or not os.path.exists(hpath):
            continue
        files = [os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', []) if not e.get('fills') and e['path'].endswith('.glb')]
        reach, lawn = measure([f for f in files if os.path.exists(f)], len(fm['tiles'][0]), len(fm['tiles']))
        if not reach:
            continue
        with open(hpath, encoding='utf-8') as f:
            heights = json.load(f)
        if heights.get('land_reach') == reach and heights.get('lawn') == lawn:
            continue
        heights['land_reach'] = reach
        if lawn:
            heights['lawn'] = lawn
        with open(hpath + '.part', 'w', encoding='utf-8') as f:
            json.dump(heights, f)
        glb_stage.again(os.replace, hpath + '.part', hpath)
        log('%s: far reach: land past %s' % (mid, ', '.join(sorted(reach))))
