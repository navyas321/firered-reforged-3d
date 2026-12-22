"""Rule 1 of the open-air scene room (design ROOMS-ss-anne-deck-rule): every walkable cell of FireRed's map has ground. The cells the scene's own ground
does not cover get one floor quad each, of the one part that covers the most walkable cells (`scene_fit.fill_parts`), written into the scene's
glb as one more mesh under its root node, in the part's own material and picture coordinates (the part's least-squares map from position to picture).
The quads are laid at the part's own floor height. What the scene holds under such a cell (sea, hull, nothing) is returned, so a quad that hangs over
open sea is listed and not hidden."""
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
    open(path, "wb").write(bytes(out))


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


RIM_WIDE, RIM_HIGH, RIM_DEEP = 0.14, 0.3, 0.6      # cells: the deck's edge board round planks laid past the model's deck: as wide, over the floor, down the side
RIM_NODE = "body_white"      # the hull's top, whose material the board wears


def deck_edge(path, filled, walk, floored, turn, slide, floor_y):
    """BUG-eb16ea34: planks laid under walkable cells past the model's deck (`filled`, map cells) stuck out over the sea beyond its edge, which still ran
    across them. There the edge moves out to the planks: what of the scene stands low over those cells is cut (`cut_walk_band`), and a board is stood along
    every side of them that borders neither a walkable cell nor a cell the model floors (`floored`). Returns how many sides got a board."""
    if not filled:
        return 0
    filled = {tuple(c) for c in filled}
    cut_walk_band(path, filled, set(), turn, slide, floor_y, 0.02, 1.2)
    j, blob = _read(path)
    mine = [p["material"] for n in j["nodes"] if RIM_NODE in n.get("name", "") and "mesh" in n for p in j["meshes"][n["mesh"]]["primitives"]]
    material = mine[0] if mine else next(p["material"] for m in j["meshes"] if m.get("name") == "deck_ground_fill" for p in m["primitives"])
    pos, nor, uvs, idx = [], [], [], []

    def face(corners, normal):
        base = len(pos)
        for x, y, z in corners:
            pos.append((x * UNIT, floor_y + y * UNIT, z * UNIT))
            nor.append(normal)
            uvs.append((x + z, y))
        idx.extend(base + k for k in (0, 1, 2, 0, 2, 3))
    sides = 0
    for c in sorted(filled):
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nb = (c[0] + dx, c[1] + dz)
            if nb in walk or nb in floored:
                continue
            sides += 1
            sx, sz = unturned(c, turn, slide)
            (ox, oz), = scene_fit.turned({(dx, dz)}, -turn)
            # u runs along the side, v outward from the cell's border
            at = lambda u, v, y: (sx + ox * (0.5 + v) - oz * u, y, sz + oz * (0.5 + v) + ox * u)
            for v, out in ((0.0, -1), (RIM_WIDE, 1)):
                face([at(-.5, v, -RIM_DEEP), at(.5, v, -RIM_DEEP), at(.5, v, RIM_HIGH), at(-.5, v, RIM_HIGH)][::out], (ox * out, 0.0, oz * out))
            face([at(-.5, 0, RIM_HIGH), at(-.5, RIM_WIDE, RIM_HIGH), at(.5, RIM_WIDE, RIM_HIGH), at(.5, 0, RIM_HIGH)][::-1], (0.0, 1.0, 0.0))
    if not sides:
        return 0
    flat = lambda vs: b"".join(struct.pack("<%df" % len(v), *v) for v in vs)
    mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
    attrs = dict(POSITION=_add(j, blob, flat(pos), "VEC3", 5126, 34962, len(pos), mm), NORMAL=_add(j, blob, flat(nor), "VEC3", 5126, 34962, len(nor)),
                 TEXCOORD_0=_add(j, blob, flat(uvs), "VEC2", 5126, 34962, len(uvs)))
    ind = _add(j, blob, struct.pack("<%dH" % len(idx), *idx), "SCALAR", 5123, 34963, len(idx))
    root = j["scenes"][j.get("scene", 0)]["nodes"][0]
    j["meshes"].append(dict(name="deck_edge", primitives=[dict(attributes=attrs, indices=ind, material=material)]))
    j["nodes"].append(dict(name="deck_edge", mesh=len(j["meshes"]) - 1))
    j["nodes"][root].setdefault("children", []).append(len(j["nodes"]) - 1)
    _write(path, j, blob)
    return sides


