"""Rule 3 of the open-air scene room (design ROOMS-ss-anne-deck-rule): FireRed's own pieces (the plan's tables, crates, barrels) are drawn on FireRed's
cells with the part of the same kind taken out of THIS scene. The scene's loose furniture is left out of the whole scene (`leave_out_nodes`), where Let's
Go put it, and the plan's pieces stand in its place on FireRed's cells.

The kind of a piece names the words its Let's Go part carries (room-kinds.json `letsgo`, the builder's own list: `table` is "table" or "desk"). A
node of the scene whose name holds one of the words is a candidate; the candidate whose footprint is nearest the piece's own size (the builder's
`size_cost` measure: the ratio of each side) is taken, ties by name. A piece whose kind has no words (a made piece, `made`) or no candidate in this
scene is LISTED, never guessed. This module is the rule on the scene's own node boxes: `node_boxes` reads them, `take` chooses."""

import glb_stage
import os
import scene_fit

UNIT = 100.0
WRAPPER = "letsgo_root"     # gf2glb's one wrapper node (cells to raw units): the only node of the importer's scene allowed a transform


class PiecesError(Exception):
    pass


def check_untransformed(j):
    """Every node but the wrapper is read as placed at the scene's origin (boxes and cuts read raw positions). A scene whose node carries a
    translation, rotation, scale or matrix stops here, named: its parts' boxes would be wrong, never guessed."""
    for nd in j["nodes"]:
        if nd.get("name") != WRAPPER and any(k in nd for k in ("translation", "rotation", "scale", "matrix")):
            raise PiecesError(f"scene_pieces: node {nd.get('name', '')!r} carries a transform ({sorted(k for k in ('translation', 'rotation', 'scale', 'matrix') if k in nd)}): its parts cannot be boxed or cut from raw positions")


def subtree_meshes(j, i):
    """The indices of the nodes that draw a mesh at node `i` or under it (the scene's parts hang under named groups: `ship_table_group` holds
    unnamed children that draw the meshes)."""
    nd = j["nodes"][i]
    out = [i] if "mesh" in nd else []
    for c in nd.get("children", []):
        out += subtree_meshes(j, c)
    return out


# A named part may be a whole GROUP of like things in one mesh (the deck's `ship_table_group`: four tables over 7.5 x 11.8 cells; laid on one
# table cell it was eight white feet, BUG-4c6bdbff). Its things are the triangles that touch, joined while their boxes overlap in plan; each is
# offered as a part of its own, "<name>#<k>".
THING = "#"


def _values(j, blob, i):
    """The elements of accessor `i`: (tuples, size in bytes of one)."""
    import struct
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    k = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    f = "<%d%s" % (k, {5126: "f", 5125: "I", 5123: "H", 5121: "B"}[a["componentType"]])
    size = struct.calcsize(f)
    off, stride = v.get("byteOffset", 0) + a.get("byteOffset", 0), v.get("byteStride", size)
    return [struct.unpack_from(f, blob, off + stride * t) for t in range(a["count"])], size


