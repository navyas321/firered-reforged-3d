"""BUG-eb16ea34 (design SSANNE-DECK-1222): the files of the S.S. Anne's deck, from the plan of ship_deck.py and what Let's Go's ship lends: its plank
picture, its white hull picture, one cell of its handrail and its end post. Positions are cells, y 0 the planks; each file carries only the pictures it uses."""
import json
import math
import statistics
import struct

import fence_plan
import glb_stage
import room_cover
import scene_fit
import scene_ground
import ship_deck

UNIT = 100.0
LEDGE = 0.17           # cells: the white ledge between the planks and the hull's wall, half the rail's depth
RIM = 0.25             # cells: the white rim round a cabin's roof
HULL_NODE = "body_white"
KEYS = ("POSITION", "NORMAL", "TEXCOORD_0", "COLOR_0")


def keep_below(path, y_raw):
    """Every node whose mesh reaches higher than `y_raw` (the file's own units) stops drawing: the sea, the rocks, the pier and the terrain stay, floor, hull,
    cabin, glass, lamps and backdrop go. Returns the names of the parts left out."""
    data = bytearray(open(path, "rb").read())
    jlen = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(bytes(data[20:20 + jlen]))
    nodes = j["nodes"]
    named = {}

    def walk(i, name):
        name = nodes[i].get("name") or name
        named[i] = name
        for c in nodes[i].get("children", []):
            walk(c, name)
    for r in j["scenes"][j.get("scene", 0)]["nodes"]:
        walk(r, "")
    out = []
    for i, nd in enumerate(nodes):
        if "mesh" not in nd:
            continue
        top = max(j["accessors"][p["attributes"]["POSITION"]]["max"][1] for p in j["meshes"][nd["mesh"]]["primitives"])
        if top > y_raw:
            del nd["mesh"]
            out.append(named.get(i) or "")
    body = json.dumps(j, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    new = bytearray(data[:12]) + struct.pack("<I", len(body)) + bytes(data[16:20]) + body + bytes(data[20 + jlen:])
    struct.pack_into("<I", new, 8, len(new))
    glb_stage.put(path, bytes(new))
    return out


def _only_used(j, prims):
    """(json, prims) with only the materials, textures, samplers and pictures the primitives [(material number, names, sizes, triangles)] draw: a source
    that holds 33 pictures lends one or two."""
    used = sorted({m for m, _, _, t in prims if t})
    mats, texs, imgs, smps = [], [], [], []

    def tex(t):
        if t not in texs:
            texs.append(t)
        return texs.index(t)

    for m in used:
        mat = json.loads(json.dumps(j["materials"][m]))
        for holder in (mat.get("pbrMetallicRoughness", {}), mat):
            for key, v in holder.items():
                if key.endswith("Texture") and "index" in v:
                    v["index"] = tex(v["index"])
        mats.append(mat)
    textures = []
    for t in texs:
        x = json.loads(json.dumps(j["textures"][t]))
        ext = x.get("extensions", {}).get("KHR_texture_basisu")
        for holder in [h for h in (x, ext) if h and "source" in h]:
            if holder["source"] not in imgs:
                imgs.append(holder["source"])
            holder["source"] = imgs.index(holder["source"])
        if "sampler" in x:
            if x["sampler"] not in smps:
                smps.append(x["sampler"])
            x["sampler"] = smps.index(x["sampler"])
        textures.append(x)
    out = dict(j, materials=mats, textures=textures, images=[j["images"][i] for i in imgs], samplers=[j["samplers"][i] for i in smps])
    for key in ("textures", "images", "samplers"):
        if not out[key]:
            del out[key]
    return out, [({"material": used.index(m)}, names, sizes, t) for m, names, sizes, t in prims if t]


def _save(dst, j, binary, prims, name):
    j2, out = _only_used(j, prims)
    room_cover._write_glb(dst, j2, binary, out, name)


class _Mesh:
    """Faces of one lent material: `attrs` are the lender's attribute names (`COLOR_0` is written white)."""

    def __init__(self, material, attrs):
        self.material, self.tris = material, []
        self.names = [k for k in KEYS if k in attrs or k in ("POSITION", "NORMAL", "TEXCOORD_0")]
        self.sizes = [{"POSITION": 3, "NORMAL": 3, "TEXCOORD_0": 2, "COLOR_0": attrs.get("COLOR_0", 4)}[k] for k in self.names]

    def face(self, pts, normal, uvs):
        """A flat convex face, fanned; wound to look along `normal`."""
        for i in range(1, len(pts) - 1):
            ids = [0, i, i + 1]
            a, b, c = (pts[k] for k in ids)
            u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
            cross = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            if math.hypot(*cross) < 1e-9:
                continue
            if sum(x * y for x, y in zip(cross, normal)) < 0:
                ids = [0, i + 1, i]
            tri = []
            for k in ids:
                v_ = list(pts[k]) + list(normal) + list(uvs[k])
                if "COLOR_0" in self.names:
                    v_ += [1.0] * self.sizes[self.names.index("COLOR_0")]
                tri.append(tuple(v_))
            self.tris.append(tuple(tri))

    def prim(self):
        return (self.material, self.names, self.sizes, self.tris)


def _lender(j, prim):
    """{attribute name: size} of a primitive."""
    return {k: {"VEC2": 2, "VEC3": 3, "VEC4": 4}[j["accessors"][a]["type"]] for k, a in prim["attributes"].items()}


def _read(path):
    j, binary, _ = room_cover._glb_prims(path)
    return j, binary


def _values(j, binary, accessor, size):
    a = j["accessors"][accessor]
    bv = j["bufferViews"][a["bufferView"]]
    off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    step = bv.get("byteStride") or 4 * size
    return [struct.unpack_from("<%df" % size, binary, off + step * i) for i in range(a["count"])]


def _indices(j, binary, prim):
    a = j["accessors"][prim["indices"]]
    bv = j["bufferViews"][a["bufferView"]]
    off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    fmt, size = {5125: ("<I", 4), 5123: ("<H", 2)}[a["componentType"]]
    return [struct.unpack_from(fmt, binary, off + size * k)[0] for k in range(a["count"])]


def floor_lender(whole):
    """(material, attribute sizes, picture fit) of the part whose level faces cover the most cells: the ship's planks."""
    j, _ = _read(whole)
    parts = scene_fit.ground_parts(whole)
    parts = {k: v for k, v in parts.items() if v[2] is not None}
    if not parts:
        raise SystemExit(f"ship_deck_glb: {whole} has no floor part with picture coordinates")
    key = max(sorted(parts), key=lambda k: len(parts[k][0]))
    prim = j["meshes"][key[0]]["primitives"][key[1]]
    return prim["material"], _lender(j, prim), parts[key][2]


def floor_box(whole):
    """(least, most) of the planks' part, in the scene's cells."""
    j, _ = _read(whole)
    parts = {k: v for k, v in scene_fit.ground_parts(whole).items() if v[2] is not None}
    key = max(sorted(parts), key=lambda k: len(parts[k][0]))
    acc = j["accessors"][j["meshes"][key[0]]["primitives"][key[1]]["attributes"]["POSITION"]]
    return [c / UNIT for c in acc["min"]], [c / UNIT for c in acc["max"]]


def hull_lender(whole):
    """(material, attribute sizes, picture per cell) of the white hull."""
    j, binary = _read(whole)
    nodes = j["nodes"]

    def under(i):
        return ([nodes[i]["mesh"]] if "mesh" in nodes[i] else []) + [m for c in nodes[i].get("children", []) for m in under(c)]
    prims = [p for i, n in enumerate(nodes) if n.get("name") == HULL_NODE for m in under(i) for p in j["meshes"][m]["primitives"]]
    if not prims:
        raise SystemExit(f"ship_deck_glb: {whole} has no part named {HULL_NODE}")
    tris = []
    for p in prims:
        pos = _values(j, binary, p["attributes"]["POSITION"], 3)
        uv = _values(j, binary, p["attributes"]["TEXCOORD_0"], 2)
        idx = _indices(j, binary, p)
        tris += [[(tuple(c / UNIT for c in pos[idx[t + k]]), uv[idx[t + k]]) for k in range(3)] for t in range(0, len(idx) - 2, 3)]
    return prims[0]["material"], _lender(j, prims[0]), density(tris)


def density(tris):
    """Picture distance over length along a lender's triangle edges, the median."""
    r = [math.dist(a[1], b[1]) / math.dist(a[0], b[0]) for t in tris for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])) if math.dist(a[0], b[0]) > 1e-6]
    return statistics.median(r) if r else 1.0


