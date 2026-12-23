"""What a built room draws on each cell FireRed blocks (0.17.2, "no invisible walls in rooms").

The rule: a cell that blocks the player is never drawn as open floor. Every blocking cell of a room is under something drawn: the
room's own wall (the plan's wall boxes are drawn for every wall cell, so they are never bare), or the footprint of the piece
FireRed puts there, or a way up's treads. A blocking cell of a piece whose own geometry leaves it open (a staircase of which only
its rail was taken, a counter of loose boards, a piece squeezed to a sliver) is BARE: the player walks into nothing.

This module measures it from what the room import wrote (rooms.json and the piece files), by the same placement the game gives a
piece (presentation.rs spawn_room): the piece centred on its cells' rectangle, turned to its side, its width and depth squeezed
to the cells (height kept), a repeating kind laid as N whole pieces; a piece the plan stands against the wall behind it (the plan's
`against_wall`, rooms.rs lay_piece) with its back against that wall, as the game draws it, and back on its cells' centre where that
would cover an open cell or a stairwell (rooms.rs keep_clear). The measure is the share of a cell's floor that the
piece's own solid parts, higher than a quarter of a metre, stand over, sampled SUB x SUB (the measure of the outdoor report,
tools/world_gaps_report.py (a): "blocked tiles with nothing drawn").

`bare_cells(...)` is the one function the importer (which writes each room's `fill` list into rooms.json for the game to cover)
and the audit (tools/letsgo/room_cover_audit.py) both call. Pure Python, no numpy.
"""
import glb_stage
import json
import math
import os
import struct

SUB = 8                 # samples per cell side
HIGH = 0.25             # a solid part counts when its top is more than this above the floor (metres)
BARE_BELOW = 0.15       # a blocking cell whose piece stands over less than this share of it is bare
WHOLE_OVER = 0.1        # rooms.rs WHOLE_OVER: a piece laid whole over a group is laid only when it overhangs the group's box by no more than this, in cells
INSET = 0.04            # rooms.rs INSET: a piece is drawn this far inside its cells' edge
FIT_MATCH = 0.05        # a run matches a fitted file's run within this, in cells (rooms.rs FIT_MATCH)
PRIMARY_COUNT = 0x280
WAYS = ("stairs", "stairs up", "stairs down", "escalator up", "escalator down")
YAW = {"south": 0.0, "east": math.pi / 2, "north": math.pi, "west": -math.pi / 2}
STEP = {"south": (0, 1), "east": (1, 0), "north": (0, -1), "west": (-1, 0)}


def read_glb(path):
    """The triangles of a piece file the importer wrote: [((x, y, z), (x, y, z), (x, y, z))] in metres (non-indexed)."""
    with open(path, "rb") as f:
        data = f.read()
    jlen, _ = struct.unpack_from("<II", data, 12)
    j = json.loads(data[20:20 + jlen])
    off = 20 + jlen + 8
    binary = data[off:]
    tris = []
    for mesh in j.get("meshes", []):
        for prim in mesh["primitives"]:
            acc = j["accessors"][prim["attributes"]["POSITION"]]
            view = j["bufferViews"][acc["bufferView"]]
            start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
            stride = view.get("byteStride") or 12
            pts = [struct.unpack_from("<fff", binary, start + i * stride) for i in range(acc["count"])]
            if "indices" in prim:
                ia = j["accessors"][prim["indices"]]
                iv = j["bufferViews"][ia["bufferView"]]
                istart = iv.get("byteOffset", 0) + ia.get("byteOffset", 0)
                fmt, size = {5125: ("<I", 4), 5123: ("<H", 2), 5121: ("<B", 1)}[ia["componentType"]]
                idx = [struct.unpack_from(fmt, binary, istart + k * size)[0] for k in range(ia["count"])]
            else:
                idx = list(range(len(pts)))
            for k in range(0, len(idx) - 2, 3):
                tris.append((pts[idx[k]], pts[idx[k + 1]], pts[idx[k + 2]]))
    return tris


def footprint(tris, tx, tz, rot, sx, sz, cells):
    """{cell: share of its floor stood over} by the triangles (local metres, floor at 0, centred on x and z), turned by `rot` about
    the vertical, scaled (sx, sz) on the floor axes, centred on (tx, tz) in cells; only parts whose top is higher than HIGH count."""
    cs, sn = math.cos(rot), math.sin(rot)
    wanted = set(cells)
    hits = {c: set() for c in wanted}
    for tri in tris:
        if max(p[1] for p in tri) <= HIGH:
            continue
        pts = []
        for p in tri:
            x, z = p[0] * sx, p[2] * sz
            pts.append((x * cs + z * sn + tx, -x * sn + z * cs + tz))
        x0, x1 = min(q[0] for q in pts), max(q[0] for q in pts)
        z0, z1 = min(q[1] for q in pts), max(q[1] for q in pts)
        (ax, az), (bx, bz), (cx, cz) = pts
        det = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
        for gx in range(math.floor((x0 + 0.5) * SUB), math.floor((x1 + 0.5) * SUB) + 1):
            px = (gx + 0.5) / SUB - 0.5
            cell_x = math.floor(px + 0.5)
            for gz in range(math.floor((z0 + 0.5) * SUB), math.floor((z1 + 0.5) * SUB) + 1):
                pz = (gz + 0.5) / SUB - 0.5
                cell = (cell_x, math.floor(pz + 0.5))
                if cell not in wanted:
                    continue
                if abs(det) < 1e-12:
                    continue
                l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / det
                l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / det
                if l1 >= 0 and l2 >= 0 and 1 - l1 - l2 >= 0:
                    hits[cell].add((gx, gz))
    return {c: len(h) / (SUB * SUB) for c, h in hits.items()}