def things(j, blob, meshes):
    """The separate things the mesh nodes `meshes` draw, in the order of their lowest corner (x, then z): each a list of (primitive, [vertex
    indices of its triangles])."""
    parent = {}

    def find(x):
        while parent.setdefault(x, x) != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    tris = []
    for m in meshes:
        for pr in j["meshes"][j["nodes"][m]["mesh"]]["primitives"]:
            if "indices" not in pr:
                return []
            pos = _values(j, blob, pr["attributes"]["POSITION"])[0]
            idx = [x[0] for x in _values(j, blob, pr["indices"])[0]]
            key = [tuple(round(c, 1) for c in p) for p in pos]
            for t in range(0, len(idx), 3):
                tri = idx[t:t + 3]
                for q in tri[1:]:
                    parent[find(key[q])] = find(key[tri[0]])
                tris.append((pr, tri, [pos[q] for q in tri], key[tri[0]]))
    groups = {}
    for pr, tri, pts, at in tris:
        g = groups.setdefault(find(at), dict(lo=[1e18, 1e18], hi=[-1e18, -1e18], tris=[]))
        g["tris"].append((pr, tri))
        for p in pts:
            g["lo"] = [min(g["lo"][0], p[0]), min(g["lo"][1], p[2])]
            g["hi"] = [max(g["hi"][0], p[0]), max(g["hi"][1], p[2])]
    out = list(groups.values())
    joined = True
    while joined:
        joined = False
        for i, a in enumerate(out):
            for b in out[i + 1:]:
                if all(a["lo"][k] <= b["hi"][k] and b["lo"][k] <= a["hi"][k] for k in (0, 1)):
                    a["lo"] = [min(x, y) for x, y in zip(a["lo"], b["lo"])]
                    a["hi"] = [max(x, y) for x, y in zip(a["hi"], b["hi"])]
                    a["tris"] += b["tris"]
                    out.remove(b)
                    joined = True
                    break
            if joined:
                break
    res = []
    for g in sorted(out, key=lambda g: g["lo"]):
        prims = {}
        for pr, tri in g["tris"]:
            prims.setdefault(id(pr), (pr, []))[1].extend(tri)
        res.append(list(prims.values()))
    return res


def _thing_nodes(j, blob, part):
    """For a part "<name>#<k>": (mesh nodes, blob) with that one thing's own vertices and triangles appended to the scene in memory, so the cut
    below reads it like any part."""
    import struct
    name, k = part.rsplit(THING, 1)
    meshes = [m for i, n in enumerate(j["nodes"]) if n.get("name") == name for m in subtree_meshes(j, i)]
    blob = bytearray(blob)

    def add(data, accessor):
        while len(blob) % 4:
            blob.append(0)
        j["bufferViews"].append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        blob.extend(data)
        a = dict(accessor, bufferView=len(j["bufferViews"]) - 1, byteOffset=0)
        j["accessors"].append(a)
        return len(j["accessors"]) - 1

    prims = []
    for pr, idx in things(j, bytes(blob), meshes)[int(k)]:
        used = sorted(set(idx))
        new = {q: n for n, q in enumerate(used)}
        attributes = {}
        for key, i in pr["attributes"].items():
            values, _ = _values(j, bytes(blob), i)
            a = dict(j["accessors"][i])
            picked = [values[q] for q in used]
            f = "<%d%s" % (len(picked[0]), {5126: "f", 5125: "I", 5123: "H", 5121: "B"}[a["componentType"]])
            a["count"] = len(picked)
            if "min" in a:
                a["min"] = [min(v[c] for v in picked) for c in range(len(picked[0]))]
                a["max"] = [max(v[c] for v in picked) for c in range(len(picked[0]))]
            attributes[key] = add(b"".join(struct.pack(f, *v) for v in picked), a)
        indices = add(struct.pack("<%dI" % len(idx), *[new[q] for q in idx]), dict(componentType=5125, count=len(idx), type="SCALAR"))
        prims.append(dict(pr, attributes=attributes, indices=indices))
    j["meshes"].append(dict(name=part, primitives=prims))
    return [dict(mesh=len(j["meshes"]) - 1)], bytes(blob)