def _clip(poly, axis, edge, keep_below_edge):
    out = []
    for a, b in zip(poly, poly[1:] + poly[:1]):
        ina = a[axis] <= edge if keep_below_edge else a[axis] >= edge
        inb = b[axis] <= edge if keep_below_edge else b[axis] >= edge
        if ina:
            out.append(a)
        if ina != inb:
            k = (edge - a[axis]) / (b[axis] - a[axis])
            out.append((a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k))
    return out


def plank_parts(poly, runs):
    """The outline less the cabin's runs, as convex pieces: cut into strips at every run's side, each strip cut over and under the runs in it."""
    cuts = sorted({min(p[0] for p in poly), max(p[0] for p in poly)} | {e for r in runs for e in r[:2]})
    out = []
    for x0, x1 in zip(cuts, cuts[1:]):
        strip = _clip(_clip(poly, 0, x0, False), 0, x1, True)
        rest = [strip] if strip else []
        for r in runs:
            if r[0] < (x0 + x1) / 2 < r[1]:
                rest = [q for p in rest for q in (_clip(p, 1, r[2], True), _clip(p, 1, r[3], False)) if len(q) > 2]
        out += [p for p in rest if len(p) > 2]
    return out


def ship(whole, dst, poly, runs, open_sides, sea_y):
    """The planks (at y 0, out to the outline, not under the cabin), the white ledge at their edge and the hull's wall down to half a cell under the sea; no
    face on an open side."""
    j, binary = _read(whole)
    fmat, fattrs, fit = floor_lender(whole)
    hmat, hattrs, per = hull_lender(whole)
    planks, hull = _Mesh(fmat, fattrs), _Mesh(hmat, hattrs)
    uv = lambda x, z: tuple(x * UNIT * fit[0][k] + z * UNIT * fit[1][k] + fit[2][k] for k in range(2))
    for part in plank_parts(poly, runs):
        planks.face([(x, 0.0, z) for x, z in part], (0.0, 1.0, 0.0), [uv(x, z) for x, z in part])
    outer = ship_deck.offset(poly, LEDGE)
    low = sea_y - 0.5
    for i in range(len(poly)):
        if i in open_sides:
            continue
        a, b = poly[i], poly[(i + 1) % len(poly)]
        c, d = outer[i], outer[(i + 1) % len(poly)]
        hull.face([(a[0], 0.0, a[1]), (b[0], 0.0, b[1]), (d[0], 0.0, d[1]), (c[0], 0.0, c[1])], (0.0, 1.0, 0.0),
                  [(x * per, z * per) for x, z in (a, b, d, c)])
        length = math.dist(c, d)
        out = ((d[1] - c[1]) / length, 0.0, -(d[0] - c[0]) / length)
        hull.face([(c[0], 0.0, c[1]), (d[0], 0.0, d[1]), (d[0], low, d[1]), (c[0], low, c[1])], out,
                  [(0.0, 0.0), (length * per, 0.0), (length * per, -low * per), (0.0, -low * per)])
    _save(dst, j, binary, [planks.prim(), hull.prim()], "deck_ship")