def unturned(cell, turn, slide):
    """The scene's cell (the glb's raw units over UNIT) that stands on map cell `cell` once the scene is turned `turn` degrees and slid `slide`."""
    x, z = cell[0] - slide[0], cell[1] - slide[1]
    (qx, qz), = scene_fit.turned({(x, z)}, -turn)
    return qx, qz


def what_is_under(every, names, scene_cell):
    """The names of the scene's parts (any height) that have a triangle over `scene_cell`: what the scene holds under a filled cell. `every` is
    `scene_fit.ground_parts(path, -1e9, 1e9, up=False)`, `names` the glb's mesh names."""
    return sorted({names[mi] for (mi, pi), v in every.items() if scene_cell in v[0]})


FILL_UNDER = 0.4      # raw units: a filled quad lies a hair under the planks it may run into, never in their plane


def fill(path, parts, runs, turn, slide):
    """Writes the quads of `runs` ([(cells, part key)], from `scene_fit.fill_parts`) into the glb at `path`. Returns [(map cell, part name, [parts
    under it])] for every cell filled. `parts` is `scene_fit.ground_parts` of the same glb."""
    j, blob = _read(path)
    listing = []
    every = scene_fit.ground_parts(path, -1e9, 1e9, up=False)
    names = [m.get("name") or f"mesh{i}" for i, m in enumerate(j["meshes"])]
    root = j["scenes"][j["scene"]]["nodes"][0] if "scene" in j else j["scenes"][0]["nodes"][0]
    for key in sorted({k for _, k in runs}):
        cells = [c for run, k in runs if k == key for c in run]
        cells_, material, fit, floor = parts[key]
        if fit is None:
            raise SystemExit(f"scene_ground: the part {key} has no picture coordinates to lay its ground by")
        src = j["meshes"][key[0]]["primitives"][key[1]]["attributes"]
        pos, nor, uvs, idx = [], [], [], []
        for c in cells:
            sx, sz = unturned(c, turn, slide)
            corners = [(sx - .5, sz - .5), (sx - .5, sz + .5), (sx + .5, sz + .5), (sx + .5, sz - .5)]
            # `turn` is applied to the scene by the game, so the quad's corners are the scene's own cells' corners: a quarter turn keeps a square.
            base = len(pos)
            for cx, cz in corners:
                x, z = cx * UNIT, cz * UNIT
                pos.append((x, floor - FILL_UNDER, z))
                nor.append((0.0, 1.0, 0.0))
                uvs.append(tuple(x * fit[0][k] + z * fit[1][k] + fit[2][k] for k in range(2)))
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
            listing.append((c, j["meshes"][key[0]].get("name") or f"mesh{key[0]}", what_is_under(every, names, (sx, sz))))
        flat = lambda vs: b"".join(struct.pack("<%df" % len(v), *v) for v in vs)
        mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
        attrs = dict(POSITION=_add(j, blob, flat(pos), "VEC3", 5126, 34962, len(pos), mm),
                     NORMAL=_add(j, blob, flat(nor), "VEC3", 5126, 34962, len(nor)),
                     TEXCOORD_0=_add(j, blob, flat(uvs), "VEC2", 5126, 34962, len(uvs)))
        if "COLOR_0" in src:
            ca = j["accessors"][src["COLOR_0"]]
            n = 4 if ca["type"] == "VEC4" else 3
            if ca["componentType"] != 5126:
                raise SystemExit(f"scene_ground: the part's vertex colours are not floats ({ca['componentType']})")
            attrs["COLOR_0"] = _add(j, blob, flat([(1.0,) * n] * len(pos)), ca["type"], 5126, 34962, len(pos))
        ind = _add(j, blob, struct.pack("<%dH" % len(idx), *idx), "SCALAR", 5123, 34963, len(idx))
        j["meshes"].append(dict(name="deck_ground_fill", primitives=[dict(attributes=attrs, indices=ind, material=material)]))
        j["nodes"].append(dict(name="deck_ground_fill", mesh=len(j["meshes"]) - 1))
        j["nodes"][root].setdefault("children", []).append(len(j["nodes"]) - 1)
    _write(path, j, blob)
    return sorted(listing)



