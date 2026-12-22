"""Where a whole Let's Go scene (the S.S. Anne's deck) stands over FireRed's map: the scene's walking ground, as the cells its up-facing ground-level
triangles cover (in cells, the glb's raw units over UNIT), is turned a quarter at a time and slid until it covers the most of FireRed's walkable
cells. The rule of import_letsgo_rooms.scene_room (the room row's `scene_at` and `scene_turn` still win)."""
import json
import math
import struct

UNIT = 100.0
TURNS = (0, 90, 180, 270)


def _glb(path):
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    off = 20 + n
    ln = struct.unpack_from("<I", data, off)[0]
    return j, data[off + 8:off + 8 + ln]


def _accessor(j, blob, i):
    a = j["accessors"][i]
    bv = j["bufferViews"][a["bufferView"]]
    fmt = {5126: "f", 5123: "H", 5125: "I"}[a["componentType"]]
    nc = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    base = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    stride = bv.get("byteStride") or struct.calcsize("<" + fmt) * nc
    out = []
    for k in range(a["count"]):
        out.append(struct.unpack_from("<" + fmt * nc, blob, base + k * stride))
    return out


def _triangle_cells(a, b, c, shrink=0.0):
    """The cells (x, z) a triangle's samples (every half cell along its edges and across it) fall in (positions in raw units, UNIT to a cell).
    `shrink` draws the corners that much of the way to the middle first (the census of the deck's walk band: a piece cut exactly on a cell border
    belongs to the cell it lies in, not to the one beside it)."""
    if shrink:
        # a wall standing exactly on a cell border (the quad that closes a cut against the rock beside it) is the edge of the cells beside it, in none of them
        for axis in (0, 2):
            if abs(a[axis] - b[axis]) < 1e-3 and abs(a[axis] - c[axis]) < 1e-3 and abs((a[axis] / UNIT + 0.5) - round(a[axis] / UNIT + 0.5)) < 1e-4:
                return set()
        mid = [(a[i] + b[i] + c[i]) / 3 for i in range(3)]
        a, b, c = [tuple(p[i] + (mid[i] - p[i]) * shrink for i in range(3)) for p in (a, b, c)]
    cells = set()
    edge = max(math.dist(a, b), math.dist(b, c), math.dist(a, c))
    n = max(1, math.ceil(edge / (UNIT * 0.5)))
    for i in range(n + 1):
        for k in range(n + 1 - i):
            p, q = i / n, k / n
            x = a[0] + (b[0] - a[0]) * p + (c[0] - a[0]) * q
            z = a[2] + (b[2] - a[2]) * p + (c[2] - a[2]) * q
            cells.add((math.floor(x / UNIT + 0.5), math.floor(z / UNIT + 0.5)))
    return cells


