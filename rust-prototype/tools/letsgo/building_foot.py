"""BUG-d6780992 (the Pewter Museum's front): a building placed by one door stands where its own door's ground is; a wing of it over lower ground ends in the air and
one sees under it, to the terrace behind. Where the lowest edge of a wall hangs over a blocked cell's ground with nothing of the building below it, the wall goes down
to the ground, in its own picture. Read from the building's written file and the map's height file."""
import hashlib
import json
import os

import area_rules
import glb_stage
import harbour_rules
import lip_close
import low_over_walked
import terrain

GAP = 0.1        # tiles: a wall that ends this near the ground stands on it
MOST = 1.2       # tiles: higher up it is an upper floor over an open one, not a wing left in the air
LEVEL = 0.03     # an edge this level is a wall's foot
UPRIGHT = 0.3    # a face whose normal points up less than this is a wall
NEAR = 0.2       # anything of the building this near a foot and lower holds it


def _faces(j, b, start):
    """[(material index, material name, triangle)] in the file's world."""
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            if 'indices' not in p or 'material' not in p:
                continue
            name = j['materials'][p['material']].get('name', '').split('|')[0].lower()
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
            idx = [k[0] for k in harbour_rules._accessor(j, b, start, p['indices'])]
            for k in range(0, len(idx) - 2, 3):
                yield p['material'], name, [pos[idx[k + n]] for n in range(3)]


def feet(faces, fm, ground):
    """[(material, a, b, foot under a, foot under b)] for the wall feet of one building file that hang over the ground of a blocked cell. `ground(x, z)`."""
    faces = list(faces)
    by_cell = {}
    for _, _, t in faces:
        xs, zs = [v[0] for v in t], [v[2] for v in t]
        for x in range(int(min(xs) - NEAR + .5), int(max(xs) + NEAR + .5) + 1):
            for z in range(int(min(zs) - NEAR + .5), int(max(zs) + NEAR + .5) + 1):
                by_cell.setdefault((x, z), []).append(t)
    out, seen = [], set()
    for mat, name, t in faces:
        if not name.startswith('wall'):
            continue
        u = [t[1][i] - t[0][i] for i in range(3)]
        v = [t[2][i] - t[0][i] for i in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        size = sum(c * c for c in n) ** 0.5
        if size < 1e-9 or abs(n[1]) / size > UPRIGHT:
            continue
        for k in range(3):
            a, b, other = t[k], t[(k + 1) % 3], t[(k + 2) % 3]
            if abs(a[1] - b[1]) > LEVEL or other[1] <= max(a[1], b[1]) + LEVEL:
                continue
            mx, mz = (a[0] + b[0]) / 2, (a[2] + b[2]) / 2
            cell = (int(mx + .5), int(mz + .5))
            if area_rules.walkable(fm, *cell):
                continue
            low = min(a[1], b[1])
            if not GAP < low - ground(mx, mz) <= MOST:
                continue
            if any(min(w[1] for w in o) < low - GAP / 2 and min(w[0] for w in o) - NEAR <= mx <= max(w[0] for w in o) + NEAR
                   and min(w[2] for w in o) - NEAR <= mz <= max(w[2] for w in o) + NEAR for o in by_cell.get(cell, ())):
                continue
            key = tuple(sorted(((round(a[0], 3), round(a[2], 3)), (round(b[0], 3), round(b[2], 3)))))
            if key in seen:
                continue
            seen.add(key)
            out.append((mat, a, b, ground(a[0], a[2]) - 0.02, ground(b[0], b[2]) - 0.02))
    return out


def apply(out, mid, fm, entry, log=print):
    """Every building file of the map; the rewritten files' hashes are set in `entry`. True when a file changed."""
    hpath = os.path.join(out, mid + '_height.json')
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath):
        return False
    with open(hpath, encoding='utf-8') as fh:
        heights = json.load(fh)
    res, grid, n = heights['res'], heights['grid'], 0
    for e in entry['scenes']:
        f = os.path.join(out, e['path'].split('/')[-1])
        if not e.get('building') or not os.path.exists(f) or glb_stage.read(f)[:4] != b'glTF':
            continue
        j, b, start = harbour_rules._read(f)
        got = lip_close.lay(f, j, b, start, feet(_faces(j, b, start), fm, lambda x, z: terrain.sample(res, grid, x, z)), 'building_foot')
        if got:
            with open(f, 'rb') as fh:
                e['sha256'] = hashlib.sha256(fh.read()).hexdigest()
        n += got
    if n:
        log('%s: %d wall foot(s) of a building carried down to the ground under them' % (mid, n))
    return bool(n)