def lay_deck(path, walk, turn, slide, floor_y, sea, log=print):
    """The deck rule's floor: planks under every walked cell the scene's ground does not cover, then the deck's edge moved out to them (BUG-eb16ea34). Beside
    the sea (`sea`) a cell is covered only when all of it is: the model's deck ends on a slant, and a half covered cell kept the old rim across it with the
    sea under the rest. Elsewhere half a cell is ground. Returns (the filled cells as `fill` lists them, a function giving the walked cells covered now)."""
    need = 16 if sea else 8
    mine = {unturned(c, turn, slide): c for c in walk}

    def laid():
        return {mine[c] for c in scene_fit.well_covered(path, mine, need=need)}
    parts = scene_fit.ground_parts(path)
    runs = scene_fit.fill_parts(parts, walk, laid() & walk, turn, slide)
    filled = fill(path, parts, runs, turn, slide) if runs else []
    over = [c for c, _, _ in filled]
    beside = {unturned((c[0] + dx, c[1] + dz), turn, slide): (c[0] + dx, c[1] + dz) for c in over for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}
    floored = {beside[c] for c in scene_fit.well_covered(path, beside)} - set(over)
    log(f"{deck_edge(path, over, walk, floored, turn, slide, floor_y)} side(s) of the filled planks got the deck's edge board")
    return filled, floored, laid


def cut_walk_band(path, walk, blocked, turn, slide, floor_y, head, clearance):
    """BUG-53dbaa31, deck rule 4: nothing of the scene stands in the walk band over a walkable cell. FireRed's grid says where the player walks; a part of
    the scene that stands lower than the player's clearance there (the hull's bulwark along the bow, the cabin wall on the east walkway, a lamp, the wall
    over a door cell) is a wall he would walk through (SF-5, D-375: what Let's Go stands on a walkable cell is taken away). Every triangle of every drawn
    part is split on the cell borders and at `head` and `clearance` over the floor (`floor_y`); the pieces that lie in the band over a walkable cell are
    dropped, the rest stay as they were (what is above the clearance stays: a doorway). Where a part is cut away from a walkable cell and still stands in the band
    over a blocked cell (`blocked`: FireRed's rock, wall and railing cells) beside it, the cut is closed with a quad on the border from the floor up to the part's
    height there (at most the clearance), in the part's own material (SF-6). The scene is laid on the map as the fit laid it (`turn`, `slide`).
    Returns ({part name: pieces dropped}, {part name: closing quads made})."""
    j, blob = _read(path)
    ax, az = slide
    low, high = floor_y + head * UNIT, floor_y + clearance * UNIT
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    dropped, closed = {}, {}
    body = bytes(blob)

    def map_cell(sx, sz):
        (qx, qz), = scene_fit.turned({(sx, sz)}, turn)
        return qx + ax, qz + az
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
                extra.extend(pc)
                return [base + k for k in range(len(pc))]
            for t in range(0, len(idx) - 2, 3):
                tri = [flat[idx[t]], flat[idx[t + 1]], flat[idx[t + 2]]]
                ys = [v[1] for v in tri]
                if not (min(ys) < high - 1e-3 and max(ys) > low + 1e-3):
                    out_idx += idx[t:t + 3]
                    continue
                kept, dropped_here = [], []
                for pc in scene_fit._pieces(tri, low, high):
                    if scene_fit._area(pc) < 1e-4:
                        continue
                    cx = sum(v[0] for v in pc) / len(pc)
                    cy = sum(v[1] for v in pc) / len(pc)
                    cz = sum(v[2] for v in pc) / len(pc)
                    s = (math.floor(cx / UNIT + 0.5), math.floor(cz / UNIT + 0.5))
                    inband = low <= cy < high
                    m = map_cell(*s)
                    if inband and m in walk:
                        dropped_here.append((s, pc))
                    else:
                        kept.append(pc)
                        if inband:
                            held.add(m)
                if not dropped_here:
                    out_idx += idx[t:t + 3]
                    continue
                changed = True
                dropped[name] = dropped.get(name, 0) + len(dropped_here)
                for s, pc in dropped_here:
                    top = max(v[1] for v in pc)
                    uv_at = keys.index("TEXCOORD_0") if "TEXCOORD_0" in keys else None
                    off = sum(widths[:uv_at]) if uv_at is not None else None
                    rec = cut_cells.setdefault(s, [0.0, [], []])
                    rec[0] = max(rec[0], top)
                    if off is not None:
                        rec[1] += [v[off:off + 2] for v in pc]
                    rec[2] += [v[3:] for v in pc]
                for pc in kept:
                    ids = add(pc)
                    for k in range(1, len(ids) - 1):
                        out_idx += [ids[0], ids[k], ids[k + 1]]
            # close each cut against the blocked cell it leaves a wall standing in
            for s, (top, uvs, rests) in sorted(cut_cells.items()):
                top = min(top, high)
                if top <= floor_y + 1e-3:
                    continue
                for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    nb = map_cell(s[0] + d[0], s[1] + d[1])
                    if nb not in blocked or nb not in held:
                        continue
                    xs = (s[0] + 0.5 * d[0]) * UNIT, (s[0] + 0.5 * d[0]) * UNIT
                    zs = (s[1] + 0.5 * d[1]) * UNIT, (s[1] + 0.5 * d[1]) * UNIT
                    if d[0]:
                        zs = ((s[1] - 0.5) * UNIT, (s[1] + 0.5) * UNIT)
                    else:
                        xs = ((s[0] - 0.5) * UNIT, (s[0] + 0.5) * UNIT)
                    corners = [(xs[0], floor_y, zs[0]), (xs[1], floor_y, zs[1]), (xs[1], top, zs[1]), (xs[0], top, zs[0])]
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