def ground_parts(path, low=-5.0, high=75.0, up=True, span=False):
    """The scene's walking ground by part: {(mesh, primitive): (cells, material, uv_fit)}, the cells (x, z) that part's up-facing triangles whose
    middle lies between `low` and `high` raw units high cover, its material, and `uv_fit`: the 3 x 2 matrix (least squares over those
    triangles' corners) that takes a point (x, z, 1) in raw units to the part's picture coordinates, and the lowest raw y of those triangles.
    `up` False: triangles of every facing. `span` True: a triangle counts when any part of its height lies in [low, high), not only its middle."""
    import numpy as np
    j, blob = _glb(path)
    out = {}
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}   # a mesh no node draws (a part the importer left out) is no ground
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for pi, prim in enumerate(mesh["primitives"]):
            pos = _accessor(j, blob, prim["attributes"]["POSITION"])
            uv = _accessor(j, blob, prim["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in prim["attributes"] else None
            idx = [i[0] for i in _accessor(j, blob, prim["indices"])] if "indices" in prim else list(range(len(pos)))
            cells, rows, uvs, floor = set(), [], [], None
            for t in range(0, len(idx) - 2, 3):
                a, b, c = pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]
                u = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
                v = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
                ny = u[2] * v[0] - u[0] * v[2]
                mid = (a[1] + b[1] + c[1]) / 3
                ys = (a[1], b[1], c[1])
                if (up and ny <= 0) or not ((min(ys) < high - 1e-3 and max(ys) > low + 1e-3) if span else low <= mid < high):
                    continue
                floor = mid if floor is None else min(floor, mid)
                if uv:
                    for k in (idx[t], idx[t + 1], idx[t + 2]):
                        rows.append((pos[k][0], pos[k][2], 1.0))
                        uvs.append(uv[k])
                cells |= _triangle_cells(a, b, c, 0.02 if span else 0.0)
            if cells:
                fit = np.linalg.lstsq(np.array(rows), np.array(uvs), rcond=None)[0].tolist() if rows else None
                out[(mi, pi)] = (cells, prim.get("material"), fit, floor)
    return out


def ground_cells(path, low=-5.0, high=75.0):
    """The cells (x, z) the scene's up-facing triangles whose middle lies between `low` and `high` raw units high cover, and the lowest raw y of
    those triangles."""
    cells, floor = set(), None
    for c, _, _, f in ground_parts(path, low, high).values():
        cells |= c
        floor = f if floor is None else min(floor, f)
    return cells, floor


def well_covered(path, cells, low=-5.0, high=75.0, need=8):
    """The cells of `cells` (the scene's own, UNIT raw units to a cell) `need` of 16 samples of which (half, unless asked) the scene's up-facing ground covers (16 samples a cell). `ground_cells`
    counts a cell one corner of a plank touches: beside the S.S. Anne's deck that left walkable cells with no ground under them, and a sailor walking on air."""
    j, blob = _glb(path)
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    tris = []
    for mi, mesh in enumerate(j["meshes"]):
        for prim in mesh["primitives"] if mi in drawn else []:
            pos = _accessor(j, blob, prim["attributes"]["POSITION"])
            idx = [i[0] for i in _accessor(j, blob, prim["indices"])] if "indices" in prim else list(range(len(pos)))
            for t in range(0, len(idx) - 2, 3):
                a, b, c = pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]
                if (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) > 0 and low <= (a[1] + b[1] + c[1]) / 3 < high:
                    tris.append(((a[0], a[2]), (b[0], b[2]), (c[0], c[2])))

    def inside(p, t):
        sides = [(t[(k + 1) % 3][0] - t[k][0]) * (p[1] - t[k][1]) - (t[(k + 1) % 3][1] - t[k][1]) * (p[0] - t[k][0]) for k in range(3)]
        return all(s >= -1e-6 for s in sides) or all(s <= 1e-6 for s in sides)
    out = set()
    for x, z in cells:
        near = [t for t in tris if min(p[0] for p in t) < (x + 0.5) * UNIT and max(p[0] for p in t) > (x - 0.5) * UNIT
                and min(p[1] for p in t) < (z + 0.5) * UNIT and max(p[1] for p in t) > (z - 0.5) * UNIT]
        n = sum(any(inside(((x - 0.375 + 0.25 * i) * UNIT, (z - 0.375 + 0.25 * k) * UNIT), t) for t in near) for i in range(4) for k in range(4))
        if n >= need:
            out.add((x, z))
    return out


def fill_parts(parts, walk, covered, turn, slide):
    """Rule 1 of the deck rule: every walkable cell the scene's ground does not cover gets ground of the one part that covers the most walkable cells
    of the map (`parts` laid as the fit laid the scene: `turn`, `slide`). Returns [(the uncovered cells, that part's key)], none when every walkable
    cell is covered. A scene with no part over a walkable cell stops the import (no guess)."""
    ax, az = slide
    todo = sorted(c for c in walk if c not in covered)
    if not todo:
        return []
    score = {k: len(walk & {(x + ax, z + az) for x, z in turned(v[0], turn)}) for k, v in parts.items()}
    best = max(sorted(score), key=lambda k: score[k], default=None)
    if best is None or score[best] == 0:
        raise SystemExit("scene_fit: no part of the scene's ground covers a walkable cell: no part to take the ground from")
    return [(todo, best)]


def turned(cells, turn):
    """The cells turned `turn` degrees about the origin the way the game turns the scene (Bevy's rotation about Y)."""
    s, c = round(math.sin(math.radians(turn))), round(math.cos(math.radians(turn)))
    return {(x * c + z * s, -x * s + z * c) for x, z in cells}


def fit(floor, walk, reach=8):
    """(turn, (ax, az), covered, total): the turn and the whole-cell slide that make `floor` cover most of `walk`."""
    best = None
    wc = (sum(x for x, _ in walk) / len(walk), sum(z for _, z in walk) / len(walk))
    for turn in TURNS:
        f = turned(floor, turn)
        fc = (sum(x for x, _ in f) / len(f), sum(z for _, z in f) / len(f))
        bx, bz = round(wc[0] - fc[0]), round(wc[1] - fc[1])
        for dx in range(-reach, reach + 1):
            for dz in range(-reach, reach + 1):
                ax, az = bx + dx, bz + dz
                covered = sum(1 for x, z in walk if (x - ax, z - az) in f)
                key = (covered, -abs(dx) - abs(dz), -TURNS.index(turn))
                if best is None or key > best[0]:
                    best = (key, turn, (ax, az), covered)
    return best[1], best[2], best[3], len(walk)