def rail(span_glb, post_glb, lines, dst):
    """One file: the lender's post at both ends of each line and at each turn and between, its rail cell from post to post, turned onto the line."""
    prims = []
    for src, is_post in ((span_glb, False), (post_glb, True)):
        j, binary, src_prims = room_cover._glb_prims(src)
        copies = [[] for _ in src_prims]
        places = []
        for line in lines:
            posts, spans = fence_plan.posts_and_spans(line, 1.0, lambda x, z: 0.0)
            if is_post:
                places += [((p[0], p[2]), 0.0, 1.0) for p in posts]
            else:
                for a, b, stretch in spans:
                    (x0, _, z0), (x1, _, z1) = posts[a], posts[b]
                    places.append((((x0 + x1) / 2, (z0 + z1) / 2), math.atan2(-(z1 - z0), x1 - x0), stretch))
        for k, (_, _, names, comps, tris) in enumerate(src_prims):
            for (cx, cz), angle, stretch in places:
                s, c = math.sin(angle), math.cos(angle)
                turn = lambda x, z: (x * c + z * s, -x * s + z * c)
                for t in tris:
                    moved = []
                    for v in t:
                        v = list(v)
                        x, z = turn(v[0] * stretch, v[2])
                        v[0], v[2] = x + cx, z + cz
                        if "NORMAL" in names:
                            o = sum(comps[:names.index("NORMAL")])
                            v[o], v[o + 2] = turn(v[o], v[o + 2])
                        moved.append(tuple(v))
                    copies[k].append(tuple(moved))
        prims.append((j, binary, [(pr.get("material", 0), names, comps, m) for (pr, _, names, comps, _), m in zip(src_prims, copies)]))
    (j, binary, a), (j2, binary2, b) = prims
    # the two donors are cut from one scene file, so one's materials and pictures are the other's
    names = [m.get("name") for m in j.get("materials", [])]
    other = [m.get("name") for m in j2.get("materials", [])]
    b = [(names.index(other[m]), n, c, t) for m, n, c, t in b]
    _save(dst, j, binary, a + b, "deck_rail")