def clip_at_plane(path, axis, plane, keep):
    """BUG-70e70b97 (G4 of the mirror join): a placed building's glb cut by the plane `axis` (0 = x, 2 = z) = `plane` (tile coordinates): every triangle is split
    on it and the side not kept goes (`keep` 'low': the side under the plane, 'high': over it); no closing quad (the twin half is the closure). A part with
    nothing left keeps one degenerate triangle (no area, so nothing counts it). Returns (triangles before, triangles after)."""
    j, blob = _read(path)
    root = next((n for n in j["nodes"] if n.get("name") == "letsgo_root"), None)
    if root is None:
        raise SystemExit(f"scene_ground: {path} has no letsgo_root node: the building is not clipped")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    body = bytes(blob)
    to_world = lambda v: [tx + sc * v[0], sc * v[1], tz + sc * v[2]] + list(v[3:])
    to_local = lambda v: [(v[0] - tx) / sc, v[1] / sc, (v[2] - tz) / sc] + list(v[3:])
    before = after = 0
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            keys = ["POSITION"] + [k for k in sorted(attrs) if k != "POSITION"]
            cols = {}
            for k in keys:
                if j["accessors"][attrs[k]]["componentType"] != 5126:
                    raise SystemExit(f"scene_ground: the part has {k} that is not floats: not clipped")
                cols[k] = scene_fit._accessor(j, body, attrs[k])
            widths = [len(cols[k][0]) for k in keys]
            n_old = len(cols["POSITION"])
            flat = [[c for k in keys for c in cols[k][i]] for i in range(n_old)]
            idx = [i[0] for i in scene_fit._accessor(j, body, prim["indices"])] if "indices" in prim else list(range(n_old))
            verts, out_idx = [], []
            for t in range(0, len(idx) - 2, 3):
                before += 1
                lo, hi = scene_fit._split([to_world(flat[i]) for i in idx[t:t + 3]], axis, plane)
                piece = lo if keep == "low" else hi
                if piece is None or scene_fit._area(piece) < 1e-9:
                    continue
                base = len(verts)
                verts.extend(to_local(v) for v in piece)
                for k in range(1, len(piece) - 1):
                    out_idx += [base, base + k, base + k + 1]
                    after += 1
            if not verts:
                verts, out_idx = [list(flat[0])] * 3, [0, 1, 2]
            pos_i = 0
            for k, wd in zip(keys, widths):
                raw = b"".join(struct.pack("<%df" % wd, *v[pos_i:pos_i + wd]) for v in verts)
                kind = {2: "VEC2", 3: "VEC3", 4: "VEC4"}[wd]
                mm = ([min(v[c] for v in verts) for c in range(3)], [max(v[c] for v in verts) for c in range(3)]) if k == "POSITION" else None
                attrs[k] = _add(j, blob, raw, kind, 5126, 34962, len(verts), mm)
                pos_i += wd
            prim["indices"] = _add(j, blob, struct.pack("<%dI" % len(out_idx), *out_idx), "SCALAR", 5125, 34963, len(out_idx))
    _write(path, j, blob)
    return before, after


