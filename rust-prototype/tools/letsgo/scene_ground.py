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


def cut_walk_band(path, walk, turn, slide, floor_y, head, clearance):
    """BUG-53dbaa31, deck rule 4: no triangle of the scene stands in the walk band over a walkable cell. FireRed's grid says where the player walks;
    a part of the scene that stands lower than the player's clearance there (the hull's bulwark along the bow, the cabin wall on the east
    walkway, a lamp, the wall over a door cell) is a wall the player would walk through. Every triangle any part of whose height lies from `head`
    over the floor to `clearance` over it (the same test as `scene_fit.under_clearance`) and whose samples (`scene_fit._triangle_cells`) touch a
    walkable cell is dropped from its mesh; what is at or under the ground, and what hangs wholly above the clearance, stays. The scene is laid
    on the map as the fit laid it (`turn`, `slide`). Returns {part name: triangles dropped}."""
    j, blob = _read(path)
    ax, az = slide
    drawn = {nd["mesh"] for nd in j["nodes"] if "mesh" in nd}
    low, high = floor_y + head * UNIT, floor_y + clearance * UNIT
    dropped = {}
    for mi, mesh in enumerate(j["meshes"]):
        if mi not in drawn:
            continue
        for prim in mesh["primitives"]:
            pos = scene_fit._accessor(j, bytes(blob), prim["attributes"]["POSITION"])
            idx = [i[0] for i in scene_fit._accessor(j, bytes(blob), prim["indices"])] if "indices" in prim else list(range(len(pos)))
            keep = []
            for t in range(0, len(idx) - 2, 3):
                a, b, c = pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]
                ys = (a[1], b[1], c[1])
                if min(ys) < high and max(ys) >= low:
                    cells = {(x + ax, z + az) for x, z in scene_fit.turned(scene_fit._triangle_cells(a, b, c), turn)}
                    if cells & walk:
                        name = mesh.get("name") or f"mesh{mi}"
                        dropped[name] = dropped.get(name, 0) + 1
                        continue
                keep += idx[t:t + 3]
            if len(keep) != len(idx):
                raw = struct.pack("<%dI" % len(keep), *keep)
                prim["indices"] = _add(j, blob, raw, "SCALAR", 5125, 34963, len(keep))
    if dropped:
        _write(path, j, blob)
    return dropped