def blocked_cells(world_map):
    w = len(world_map["tiles"][0])
    return {(i % w, i // w) for i, v in enumerate(world_map["cells"]) if (v >> 10) & 3}


def walkable_cells(world_map):
    w = len(world_map["tiles"][0])
    return {(i % w, i // w) for i, v in enumerate(world_map["cells"]) if not (v >> 10) & 3}


def piece_rect(cells):
    xs, zs = [c[0] for c in cells], [c[1] for c in cells]
    return (min(xs) - 0.5 + INSET, min(zs) - 0.5 + INSET, max(xs) + 0.5 - INSET, max(zs) + 0.5 - INSET)


def outline(at, side, size, sx, sz):
    """rooms.rs drawn_outline: the floor box (x0, z0, x1, z1) of a piece `size` (width, height, depth made facing south) scaled (sx, sz) on
    its width and depth, standing at `at` facing `side`."""
    hx, hz = (size[0] * sx, size[2] * sz) if side in ("south", "north") else (size[2] * sz, size[0] * sx)
    return (at[0] - hx / 2, at[1] - hz / 2, at[0] + hx / 2, at[1] + hz / 2)


def open_cover(world_map, box):
    """rooms.rs open_cover: the cells FireRed ships open that a floor box covers more than 0.02 of."""
    w, h = len(world_map["tiles"][0]), len(world_map["tiles"])
    out = []
    for z in range(math.floor(box[1] + 0.5), math.floor(box[3] + 0.5) + 1):
        for x in range(math.floor(box[0] + 0.5), math.floor(box[2] + 0.5) + 1):
            share = max(0.0, min(box[2], x + 0.5) - max(box[0], x - 0.5)) * max(0.0, min(box[3], z + 0.5) - max(box[1], z - 0.5))
            if 0 <= x < w and 0 <= z < h and not (world_map["cells"][z * w + x] >> 10) & 3 and share > 0.02:
                out.append(((x, z), share))
    return out


def keep_clear(world_map, plan_pieces, at, centre, side, size, sx, sz, cells):
    """rooms.rs keep_clear (RC-27, RC-28): a piece stands on FireRed's own cells for it: where its outline at `at` (against the wall) would
    cover a cell FireRed leaves open or a stairwell's cells, it stands on its cells' centre; where that still would, it is squeezed to its own
    cells `cells` (the rectangle's width and depth along x and z). Returns (at, sx, sz). A stairwell is a way between floors (rooms.rs: a
    piece with `stairs`), laid exactly on its cells: a piece of a way kind (WAYS). A stairs of no way (set dressing: the Pokemon Mansion 1F's,
    the Celadon Hotel's) is none to the game, but no piece the plan stands at a wall has one behind it (rooms.rs
    the_plan_file_names_the_pieces_that_stand_against_the_wall), so taking it as one changes nothing."""
    wells = []
    for q in plan_pieces or ():
        if q["kind"] in WAYS:
            xs, zs = [c[0] for c in q["cells"]], [c[1] for c in q["cells"]]
            wells.append((min(xs) - 0.5, min(zs) - 0.5, max(xs) + 0.5, max(zs) + 0.5))

    def clear(at_, sx_, sz_):
        o = outline(at_, side, size, sx_, sz_)
        return not open_cover(world_map, o) and not any(q[0] < o[2] - 0.02 and o[0] + 0.02 < q[2] and q[1] < o[3] - 0.02 and o[1] + 0.02 < q[3] for q in wells)
    if clear(at, sx, sz):
        return at, sx, sz
    if clear(centre, sx, sz):
        return centre, sx, sz
    o = outline(centre, side, size, sx, sz)
    f = min(max(cells[0], 0.1) / max(o[2] - o[0], 0.01), max(cells[1], 0.1) / max(o[3] - o[1], 0.01), 1.0)
    return centre, sx * f, sz * f


def fitted_for(art, want_w, want_d):
    """BUG-cf3f1557: the art the game lays on a run of `want_w` x `want_d` cells (its side's frame): the kind's file made for that run where
    the import fitted the kind to each of its runs (`fitted`, room_cover.fitted_piece; rooms.rs `RoomPiece::fitted_for`), else the kind's own."""
    for v in art.get("fitted") or []:
        if abs(v["want"][0] - want_w) < FIT_MATCH and abs(v["want"][1] - want_d) < FIT_MATCH:
            return {k: x for k, x in art.items() if k != "base_back"} | {"path": v["path"], "size": v["size"]}
    return art


def placed(entry, plan_piece, kind_class, glb_dir, cache, world_map=None, plan_pieces=None, stand=False):
    """(tris, tx, tz, rot, sx, sz, tiles) for one plan piece with the art the import made for its kind: where and how the game
    draws it. `tiles` is how many whole pieces side by side (nw, nd) for a repeating kind, else None. A piece the plan stands against
    the wall (`against_wall`, rooms.rs lay_piece) stands with its back (`base_back`: what touches the floor) against the wall behind it,
    its rows together; one piece that is not stood on (`stand`) is kept clear of open cells and stairwells (`keep_clear`, given the room's
    `world_map` and `plan_pieces`)."""
    art = entry["pieces"].get(plan_piece["kind"])
    if not art or "path" not in art:
        return None
    side = plan_piece["side"]
    x0, z0, x1, z1 = piece_rect(plan_piece["cells"])
    w, d = x1 - x0, z1 - z0
    want_w, want_d = (w, d) if side in ("south", "north") else (d, w)
    art = fitted_for(art, want_w, want_d)
    path = os.path.join(glb_dir, os.path.basename(art["path"]))
    if path not in cache:
        cache[path] = read_glb(path)
    tris = cache[path]
    size = art["size"]   # width, height, depth made facing south
    tx, tz = (x0 + x1) / 2, (z0 + z1) / 2
    tiles = None
    if art.get("repeat") and kind_class == "piece":
        # ROOM-PIECES K5 (rooms.rs run_layout): whole pieces at true size along the run, centred; the older slot layout where not one whole piece fits.
        along_x = want_w >= want_d
        la, lb, pa, pb = (want_w, want_d, size[0], size[2]) if along_x else (want_d, want_w, size[2], size[0])
        na = int((la + 0.02) // max(pa, 0.01))
        if na >= 1:
            nb = max(1, round(lb / max(pb, 0.01)))
            sb = min(1.0, lb / nb / max(pb, 0.01))
            (nw, nd, sx, sz) = (na, nb, 1.0, sb) if along_x else (nb, na, sb, 1.0)
            tiles = (nw, nd, want_w, want_d, size, True)
        else:
            nw, nd = max(1, round(want_w / max(size[0], 0.01))), max(1, round(want_d / max(size[2], 0.01)))
            sx, sz = min(1.0, want_w / nw / max(size[0], 0.01)), min(1.0, want_d / nd / max(size[2], 0.01))
            tiles = (nw, nd, want_w, want_d, size, False)
    else:
        sx, sz = min(1.0, want_w / max(size[0], 0.01)), min(1.0, want_d / max(size[2], 0.01))
    if plan_piece.get("against_wall"):
        # rooms.rs against_wall_at: its back (what touches the floor, `base_back` in front of its box's back) against the wall behind it.
        rows = tiles[1] if tiles else 1
        k = (want_d - rows * size[2] * sz) / 2 + art.get("base_back", 0.0) * sz
        at = (tx - STEP[side][0] * k, tz - STEP[side][1] * k)
        if tiles is None and not stand and world_map is not None:
            at, sx, sz = keep_clear(world_map, plan_pieces, at, (tx, tz), side, size, sx, sz, (w, d))
        tx, tz = at
    return tris, tx, tz, YAW[side], sx, sz, tiles


def piece_cover(entry, plan_piece, kind_class, glb_dir, cache, blocked, world_map=None, plan_pieces=None, stand=False):
    """{blocked cell of the piece: share stood over}, or None for a piece with no art of its own."""
    p = placed(entry, plan_piece, kind_class, glb_dir, cache, world_map, plan_pieces, stand)
    if p is None:
        return None
    tris, tx, tz, rot, sx, sz, tiles = p
    cells = [tuple(c) for c in plan_piece["cells"] if tuple(c) in blocked]
    if not cells:
        return {}
    if tiles is None:
        return footprint(tris, tx, tz, rot, sx, sz, cells)
    nw, nd, want_w, want_d, size, exact = tiles
    cw, cd = (size[0] * sx, size[2] * sz) if exact else (want_w / nw, size[2] * sz)
    if exact:
        want_w = nw * cw          # K5: whole pieces centred on the run (rooms.rs: `local` = (i + 0.5) * piece - n * piece / 2)
    cs, sn = math.cos(rot), math.sin(rot)
    out = {c: 0.0 for c in cells}
    used_d = nd * cd
    for ix in range(nw):
        for iz in range(nd):
            lx, lz = (ix + 0.5) * cw - want_w / 2, (iz + 0.5) * cd - used_d / 2
            ox, oz = lx * cs + lz * sn, -lx * sn + lz * cs
            part = footprint(tris, tx + ox, tz + oz, rot, sx, sz, cells)
            for c, v in part.items():
                out[c] = min(1.0, out[c] + v)
    return out


# 0.17.2: kinds that stay out of the fill, named: the Vermilion Gym's electric barrier is a puzzle object (it opens when both switches are
# found), drawn by the game as its own thin beam between the posts; a solid block there would be wrong. Left to a later look pass.
NOT_FILLED = {"electric barrier": "a puzzle gate drawn as a thin beam (opens with the two switches); no solid block",
              # trainer-tower-roof-block: FireRed's aerial is thin and its upper cell is its shaft against the sky; a block or a second post there was a grey block.
              "lamp post": "a thin aerial: nothing stands over its shaft",
              # the Pokemon Mansion's columns: two or three cells of FireRed's are one column; a second post or a block before and behind it is what was mended
              "pillar": "one column stands on the middle of its cells"}


def kind_groups(plan_pieces, kind):
    """The cells of the plan's `kind` joined side by side, one set for each group."""
    left = {tuple(c) for q in plan_pieces if q["kind"] == kind for c in q["cells"]}
    groups = []
    while left:
        group, todo = set(), [left.pop()]
        while todo:
            c = todo.pop()
            group.add(c)
            for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                o = (c[0] + d[0], c[1] + d[1])
                if o in left:
                    left.discard(o)
                    todo.append(o)
        groups.append(group)
    return groups


def turned_groups(plan_pieces, first):
    """RC-11k, BUG-a9d0ae7c (rooms.rs `whole_side`): the other groups of `first`'s kind (a group: the cells of the kind joined side by side
    round a piece the plan cuts from a group, `group`) that are `first`'s group turned a quarter, a half or three quarters, each with the
    side the kind's one piece faces over it, turned the same: [(cells, side)]; a group of the first's own shape keeps its own side. The
    Underground Path entrances' two C-shaped counters are each the other turned a half."""
    kind = first["kind"]
    heads = {tuple(c) for q in plan_pieces if q["kind"] == kind and q.get("group") for c in q["cells"]}
    groups = [g for g in kind_groups(plan_pieces, kind) if g & heads]

    def shape(cells):
        x0, z0 = min(c[0] for c in cells), min(c[1] for c in cells)
        return frozenset((c[0] - x0, c[1] - z0) for c in cells)
    g0 = next(g for g in groups if tuple(first["cells"][0]) in g)
    out = []
    for g in groups:
        if g is g0 or shape(g) == shape(g0):
            continue
        turned, step = shape(g0), STEP[first["side"]]
        for _ in range(3):
            # a quarter turn as the piece's yaw turns it (from facing south to facing west): (x, z) -> (-z, x)
            turned, step = shape({(-c[1], c[0]) for c in turned}), (-step[1], step[0])
            if turned == shape(g):
                out.append((g, next(s for s, v in STEP.items() if v == step)))
                break
    return out


def bare_cells(world_map, plan_pieces, entry, kinds, glb_dir, released=False):
    """The bare blocking cells of one built room: {cell: (kind, share)} for each blocking cell of a drawn piece (a piece or a way
    up) that the piece stands over by less than BARE_BELOW; and the kinds with no art at all (their cells are bare too).
    Walls, openings and water are drawn by the room itself and are never bare; a floor covering and a cushion are walked on.
    A piece scaled below the squeeze bound (RC-19, `unbound`) is drawn scaled whole (furn-never-left-out, models.rs), released or not: it covers its cells as any piece does."""
    if "pieces" not in entry or entry.get("scene"):
        return {}   # a room drawn as one whole scene (the S.S. Anne's deck) has its own geometry and no pieces
    blocked = blocked_cells(world_map)
    cache = {}
    bare = {}
    done = set()
    for p in plan_pieces:
        cls = kinds.get(p["kind"], {}).get("class")
        if cls not in ("piece", "structure") or p["kind"] in WAYS:
            continue    # a way up is chosen whole (the importer's way_up_whole) and listed by the audit; a way down is a shaft
        art = entry["pieces"].get(p["kind"], {})
        if art.get("whole"):
            # RC-11k: one piece over a GROUP's box (the Museum's reception counter); a room may hold several groups of the kind, each the cells of the kind joined side by side
            # round a head (the plan's rectangle with `group`). BUG-ed438ef8: each is measured over its own cells on its own box (the first one's was measured over all the
            # kind's cells, so the Indigo Center's counter read bare under its own piece and got a second counter of bars over it).
            mine = next((g for g in kind_groups(plan_pieces, p["kind"]) if tuple(p["cells"][0]) in g), set())
            head = next((q for q in plan_pieces if q["kind"] == p["kind"] and q.get("group") and tuple(q["cells"][0]) in mine), None)
            if head is not None:
                key = (p["kind"], min(mine))
                if key in done:
                    continue
                done.add(key)
                want = head["group"]
                first = next(q for q in plan_pieces if q["kind"] == p["kind"] and q.get("group"))
                side = next((s for g, s in turned_groups(plan_pieces, first) if g == mine), head["side"])
                here = [c for c in mine if c in blocked]
                size, (sx, sz) = art.get("size"), art["squeeze"]
                if size and (size[0] * sx > want[0] + WHOLE_OVER or size[2] * sz > want[1] + WHOLE_OVER):
                    for c in here:      # too big for this group: the game leaves it off (rooms.rs whole_is_laid) and lays the bar
                        bare[c] = (p["kind"], 0.0)
                    continue
                gw, gd = (round(want[0]), round(want[1])) if side in ("south", "north") else (round(want[1]), round(want[0]))
                tx = min(c[0] for c in mine) - 0.5 + gw / 2
                tz = max(c[1] for c in mine) + 0.5 - gd / 2
                tris = cache.setdefault(art["path"], read_glb(os.path.join(glb_dir, os.path.basename(art["path"]))))
                for c, v in footprint(tris, tx, tz, YAW[side], sx, sz, here).items():
                    if v < BARE_BELOW:
                        bare[c] = (p["kind"], round(v, 3))
                continue
            if p["kind"] == "counter":
                for c in p["cells"]:    # a counter's cell outside its groups: the bar, never the whole counter shrunk onto it (rooms.rs whole_is_laid)
                    if tuple(c) in blocked:
                        bare[tuple(c)] = (p["kind"], 0.0)
                continue
        if "joined_into" in entry["pieces"].get(p["kind"], {}):
            continue    # drawn as one piece with its partner (RC-13): the partner's footprint covers both
        cover = piece_cover(entry, p, cls, glb_dir, cache, blocked, world_map, plan_pieces, bool(kinds.get(p["kind"], {}).get("stand")))
        if cover is None:
            for c in p["cells"]:
                if tuple(c) in blocked:
                    bare[tuple(c)] = (p["kind"], 0.0)
            continue
        if laid_whole_in_cell(entry["pieces"].get(p["kind"], {}), p):
            continue    # furn-fill-true-size: the thing stands there whole at Let's Go's size (a telephone on its one cell): a bare cell would get a second copy laid over it
        for c, v in cover.items():
            if v < BARE_BELOW:
                bare[c] = (p["kind"], round(v, 3))
    return bare


def laid_whole_in_cell(art, plan_piece):
    """furn-fill-true-size: whether a one-cell plan piece is laid whole inside its cell: its piece, at the size the room lays it (`squeeze`), is no larger than the cell. Such a
    piece covers its cell by what it is, so the cell is not bare however small its share."""
    size = art.get("size")
    if len(plan_piece["cells"]) != 1 or not size or art.get("whole") or "unbound" in art or art.get("scene"):
        return False
    sx, sz = art.get("squeeze") or (1.0, 1.0)
    return size[0] * sx <= 1.0 + 1e-6 and size[2] * sz <= 1.0 + 1e-6


def top_colour(path):
    """0.17.2: the colour of a piece's own top surface, as linear-free sRGB 0..1 (the average of the picture its highest big up-facing
    triangles carry, times the material's colour factor): the game draws the block it stands on a bare cell of that piece in it, so
    the block matches the counter or desk it belongs to. None when the file has no such surface."""
    try:
        from PIL import Image
    except ImportError:
        return None
    import mips
    with open(path, "rb") as f:
        data = f.read()
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]
    best = {}
    top = -1e9
    prims = []
    for mesh in j["meshes"]:
        for pr in mesh["primitives"]:
            a = j["accessors"][pr["attributes"]["POSITION"]]
            bv = j["bufferViews"][a["bufferView"]]
            off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
            pos = [struct.unpack_from("<3f", binary, off + 12 * i) for i in range(a["count"])]
            ia = j["accessors"][pr["indices"]]
            ib = j["bufferViews"][ia["bufferView"]]
            fmt, size = {5123: ("<H", 2), 5125: ("<I", 4)}[ia["componentType"]]
            ioff = ib.get("byteOffset", 0) + ia.get("byteOffset", 0)
            idx = [struct.unpack_from(fmt, binary, ioff + size * i)[0] for i in range(ia["count"])]
            prims.append((pr.get("material", 0), pos, idx))
            top = max(top, max(p[1] for p in pos))
    for mat, pos, idx in prims:
        for t in range(0, len(idx) - 2, 3):
            a, b, c = pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]
            u = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
            v = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
            nx, ny, nz = u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
            ln = math.sqrt(nx * nx + ny * ny + nz * nz)
            if ln < 1e-9 or abs(ny) / ln < 0.9 or min(a[1], b[1], c[1]) < top - 0.12:
                continue
            best[mat] = best.get(mat, 0.0) + ln / 2
    if not best:
        return None
    mat = j["materials"][max(best, key=best.get)]
    pbr = mat.get("pbrMetallicRoughness", {})
    factor = pbr.get("baseColorFactor", [1, 1, 1, 1])
    rgb = [1.0, 1.0, 1.0]
    tex = pbr.get("baseColorTexture")
    if tex is not None:
        img = j["images"][j["textures"][tex["index"]]["source"]]
        bv = j["bufferViews"][img["bufferView"]]
        raw = binary[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        small = Image.fromarray(mips.rgba(raw)).convert("RGB").resize((1, 1), Image.BOX)
        rgb = [c / 255.0 for c in small.getpixel((0, 0))]
    return [round(rgb[i] * factor[i], 3) for i in range(3)]


def lift_vertex_colours(path, floor=0.8):
    """0.17.2: Let's Go bakes shading into a part's vertex colours (a stairwell's casing is near black where it stood against a wall of
    its own room). A way up has to read as stairs from any side, so every vertex colour of its file is lifted to at least `floor` of
    its own brightest channel's hue (a black vertex becomes a plain grey); the file keeps its size. Returns the vertices lifted."""
    with open(path, "rb") as f:
        data = bytearray(f.read())
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(bytes(data[20:20 + n]))
    base = 20 + n + 8
    lifted = 0
    for mesh in j["meshes"]:
        for pr in mesh["primitives"]:
            if "COLOR_0" not in pr["attributes"]:
                continue
            a = j["accessors"][pr["attributes"]["COLOR_0"]]
            if a["componentType"] != 5126:
                continue
            bv = j["bufferViews"][a["bufferView"]]
            off = base + bv.get("byteOffset", 0) + a.get("byteOffset", 0)
            width = 4 if a["type"] == "VEC4" else 3
            stride = bv.get("byteStride") or 4 * width
            for i in range(a["count"]):
                o = off + i * stride
                r, g, b = struct.unpack_from("<3f", data, o)
                m = max(r, g, b)
                if m >= floor:
                    continue
                if m > 1e-3:
                    r, g, b = r * floor / m, g * floor / m, b * floor / m
                else:
                    r = g = b = floor
                struct.pack_into("<3f", data, o, r, g, b)
                lifted += 1
    glb_stage.put(path, data)
    return lifted


def open_low_end(path):
    """0.17.2: a stairwell's casing closes the flight at its foot with an end wall (the Pewter Museum's `wall05`, a plain box face
    from the front), so the steps cannot be seen from the way one walks up. The vertical faces across the flight at its low end are
    cut away (made degenerate, the file keeps its size): the treads show from the foot. The flight runs along x or z of the piece, rising
    towards its high end; the foot is the end whose treads are lower. Returns the triangles cut."""
    with open(path, "rb") as f:
        data = bytearray(f.read())
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(bytes(data[20:20 + n]))
    base = 20 + n + 8
    prims = []
    for mesh in j["meshes"]:
        for pr in mesh["primitives"]:
            a = j["accessors"][pr["attributes"]["POSITION"]]
            bv = j["bufferViews"][a["bufferView"]]
            off = base + bv.get("byteOffset", 0) + a.get("byteOffset", 0)
            stride = bv.get("byteStride") or 12
            pos = [struct.unpack_from("<3f", data, off + stride * i) for i in range(a["count"])]
            ia = j["accessors"][pr["indices"]]
            ib = j["bufferViews"][ia["bufferView"]]
            fmt, size = {5123: ("<H", 2), 5125: ("<I", 4)}[ia["componentType"]]
            ioff = base + ib.get("byteOffset", 0) + ia.get("byteOffset", 0)
            idx = [struct.unpack_from(fmt, data, ioff + size * i)[0] for i in range(ia["count"])]
            prims.append((pos, idx, fmt, size, ioff))
    lo = [min(p[k] for pos, *_ in prims for p in pos) for k in range(3)]
    hi = [max(p[k] for pos, *_ in prims for p in pos) for k in range(3)]
    # the flight's axis: the one along which the up-facing tread tops differ most between the two ends
    def tread_tops(axis):
        mid = (lo[axis] + hi[axis]) / 2
        a = b = None
        for pos, idx, *_ in prims:
            for t in range(0, len(idx) - 2, 3):
                v = [pos[idx[t + k]] for k in range(3)]
                u = (v[1][0] - v[0][0], v[1][1] - v[0][1], v[1][2] - v[0][2])
                w = (v[2][0] - v[0][0], v[2][1] - v[0][1], v[2][2] - v[0][2])
                ny = u[2] * w[0] - u[0] * w[2]
                nl = math.sqrt(sum(c * c for c in (u[1] * w[2] - u[2] * w[1], ny, u[0] * w[1] - u[1] * w[0]))) or 1.0
                if ny / nl < 0.9:
                    continue
                y = sum(p[1] for p in v) / 3
                c = sum(p[axis] for p in v) / 3
                if c > mid:
                    b = y if b is None else min(b, y)
                else:
                    a = y if a is None else min(a, y)
        return a, b
    best = None
    for axis in (0, 2):
        a, b = tread_tops(axis)
        if a is None or b is None:
            continue
        gap = abs(a - b)
        if best is None or gap > best[0]:
            best = (gap, axis, 1 if b < a else -1)   # +1: the foot is at the high coordinate
    if best is None or best[0] < 0.3:
        return 0
    _, axis, sign = best
    end = hi[axis] if sign > 0 else lo[axis]
    cut = 0
    for pos, idx, fmt, size, ioff in prims:
        for t in range(0, len(idx) - 2, 3):
            v = [pos[idx[t + k]] for k in range(3)]
            u = (v[1][0] - v[0][0], v[1][1] - v[0][1], v[1][2] - v[0][2])
            w = (v[2][0] - v[0][0], v[2][1] - v[0][1], v[2][2] - v[0][2])
            nrm = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
            nl = math.sqrt(sum(c * c for c in nrm)) or 1.0
            # only a face looking back along the flight (the casing's own end wall, seen from outside); a riser looks out of the foot
            if all(abs(p[axis] - end) < 0.02 for p in v) and nrm[axis] / nl * sign < -0.9:
                for k in range(3):
                    struct.pack_into(fmt, data, ioff + size * (t + k), idx[t])
                cut += 1
    glb_stage.put(path, data)
    return cut


def _clip_poly(poly, axis, bound, keep_below):
    """Sutherland-Hodgman against one plane: poly is a list of vertex tuples (every attribute, floats; the position is the first three);
    returns the part with position[axis] <= bound (keep_below) or >= bound, new vertices interpolated in every attribute."""
    def inside(v):
        return v[axis] <= bound if keep_below else v[axis] >= bound
    out = []
    for i, a in enumerate(poly):
        b = poly[(i + 1) % len(poly)]
        if inside(a):
            out.append(a)
        if inside(a) != inside(b):
            t = (bound - a[axis]) / (b[axis] - a[axis])
            out.append(tuple(x + (y - x) * t for x, y in zip(a, b)))
    return out


def bar_joins(path, top=0.9, near=0.15):
    """Whether a counter's part joins into one bar with the next (the counter rule, owner 12-22): seen from above, a top covers at least `top` of its floor
    outline within `near` of its highest point. A showcase whose top does not draw, a curved segment and a desk with its own ends do not: laid side by side
    they are two rails, a row with gaps or separate desks."""
    tris = read_glb(path)
    pts = [v for t in tris for v in t]
    if not pts:
        return False
    x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
    z0, z1 = min(p[2] for p in pts), max(p[2] for p in pts)
    floor = max(p[1] for p in pts) - near
    flat = [(a, b, c, (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])) for a, b, c in tris]
    flat = [t for t in flat if abs(t[3]) > 1e-12]
    n, hit = 24, 0
    for i in range(n):
        px = x0 + (i + .5) * (x1 - x0) / n
        for k in range(n):
            pz = z0 + (k + .5) * (z1 - z0) / n
            for a, b, c, d in flat:
                l1 = ((b[2] - c[2]) * (px - c[0]) + (c[0] - b[0]) * (pz - c[2])) / d
                l2 = ((c[2] - a[2]) * (px - c[0]) + (a[0] - c[0]) * (pz - c[2])) / d
                if l1 >= -1e-6 and l2 >= -1e-6 and 1 - l1 - l2 >= -1e-6 and l1 * a[1] + l2 * b[1] + (1 - l1 - l2) * c[1] >= floor:
                    hit += 1
                    break
    return hit / (n * n) >= top


def _end_caps(tris, axis, a, b):
    """The faces that close closed solids cut at the planes `a` and `b` across `axis`: for each solid (triangles that share corners) that crosses a plane, the fan
    of its cross-section's hull there, facing out of the slab."""
    key = lambda v: tuple(round(c, 5) for c in v[:3])
    head = {}

    def find(k):
        while head.setdefault(k, k) != k:
            head[k] = head[head[k]]
            k = head[k]
        return k
    for t in tris:
        for v in t[1:]:
            head[find(key(v))] = find(key(t[0]))
    solids = {}
    for t in tris:
        solids.setdefault(find(key(t[0])), []).append(t)
    other = 2 if axis == 0 else 0
    out = []
    for solid in solids.values():
        lo, hi = min(v[axis] for t in solid for v in t), max(v[axis] for t in solid for v in t)
        for at, side in ((a, -1.0), (b, 1.0)):
            if not lo + 1e-6 < at < hi - 1e-6:
                continue
            pts = {}
            for t in solid:
                for v in _clip_poly(_clip_poly(list(t), axis, at, True), axis, at, False):
                    pts.setdefault((round(v[other], 5), round(v[1], 5)), v)
            turn = lambda o, p, q: (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
            hull = []
            for run in (sorted(pts), sorted(pts, reverse=True)):      # the lower and the upper chain
                chain = []
                for p in run:
                    while len(chain) > 1 and turn(chain[-2], chain[-1], p) <= 0:
                        chain.pop()
                    chain.append(p)
                hull += chain[:-1]
            normal = tuple(side if k == axis else 0.0 for k in range(3))
            face = [pts[p][:3] + normal + pts[p][6:] for p in hull]
            out += [(face[0], face[i], face[i + 1]) for i in range(1, len(face) - 1)]
    return out


def straight_run(src, dst, half=0.4, max_cross=1.6, meshes=None, box=None, scale=1.0, floor_at=None, cap=False):
    """0.17.2: a straight bar cut from a counter's own mesh: the triangles of `src` within `half` metres of the middle of its longer
    horizontal axis, clipped at that slab, every attribute kept (picture, vertex colours) and the same materials and pictures, centred
    on the floor plan (x and z) and standing on the floor, made facing south as the piece was. Written to `dst`. Returns the bar's size
    [width, height, depth] (width along x), or None when the slab is not one bar (a U of two arms, nothing there): a counter that
    cannot be run is stretched whole by the game, as before.
    D-587 (the deck's handrail): `meshes` limits the meshes read to those indices, `scale` multiplies positions (the scene's units to cells),
    `box` = (x0, x1, z0, z1) cuts exactly that part (along x), and `floor_at` keeps heights above that value instead of lifting the bar
    to the floor (the rail stands where it did over the deck).
    `cap` (a piece made by rule, closed solids): each solid's cut ends are closed (BUG-9d78f3c7: the bar of a made machine was a tube, open at the end of a run)."""
    with open(src, "rb") as f:
        data = f.read()
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]

    def floats(acc_i, comps):
        a = j["accessors"][acc_i]
        bv = j["bufferViews"][a["bufferView"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<%df" % comps, binary, off + 4 * comps * i) for i in range(a["count"])]

    tris_by_prim = []
    lo = [1e9, 1e9, 1e9]
    hi = [-1e9, -1e9, -1e9]
    for mesh_index, mesh in enumerate(j["meshes"]):
        if meshes is not None and mesh_index not in meshes:
            continue
        for pr in mesh["primitives"]:
            at = pr["attributes"]
            names = [k for k in ("POSITION", "NORMAL", "TEXCOORD_0", "TEXCOORD_1", "COLOR_0") if k in at]
            comps = [{"VEC2": 2, "VEC3": 3, "VEC4": 4}[j["accessors"][at[k]]["type"]] for k in names]
            cols = [floats(at[k], c) for k, c in zip(names, comps)]
            ia = j["accessors"][pr["indices"]]
            iv = j["bufferViews"][ia["bufferView"]]
            ioff = iv.get("byteOffset", 0) + ia.get("byteOffset", 0)
            fmt, size = {5125: ("<I", 4), 5123: ("<H", 2)}[ia["componentType"]]
            idx = [struct.unpack_from(fmt, binary, ioff + size * k)[0] for k in range(ia["count"])]
            verts = [tuple(x for c in cols for x in c[i]) for i in range(len(cols[0]))]
            if scale != 1.0:
                verts = [(v[0] * scale, v[1] * scale, v[2] * scale) + tuple(v[3:]) for v in verts]
            for v in verts:
                for k in range(3):
                    lo[k], hi[k] = min(lo[k], v[k]), max(hi[k], v[k])
            tris_by_prim.append((pr, names, comps, [(verts[idx[k]], verts[idx[k + 1]], verts[idx[k + 2]]) for k in range(0, len(idx) - 2, 3)]))
    axis = 0 if hi[0] - lo[0] >= hi[2] - lo[2] else 2
    if box:
        axis = 0
    mid = (lo[axis] + hi[axis]) / 2
    # (BUG-0644938d: a bank of two halves with a gap mid-way, the Game Corner's slot machines: the bar is the middle of one half)
    if not box and not any(min(v[axis] for v in t) < mid + half and max(v[axis] for v in t) > mid - half for *_, tris in tris_by_prim for t in tris):
        mid = lo[axis] + (hi[axis] - lo[axis]) / 4
    cut = []
    xs, zs, ys = [], [], []
    for pr, names, comps, tris in tris_by_prim:
        out = []
        for t in tris:
            if box:
                poly = list(t)
                for ax_, bound, below in ((0, box[1], True), (0, box[0], False), (2, box[3], True), (2, box[2], False)) + ((((1, box[4], False), (1, box[5], True))) if len(box) > 4 else ()):
                    poly = _clip_poly(poly, ax_, bound, below) if len(poly) >= 3 else poly
            else:
                poly = _clip_poly(list(t), axis, mid + half, True)
                poly = _clip_poly(poly, axis, mid - half, False) if len(poly) >= 3 else poly
            if len(poly) < 3:
                continue
            for k in range(1, len(poly) - 1):
                out.append((poly[0], poly[k], poly[k + 1]))
            for v in poly:
                xs.append(v[0]); zs.append(v[2]); ys.append(v[1])
        if cap:
            out += _end_caps(tris, axis, mid - half, mid + half)
        cut.append((pr, names, comps, out))
    if not xs:
        return None
    cross = (max(zs) - min(zs)) if axis == 0 else (max(xs) - min(xs))
    if not box and cross > max_cross:
        # The gatehouse counters: the slab across a counter that is a frame (the Route 12 gate's, the Celadon Department Store 1F's) is
        # wider than one bar: it crosses the frame's front bar and its back. The parts of the slab are its runs along the cross axis that
        # touch; the front one (+z, the side the piece is made facing; +x for a slab across z) is the counter's bar. A slab within one
        # bar's width is kept whole, as before.
        c_ax = 2 if axis == 0 else 0
        spans = sorted((min(v[c_ax] for v in t), max(v[c_ax] for v in t)) for _, _, _, out in cut for t in out)
        parts = []
        for a, b in spans:
            if parts and a <= parts[-1][1] + 0.02:
                parts[-1][1] = max(parts[-1][1], b)
            else:
                parts.append([a, b])
        if len(parts) > 1:
            keep_lo, keep_hi = parts[-1]
            cut = [(pr, names, comps, [t for t in out if min(v[c_ax] for v in t) >= keep_lo - 1e-6]) for pr, names, comps, out in cut]
            kept = [v for _, _, _, out in cut for t in out for v in t]
            xs, zs, ys = [v[0] for v in kept], [v[2] for v in kept], [v[1] for v in kept]
    cross = (max(zs) - min(zs)) if axis == 0 else (max(xs) - min(xs))
    along = (max(xs) - min(xs)) if axis == 0 else (max(zs) - min(zs))
    if cross > max_cross or max(ys) < 0.2 or (not box and min(cross, along) < 0.05):     # (a bar with no size is never laid; a box cut may be a flat rail)
        return None
    if floor_at is None and not box and min(ys) > lo[1] + 0.1:
        return None      # BUG-9d78f3c7: a top whose legs stand at the piece's ends is no bar: lifted to the floor it lay there as a flat strip; the piece is laid whole
    cx, cz = (max(xs) + min(xs)) / 2, (max(zs) + min(zs)) / 2
    floor = min(ys) if floor_at is None else floor_at
    if box:
        cx = (box[0] + box[1]) / 2
    # a bar along x is made as it was; a bar along z is turned a quarter so every run bar is made lying along x
    blob = bytearray()
    views, accessors, prims = [], [], []
    for pr, names, comps, tris in cut:
        if not tris:
            continue
        verts = [v for t in tris for v in t]
        attrs = {}
        o = 0
        cols = {}
        for k, c in zip(names, comps):
            cols[k] = [v[o:o + c] for v in verts]
            o += c
        pos = []
        for p in cols["POSITION"]:
            x, y, z = p[0] - cx, p[1] - floor, p[2] - cz
            pos.append((x, y, z) if axis == 0 else (z, y, -x))
        cols["POSITION"] = pos
        if axis == 2 and "NORMAL" in cols:
            cols["NORMAL"] = [(q[2], q[1], -q[0]) for q in cols["NORMAL"]]
        for k, c in zip(names, comps):
            raw = b"".join(struct.pack("<%df" % c, *q) for q in cols[k])
            while len(blob) % 4:
                blob.append(0)
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": 34962})
            blob += raw
            a = {"bufferView": len(views) - 1, "componentType": 5126, "count": len(cols[k]), "type": {2: "VEC2", 3: "VEC3", 4: "VEC4"}[c]}
            if k == "POSITION":
                a["min"] = [min(q[i] for q in pos) for i in range(3)]
                a["max"] = [max(q[i] for q in pos) for i in range(3)]
            accessors.append(a)
            attrs[k] = len(accessors) - 1
        raw = struct.pack("<%dI" % len(verts), *range(len(verts)))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": 34963})
        blob += raw
        accessors.append({"bufferView": len(views) - 1, "componentType": 5125, "count": len(verts), "type": "SCALAR"})
        prims.append({"attributes": attrs, "indices": len(accessors) - 1, "material": pr.get("material", 0)})
    # the pictures keep their bytes
    images = []
    for img in j.get("images", []):
        bv = j["bufferViews"][img["bufferView"]]
        raw = binary[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw)})
        blob += raw
        images.append({**{k: v for k, v in img.items() if k != "bufferView"}, "bufferView": len(views) - 1})
    doc = {k: v for k, v in j.items() if k not in ("accessors", "bufferViews", "buffers", "meshes", "images", "nodes", "scenes", "scene")}
    doc.update({"asset": j["asset"], "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "run", "mesh": 0}], "meshes": [{"name": "run", "primitives": prims}],
                "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}]})
    if images:
        doc["images"] = images
    while len(blob) % 4:
        blob.append(0)
    doc["buffers"][0]["byteLength"] = len(blob)
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    glb_stage.put(dst, out)
    w = (max(xs) - min(xs)) if axis == 0 else (max(zs) - min(zs))
    d = cross
    return [round(w, 3), round(max(ys) - floor, 3), round(d, 3)]      # (a bar of no size is turned away above)


def _glb_prims(src):
    """The primitives of a piece file: (json, binary, [(primitive, material name, attribute names, sizes, [triangles of vertex tuples])])."""
    with open(src, "rb") as f:
        data = f.read()
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]

    def floats(acc_i, comps):
        a = j["accessors"][acc_i]
        bv = j["bufferViews"][a["bufferView"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<%df" % comps, binary, off + 4 * comps * i) for i in range(a["count"])]

    out = []
    for mesh in j["meshes"]:
        for pr in mesh["primitives"]:
            at = pr["attributes"]
            names = [k for k in ("POSITION", "NORMAL", "TEXCOORD_0", "TEXCOORD_1", "COLOR_0") if k in at]
            comps = [{"VEC2": 2, "VEC3": 3, "VEC4": 4}[j["accessors"][at[k]]["type"]] for k in names]
            cols = [floats(at[k], c) for k, c in zip(names, comps)]
            ia = j["accessors"][pr["indices"]]
            iv = j["bufferViews"][ia["bufferView"]]
            ioff = iv.get("byteOffset", 0) + ia.get("byteOffset", 0)
            fmt, size = {5125: ("<I", 4), 5123: ("<H", 2)}[ia["componentType"]]
            idx = [struct.unpack_from(fmt, binary, ioff + size * k)[0] for k in range(ia["count"])]
            verts = [tuple(x for c in cols for x in c[i]) for i in range(len(cols[0]))]
            mat = j.get("materials", [{}])[pr.get("material", 0)].get("name", "") if j.get("materials") else ""
            out.append((pr, mat, names, comps, [(verts[idx[k]], verts[idx[k + 1]], verts[idx[k + 2]]) for k in range(0, len(idx) - 2, 3)]))
    return j, binary, out


def _write_glb(dst, j, binary, prims, name):
    """Writes `prims` [(primitive, attribute names, sizes, triangles)] as one mesh, with the source's materials and pictures (bytes kept)."""
    blob = bytearray()
    views, accessors, out = [], [], []
    for pr, names, comps, tris in prims:
        if not tris:
            continue
        verts = [v for t in tris for v in t]
        attrs, o = {}, 0
        for k, c in zip(names, comps):
            col = [v[o:o + c] for v in verts]
            o += c
            raw = b"".join(struct.pack("<%df" % c, *q) for q in col)
            while len(blob) % 4:
                blob.append(0)
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": 34962})
            blob += raw
            a = {"bufferView": len(views) - 1, "componentType": 5126, "count": len(col), "type": {2: "VEC2", 3: "VEC3", 4: "VEC4"}[c]}
            if k == "POSITION":
                a["min"] = [min(q[i] for q in col) for i in range(3)]
                a["max"] = [max(q[i] for q in col) for i in range(3)]
            accessors.append(a)
            attrs[k] = len(accessors) - 1
        raw = struct.pack("<%dI" % len(verts), *range(len(verts)))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": 34963})
        blob += raw
        accessors.append({"bufferView": len(views) - 1, "componentType": 5125, "count": len(verts), "type": "SCALAR"})
        out.append({"attributes": attrs, "indices": len(accessors) - 1, "material": pr.get("material", 0)})
    images = []
    for img in j.get("images", []):
        bv = j["bufferViews"][img["bufferView"]]
        raw = binary[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw)})
        blob += raw
        images.append({**{k: v for k, v in img.items() if k != "bufferView"}, "bufferView": len(views) - 1})
    doc = {k: v for k, v in j.items() if k not in ("accessors", "bufferViews", "buffers", "meshes", "images", "nodes", "scenes", "scene")}
    doc.update({"asset": j["asset"], "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": name, "mesh": 0}], "meshes": [{"name": name, "primitives": out}],
                "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}]})
    if images:
        doc["images"] = images
    while len(blob) % 4:
        blob.append(0)
    doc["buffers"][0]["byteLength"] = len(blob)
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    data = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    glb_stage.put(dst, data)


def back_cover(tris, depth=0.1, grid=0.04):
    """The share (0..1) of a piece's back plane (its width by its height, at its lowest z: a piece is made facing +z) that triangles facing
    -z cover within `depth` of that plane. `tris`: vertex tuples whose first three numbers are the position."""
    pts = [v[:3] for t in tris for v in t]
    if not pts:
        return 1.0
    x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
    y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
    z0 = min(p[2] for p in pts)
    back = []
    for t in tris:
        a, b, c = (v[:3] for v in t)
        n = ((b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]), (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
             (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
        if n[2] < 0 and abs(n[2]) > 0.9 * math.sqrt(n[0] ** 2 + n[1] ** 2 + n[2] ** 2) and (a[2] + b[2] + c[2]) / 3 < z0 + depth:
            back.append((a, b, c))
    nx, ny = max(1, int((x1 - x0) / grid)), max(1, int((y1 - y0) / grid))
    hit = 0
    for i in range(nx):
        for k in range(ny):
            px, py = x0 + (i + .5) * (x1 - x0) / nx, y0 + (k + .5) * (y1 - y0) / ny
            for a, b, c in back:
                d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
                if abs(d) < 1e-12:
                    continue
                l1 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) / d
                l2 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) / d
                if l1 >= -1e-6 and l2 >= -1e-6 and 1 - l1 - l2 >= -1e-6:
                    hit += 1
                    break
    return hit / (nx * ny)


def open_backed(tris, whole=0.9):
    """loose-room-pieces (1.3.1): whether a piece made facing +z has an open back: its back plane (`back_cover`) is covered less than `whole`. `tris`: vertex tuples whose first
    three numbers are the position (tiles), as `back_cover` takes them."""
    return back_cover(tris) < whole


def has_body(tris, whole=0.5, grid=12):
    """A machine or a stove is a whole piece with a body (BUG-c0f42b3f: rings and loose panels; BUG-76f6efa9: hob plates with nothing under them): the lower half of
    its height, seen from the front and from the side, is at least half filled (a cabinet with a wide deck or a sink on legs is, the two found are not). `tris`: vertex tuples whose first three numbers are the position."""
    pts = [v[:3] for t in tris for v in t]
    if not pts:
        return False
    lo, hi = [min(p[i] for p in pts) for i in range(3)], [max(p[i] for p in pts) for i in range(3)]
    for across in (0, 2):
        flat = [[(v[across], v[1]) for v in t] for t in tris]
        hit = 0
        for i in range(grid):
            for k in range(grid):
                px, py = lo[across] + (i + .5) * (hi[across] - lo[across]) / grid, lo[1] + (k + .5) * (hi[1] - lo[1]) / 2 / grid
                for a, b, c in flat:
                    d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
                    if abs(d) < 1e-12:
                        continue
                    l1 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) / d
                    l2 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) / d
                    if l1 >= -1e-6 and l2 >= -1e-6 and 1 - l1 - l2 >= -1e-6:
                        hit += 1
                        break
        if hit < whole * grid * grid:
            return False
    return True


def close_back(path, whole=0.9):
    """store-counters (5F, 12-21: a free-standing shelf is walked round, and its back shows what the model never drew, the open shelves seen
    from behind): a shelf whose back plane (`back_cover`) is covered less than `whole` gets one plain back panel in the piece's OWN material,
    over its whole width and height at the plane, facing -z, with the picture position and colour of a vertex of the piece's own back
    (else of its largest face). The file keeps its materials and pictures. Returns the share covered before, or None when it was whole."""
    j, binary, prims = _glb_prims(path)
    tris = [t for p in prims for t in p[4]]
    share = back_cover(tris)
    if share >= whole:
        return None
    pts = [v[:3] for t in tris for v in t]
    x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
    y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
    z0 = min(p[2] for p in pts)

    def area(t):
        a, b, c = (v[:3] for v in t)
        u, w = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        return math.sqrt((u[1] * w[2] - u[2] * w[1]) ** 2 + (u[2] * w[0] - u[0] * w[2]) ** 2 + (u[0] * w[1] - u[1] * w[0]) ** 2) / 2

    near = [(area(t), pi, t) for pi, p in enumerate(prims) for t in p[4] if min(v[2] for v in t) < z0 + 0.1]
    pick = max(near or [(area(t), pi, t) for pi, p in enumerate(prims) for t in p[4]], key=lambda q: q[0])
    pr = prims[pick[1]]
    names, comps = pr[2], pr[3]
    sample = pick[2][0]
    n0 = sum(comps[:names.index("NORMAL")]) if "NORMAL" in names else None

    def vert(x, y):
        w = list(sample)
        w[0], w[1], w[2] = x, y, z0
        if n0 is not None:
            w[n0], w[n0 + 1], w[n0 + 2] = 0.0, 0.0, -1.0
        return tuple(w)
    a, b, c, d = vert(x0, y0), vert(x0, y1), vert(x1, y1), vert(x1, y0)
    out = [(p[0], p[2], p[3], list(p[4]) + ([(a, b, c), (a, c, d)] if i == pick[1] else [])) for i, p in enumerate(prims)]
    _write_glb(path, j, binary, out, os.path.splitext(os.path.basename(path))[0])
    return share


def fitted_piece(src, dst, want, part_words):
    """BUG-cf3f1557, BUG-66a5e4aa (the owner's ruling, 12-14: made pieces, chosen by rule): Let's Go's own part on its base (`src`, a piece
    file the import wrote: Silph Co. 9F's telephone on its table) fitted to one of FireRed's runs of the kind, `want` = (width, depth) in
    cells in the piece's own frame (made facing south). The part (the primitives whose material names hold one of `part_words`) is kept
    whole; the base is cut to the run's length around it. A run along the wall (width at least its depth) keeps the base lying along x,
    cut to the width; a run into the room (deeper than wide: Silph Co.'s telephones against the north wall, one cell wide and two deep) has
    the base turned a quarter to lie along z, cut to the depth, the part on its middle still facing south. Centred on the floor plan,
    standing on the floor. Returns the piece's size [width, height, depth], or None when the file has no part or no base."""
    j, binary, prims = _glb_prims(src)
    words = [w.lower() for w in part_words]
    part = [p for p in prims if any(w in p[1].lower() for w in words)]
    base = [p for p in prims if p not in part]
    if not part or not base:
        return None
    pv = [v for p in part for t in p[4] for v in t]
    bv = [v for p in base for t in p[4] for v in t]
    px = (min(v[0] for v in pv) + max(v[0] for v in pv)) / 2
    lo, hi = min(v[0] for v in bv), max(v[0] for v in bv)
    bz = (min(v[2] for v in bv) + max(v[2] for v in bv)) / 2
    along = want[0] >= want[1]
    cut = min(hi - lo, want[0] if along else want[1])
    mid = min(max(px, lo + cut / 2), hi - cut / 2)
    floor = min(v[1] for v in bv + pv)
    out = []
    for pr, _, names, comps, tris in base:
        kept = []
        for t in tris:
            poly = _clip_poly(list(t), 0, mid + cut / 2, True)
            poly = _clip_poly(poly, 0, mid - cut / 2, False) if len(poly) >= 3 else poly
            for k in range(1, len(poly) - 1):
                kept.append((poly[0], poly[k], poly[k + 1]))
        normal = "NORMAL" in names
        n0 = sum(comps[:names.index("NORMAL")]) if normal else 0

        def moved(v):
            x, y, z = v[0] - mid, v[1] - floor, v[2] - bz
            if along:
                return (x, y, z) + tuple(v[3:])
            # turned a quarter: its length along x now lies along z
            w = list(v)
            w[0], w[1], w[2] = z, y, -x
            if normal:
                w[n0], w[n0 + 2] = v[n0 + 2], -v[n0]
            return tuple(w)
        out.append((pr, names, comps, [tuple(moved(v) for v in t) for t in kept]))
    pz = (min(v[2] for v in pv) + max(v[2] for v in pv)) / 2
    for pr, _, names, comps, tris in part:
        # the part keeps its own facing; along the wall it keeps its place on the base, into the room it stands on the base's middle
        dx, dz = (-mid, -bz) if along else (-px, -pz)
        out.append((pr, names, comps, [tuple((v[0] + dx, v[1] - floor, v[2] + dz) + tuple(v[3:]) for v in t) for t in tris]))
    pts = [v for _, _, _, tris in out for t in tris for v in t]
    if not pts:
        return None
    _write_glb(dst, j, binary, out, os.path.splitext(os.path.basename(dst))[0])
    return [round(max(v[0] for v in pts) - min(v[0] for v in pts), 3), round(max(v[1] for v in pts), 3),
            round(max(v[2] for v in pts) - min(v[2] for v in pts), 3)]


def rail_box(src, meshes, scale=0.01, cell=1.0):
    """D-587: where to cut one cell of the deck's straight handrail from the scene `src` (the meshes `meshes` are the handrail's): the longest
    stretch, along x on the north half, where the rail keeps its line (its vertices within a tenth of a cell across), and one whole cell of it
    in the middle. Returns (x0, x1, z0, z1) in the scene's cells (positions times `scale`), or None when no stretch is as long as `cell`."""
    with open(src, "rb") as f:
        data = f.read()
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]
    # The rail's bars (the meshes that stay low: the top rail and its lower bar; the posts and masts that reach higher are only cut at the rail's
    # top) give the lines.
    lows, all_pts = [], []
    for mi in meshes:
        mp = []
        for pr in j["meshes"][mi]["primitives"]:
            a = j["accessors"][pr["attributes"]["POSITION"]]
            bv = j["bufferViews"][a["bufferView"]]
            off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
            mp += [tuple(c * scale for c in struct.unpack_from("<3f", binary, off + 12 * i)) for i in range(a["count"])]
        all_pts += mp
        if mp and max(p[1] for p in mp) < 1.3:
            lows.append(mp)
    # The top bar is the low mesh that stands highest (a lower bar and the posts are cut with it but do not give the line).
    bars = max(lows, key=lambda m: max(p[1] for p in m)) if lows else []
    if not bars:
        return None
    zmid = (min(p[2] for p in all_pts) + max(p[2] for p in all_pts)) / 2
    top = max(p[1] for p in bars)
    north = [p for p in bars if p[2] < zmid - 0.5]
    # The rail's straight runs: the bar's vertices fall in clusters along x (its joints); between two joints the run is straight when it
    # keeps its line (a slope under 0.15), as the stern's does where the bow's runs are slanted. The longest straight run is cut.
    north.sort()
    clusters = []
    for x, _, z in north:
        if clusters and x - clusters[-1][-1][0] < 0.15:
            clusters[-1].append((x, z))
        else:
            clusters.append([(x, z)])
    joints = [(sum(c[0] for c in cl) / len(cl), sum(c[1] for c in cl) / len(cl)) for cl in clusters]
    best = None
    for (xa, za), (xb, zb) in zip(joints, joints[1:]):
        if xb - xa >= cell and abs(zb - za) < 0.15 * (xb - xa) and (best is None or xb - xa > best[1] - best[0]):
            best = (xa, xb, (za + zb) / 2)
    if best is None:
        return None
    mid = (best[0] + best[1]) / 2
    z = best[2]
    return (mid - cell / 2, mid + cell / 2, z - 0.3, z + 0.3, -1.0, top + 0.05)


RUN_SCALE_MAX = 1.25     # furn-never-left-out: a piece is never enlarged past a quarter for a run


def run_scale(size, run):
    """furn-never-left-out: the one scale (proportions kept) that lays a piece of `size` (width, height, depth) whole on a run of `run` (width, depth) cells: the run's
    larger side to the piece's longer, the smaller to the shorter, whichever is the tighter; never over RUN_SCALE_MAX. The piece's height is kept by the caller."""
    w, d = size[0], size[2]
    (rw, rd) = run if (w >= d) == (run[0] >= run[1]) else (run[1], run[0])
    return min(RUN_SCALE_MAX, rw / max(w, 0.01), rd / max(d, 0.01))


# counters-as-plain-coloured-boxes: how much of each end of a counter is its own end, and how long a piece of its middle is repeated, in cells
COUNTER_END, COUNTER_MIDDLE = 0.3, 0.4


def counter_body(src, dst, want, max_cross=1.6):
    """Let's Go's own counter cut along its length into its two ends and a middle, written to `dst` as one body of a run of `want` = (width, depth) cells: the ends
    stay as they are, the middle repeats to the run's length, and across the run it is its own depth, or the run's where that is narrower or two cells deep (one body,
    not two bars). Of a frame or a U the front bar is taken. Returns the body's size [width, height, depth], or None where the part is no bar to cut."""
    j, binary, prims = _glb_prims(src)
    pts = [v for p in prims for t in p[4] for v in t]
    if not pts:
        return None
    lo, hi = [min(v[i] for v in pts) for i in range(3)], [max(v[i] for v in pts) for i in range(3)]
    turn = hi[2] - lo[2] > hi[0] - lo[0]
    mid = [(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]

    def lengthwise(v, names, comps):
        """The vertex about the middle of the floor, its length along x."""
        out = [v[0] - mid[0], v[1] - mid[1], v[2] - mid[2]] + list(v[3:])
        if turn:
            out[0], out[2] = out[2], -out[0]
            o = 0
            for k, c in zip(names, comps):
                if k == "NORMAL":
                    out[o], out[o + 2] = out[o + 2], -out[o]
                o += c
        return tuple(out)
    parts = [(pr, names, comps, [tuple(lengthwise(v, names, comps) for v in t) for t in tris]) for pr, _, names, comps, tris in prims]
    half = max(v[0] for p in parts for t in p[3] for v in t)

    def clip(tris, axis, bound, below):
        out = []
        for t in tris:
            poly = _clip_poly(list(t), axis, bound, below)
            out += [(poly[0], poly[k], poly[k + 1]) for k in range(1, len(poly) - 1)]
        return out
    end = min(COUNTER_END, half / 2)
    middle = min(COUNTER_MIDDLE, 2 * (half - end))
    slab = [(pr, names, comps, clip(clip(tris, 0, middle / 2, True), 0, -middle / 2, False)) for pr, names, comps, tris in parts]
    spans = sorted((min(v[2] for v in t), max(v[2] for v in t)) for p in slab for t in p[3])
    if not spans or middle < 0.05:
        return None
    runs = []
    for a, b in spans:
        if runs and a <= runs[-1][1] + 0.02:
            runs[-1][1] = max(runs[-1][1], b)
        else:
            runs.append([a, b])
    front, back = runs[-1][1], runs[-1][0]
    if front - back > max_cross:
        return None
    if len(runs) > 1 or max(v[2] for p in parts for t in p[3] for v in t) - min(v[2] for p in parts for t in p[3] for v in t) > max_cross:
        parts = [(pr, names, comps, clip(clip(tris, 2, front + 1e-4, True), 2, back - 1e-4, False)) for pr, names, comps, tris in parts]
        slab = [(pr, names, comps, clip(clip(tris, 2, front + 1e-4, True), 2, back - 1e-4, False)) for pr, names, comps, tris in slab]
    along, cross = max(want), min(want)
    deep = front - back
    wide = cross - 0.08 if cross >= 1.5 else min(deep, cross)
    centre, k = (front + back) / 2, wide / deep
    left, right = max(along / 2 - end, 0.0), max(along - 2 * end, 0.0)
    squeeze_end = min(1.0, along / (2 * end))
    copies = max(1, int(round(right / middle))) if right > 0.02 else 0
    step = right / copies if copies else 0.0
    out = []
    for (pr, names, comps, tris), (_, _, _, mids) in zip(parts, slab):
        def moved(ts, sx, x0, dx):
            return [tuple((dx + (v[0] - x0) * sx, v[1], (v[2] - centre) * k) + tuple(v[3:]) for v in t) for t in ts]
        body = moved(clip(tris, 0, -half + end, True), squeeze_end, -half, -along / 2)
        body += moved(clip(tris, 0, half - end, False), squeeze_end, half, along / 2)
        for n in range(copies):
            body += moved(mids, step / middle, -middle / 2, -left + n * step)
        out.append((pr, names, comps, body))
    across_z = want[1] > want[0]
    if across_z:      # the run lies along the piece's depth
        o_of = lambda names, comps: sum(comps[:names.index("NORMAL")]) if "NORMAL" in names else None
        turned = []
        for pr, names, comps, body in out:
            o = o_of(names, comps)

            def spin(v, o=o):
                w = [-v[2], v[1], v[0]] + list(v[3:])
                if o is not None:
                    w[o], w[o + 2] = -v[o + 2], v[o]
                return tuple(w)
            turned.append((pr, names, comps, [tuple(spin(v) for v in t) for t in body]))
        out = turned
    done = [v for p in out for t in p[3] for v in t]
    _write_glb(dst, j, binary, out, os.path.splitext(os.path.basename(dst))[0])
    return [round(max(v[0] for v in done) - min(v[0] for v in done), 3), round(max(v[1] for v in done), 3), round(max(v[2] for v in done) - min(v[2] for v in done), 3)]


def scaled_piece(src, dst, scale):
    """The piece `src` written to `dst` scaled by `scale` on x and z about its centre (height kept, the floor kept): a whole copy, proportions of the footprint kept. Returns its size
    [width, height, depth]."""
    j, binary, prims = _glb_prims(src)
    out = []
    for pr, _, names, comps, tris in prims:
        out.append((pr, names, comps, [tuple((v[0] * scale, v[1], v[2] * scale) + tuple(v[3:]) for v in t) for t in tris]))
    pts = [v for _, _, _, tris in out for t in tris for v in t]
    _write_glb(dst, j, binary, out, os.path.splitext(os.path.basename(dst))[0])
    return [round(max(v[0] for v in pts) - min(v[0] for v in pts), 3), round(max(v[1] for v in pts), 3), round(max(v[2] for v in pts) - min(v[2] for v in pts), 3)]


WALL_TOP = 2.75      # a thing on the wall ends here at the latest: the game's wall is 2.8 high


def under_the_wall(path):
    """rooms-wall-top: a thing hung on the wall that reaches over the wall's top (the Celadon and Fuchsia gyms' windows, 2.85 high from 0.75) is pressed down to end
    under it, its foot where it was and as wide as it was. Returns ([width, height, depth], [foot, top]), or None for one that already ends under it."""
    j, binary, prims = _glb_prims(path)
    pts = [v for p in prims for t in p[4] for v in t]
    low, high = min(v[1] for v in pts), max(v[1] for v in pts)
    if high <= WALL_TOP or low >= WALL_TOP:
        return None
    s = (WALL_TOP - low) / (high - low)
    out = [(pr, names, comps, [tuple((v[0], low + (v[1] - low) * s) + tuple(v[2:]) for v in t) for t in tris]) for pr, _, names, comps, tris in prims]
    _write_glb(path, j, binary, out, os.path.splitext(os.path.basename(path))[0])
    size = [round(max(v[i] for v in pts) - min(v[i] for v in pts), 3) for i in (0, 2)]
    return [size[0], round(WALL_TOP - low, 3), size[1]], [round(low, 3), WALL_TOP]


# mansion-rubble: one stone of a heap: the rubble's own rock drawn this wide and deep, its height between the two; stones this far apart, in cells
HEAP_STONE, HEAP_HIGH, HEAP_STEP = 0.72, (0.32, 0.78), 0.38


STONE_GREYS = ((150, 144, 134), (164, 158, 148), (132, 126, 118), (176, 171, 162))      # broken stone, no grain far from the others


def _write_stones(dst, tris, source_normals):
    """BUG-05ef721b, first miss: the stones' faces in ONE stone picture, each face with its own normal. The rock's own normals are shared across its hard
    edges (a face ran from white to near black, like crumpled paper) and its picture is a wall's; they only say which side of a face is outside."""
    import gf2glb
    import tempfile
    import import_letsgo_rooms as rooms
    pos, nrm, uv = [], [], []
    for tri, was in zip(tris, source_normals):
        (a, b, c) = tri = [tuple(v) for v in tri]
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        length = math.sqrt(sum(x * x for x in n))
        if length < 1e-12:
            continue
        n = [x / length for x in n]
        if was and sum(n[i] * sum(m[i] for m in was) for i in range(3)) < 0:
            tri, n = [tri[0], tri[2], tri[1]], [-x for x in n]
        drop = max(range(3), key=lambda i: abs(n[i]))
        pos += tri
        nrm += [tuple(n)] * 3
        uv += [tuple(q[i] for i in range(3) if i != drop) for q in tri]
    g = gf2glb.GLB()
    name = os.path.splitext(os.path.basename(dst))[0]
    with tempfile.TemporaryDirectory() as folder:      # (the picture goes into the file; no loose one is left in the rooms' folder)
        mat = g.material("rubble_stone", rooms.speckle_picture(folder, "rubble_stone", STONE_GREYS), False, True, (1.0, 1.0, 1.0, 1.0))
    g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc(nrm, "VEC3"), TEXCOORD_0=g.acc(uv, "VEC2")),
                                                          indices=g.acc(list(range(len(pos))), "SCALAR", comp=5125, target=34963), material=mat)]))
    g.j["nodes"].append(dict(name=name, mesh=0))
    g.j["scenes"][0]["nodes"] = [0]
    g.save(dst)