def open_edges_on_plane(tris, axis, plane, eps=1e-4):
    """The edges of `tris` that lie on the plane `axis` = `plane` and belong to one triangle only: a cut's edge (a polyline of (other axis, y) pairs)."""
    other = 2 if axis == 0 else 0
    count = {}
    for t in tris:
        if scene_fit._area([list(v) for v in t]) < 1e-9:
            continue
        for a, b in ((0, 1), (1, 2), (2, 0)):
            p, q = t[a], t[b]
            if abs(p[axis] - plane) < eps and abs(q[axis] - plane) < eps:
                key = tuple(sorted(((round(p[other], 3), round(p[1], 3)), (round(q[other], 3), round(q[1], 3)))))
                count[key] = count.get(key, 0) + 1
    return [k for k, n in count.items() if n == 1 and k[0] != k[1]]


def _near_segment(p, seg, tol):
    (ax, ay), (bx, by) = seg
    dx, dy = bx - ax, by - ay
    ll = dx * dx + dy * dy
    t = 0.0 if ll == 0 else max(0.0, min(1.0, ((p[0] - ax) * dx + (p[1] - ay) * dy) / ll))
    return math.hypot(p[0] - (ax + t * dx), p[1] - (ay + t * dy)) <= tol


def seam_matches(edges_a, edges_b, tol=0.02):
    """G6 (b): every end of every open edge of one half lies on an open edge of the other within `tol` (and the other way round). Returns (matched ends, ends)."""
    ok = n = 0
    for mine, theirs in ((edges_a, edges_b), (edges_b, edges_a)):
        for seg in mine:
            for p in seg:
                n += 1
                ok += any(_near_segment(p, o, tol) for o in theirs)
    return ok, n


def mirror_match(tris_a, tris_b, axis, plane, cell=0.15):
    """G6 (a): the copy `tris_a` mirrored about the plane `axis` = `plane` is the copy `tris_b`: the share of occupied cells (of side `cell`, a neighbour
    counts) of each that the other occupies; returns the lower of the two shares."""
    def occupied(tris, mirror):
        cells = set()
        for t in tris:
            if scene_fit._area([list(v) for v in t]) < 1e-9:
                continue
            for a in range(5):
                for b in range(5 - a):
                    w = (a / 4.0, b / 4.0, 1.0 - a / 4.0 - b / 4.0)
                    p = [sum(w[k] * t[k][c] for k in range(3)) for c in range(3)]
                    if mirror:
                        p[axis] = 2 * plane - p[axis]
                    cells.add(tuple(math.floor(c / cell) for c in p))
        return cells
    a, b = occupied(tris_a, True), occupied(tris_b, False)
    near = lambda s, o: sum(any((c[0] + i, c[1] + j, c[2] + k) in o for i in (-1, 0, 1) for j in (-1, 0, 1) for k in (-1, 0, 1)) for c in s) / max(1, len(s))
    return min(near(a, b), near(b, a))