def _clip_z(tri, lo, hi):
    """The part of a triangle of vertex tuples between z `lo` and `hi`, as triangles."""
    poly = list(tri)
    for edge, keep_above in ((lo, True), (hi, False)):
        out = []
        for a, b in zip(poly, poly[1:] + poly[:1]):
            ina, inb = (a[2] >= edge) == keep_above or a[2] == edge, (b[2] >= edge) == keep_above or b[2] == edge
            if ina:
                out.append(a)
            if ina != inb:
                k = (edge - a[2]) / (b[2] - a[2])
                out.append(tuple(x + (y - x) * k for x, y in zip(a, b)))
        poly = out
        if len(poly) < 3:
            return []
    return [(poly[0], poly[i], poly[i + 1]) for i in range(1, len(poly) - 1)]


def pier(whole, dst, at, target_z, step=8.0):
    """FireRed draws its pier beside the whole north of the deck; Let's Go's ends short of the ship once the ship's side is on FireRed's. The pier's own
    last stretch (its deck, sides, posts and rope: what lies within its bollards' span) is carried on to `target_z`, at its own height. `at` is where the
    scene's origin stands. Writes `dst` and returns True; False when the pier already reaches it."""
    j, binary = _read(whole)
    nodes = j["nodes"]

    def meshes(i):
        return ([nodes[i]["mesh"]] if "mesh" in nodes[i] else []) + [m for c in nodes[i].get("children", []) for m in meshes(c)]
    span = [_values(j, binary, p["attributes"]["POSITION"], 3) for i, n in enumerate(nodes) if "bollard" in n.get("name", "")
            for m in meshes(i) for p in j["meshes"][m]["primitives"]]
    if not span:
        return False
    x0, x1 = min(v[0] for s in span for v in s) - UNIT, max(v[0] for s in span for v in s) + UNIT
    mine = []
    for mesh in j["meshes"]:
        for p in mesh["primitives"]:
            name = j["materials"][p["material"]].get("name", "") if "material" in p else ""
            pos = _values(j, binary, p["attributes"]["POSITION"], 3)
            if not name.startswith(("sea", "wave")) and all(x0 <= v[0] <= x1 and v[1] <= -UNIT for v in pos):      # (a cell or more under the planks: what keep_below keeps)
                mine.append(p)
    end = max(v[2] for p in mine for v in _values(j, binary, p["attributes"]["POSITION"], 3)) / UNIT + at[2]
    if end >= target_z - 1e-6:
        return False
    prims = []
    for p in mine:
        sizes = _lender(j, p)
        names = [k for k in KEYS if k in sizes]
        cols = [_values(j, binary, p["attributes"][k], sizes[k]) for k in names]
        verts = []
        for i in range(len(cols[0])):
            v = [c for col in cols for c in col[i]]
            v[0], v[1], v[2] = v[0] / UNIT + at[0], v[1] / UNIT + at[1], v[2] / UNIT + at[2]
            verts.append(tuple(v))
        idx = _indices(j, binary, p)
        tris, cur = [], end
        while cur < target_z - 1e-6:
            d = min(step, target_z - cur)
            shift = cur - (end - d)
            for t in range(0, len(idx) - 2, 3):
                for tri in _clip_z([verts[idx[t + k]] for k in range(3)], end - d, end):
                    tris.append(tuple(v[:2] + (v[2] + shift,) + v[3:] for v in tri))
            cur += d
        prims.append((p["material"], names, [sizes[k] for k in names], tris))
    _save(dst, j, binary, prims, "deck_pier")
    return True


