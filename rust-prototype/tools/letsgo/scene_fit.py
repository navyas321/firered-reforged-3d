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


def ground_parts(path, low=-5.0, high=75.0):
    """The scene's walking ground by part: {(mesh, primitive): (cells, material, uv_fit)}, the cells (x, z) that part's up-facing triangles whose
    middle lies between `low` and `high` raw units high cover, its material, and `uv_fit`: the 3 x 2 matrix (least squares over those
    triangles' corners) that takes a point (x, z, 1) in raw units to the part's picture coordinates, and the lowest raw y of those triangles."""
    import numpy as np
    j, blob = _glb(path)
    out = {}
    for mi, mesh in enumerate(j["meshes"]):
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
                if ny <= 0 or not low <= mid < high:
                    continue
                floor = mid if floor is None else min(floor, mid)
                if uv:
                    for k in (idx[t], idx[t + 1], idx[t + 2]):
                        rows.append((pos[k][0], pos[k][2], 1.0))
                        uvs.append(uv[k])
                edge = max(math.dist(a, b), math.dist(b, c), math.dist(a, c))
                n = max(1, math.ceil(edge / (UNIT * 0.5)))
                for i in range(n + 1):
                    for k in range(n + 1 - i):
                        p, q = i / n, k / n
                        x = a[0] + (b[0] - a[0]) * p + (c[0] - a[0]) * q
                        z = a[2] + (b[2] - a[2]) * p + (c[2] - a[2]) * q
                        cells.add((math.floor(x / UNIT + 0.5), math.floor(z / UNIT + 0.5)))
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