def shear_y(path, axis, plane, slope):
    """BUG-70e70b97 (the mirror join on a slope): a placed building's glb sheared in height about the plane `axis` (0 = x, 2 = z) = `plane`: every vertex moves up by
    `slope` (tiles of height per tile along the axis) times its distance from the plane, so a floor that rose with the ground at one door and fell with it at the
    other follows it between them. The plane itself stays where it is."""
    if not slope:
        return
    j, blob = _read(path)
    root = next((n for n in j["nodes"] if n.get("name") == "letsgo_root"), None)
    if root is None:
        raise SystemExit(f"scene_ground: {path} has no letsgo_root node: the building is not sheared")
    tx, _, tz = root.get("translation", [0.0, 0.0, 0.0])
    sc = root.get("scale", [1.0])[0]
    origin = tx if axis == 0 else tz
    body = bytes(blob)
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    done = {}      # old POSITION accessor -> its sheared copy (parts may share one)
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for prim in mesh["primitives"]:
            acc = prim["attributes"]["POSITION"]
            if acc in done:
                prim["attributes"]["POSITION"] = done[acc]
                continue
            pos = [list(v) for v in scene_fit._accessor(j, body, acc)]
            for v in pos:
                v[1] += slope * (origin + sc * v[0 if axis == 0 else 2] - plane) / sc
            raw = b"".join(struct.pack("<3f", *v) for v in pos)
            mm = ([min(v[c] for v in pos) for c in range(3)], [max(v[c] for v in pos) for c in range(3)])
            done[acc] = prim["attributes"]["POSITION"] = _add(j, blob, raw, "VEC3", 5126, 34962, len(pos), mm)
    _write(path, j, blob)


def dark_pocket(path, face, side, depth, floor, height, half=0.5, shade=(0.02, 0.02, 0.02)):
    """BUG-2071c0c1: the dark inside of an opening cut into a building's wall: a floor-to-`height` box of four dark quads (back, two sides, top), open to the
    front, `depth` cells deep from the wall face `face` (x, z in tiles) along `side` (the unit step into the wall), `half` cells either side of its middle.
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
    _write_dark(path, j, blob, root_i, tx, tz, sc, quads, shade)


def dark_sheet(path, a, b, y0, y1, shade=(0.02, 0.02, 0.02)):
    """CAVE-GATE-OPEN-1221: a flat dark sheet from the point `a` to the point `b` (x, z in tiles) and from height `y0` to `y1`, written into the glb of a cave gate
    under its root node as `dark_pocket` writes its box: the black mouth of the way in, one dark material, both sides drawn."""
    j, blob = _read(path)
    root_i = next(i for i, n in enumerate(j["nodes"]) if n.get("name") == "letsgo_root")
    tx, _, tz = j["nodes"][root_i].get("translation", [0.0, 0.0, 0.0])
    sc = j["nodes"][root_i].get("scale", [1.0])[0]
    quad = ((a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1]))
    _write_dark(path, j, blob, root_i, tx, tz, sc, [quad], shade)


def _write_dark(path, j, blob, root_i, tx, tz, sc, quads, shade):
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
    j.setdefault("materials", []).append(dict(name="dark_inside", doubleSided=True, pbrMetallicRoughness=dict(
        baseColorFactor=[shade[0], shade[1], shade[2], 1.0], metallicFactor=0.0, roughnessFactor=1.0)))
    j["meshes"].append(dict(name="dark_inside", primitives=[dict(attributes=attrs, indices=ind, material=len(j["materials"]) - 1)]))
    j["nodes"].append(dict(name="dark_inside", mesh=len(j["meshes"]) - 1))
    j["nodes"][root_i].setdefault("children", []).append(len(j["nodes"]) - 1)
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


def mirror_glb(path, axis, plane):
    """BUG-70e70b97 (a gate with ONE door of its own, drawn again from its other door): a placed building's glb reflected in the plane `axis` (0 = x, 2 = z) =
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
