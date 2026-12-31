"""A town's buildings where Let's Go lacks the town (FORM.md, "Added zones"): FireRed's door says where one stands and, by where it leads, which
kind it is; a Let's Go building of that kind is cut whole from a town that has one and stood with its door on FireRed's door cell."""
import re

import numpy as np

import gf2glb

WIDE = 10.0      # cells: a mesh wider than this is many buildings', or the trees', never one house's part
LAND = ('grass', 'cliff', 'road0', 'soil')      # a mesh wearing only these is the town's ground
KINDS = (('center', r'_center$|pokemon_?center'), ('mart', r'_mart$'), ('hall', r'gym|trainer_tower|hall'))
SIZES, DOORS = (1, 0.9, 0.8, 0.7, 0.6), (-0.5, 0.0, 0.25, 0.5)      # tried in turn: the house's size; where its door stands from the door cell's middle


def kind_of(to, dest):
    """'center', 'mart', 'hall' or 'house' for a door leading to `to` (its zone `dest`, or None); None for a way that is no building's."""
    if dest is None or dest.get('kind') != 'room':
        return None
    return next((kind for kind, word in KINDS if re.search(word, to)), 'house')


def mostly_on(low, high, box):
    """More than half of the ground a part (low, high) stands over lies on `box` (x0, z0, x1, z1)."""
    on = max(0, min(high[0], box[2]) - max(low[0], box[0])) * max(0, min(high[2], box[3]) - max(low[2], box[1]))
    return on * 2 > (high[0] - low[0]) * (high[2] - low[2])


def cut(model, placed, door, ground=0.0):
    """(the model with only the building at `door` (x, z cell of its source zone, local units) kept, (x0, z0, x1, z1) of what it covers in cells
    about the door cell's corner); None where no building stands north of that cell. `placed(bone, point)` -> cells from the source zone's
    own corner."""
    faces = []      # (mesh, poly, bone, corners, points in cells)
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                points = [placed(group['bone'], cols[0][v][:3]) for v in face]
                faces.append((group['mesh'], k, group['bone'], list(face), points))
    boxes, worn = {}, {}
    for mesh, k, bone, _, points in faces:
        worn.setdefault(bone, set()).add(model['materials'][model['meshes'][mesh]['polys'][k]['material']]['name'])
        low, high = boxes.setdefault(bone, [[1e9] * 3, [-1e9] * 3])
        for p in points:
            for i in range(3):
                low[i], high[i] = min(low[i], p[i]), max(high[i], p[i])
    own = {b: (low, high) for b, (low, high) in boxes.items() if high[0] - low[0] <= WIDE and high[2] - low[2] <= WIDE and high[1] > ground + 0.3
           and not all(name.startswith(LAND) for name in worn[b])}
    px, pz = door[0] + 0.5, door[1] - 0.5
    chosen = {b for b, (low, high) in own.items() if low[0] <= px <= high[0] and low[2] <= pz <= high[2] and high[1] - low[1] > 1}
    if not chosen:
        return None
    grown = True
    while grown:
        box = [min(own[b][0][0] for b in chosen), min(own[b][0][2] for b in chosen), max(own[b][1][0] for b in chosen), max(own[b][1][2] for b in chosen)]
        # a part of this house lies within it, or mostly on it (walls and roof standing further back than an entrance); the next house's does not
        more = {b for b, (low, high) in own.items() if box[0] - 0.6 <= low[0] and high[0] <= box[2] + 0.6
                and box[1] - 0.6 <= low[2] and high[2] <= box[3] + 0.6 or mostly_on(low, high, box)}
        grown = not more <= chosen
        chosen |= more
    kept = {}
    for mesh, poly, bone, face, points in faces:
        cx, cy, cz = (sum(p[i] for p in points) / 3 for i in range(3))
        # the door frames of a whole town are one mesh: it gives its triangles that lie at this house
        if bone in chosen or (model['materials'][model['meshes'][mesh]['polys'][poly]['material']]['name'].startswith('doorway') and box[0] - 0.3 <= cx <= box[2] + 0.3 and box[1] - 0.3 <= cz <= box[3] + 0.3):
            kept.setdefault((mesh, poly), []).extend(face)
    meshes = [dict(m, polys=[dict(p, faces=kept[i, k]) for k, p in enumerate(m['polys']) if (i, k) in kept]) for i, m in enumerate(model['meshes'])]
    groups = [g for g in model['groups'] if any((g['mesh'], k) in kept for k in range(len(model['meshes'][g['mesh']]['polys'])))]
    return dict(model, meshes=meshes, groups=groups), (round(box[0] - door[0], 4), round(box[1] - door[1], 4), round(box[2] - door[0], 4), round(box[3] - door[1], 4))