def heap_piece(src, dst, want):
    """mansion-rubble (BUG-05ef721b): the run `want` (width, depth) as a heap: copies of the piece `src` (the rubble's one tall slab) made into stones, each
    turned, tipped and as high as its place says (lower at the run's edge), laid over all of the run's cells and none past them. The same run gives the same
    heap. Returns its size [width, height, depth]."""
    j, binary, prims = _glb_prims(src)
    pts = [v for _, _, _, _, tris in prims for t in tris for v in t]
    lo = [min(v[i] for v in pts) for i in range(3)]
    size = [max(v[i] for v in pts) - lo[i] for i in range(3)]
    w, d = want
    nx, nz = max(2, math.ceil(w / HEAP_STEP)), max(2, math.ceil(d / HEAP_STEP))
    out = [(pr, names, comps, []) for pr, _, names, comps, _ in prims]
    for k in range(nx * nz):
        ix, iz = k % nx, k // nx
        chance = [(math.sin((k + 1) * a) * 43758.5453) % 1.0 for a in (12.9898, 78.233, 37.719, 4.581, 93.989)]
        inner = min(1.0, min(ix, nx - 1 - ix, iz, nz - 1 - iz) / 2)
        high = HEAP_HIGH[0] + (HEAP_HIGH[1] - HEAP_HIGH[0]) * (0.6 * inner + 0.4 * chance[0])
        scale = [HEAP_STONE * (0.8 + 0.4 * chance[1]) / size[0], high / size[1], HEAP_STONE * (0.8 + 0.4 * chance[2]) / size[2]]
        yaw, tip = chance[3] * 2 * math.pi, (chance[4] - 0.5) * 0.7
        cy, sy, ct, st = math.cos(yaw), math.sin(yaw), math.cos(tip), math.sin(tip)

        def turned(x, y, z):      # tipped about x, then turned about y
            y, z = y * ct - z * st, y * st + z * ct
            return x * cy + z * sy, y, z * cy - x * sy

        def placed_at(v):
            return turned((v[0] - lo[0] - size[0] / 2) * scale[0], (v[1] - lo[1]) * scale[1], (v[2] - lo[2] - size[2] / 2) * scale[2])

        moved = [placed_at(v) for v in pts]
        low = [min(v[i] for v in moved) for i in range(3)]
        top = [max(v[i] for v in moved) for i in range(3)]
        fit = min(1.0, w / (top[0] - low[0]), d / (top[2] - low[2]))
        cell = (-w / 2 + (ix + 0.5) * w / nx, -d / 2 + (iz + 0.5) * d / nz)
        at = []
        for axis, c, half in ((0, cell[0], w / 2), (2, cell[1], d / 2)):
            mid, reach = (low[axis] + top[axis]) / 2 * fit, (top[axis] - low[axis]) / 2 * fit
            if axis == (0 if k % 2 else 2):
                c += (chance[1] - 0.5) * 0.12
            c = -half + reach if ix * (axis == 0) + iz * (axis == 2) == 0 else half - reach if (ix == nx - 1 and axis == 0) or (iz == nz - 1 and axis == 2) else c
            at.append(min(max(c, -half + reach), half - reach) - mid)
        for (_, _, names, comps, tris), (_, _, _, made) in zip(prims, out):
            offs = {n: sum(comps[:i]) for i, n in enumerate(names)}
            for t in tris:
                tri = []
                for v in t:
                    v = list(v)
                    x, y, z = placed_at(v)
                    v[0:3] = [x * fit + at[0], (y - low[1]) * fit, z * fit + at[1]]
                    if "NORMAL" in offs:
                        o = offs["NORMAL"]
                        n = turned(v[o] / scale[0], v[o + 1] / scale[1], v[o + 2] / scale[2])
                        length = math.sqrt(sum(a * a for a in n)) or 1.0
                        v[o:o + 3] = [a / length for a in n]
                    tri.append(tuple(v))
                made.append(tuple(tri))
    _write_stones(dst, [[v[:3] for v in t] for _, _, _, tris in out for t in tris], [[v[3:6] for v in t] if "NORMAL" in names else None for _, names, _, tris in out for t in tris])
    all_pts = [v for _, _, _, tris in out for t in tris for v in t]
    return [round(max(v[0] for v in all_pts) - min(v[0] for v in all_pts), 3), round(max(v[1] for v in all_pts), 3), round(max(v[2] for v in all_pts) - min(v[2] for v in all_pts), 3)]


