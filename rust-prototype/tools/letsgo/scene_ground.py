"""Cuts and small made things on a scene or building glb: the sea of an open-air scene reaching the horizon, a building cut over the cells FireRed leaves
open (`cut_over_cells`), the dark inside an opening, and a mirrored or turned copy."""
import glb_stage
import json
import math
import struct

import scene_fit

UNIT = 100.0


def _read(path):
    data = bytearray(open(path, "rb").read())
    jlen = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(bytes(data[20:20 + jlen]))
    off = 20 + jlen
    blen = struct.unpack_from("<I", data, off)[0]
    return j, bytearray(data[off + 8:off + 8 + blen])


def _write(path, j, blob):
    blob += b"\0" * (-len(blob) % 4)
    j["buffers"][0]["byteLength"] = len(blob)
    body = json.dumps(j, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    out = bytearray(b"glTF") + struct.pack("<II", 2, 12 + 8 + len(body) + 8 + len(blob))
    out += struct.pack("<I", len(body)) + b"JSON" + body + struct.pack("<I", len(blob)) + b"BIN\0" + blob
    glb_stage.put(path, bytes(out))


def _add(j, blob, raw, kind, comp, target, count, minmax=None):
    while len(blob) % 4:
        blob.append(0)
    j["bufferViews"].append(dict(buffer=0, byteOffset=len(blob), byteLength=len(raw), target=target))
    blob += raw
    a = dict(bufferView=len(j["bufferViews"]) - 1, componentType=comp, count=count, type=kind)
    if minmax:
        a["min"], a["max"] = minmax
    j["accessors"].append(a)
    return len(j["accessors"]) - 1


SEA_MATERIAL = "sea_com"      # the S.S. Anne deck's sea sheet (nodes umi_panel*)
HORIZON = 600.0               # cells from the sheet's middle: past the camera's sight on every side
HORIZON = 600.0               # cells from the sheet's middle: past the camera's sight on every side


def sea_to_horizon(path, material=SEA_MATERIAL, reach=HORIZON):
    """BUG-eb16ea34: the sea sheet ended in a straight edge with sky beside it. Its outer edge (the vertices on the box of all its meshes, read and written
    through the nodes above them: the file's root scales them to cells) goes out `reach` cells from its middle; the seams between its panels stay."""
    import numpy as np
    j, blob = _read(path)
    worlds = {}

    def walk(i, m):
        nd = j["nodes"][i]
        here = np.eye(4)
        if "matrix" in nd:
            here = np.array(nd["matrix"], float).reshape(4, 4).T
        else:
            x, y, z, w = nd.get("rotation", [0, 0, 0, 1])
            here[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) @ np.diag(nd.get("scale", [1, 1, 1]))
            here[:3, 3] = nd.get("translation", [0, 0, 0])
        m = m @ here
        if "mesh" in nd:
            worlds[nd["mesh"]] = m
        for c in nd.get("children", []):
            walk(c, m)
    for r in j["scenes"][j.get("scene", 0)]["nodes"]:
        walk(r, np.eye(4))

    def read(a, width):
        acc = j["accessors"][a]
        view = j["bufferViews"][acc["bufferView"]]
        off = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        step = view.get("byteStride", 4 * width)
        return np.array([struct.unpack_from("<%df" % width, blob, off + step * k) for k in range(acc["count"])], float)
    sheets = []
    for mi, mesh in enumerate(j["meshes"]):
        for prim in mesh["primitives"]:
            if mi in worlds and j["materials"][prim["material"]]["name"].split("|")[0] == material:      # (a converted material is "name|shader")
                local = read(prim["attributes"]["POSITION"], 3)
                sheets.append((prim, worlds[mi], (np.c_[local, np.ones(len(local))] @ worlds[mi].T)[:, :3]))
    if not sheets:
        return 0
    every = np.concatenate([w for _, _, w in sheets])
    lo, hi = every.min(axis=0), every.max(axis=0)
    mid = (lo + hi) / 2
    for prim, m, world in sheets:
        out = world.copy()
        for axis in (0, 2):
            out[world[:, axis] <= lo[axis] + 0.01, axis] = mid[axis] - reach
            out[world[:, axis] >= hi[axis] - 0.01, axis] = mid[axis] + reach
        back = (np.c_[out, np.ones(len(out))] @ np.linalg.inv(m).T)[:, :3]
        flat = back.astype("<f4")
        prim["attributes"] = dict(prim["attributes"], POSITION=_add(j, blob, flat.tobytes(), "VEC3", 5126, 34962, len(flat),
                                                                     ([float(v) for v in flat.min(axis=0)], [float(v) for v in flat.max(axis=0)])))
        if "TEXCOORD_0" in prim["attributes"]:      # the picture goes on at the same size over the wider sheet
            uv = read(prim["attributes"]["TEXCOORD_0"], 2)
            at = np.c_[world[:, 0], world[:, 2], np.ones(len(world))]
            fit = np.linalg.lstsq(at, uv, rcond=None)[0]
            if np.abs(at @ fit - uv).max() < 0.01:
                wide = (np.c_[out[:, 0], out[:, 2], np.ones(len(out))] @ fit).astype("<f4")
                prim["attributes"]["TEXCOORD_0"] = _add(j, blob, wide.tobytes(), "VEC2", 5126, 34962, len(wide))
    _write(path, j, blob)
    return len(sheets)


MARGIN = 0.04      # D-1152: the cut reaches this far past a cell's border into the cells beside it, so what is left has its edge in them, not on the border


def _world_pieces(tri, low, high, extra=((), ())):
    """`scene_fit._pieces` for a triangle in tile coordinates (a cell's border at k + 0.5): cut on the cell borders and at heights `low` and `high`."""
    pieces = [list(tri)]
    for axis in (0, 2, 1):
        vs = [v[axis] for v in tri]
        lo, hi = min(vs), max(vs)
        if axis == 1:
            planes = [y for y in (low, high) if lo < y < hi]
        else:
            planes = [k + 0.5 for k in range(math.floor(lo + 0.5), math.floor(hi + 0.5))] + list(extra[0 if axis == 0 else 1])
            planes = sorted({round(v, 6) for v in planes if lo < v < hi})
        for v in planes:
            nxt = []
            for pc in pieces:
                for part in scene_fit._split(pc, axis, v):
                    if part:
                        nxt.append(part)
            pieces = nxt
    return pieces


def _on_cell_border(pc):
    """Whether a polygon in tile coordinates stands wholly on one cell border (x or z = k + 0.5): a wall exactly between two cells, such as the quad that closes a
    cut, is the edge of the cells beside it and in none of them (as `scene_fit._on_border` has it for a scene)."""
    for axis in (0, 2):
        v = pc[0][axis]
        if all(abs(p[axis] - v) < 1e-4 for p in pc) and abs((v - 0.5) - round(v - 0.5)) < 1e-4:
            return True
    return False


def cut_over_cells(path, cells, blocked, ground, low=0.25, high=2.0):
    """BUG-268a6413 (D-1152, the cut of the deck, #1185, for a building): a placed building's glb (the scene of one building under its `letsgo_root` node,
    which puts model units on FireRed's tile coordinates) is cut over the cells `cells` that it covers and FireRed lets one walk on: every triangle of every
    drawn part is split on the cell borders and at `low` and `high` over the ground (`ground(x, z)`, tiles, read at the triangle's middle as the placement's
    measure reads it); the pieces that lie in that band over `cells` are dropped, the rest stay as they were (what stands above `high` stays: eaves, D-617; what
    is under `low` stays: the foot). Where a part is cut away from a cell and still stands in the band over a cell FireRed blocks (`blocked`, a set of cells)
    beside it, the cut is closed with a quad on the border from the ground up to the height of what was cut (at most `high`), in the part's own material
    (SF-6). A cell is (round(x), round(z)): its border at k + 0.5. Returns ({part name: pieces dropped}, {part name: closing quads made})."""
    j, blob = _read(path)
    root = next((n for n in j["nodes"] if n.get("name") == "letsgo_root"), None)
    if root is None:
        raise SystemExit(f"scene_ground: {path} has no letsgo_root node: the building is not cut")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    for nd in j["nodes"]:
        if nd is not root and ("mesh" in nd) and any(k in nd for k in ("translation", "rotation", "scale", "matrix")):
            raise SystemExit(f"scene_ground: the node {nd.get('name')} of {path} has a transform of its own: the building is not cut")
    cells = {tuple(c) for c in cells}
    margins = (sorted({c[0] + d * (0.5 + MARGIN) for c in cells for d in (-1, 1)}), sorted({c[1] + d * (0.5 + MARGIN) for c in cells for d in (-1, 1)}))
    inside = lambda cx, cz: next((c for c in sorted(cells) if abs(cx - c[0]) < 0.5 + MARGIN - 1e-6 and abs(cz - c[1]) < 0.5 + MARGIN - 1e-6), None)
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    body = bytes(blob)
    to_world = lambda v: [tx + sc * v[0], sc * v[1], tz + sc * v[2]] + list(v[3:])
    to_local = lambda v: [(v[0] - tx) / sc, v[1] / sc, (v[2] - tz) / sc] + list(v[3:])
    dropped, closed = {}, {}
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        name = mesh.get("name") or f"mesh{mi}"
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            keys = ["POSITION"] + [k for k in sorted(attrs) if k != "POSITION"]
            cols = {}
            for k in keys:
                acc = j["accessors"][attrs[k]]
                if acc["componentType"] != 5126:
                    raise SystemExit(f"scene_ground: the part {name} has {k} that is not floats ({acc['componentType']}): not cut")
                cols[k] = scene_fit._accessor(j, body, attrs[k])
            widths = [len(cols[k][0]) for k in keys]
            n_old = len(cols["POSITION"])
            flat = [[c for k in keys for c in cols[k][i]] for i in range(n_old)]
            idx = [i[0] for i in scene_fit._accessor(j, body, prim["indices"])] if "indices" in prim else list(range(n_old))
            out_idx, extra = [], []
            cut_cells, held = {}, set()
            changed = False

            def add(pc):
                base = n_old + len(extra)
                extra.extend(to_local(v) for v in pc)
                return [base + k for k in range(len(pc))]
            for t in range(0, len(idx) - 2, 3):
                tri = [to_world(flat[idx[t]]), to_world(flat[idx[t + 1]]), to_world(flat[idx[t + 2]])]
                g = ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
                lo_y, hi_y = g + low, g + high
                ys = [v[1] for v in tri]
                if not (min(ys) < hi_y - 1e-3 and max(ys) > lo_y + 1e-3):
                    out_idx += idx[t:t + 3]
                    continue
                xs, zs = [v[0] for v in tri], [v[2] for v in tri]
                near = any(min(xs) < c[0] + 0.5 + MARGIN and max(xs) > c[0] - 0.5 - MARGIN and min(zs) < c[1] + 0.5 + MARGIN and max(zs) > c[1] - 0.5 - MARGIN for c in cells)
                if not near:
                    out_idx += idx[t:t + 3]
                    if (cx0 := (math.floor(sum(xs) / 3 + 0.5), math.floor(sum(zs) / 3 + 0.5))) and lo_y <= sum(ys) / 3 < hi_y:
                        held.add(cx0)
                    continue
                kept, gone = [], []
                for pc in _world_pieces(tri, lo_y, hi_y, margins):
                    if scene_fit._area(pc) < 1e-6:
                        continue
                    cx = sum(v[0] for v in pc) / len(pc)
                    cy = sum(v[1] for v in pc) / len(pc)
                    cz = sum(v[2] for v in pc) / len(pc)
                    s = (math.floor(cx + 0.5), math.floor(cz + 0.5))
                    inband = lo_y <= cy < hi_y
                    cut_s = inside(cx, cz) if inband else None
                    if cut_s is not None:
                        gone.append((cut_s, pc))
                    else:
                        kept.append(pc)
                        if inband:
                            held.add(s)
                if not gone:
                    out_idx += idx[t:t + 3]
                    continue
                changed = True
                dropped[name] = dropped.get(name, 0) + len(gone)
                for s, pc in gone:
                    rec = cut_cells.setdefault(s, [0.0, [], g])
                    rec[0] = max(rec[0], min(max(v[1] for v in pc), hi_y))
                    uv_at = keys.index("TEXCOORD_0") if "TEXCOORD_0" in keys else None
                    if uv_at is not None:
                        off = sum(widths[:uv_at])
                        rec[1] += [v[off:off + 2] for v in pc]
                for pc in kept:
                    ids = add(pc)
                    for k in range(1, len(ids) - 1):
                        out_idx += [ids[0], ids[k], ids[k + 1]]
            for s, (top, uvs, g) in sorted(cut_cells.items()):
                floor = ground(*s)
                if top <= floor + 1e-3:
                    continue
                for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nb = (s[0] + d[0], s[1] + d[1])
                    if nb not in blocked or nb not in held:
                        continue
                    reach = 0.5 + MARGIN
                    x0 = x1 = s[0] + reach * d[0]
                    z0 = z1 = s[1] + reach * d[1]
                    if d[0]:
                        z0, z1 = s[1] - reach, s[1] + reach
                    else:
                        x0, x1 = s[0] - reach, s[0] + reach
                    corners = [(x0, floor, z0), (x1, floor, z1), (x1, top, z1), (x0, top, z0)]
                    u = [corners[1][i] - corners[0][i] for i in range(3)]
                    w = [corners[2][i] - corners[0][i] for i in range(3)]
                    nrm = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
                    if nrm[0] * -d[0] + nrm[2] * -d[1] < 0:
                        corners.reverse()
                    verts = []
                    for cpos in corners:
                        v = []
                        for k, wd in zip(keys, widths):
                            if k == "POSITION":
                                v += list(cpos)
                            elif k == "NORMAL":
                                v += [float(-d[0]), 0.0, float(-d[1])]
                            elif k == "TEXCOORD_0" and uvs:
                                v += [sum(q[0] for q in uvs) / len(uvs), sum(q[1] for q in uvs) / len(uvs)]
                            elif k.startswith("COLOR") and wd:
                                v += [1.0] * wd
                            else:
                                v += [0.0] * wd
                        verts.append(v)
                    ids = add(verts)
                    out_idx += [ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]
                    closed[name] = closed.get(name, 0) + 1
                    changed = True
            if not changed:
                continue
            allv = flat + extra
            pos_i = 0
            for k, wd in zip(keys, widths):
                raw = b"".join(struct.pack("<%df" % wd, *v[pos_i:pos_i + wd]) for v in allv)
                kind = {2: "VEC2", 3: "VEC3", 4: "VEC4"}[wd]
                mm = None
                if k == "POSITION":
                    mm = ([min(v[c] for v in allv) for c in range(3)], [max(v[c] for v in allv) for c in range(3)])
                attrs[k] = _add(j, blob, raw, kind, 5126, 34962, len(allv), mm)
                pos_i += wd
            prim["indices"] = _add(j, blob, struct.pack("<%dI" % len(out_idx), *out_idx), "SCALAR", 5125, 34963, len(out_idx))
    if dropped:
        _write(path, j, blob)
    return dropped, closed


def world_tris(path):
    """The triangles of a placed building's glb in tile coordinates (its `letsgo_root` node's translation and uniform scale applied), each three (x, y, z)."""
    j, blob = _read(path)
    root = next(n for n in j["nodes"] if n.get("name") == "letsgo_root")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    out = []
    for mesh in j["meshes"]:
        for prim in mesh["primitives"]:
            pos = scene_fit._accessor(j, bytes(blob), prim["attributes"]["POSITION"])
            idx = [i[0] for i in scene_fit._accessor(j, bytes(blob), prim["indices"])] if "indices" in prim else list(range(len(pos)))
            for t in range(0, len(idx) - 2, 3):
                out.append([(tx + sc * pos[i][0], sc * pos[i][1], tz + sc * pos[i][2]) for i in idx[t:t + 3]])
    return out


def dark_pocket(path, face, side, depth, floor, height, half=0.5, shade=(0.02, 0.02, 0.02)):
    """BUG-2071c0c1: the dark inside of an opening cut into a building's wall: a floor-to-`height` box of four dark quads (back, two sides, top), open to the
    front, drawn from the inside only, `depth` cells deep from the wall face `face` (x, z in tiles) along `side` (the unit step into the wall), `half` cells either side of its middle.
    Written into the glb under its root node (the building's `letsgo_root`: model units on tile coordinates), one dark material, both sides drawn."""
    j, blob = _read(path)
    root_i = next(i for i, n in enumerate(j["nodes"]) if n.get("name") == "letsgo_root")
    tx, _, tz = j["nodes"][root_i].get("translation", [0.0, 0.0, 0.0])
    sc = j["nodes"][root_i].get("scale", [1.0])[0]
    fx, fz = face
    sx, sz = side
    px, pz = -sz, sx      # along the wall
    def pt(u, v, y):      # u along the wall from the face's middle, v into the wall
        return (fx + px * u + sx * v, y, fz + pz * u + sz * v)
    y0, y1 = floor, floor + height
    quads = [(pt(-half, depth, y0), pt(half, depth, y0), pt(half, depth, y1), pt(-half, depth, y1)),
             (pt(-half, 0, y0), pt(-half, depth, y0), pt(-half, depth, y1), pt(-half, 0, y1)),
             (pt(half, 0, y0), pt(half, depth, y0), pt(half, depth, y1), pt(half, 0, y1)),
             (pt(-half, 0, y1), pt(half, 0, y1), pt(half, depth, y1), pt(-half, depth, y1))]
    mid = pt(0, depth / 2.0, floor + height / 2.0)

    def facing(q):      # wound so that its front is toward the pocket's middle
        a, b = [q[1][k] - q[0][k] for k in range(3)], [q[3][k] - q[0][k] for k in range(3)]
        n = (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
        return q if sum(n[k] * (mid[k] - q[0][k]) for k in range(3)) > 0 else (q[0], q[3], q[2], q[1])
    # one side only: from behind (the camera in the house, RED stepping out of it) the box is not there (BUG-2601b098)
    _write_dark(path, j, blob, root_i, tx, tz, sc, [facing(q) for q in quads], shade, both=False)


def dark_sheet(path, a, b, y0, y1, shade=(0.02, 0.02, 0.02)):
    """CAVE-GATE-OPEN-1221: a flat dark sheet from the point `a` to the point `b` (x, z in tiles) and from height `y0` to `y1`, written into the glb of a cave gate
    under its root node as `dark_pocket` writes its box: the black mouth of the way in, one dark material, both sides drawn."""
    j, blob = _read(path)
    root_i = next(i for i, n in enumerate(j["nodes"]) if n.get("name") == "letsgo_root")
    tx, _, tz = j["nodes"][root_i].get("translation", [0.0, 0.0, 0.0])
    sc = j["nodes"][root_i].get("scale", [1.0])[0]
    quad = ((a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1]))
    _write_dark(path, j, blob, root_i, tx, tz, sc, [quad], shade)


def _write_dark(path, j, blob, root_i, tx, tz, sc, quads, shade, name='dark_inside', both=True):
    pos, idx = [], []
    for q in quads:
        base = len(pos)
        for x, y, z in q:
            pos.append(((x - tx) / sc, y / sc, (z - tz) / sc))
        idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    flat = lambda vs: b"".join(struct.pack("<%df" % len(v), *v) for v in vs)
    mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
    attrs = dict(POSITION=_add(j, blob, flat(pos), "VEC3", 5126, 34962, len(pos), mm),
                 NORMAL=_add(j, blob, flat([(0.0, 1.0, 0.0)] * len(pos)), "VEC3", 5126, 34962, len(pos)),
                 TEXCOORD_0=_add(j, blob, flat([(0.0, 0.0)] * len(pos)), "VEC2", 5126, 34962, len(pos)))
    ind = _add(j, blob, struct.pack("<%dH" % len(idx), *idx), "SCALAR", 5123, 34963, len(idx))
    j.setdefault("materials", []).append(dict(name=name, doubleSided=both, pbrMetallicRoughness=dict(
        baseColorFactor=[shade[0], shade[1], shade[2], 1.0], metallicFactor=0.0, roughnessFactor=1.0)))
    j["meshes"].append(dict(name=name, primitives=[dict(attributes=attrs, indices=ind, material=len(j["materials"]) - 1)]))
    j["nodes"].append(dict(name=name, mesh=len(j["meshes"]) - 1))
    j["nodes"][root_i].setdefault("children", []).append(len(j["nodes"]) - 1)
    _write(path, j, blob)


def mirror_glb(path, axis, plane):
    """BUG-bab8a30e (a house that stands past its way out, area_rules.past_the_warp): a placed building's glb reflected in the plane `axis` (0 = x, 2 = z) =
    `plane` (tile coordinates). Positions are reflected, normals flip along the axis, tangents too (and their handedness), and the triangles' winding turns so
    the faces still face outward. Heights and picture coordinates stay."""
    j, blob = _read(path)
    root = next((n for n in j["nodes"] if n.get("name") == "letsgo_root"), None)
    if root is None:
        raise SystemExit(f"scene_ground: {path} has no letsgo_root node: the building is not mirrored")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    origin = tx if axis == 0 else tz
    c = 0 if axis == 0 else 2
    body = bytes(blob)
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    done_attr, done_idx = {}, {}
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            for k in ("POSITION", "NORMAL", "TANGENT"):
                if k not in attrs:
                    continue
                acc = attrs[k]
                if (k, acc) in done_attr:
                    attrs[k] = done_attr[(k, acc)]
                    continue
                if j["accessors"][acc]["componentType"] != 5126:
                    raise SystemExit(f"scene_ground: the part has {k} that is not floats: not mirrored")
                vs = [list(v) for v in scene_fit._accessor(j, body, acc)]
                for v in vs:
                    if k == "POSITION":
                        v[c] = 2.0 * (plane - origin) / sc - v[c]
                    else:
                        v[c] = -v[c]
                        if k == "TANGENT":
                            v[3] = -v[3]
                raw = b"".join(struct.pack("<%df" % len(v), *v) for v in vs)
                mm = ([min(v[i] for v in vs) for i in range(3)], [max(v[i] for v in vs) for i in range(3)]) if k == "POSITION" else None
                kind = {3: "VEC3", 4: "VEC4"}[len(vs[0])]
                done_attr[(k, acc)] = attrs[k] = _add(j, blob, raw, kind, 5126, 34962, len(vs), mm)
            if "indices" in prim:
                acc = prim["indices"]
                if acc not in done_idx:
                    idx = [i[0] for i in scene_fit._accessor(j, body, acc)]
                    for t in range(0, len(idx) - 2, 3):
                        idx[t + 1], idx[t + 2] = idx[t + 2], idx[t + 1]
                    done_idx[acc] = _add(j, blob, struct.pack("<%dI" % len(idx), *idx), "SCALAR", 5125, 34963, len(idx))
                prim["indices"] = done_idx[acc]
            else:
                n = len(scene_fit._accessor(j, body, attrs["POSITION"]))
                idx = [i for t in range(0, n - 2, 3) for i in (t, t + 2, t + 1)]
                prim["indices"] = _add(j, blob, struct.pack("<%dI" % len(idx), *idx), "SCALAR", 5125, 34963, len(idx))
    _write(path, j, blob)


def turn_glb(path, turns, pivot):
    """BUG (Route 10's back opening: the kit's doorway frames open to the south only): a placed building's glb turned `turns` quarter turns about the vertical
    through `pivot` (tile x, z), by the right-hand rule about +y: a point (x, z) goes to (x cos + z sin, -x sin + z cos) about the pivot, so one turn takes
    +z (south) to +x (east). Positions and the vectors of their faces (normals, tangents) turn with them; heights, windings and picture coordinates stay."""
    turns %= 4
    if turns == 0:
        return
    c, sn = (0, 1, 0, -1)[(turns + 1) % 4], (0, 1, 0, -1)[turns % 4]
    j, blob = _read(path)
    root = next((n for n in j["nodes"] if n.get("name") == "letsgo_root"), None)
    if root is None:
        raise SystemExit(f"scene_ground: {path} has no letsgo_root node: the building is not turned")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    px, pz = pivot
    body = bytes(blob)
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    done = {}
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            for k in ("POSITION", "NORMAL", "TANGENT"):
                if k not in attrs:
                    continue
                acc = attrs[k]
                if (k, acc) in done:
                    attrs[k] = done[(k, acc)]
                    continue
                if j["accessors"][acc]["componentType"] != 5126:
                    raise SystemExit(f"scene_ground: the part has {k} that is not floats: not turned")
                vs = [list(v) for v in scene_fit._accessor(j, body, acc)]
                for v in vs:
                    if k == "POSITION":
                        x, z = tx + sc * v[0] - px, tz + sc * v[2] - pz
                        x, z = px + x * c + z * sn, pz - x * sn + z * c
                        v[0], v[2] = (x - tx) / sc, (z - tz) / sc
                    else:
                        v[0], v[2] = v[0] * c + v[2] * sn, -v[0] * sn + v[2] * c
                raw = b"".join(struct.pack("<%df" % len(v), *v) for v in vs)
                mm = ([min(v[i] for v in vs) for i in range(3)], [max(v[i] for v in vs) for i in range(3)]) if k == "POSITION" else None
                kind = {3: "VEC3", 4: "VEC4"}[len(vs[0])]
                done[(k, acc)] = attrs[k] = _add(j, blob, raw, kind, 5126, 34962, len(vs), mm)
    _write(path, j, blob)