def gate(model, placed, door, ground=0.0):
    """`cut`'s answer for Let's Go's cave gate at `door`: the parts named `cave_gate` that reach within 3 cells of the door's column."""
    px = door[0] + 0.5
    chosen = []
    for group in model['groups']:
        if 'cave_gate' not in model['bones'][group['bone']]['name']:
            continue
        _, cols = gf2glb.decoded(model['meshes'][group['mesh']])
        points = [placed(group['bone'], v[:3]) for v in cols[0]]
        if min(p[0] for p in points) - 3 <= px <= max(p[0] for p in points) + 3:
            chosen.append((group, points))
    if not chosen:
        return None
    every = [p for _, points in chosen for p in points]
    covers = (min(p[0] for p in every) - door[0], min(p[2] for p in every) - door[1], max(p[0] for p in every) - door[0], max(p[2] for p in every) - door[1])
    return dict(model, groups=[group for group, _ in chosen]), tuple(round(v, 4) for v in covers)


def passage(triangles, seed):
    """(x0, x1, high, back, arch) of the way through a gate piece, in its own cells: its inner walls, its ceiling over its foot, its back wall
    and its front face, by rays against `triangles` ([(n, 3, 3)]) from `seed` (across, up from the foot, north to south). None where a side,
    the ceiling, the back or the front is not hit."""
    if not len(triangles):
        return None
    t = np.concatenate(list(triangles))
    foot, south = t[..., 1].min(), t[..., 2].max()

    def ray(start, way):      # how far the first face stands (Moller-Trumbore), None where none does
        a, u, v = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        p = np.cross(way, v)
        d = (u * p).sum(1)
        live = np.abs(d) > 1e-12
        a, u, v, p, d = a[live], u[live], v[live], p[live], d[live]
        s = start - a
        first = (s * p).sum(1) / d
        q = np.cross(s, u)
        second = (q * way).sum(1) / d
        far = (q * v).sum(1) / d
        hit = (first >= -1e-6) & (second >= -1e-6) & (first + second <= 1 + 1e-6) & (far > 1e-6)
        return float(far[hit].min()) if hit.any() else None

    x, z = seed[0], seed[2]
    at = np.array([x, foot + seed[1], z], float)
    west, east, up, north = (ray(at, np.array(way, float)) for way in ((-1, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, -1)))
    if None in (west, east, up, north):
        return None
    high = at[1] + up - foot
    front = ray(np.array([x, foot + high + 0.05, south + 1], float), np.array((0, 0, -1), float))
    if front is None:
        return None
    return tuple(float(v) for v in (x - west, x + east, high, z - north, south + 1 - front))


def covered(at, covers):
    """The cells whose middle the building at door cell `at` covers."""
    x0, z0, x1, z1 = (covers[0] + at[0], covers[1] + at[1], covers[2] + at[0], covers[3] + at[1])
    return {(x, z) for x in range(int(x0) - 1, int(x1) + 2) for z in range(int(z0) - 1, int(z1) + 2) if x0 < x + 0.5 < x1 and z0 < z + 0.5 < z1}


def fit(cells, door, covers, leaf_z, taken, sizes=SIZES):
    """(size, how far south of the door cell's middle) of the building at FireRed's `door` cell, so that it stands on no walked cell (any cell
    of `cells` that is not '#', the door's own aside) and on none `taken`; where none is free, the one on the fewest. `leaf_z`: its door, from
    its middle. The first tried is Let's Go's own: the facade at the door cell's near edge, one stands before it."""
    best = None
    for size in sizes:
        for at in DOORS:
            south = round(at - leaf_z * size, 4)
            stands = covered((door[0], door[1] + south), [v * size for v in covers])
            on = sum(1 for x, z in stands if (x, z) != door and ((x, z) in taken or 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] != '#'))
            if best is None or on < best[0]:
                best = on, size, south
            if not on:
                return size, south
    return best[1], best[2]


def bare_by_rock(zone, stands):
    """[[x, z]]: the shut cells FireRed draws a building on ('?': a tile no list names) that its piece, on `stands`, leaves bare in a corner
    of the rock: rock, or a bare cell already taken so, on two of its sides. There the rock goes on to the building's wall: lying as the
    lot they were square hollows in the rock beside the Trainer Tower (BUG-5e1a7bc1)."""
    cells, walls = zone.get('cells', []), zone.get('walls')
    if not walls:
        return []
    inside = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z])
    own = lambda x, z: inside(x, z) and cells[z][x] == '#' and walls[z][x] == '?' and (x, z) not in stands
    near = lambda x, z: ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
    patch, todo, seen = set(), [n for c in stands for n in near(*c) if own(*n)], set()
    while todo:      # the bare cells joined by sides to the piece's
        c = todo.pop()
        if c not in seen:
            seen.add(c)
            patch.add(c)
            todo += [n for n in near(*c) if own(*n)]
    rock = lambda c: inside(*c) and cells[c[1]][c[0]] == '#' and walls[c[1]][c[0]] == 'r'
    out, more = set(), True
    while more:
        more = False
        for c in sorted(patch - out):
            if sum(rock(n) or n in out for n in near(*c)) >= 2:
                out.add(c)
                more = True
    return [list(c) for c in sorted(out)]
