"""A ledge in a paved yard (Fuchsia (7,33), h03): the game draws a ledge piece in soil and lawn only. Where the ground beside a ledge cell is Let's Go's paving,
the importer lays that paving on the top of the ledge, over the game's sheet; the face that drops is left as the game draws it. Read from a map's written scene
files; no other file is changed."""
import collections
import hashlib
import json
import os

import harbour_rules
import scenery_kinds
import terrain
import world_fit

UP = 0.85        # a face that looks up
TOP = 0.06       # tiles: a sample this near the cell's highest is the ledge's top, one lower is its face
LIFT = 0.03      # tiles over the walked height: above the game's own sheet (0.012)


def paved(fm, faces):
    """{ledge cell: material}: the ledge cells ('L') whose ground beside them (the 8 cells round, ledge cells not counted) is paving for more than half of its
    area; the material is the paving one with the most of it. `faces`: [(material, triangle)] of up-facing ground."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    at = collections.defaultdict(list)
    for name, t in faces:
        x, z = sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3
        area = abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2
        at[(int(x + .5), int(z + .5))].append((name, area))
    out = {}
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] != 'L':
                continue
            total, pave = 0.0, collections.Counter()
            for c in ((x + dx, z + dz) for dz in (-1, 0, 1) for dx in (-1, 0, 1)):
                if not (0 <= c[0] < w and 0 <= c[1] < h) or fm['tiles'][c[1]][c[0]] == 'L':
                    continue
                for name, area in at.get(c, ()):
                    total += area
                    if scenery_kinds.kind(name) == 'paving':
                        pave[name] += area
            if total and sum(pave.values()) > total / 2:
                out[(x, z)] = max(sorted(pave), key=pave.get)
    return out


def tops(cells, grid, res):
    """One level quad for each top sample of each cell: [((x0, z0, x1, z1, y), material)], the form harbour_rules.write_stairs takes."""
    out = []
    for (cx, cz), name in sorted(cells.items()):
        samples = [(i, j) for j in range(cz * res, (cz + 1) * res) for i in range(cx * res, (cx + 1) * res)]
        high = max(grid[j][i] for i, j in samples)
        for i, j in samples:
            if grid[j][i] >= high - TOP:
                out.append(((i / res - .5, j / res - .5, (i + 1) / res - .5, (j + 1) / res - .5, grid[j][i] + LIFT), name))
    return out


def apply(out, mid, fm, entry, log=print):
    """The pass over one map: `entry` is its scenery.json entry, which takes the new file. Returns whether it did."""
    hpath = os.path.join(out, mid + '_height.json')
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath) or not any('L' in row for row in fm['tiles']):
        return False
    with open(hpath, encoding='utf-8') as fh:
        heights = json.load(fh)
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    faces = [(name, t) for f in files for _, m, t in world_fit.glb_triangles(f, materials=True)
             for name in [(m or '').split('|')[0]] if scenery_kinds.is_ground(name) and terrain.tri_normal_y(t) > UP]
    cells = paved(fm, faces)
    if not cells:
        return False
    res = int(heights['res'])
    _, rates = harbour_rules.classes(files, len(fm['tiles'][0]), len(fm['tiles']), res)
    name = '%s_ledgetop.glb' % mid
    dst = os.path.join(out, name)
    info = harbour_rules.write_stairs(dst, tops(cells, heights['grid'], res), [], rates, files)
    if not info:
        return False
    with open(dst, 'rb') as fh:
        sha = hashlib.sha256(fh.read()).hexdigest()
    entry['scenes'].append(dict(path='letsgo/%s' % name, source='the paving beside a ledge, on the top of the ledge', sha256=sha, **info))
    log('%s: ledge paving: %d ledge cell(s) in paving wear it on top' % (mid, len(cells)))
    return True