def cabin(whole, dst, run, high, roof_rgb):
    """One closed box over `run` (x0, x1, z0, z1), `high` cells, faces looking out: white hull walls, a roof in `roof_rgb` inside a white rim."""
    j, binary = _read(whole)
    hmat, hattrs, per = hull_lender(whole)
    hull = _Mesh(hmat, hattrs)
    j = dict(j, materials=list(j["materials"]) + [{"name": "cabin_roof", "pbrMetallicRoughness": {"baseColorFactor": list(roof_rgb[:3]) + [1.0],
                                                                                              "metallicFactor": 0.0, "roughnessFactor": 1.0}}])
    roof = _Mesh(len(j["materials"]) - 1, hattrs)
    x0, x1, z0, z1 = run
    for a, b, out in (((x0, z0), (x1, z0), (0, 0, -1)), ((x1, z0), (x1, z1), (1, 0, 0)), ((x1, z1), (x0, z1), (0, 0, 1)), ((x0, z1), (x0, z0), (-1, 0, 0))):
        w = math.dist(a, b)
        hull.face([(a[0], 0.0, a[1]), (b[0], 0.0, b[1]), (b[0], high, b[1]), (a[0], high, a[1])], out,
                  [(0.0, 0.0), (w * per, 0.0), (w * per, -high * per), (0.0, -high * per)])
    rim = min(RIM, (x1 - x0) / 2, (z1 - z0) / 2)
    ix0, ix1, iz0, iz1 = x0 + rim, x1 - rim, z0 + rim, z1 - rim
    up = (0.0, 1.0, 0.0)
    for quad in ([(x0, z0), (x1, z0), (ix1, iz0), (ix0, iz0)], [(x1, z0), (x1, z1), (ix1, iz1), (ix1, iz0)],
                 [(x1, z1), (x0, z1), (ix0, iz1), (ix1, iz1)], [(x0, z1), (x0, z0), (ix0, iz0), (ix0, iz1)]):
        hull.face([(x, high, z) for x, z in quad], up, [(x * per, z * per) for x, z in quad])
    if ix1 > ix0 and iz1 > iz0:
        roof.face([(ix0, high, iz0), (ix1, high, iz0), (ix1, high, iz1), (ix0, high, iz1)], up, [(0.0, 0.0)] * 4)
    _save(dst, j, binary, [hull.prim(), roof.prim()], "deck_cabin")