def heap_runs(item, src, dest, stem, runs):
    """The rubble's manifest entry: a heap file for each of its runs (`fitted`, the game lays the one of the run), and no `repeat`, which laid the one
    slab as N pieces in rows. `src` (the slab) is removed."""
    made = []
    for r in sorted(dict.fromkeys((round(w, 3), round(d, 3)) for w, d in runs), key=lambda r: -r[0] * r[1]):
        file = f"{stem}_heap_{round(r[0] * 100)}x{round(r[1] * 100)}.glb"
        got = heap_piece(src, os.path.join(dest, file), r)
        made.append({"want": [r[0], r[1]], "path": "letsgo/rooms/" + file, "size": got})
    os.remove(src)
    item["path"], item["size"], item["fitted"] = made[0]["path"], made[0]["size"], made
    for k in ("repeat", "tops", "base_back", "whole", "squeeze", "unbound"):
        item.pop(k, None)
    item["counted"], item["worst"] = [1.0, 1.0], 1.0
    item["y"] = [0.0, max(v["size"][1] for v in made)]
    item["rest"] = item["y"][1]


def single_runs_of_whole(item, src, dest, stem, singles):
    """furn-fill-true-size (C iii): a piece laid whole over a group (`whole`) is the art of that group only. The single runs of its kind elsewhere in the room (`singles`: each
    (width, depth) of a plan piece with no group) each take a variant of the piece at that run's own size (`run_pieces`), set as the entry's `fitted` as the game reads it; the
    entry's own file stays the group's. [] (and no `fitted`) for an entry not laid whole or a kind with no single run."""
    if not item.get("whole") or not singles:
        return []
    runs = sorted(dict.fromkeys((round(w, 3), round(d, 3)) for w, d in singles), key=lambda r: -r[0] * r[1])
    made = run_pieces(src, dest, stem, runs)
    item["fitted"] = made
    return made


