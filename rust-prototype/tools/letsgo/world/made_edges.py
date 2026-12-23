"""Where a place Let's Go lacks has a cliff, a rocky shore or a fence in FireRed (the zone's `walls`, FORM.md), a straight length of Let's Go's
own is cut from a place that has one and stood along FireRed's run of such cells, not a piece a cell."""
import math

import gf2glb

REACH = 0.75      # cells: how far a face's middle lies from the length's line


def straight(model, placed, prefix, length, tall=1.2):
    """(the model with only one straight south-facing `length` of the materials whose names begin `prefix` kept, (middle x, lowest y, line z) in
    cells), or None. `placed(bone, point, direction=False)` -> cells (a direction as it is). Of all the lengths the source holds, the one with a
    face in the most of its half cells, then the most faces."""
    faces, south = [], []      # (mesh, poly, face, middle), (the same, its lowest y)
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            if not model['materials'][poly['material']]['name'].startswith(prefix):
                continue
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                points = [placed(group['bone'], cols[0][v][:3]) for v in face]
                middle = [sum(p[i] for p in points) / 3 for i in range(3)]
                faces.append((group['mesh'], k, list(face), middle, group['bone']))
                normals = [placed(group['bone'], cols[1][v][:3], True) for v in face] if 1 in cols else []
                nx, ny, nz = (sum(n[i] for n in normals) for i in range(3)) if normals else (0, 0, 1)
                if nz > 0.7 * math.hypot(nx, ny, nz):
                    south.append((middle, min(p[1] for p in points)))
    lines = {}      # (line z, level): the half cells along x with a face, and how many
    for (x, _, z), low in south:
        lines.setdefault((round(z), math.floor(low + 0.25)), {}).setdefault(math.floor(x * 2), []).append(z)
    best = None
    for (line, level), halves in sorted(lines.items()):
        for x0 in sorted({h // 2 for h in halves}):
            held = [z for h in range(2 * x0, 2 * (x0 + length)) for z in halves.get(h, ())]
            score = (sum(h in halves for h in range(2 * x0, 2 * (x0 + length))), len(held))
            if held and (best is None or score > best[0]):
                best = score, x0, level, sum(held) / len(held)
    if not best or best[0][0] < length:      # fewer than half of its half cells hold anything: no run
        return None
    _, x0, level, line = best
    kept = {}
    for mesh, poly, face, (x, y, z), _ in faces:
        if x0 <= x < x0 + length and level - 0.25 <= y < level + tall and abs(z - line) <= REACH:
            kept.setdefault((mesh, poly), []).extend(face)
    meshes = [dict(m, polys=[dict(p, faces=kept[i, k]) for k, p in enumerate(m['polys']) if (i, k) in kept]) for i, m in enumerate(model['meshes'])]
    groups = [g for g in model['groups'] if any((g['mesh'], k) in kept for k in range(len(model['meshes'][g['mesh']]['polys'])))]
    return dict(model, meshes=meshes, groups=groups), (x0 + length / 2, level, round(line, 3))


def runs(cells):
    """`cells` -> [(first cell, how many)] along x of the cells of one row that touch, and along z the same, by the side asked (see `along`)."""
    out = []
    for c in sorted(cells):
        if out and out[-1][0] == c[0] and out[-1][1] + out[-1][2] == c[1]:
            out[-1][2] += 1
        else:
            out.append([c[0], c[1], 1])
    return out


SIDES = (((0, 1), 0), ((1, 0), 90), ((0, -1), 180), ((-1, 0), 270))      # the open side, and the turn that faces it


def along(cells, open_, length):
    """[(middle (x, z) on the open edge, turn, scale along the run)] of the pieces standing along the cells `cells` wherever a side of one is in
    `open_`: each run of touching cells cut into as few lengths of at most `length` as cover it."""
    out = []
    for (dx, dz), turn in SIDES:
        lit = [(x, z) for x, z in cells if (x + dx, z + dz) in open_]
        keyed = [(z, x) for x, z in lit] if dz else lit
        for line, start, n in runs(keyed):
            count = -(-n // length)
            each = n / count
            for i in range(count):
                mid = start + each * (i + 0.5)
                edge = line + (1 if dx + dz > 0 else 0)
                out.append(((mid, edge) if dz else (edge, mid), turn, round(each / length, 4)))
    return out


def through(cells, length):
    """[(middle (x, z), turn, scale along the run)] of the pieces standing through the middle of `cells`: the cells that touch along x as runs that
    way, the rest as runs along z (a cell alone lies along x), each cut into as few lengths of at most `length` as cover it."""
    cells = set(cells)
    flat = {(x, z) for x, z in cells if (x - 1, z) in cells or (x + 1, z) in cells}
    lone = {(x, z) for x, z in cells - flat if (x, z - 1) not in cells and (x, z + 1) not in cells}
    out = []
    for turn, keyed in ((0, [(z, x) for x, z in flat | lone]), (90, list(cells - flat - lone))):
        for line, start, n in runs(keyed):
            count = -(-n // length)
            each = n / count
            for i in range(count):
                mid = start + each * (i + 0.5)
                out.append(((mid, line + 0.5) if not turn else (line + 0.5, mid), turn, round(each / length, 4)))
    return out