def _split(poly, axis, v):
    """A convex polygon (vertices as flat lists: x, y, z, then the attributes) cut by the plane `axis` = v: (the part at or under it, the part at or over it),
    each a polygon or None; a cut edge's new vertex has every attribute interpolated."""
    below, above = [], []
    n = len(poly)
    for i in range(n):
        p, q = poly[i], poly[(i + 1) % n]
        dp, dq = p[axis] - v, q[axis] - v
        if dp <= 0:
            below.append(p)
        if dp >= 0:
            above.append(p)
        if (dp < 0 < dq) or (dq < 0 < dp):
            t = dp / (dp - dq)
            r = [a + (b - a) * t for a, b in zip(p, q)]
            r[axis] = v
            below.append(r)
            above.append(r)
    return (below if len(below) >= 3 else None), (above if len(above) >= 3 else None)


def _pieces(tri, low, high):
    """The triangle (three flat vertices) cut on the cell borders (the half cells of the scene's own units) and at heights `low` and `high`."""
    pieces = [list(tri)]
    for axis in (0, 2, 1):
        vs = [v[axis] for v in tri]
        lo, hi = min(vs), max(vs)
        if axis == 1:
            planes = [y for y in (low, high) if lo < y < hi]
        else:
            planes = [(k + 0.5) * UNIT for k in range(math.floor(lo / UNIT + 0.5), math.floor(hi / UNIT + 0.5))]
            planes = [v for v in planes if lo < v < hi]
        for v in planes:
            nxt = []
            for pc in pieces:
                for part in _split(pc, axis, v):
                    if part:
                        nxt.append(part)
            pieces = nxt
    return pieces


def _area(pc):
    a = pc[0]
    tot = 0.0
    for k in range(1, len(pc) - 1):
        u = [pc[k][i] - a[i] for i in range(3)]
        w = [pc[k + 1][i] - a[i] for i in range(3)]
        c = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        tot += math.sqrt(sum(x * x for x in c)) / 2
    return tot


def _on_border(pc):
    """Whether the polygon stands wholly on one cell border (a wall exactly between two cells: the quad that closes a cut against the rock beside it):
    it is the edge of the cells beside it, in none of them."""
    for axis in (0, 2):
        v = pc[0][axis]
        if all(abs(p[axis] - v) < 1e-3 for p in pc) and abs((v / UNIT + 0.5) - round(v / UNIT + 0.5)) < 1e-4:
            return True
    return False


def under_clearance(path, walk, turn, slide, floor_y, head, clearance):
    """Deck rule 4: {part name: (the walkable cells it stands lower than the clearance over, its lowest and highest point over those cells in cells
    measured from the floor)}: the scene's triangles (any facing) are split on the cell borders and at `head` over the floor (what is at or under the
    ground is no obstacle: world_fit.HIGH) and at `clearance` over it (both in cells, world_fit), laid on the map as the fit laid the scene (`turn`,
    `slide`); a part with a piece in that band whose middle is over a walkable cell is listed with that cell. The lowest and highest point are of every
    such triangle whole, whatever its height, so hull under the floor and wall above it can be told apart. A part that does is listed; none is left out."""
    j, blob = _glb(path)
    ax, az = slide
    low, high = floor_y + head * UNIT, floor_y + clearance * UNIT
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    out = {}
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        name = mesh.get("name") or f"mesh{mi}"
        for prim in mesh["primitives"]:
            pos = _accessor(j, blob, prim["attributes"]["POSITION"])
            idx = [i[0] for i in _accessor(j, blob, prim["indices"])] if "indices" in prim else list(range(len(pos)))
            for t in range(0, len(idx) - 2, 3):
                tri = [pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]]
                ys = [(v[1] - floor_y) / UNIT for v in tri]
                if not (min(v[1] for v in tri) < high - 1e-3 and max(v[1] for v in tri) > low + 1e-3):
                    continue
                here = set()
                for pc in _pieces([list(v) for v in tri], low, high):
                    if _area(pc) < 1e-4 or _on_border(pc):
                        continue
                    cx, cy, cz = (sum(v[k] for v in pc) / len(pc) for k in range(3))
                    if low <= cy < high:
                        (qx, qz), = turned({(math.floor(cx / UNIT + 0.5), math.floor(cz / UNIT + 0.5))}, turn)
                        if (qx + ax, qz + az) in walk:
                            here.add((qx + ax, qz + az))
                if here:
                    lo, hi, cells = out.get(name, (None, None, set()))
                    out[name] = (min(ys) if lo is None else min(lo, min(ys)), max(ys) if hi is None else max(hi, max(ys)), cells | here)
    return {k: (sorted(v[2]), round(v[0], 2), round(v[1], 2)) for k, v in out.items()}