def run_pieces(src, dest, stem, runs):
    """furn-never-left-out (B): one file for each run of a kind, the kind's piece scaled whole to that run (`run_scale`), so no run is left to a piece that fits another's:
    [{"want": [w, d], "path": "letsgo/rooms/<file>", "size": [w, h, d]}] in the order of `runs` (the largest first), the manifest's `fitted` as the game reads it."""
    j, binary, prims = _glb_prims(src)
    pts = [v for _, _, _, _, tris in prims for t in tris for v in t]
    size = (max(v[0] for v in pts) - min(v[0] for v in pts), max(v[1] for v in pts), max(v[2] for v in pts) - min(v[2] for v in pts))
    made = []
    for r in runs:
        file = f"{stem}_run_{round(r[0] * 100)}x{round(r[1] * 100)}.glb"
        got = scaled_piece(src, os.path.join(dest, file), run_scale(size, r))
        made.append({"want": [round(r[0], 3), round(r[1], 3)], "path": "letsgo/rooms/" + file, "size": got})
    return made


POT_WIDE = 1.2      # a plant no wider than this is one pot; a wider one is a planter, laid as it is


def pots_in_a_row(path, want):
    """rooms-read-b: FireRed draws a pot on each cell of a run of potted plants; `path` (one pot, standing for the whole run) is rewritten as a copy of it on
    each cell of `want`'s width, none wider than a cell. Returns the new size [width, height, depth], or None where the run is one cell or the piece is
    a planter."""
    j, binary, prims = _glb_prims(path)
    pts = [v for p in prims for t in p[4] for v in t]
    wide, deep = (max(v[i] for v in pts) - min(v[i] for v in pts) for i in (0, 2))
    n = int(round(want[0]))
    if n < 2 or max(wide, deep) > POT_WIDE:
        return None
    s = min(1.0, 0.92 / max(wide, deep))
    mid = [(max(v[i] for v in pts) + min(v[i] for v in pts)) / 2 for i in (0, 2)]
    step = want[0] / n
    offs = [-want[0] / 2 + (k + 0.5) * step for k in range(n)]
    copies = [(pr, names, comps, [tuple(((v[0] - mid[0]) * s + x, v[1] * s, (v[2] - mid[1]) * s) + tuple(v[3:]) for v in t) for x in offs for t in tris])
              for pr, _, names, comps, tris in prims]
    _write_glb(path, j, binary, copies, None)
    return [round(offs[-1] - offs[0] + wide * s, 3), round(max(v[1] for v in pts) * s, 3), round(deep * s, 3)]


def rail_end(src, dst, want, side=0.35):
    """museum-beige-block (BUG-3ae8fec8): the end panel of a stairwell's own railing for a run of `want` = (width, depth) cells: of the stairs piece `src`, the
    part that reaches highest over the floor (the railing), its run along one side that goes the run's long way, cut to that length as a counter is
    (counter_body: the posts at its ends stay, the middle repeats). Written to `dst`. Returns [width, height, depth], or None where the piece has no railing."""
    j, binary, prims = _glb_prims(src)
    tops = [(max(v[1] for t in p[4] for v in t), i) for i, p in enumerate(prims) if p[4]]
    if not tops or max(tops)[0] < 0.3:
        return None
    pr, _, names, comps, tris = prims[max(tops)[1]]
    axis = 0 if want[0] < want[1] else 2      # across the run
    lo = min(v[axis] for t in tris for v in t)
    run = [t for t in tris if sum(v[axis] for v in t) / 3 <= lo + side]
    part = dst + ".rail"      # not ".part": that is the name glb_stage.put writes dst under, and takes away
    _write_glb(part, j, binary, [(pr, names, comps, run)], None)
    try:
        return counter_body(part, dst, want)
    finally:
        os.remove(part)