def node_boxes(path):
    """{node name: (min, max)} of every NAMED node of the glb that has a mesh at or under it, the box of those meshes' positions in cells (raw units
    over UNIT; the importer's scenes carry no node transform below the root). A name held by two nodes: the box that holds both."""
    j, blob = _read_glb(path)
    check_untransformed(j)
    out = {}
    for i, nd in enumerate(j["nodes"]):
        name = nd.get("name", "")
        meshes = subtree_meshes(j, i) if name else []
        if not meshes:
            continue
        lo, hi = [1e18] * 3, [-1e18] * 3
        for m in meshes:
            for pr in j["meshes"][j["nodes"][m]["mesh"]]["primitives"]:
                acc = j["accessors"][pr["attributes"]["POSITION"]]
                for k in range(3):
                    lo[k] = min(lo[k], acc["min"][k] / UNIT)
                    hi[k] = max(hi[k], acc["max"][k] / UNIT)
        if name in out:
            a_, b_ = out[name]
            lo, hi = [min(x, y) for x, y in zip(a_, lo)], [max(x, y) for x, y in zip(b_, hi)]
        out[name] = (lo, hi)
        separate = things(j, blob, meshes) if name != WRAPPER else []
        if len(separate) > 1:
            for k, thing in enumerate(separate):
                pts = []
                for pr, idx in thing:
                    pos = _values(j, blob, pr["attributes"]["POSITION"])[0]
                    pts += [pos[q] for q in idx]
                out[f"{name}{THING}{k}"] = ([min(p[c] for p in pts) / UNIT for c in range(3)], [max(p[c] for p in pts) / UNIT for c in range(3)])
    return out


def footprint(box, turn=0):
    """(width along x, depth along z) of a node box in cells, as it stands in FireRed's frame: the scene is turned by `turn` degrees to meet
    FireRed's cells (a quarter turn swaps the two sides). Only whole quarter turns (scene_fit.TURNS) exist."""
    lo, hi = box
    w, d = hi[0] - lo[0], hi[2] - lo[2]
    if turn % 90:
        raise PiecesError(f"scene_pieces: a turn of {turn} degrees is not a quarter turn")
    return (d, w) if turn % 180 == 90 else (w, d)


def size_cost(have, want):
    """How far a part's footprint is from a piece's size: the sum over the two sides of the ratio's distance from 1, larger over smaller (so a part
    twice as wide costs 1, a part half as wide costs 1)."""
    cost = 0.0
    for h, w in zip(have, want):
        if h <= 0 or w <= 0:
            return float("inf")
        cost += max(h, w) / min(h, w) - 1.0
    return cost


FILL_BOUND = (0.5, 1.25)      # furn-fill-true-size: the scale a part may be laid at (presentation.rs FILL_SCALE)


def within_bound(have, want):
    """Whether a part of footprint `have` laid to a piece of size `want` stays inside FILL_BOUND on both sides."""
    return all(h > 0 and FILL_BOUND[0] <= w / h <= FILL_BOUND[1] for h, w in zip(have, want))


def take(plan, kinds, boxes, turn=0):
    """(taken, listed): for each piece of the plan (`{"kind", "cells", "size", ...}` rows of room-plans.json) the part of its kind in this scene.
    `taken` = [{"kind", "cells", "part", "footprint"}] in the plan's order; `listed` = [{"kind", "cells", "why"}] of the pieces that took none:
    a kind with no Let's Go words (a made piece) or with no node of the scene named by them."""
    taken, listed = [], []
    for piece in plan:
        kind = piece["kind"]
        if kind not in kinds:
            raise PiecesError(f"the plan's kind {kind!r} is not in room-kinds.json: no piece of it can be made or taken")
        words = [w.lower() for w in kinds[kind].get("letsgo", [])]
        if not words:
            listed.append({"kind": kind, "cells": piece["cells"], "size": piece["size"], "side": piece.get("side", "south"), "why": "the kind names no part of Let's Go's (made, or a wall piece)"})
            continue
        # furn-fill-true-size: a part that lies inside the bound at this piece's size comes before one that does not (one table, not the table group), then the nearest size
        cands = sorted((not within_bound(footprint(b, turn), piece["size"]), size_cost(footprint(b, turn), piece["size"]), n) for n, b in boxes.items() if any(w in n.lower() for w in words))
        if not cands:
            listed.append({"kind": kind, "cells": piece["cells"], "size": piece["size"], "side": piece.get("side", "south"), "why": f"no part of this scene is named by {words}"})
            continue
        part = cands[0][2]
        taken.append({"kind": kind, "cells": piece["cells"], "size": piece["size"], "part": part, "footprint": [round(v, 3) for v in footprint(boxes[part], turn)]})
    return taken, listed


