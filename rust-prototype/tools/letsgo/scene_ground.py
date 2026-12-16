"""Rule 1 of the open-air scene room (design ROOMS-ss-anne-deck-rule): every walkable cell of FireRed's map has ground. The cells the scene's own ground
does not cover get one floor quad each, of the one part that covers the most walkable cells (`scene_fit.fill_parts`), written into the scene's
glb as one more mesh under its root node, in the part's own material and picture coordinates (the part's least-squares map from position to picture).
The quads are laid at the part's own floor height. What the scene holds under such a cell (sea, hull, nothing) is returned, so a quad that hangs over
open sea is listed and not hidden."""
import json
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


def unturned(cell, turn, slide):
    """The scene's cell (the glb's raw units over UNIT) that stands on map cell `cell` once the scene is turned `turn` degrees and slid `slide`."""
    x, z = cell[0] - slide[0], cell[1] - slide[1]
    (qx, qz), = scene_fit.turned({(x, z)}, -turn)
    return qx, qz


def what_is_under(every, names, scene_cell):
    """The names of the scene's parts (any height) that have a triangle over `scene_cell`: what the scene holds under a filled cell. `every` is
    `scene_fit.ground_parts(path, -1e9, 1e9, up=False)`, `names` the glb's mesh names."""
    return sorted({names[mi] for (mi, pi), v in every.items() if scene_cell in v[0]})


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
                pos.append((x, floor, z))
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

import math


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