def _read_glb(path):
    import json
    import struct
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    off = 20 + n
    ln = struct.unpack_from("<I", data, off)[0]
    return j, data[off + 8:off + 8 + ln]


def _write_glb(path, j, blob):
    import json
    import struct
    # The property: no file names a texture it does not hold (a number in a material's textureInfos, lg.tex or lg.cloud).
    held = len(j.get("textures", []))
    for m in j.get("materials", []):
        lg = (m.get("extras") or {}).get("lg") or {}
        named = [t for t in lg.get("tex", []) if t >= 0] + [lg.get("cloud", -1)] * (lg.get("cloud", -1) >= 0)
        named += [v["index"] for h in (m.get("pbrMetallicRoughness", {}), m) for k, v in h.items() if isinstance(v, dict) and k.endswith("Texture") and "index" in v]
        if any(not 0 <= t < held for t in named):
            raise SystemExit(f"scene_pieces: {os.path.basename(path)}: a material names texture(s) {sorted(set(named))} but the file holds {held}")
    blob = bytes(blob) + b"\0" * (-len(blob) % 4)
    j["buffers"] = [dict(byteLength=len(blob))]
    body = json.dumps(j, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    out = b"glTF" + struct.pack("<II", 2, 12 + 8 + len(body) + 8 + len(blob)) + struct.pack("<I", len(body)) + b"JSON" + body \
        + struct.pack("<I", len(blob)) + b"BIN\0" + blob
    glb_stage.put(path, out)


def cut_part(src, part, dst):
    """Cuts the node named `part` (and what hangs under it) out of the scene glb `src` into its own glb `dst`: only its meshes, accessors, views, materials, textures and pictures
    (re-numbered, the bytes copied), under one root node scaled 1/UNIT (so the glb is in cells) and moved so the part's footprint is centred on
    the origin and its lowest point on y = 0. Returns {"footprint": (width, depth) in cells, "height": cells}. A part no node of the scene carries
    stops the cut (no guess)."""
    j, blob = _read_glb(src)
    check_untransformed(j)
    nodes = [j["nodes"][m] for i, n in enumerate(j["nodes"]) if n.get("name") == part for m in subtree_meshes(j, i)]
    if not nodes and THING in part:
        nodes, blob = _thing_nodes(j, blob, part)
    if not nodes:
        raise SystemExit(f"scene_pieces: the scene holds no part named {part}")
    new = dict(asset=j["asset"], scene=0, scenes=[dict(nodes=[0])], nodes=[], meshes=[], accessors=[], bufferViews=[], materials=[], textures=[],
               images=[], samplers=[])
    out = bytearray()
    maps = {k: {} for k in ("accessors", "bufferViews", "materials", "textures", "images", "samplers")}

    def view(i):
        if i not in maps["bufferViews"]:
            v = dict(j["bufferViews"][i])
            while len(out) % 4:
                out.append(0)
            start = v.get("byteOffset", 0)
            out.extend(blob[start:start + v["byteLength"]])
            v["byteOffset"] = len(out) - v["byteLength"]
            v["buffer"] = 0
            maps["bufferViews"][i] = len(new["bufferViews"])
            new["bufferViews"].append(v)
        return maps["bufferViews"][i]

    def accessor(i):
        if i not in maps["accessors"]:
            a = dict(j["accessors"][i])
            a["bufferView"] = view(a["bufferView"])
            maps["accessors"][i] = len(new["accessors"])
            new["accessors"].append(a)
        return maps["accessors"][i]

    def sampler(i):
        if i not in maps["samplers"]:
            maps["samplers"][i] = len(new["samplers"])
            new["samplers"].append(dict(j["samplers"][i]))
        return maps["samplers"][i]

    def image(i):
        if i not in maps["images"]:
            im = dict(j["images"][i])
            if "bufferView" in im:
                im["bufferView"] = view(im["bufferView"])
            maps["images"][i] = len(new["images"])
            new["images"].append(im)
        return maps["images"][i]

    def texture(i):
        if i not in maps["textures"]:
            t = dict(j["textures"][i])
            if "source" in t:
                t["source"] = image(t["source"])
            if "sampler" in t:
                t["sampler"] = sampler(t["sampler"])
            maps["textures"][i] = len(new["textures"])
            new["textures"].append(t)
        return maps["textures"][i]

    def material(i):
        if i not in maps["materials"]:
            m = __import__("copy").deepcopy(j["materials"][i])
            for holder in (m.get("pbrMetallicRoughness", {}), m):
                for key, val in list(holder.items()):
                    if isinstance(val, dict) and "index" in val and key.endswith("Texture"):
                        val["index"] = texture(val["index"])
            # The Let's Go extras name textures by the same numbers (lg.tex slots, -1 for none, and lg.cloud): renumbered with them, and the picture
            # they name is copied too (ssanne-deck-pictures: the tables named Texture3 in a file holding one texture).
            lg = (m.get("extras") or {}).get("lg")
            if lg:
                lg["tex"] = [texture(t) if t >= 0 else t for t in lg.get("tex", [])]
                if lg.get("cloud", -1) >= 0:
                    lg["cloud"] = texture(lg["cloud"])
            maps["materials"][i] = len(new["materials"])
            new["materials"].append(m)
        return maps["materials"][i]
    lo, hi = [1e18] * 3, [-1e18] * 3
    mesh_nodes = []
    for nd in nodes:
        prims = []
        for pr in j["meshes"][nd["mesh"]]["primitives"]:
            q = dict(pr)
            q["attributes"] = {k: accessor(v) for k, v in pr["attributes"].items()}
            if "indices" in pr:
                q["indices"] = accessor(pr["indices"])
            if "material" in pr:
                q["material"] = material(pr["material"])
            prims.append(q)
            pos = j["accessors"][pr["attributes"]["POSITION"]]
            for k in range(3):
                lo[k] = min(lo[k], pos["min"][k])
                hi[k] = max(hi[k], pos["max"][k])
        new["meshes"].append(dict(name=part, primitives=prims))
        mesh_nodes.append(len(new["nodes"]) + 2)
        new["nodes"].append(None)
    # node 0: the root, scaled to cells; node 1: the centring node (footprint centred on the origin, lowest point on y = 0); then the mesh nodes
    new["nodes"] = [dict(name="piece", scale=[1 / UNIT] * 3, children=[1]),
                    dict(name="centred", translation=[-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2], children=mesh_nodes)]         + [dict(name=part, mesh=i) for i in range(len(mesh_nodes))]
    for k in [k for k, v in new.items() if v == []]:
        del new[k]
    _write_glb(dst, new, out)
    return {"footprint": ((hi[0] - lo[0]) / UNIT, (hi[2] - lo[2]) / UNIT), "height": (hi[1] - lo[1]) / UNIT}


def place(piece, cut, turn=0):
    """The manifest entry of one taken piece, placed by FireRed's cell and nothing else: `at` is the middle of the piece's cells (cell units from the
    map's origin, x and z), `scale` the one scale that fits the part's footprint into the piece's size (the smaller of the two ratios), so the
    piece stands inside its own cells whatever the scene's size. `cut` is `cut_part`'s answer for the part (its footprint in the scene's own frame); `turn` is the scene's turn to FireRed's cells: the game turns the piece by it, so
    its footprint in FireRed's frame is the cut's turned by it."""
    cells = piece["cells"]
    at = [(min(c[0] for c in cells) + max(c[0] for c in cells)) / 2, (min(c[1] for c in cells) + max(c[1] for c in cells)) / 2]
    fw, fd = footprint(([0, 0, 0], [cut["footprint"][0], 0, cut["footprint"][1]]), turn)
    return {"kind": piece["kind"], "cells": cells, "part": piece["part"], "at": at, "turn": turn,
            "scale": round(min(piece["size"][0] / fw, piece["size"][1] / fd), 4)}
