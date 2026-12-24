"""Let's Go's pieces and materials for the rooms built to FireRed's plan (design 0.9.0 C-1, rulings RC-1 to RC-4;
ROOMS-furniture-analysis.md FA-3, FA-5, FA-9).

usage: python import_letsgo_rooms.py <Let's Go RomFS root> <out assets dir>
Writes <out>/rooms/<room>_<kind>.glb (one piece per kind of each room, made facing south, centred on x and z, Let's
Go's floor at y=0, 0.01 scale), the floor and wall pictures, and <out>/rooms/rooms.json.

What is a room's and what a kind's comes from the repository's data only: rooms.json (the rooms built, each with
its Let's Go room, and the corrections table) and room-kinds.json (the kind table, FA-5); world.json says which
kinds stand in each room. A fixture with no row, or one not named yet, stops that room's import (FA-5, FA-11).

By rule, nothing named:
- RC-2: the floor and the wall are the Let's Go room's own: its largest "floor" part's and "wall" part's picture,
  and how many cells one picture covers there, so the game lays it on FireRed's plan at Let's Go's own size.
- RC-3: each kind's piece is the Let's Go piece or named part whose name has one of the kind's words, found in
  this order: the room's own model, the rooms of the same kind of building, every room; of those found first, the
  one whose size is nearest the FireRed piece. A part standing on another (a PC on a desk, a TV on its stand) is
  cut with what it stands on. A corrections row may name the piece by hand.
- A part's front is away from the wall it stands against in its own room (none near: south); stairs face the
  side one steps on from. Each piece is turned so its front looks south (+z).

This is a new kind of import (MR-8): it reads room models only and changes nothing the other importers make.
Needs numpy-free Python 3.10+ with lz4, texture2ddecoder and Pillow (as the other Let's Go importers).
"""
import array
import bisect
import collections
import copy
import glob
import functools
import hashlib
import json
import math
import os
import re
import shutil
import struct
import sys
import time
from collections.abc import Mapping, Sequence

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bntx  # noqa: E402
import glb_stage
import gf2glb  # noqa: E402
import goes_on
import material_anim  # noqa: E402
import gfbmdl  # noqa: E402
import game_data  # noqa: E402
import piece_tops  # noqa: E402
import room_cover  # noqa: E402
import own_room
import room_shell  # noqa: E402
import run_fit  # noqa: E402
import tile_colour  # noqa: E402
import scene_fit  # noqa: E402
import scene_ground  # noqa: E402
import ship_deck  # noqa: E402
import ship_deck_glb  # noqa: E402
import scene_pieces  # noqa: E402
import tile_colour  # noqa: E402
import world_fit  # noqa: E402
import gfpak  # noqa: E402
import scenery_kinds  # noqa: E402
from import_letsgo_kit import piece_from_tris, norms  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
# FR3D_ONLY_ROOMS=Room_A,Room_B: the import makes only these rooms (to try a correction row; the manifest then holds only them).
ONLY = {n for n in os.environ.get("FR3D_ONLY_ROOMS", "").split(",") if n}
UNIT = 100.0          # Let's Go units to a cell
# A part of this many separate lumps or more is a heap (the Pewter Gym's rocks: 166), whose cells take lumps of it.
MANY_LUMPS = 50
HASH = re.compile(r"^[0-9a-f]{16,32}$")
SURFACE = {"floor", "wall", "carpet", "light", "comlight", "base", "mat", "rug", "shadow", "ceiling", "combg", "room", "grp", "com", "obj", "trans"}
STAIR_WORDS = ["stairs", "stair", "kaidan", "steps", "escalator"]
# 0.17.2: a way up (stairs; an escalator rises to a lower landing) reaches the height it leads to when it stands at least this share
# of the room's wall (Red's 1F stairs: 2.546 of 2.8). A pinned way up that does not (the Museum's pole of rails, 2.06) is let go.
STAIRS_REACH = 0.9 * 2.8 * UNIT
STAIRS_BOUND = 0.45  # a staircase kept at its full height is squeezed along its run no further than this (RC-19 ii)
FLOAT_TOLERANCE = 3.0   # a floor piece's lowest point this far above the floor (Let's Go units) is floating (RC-16)
ON_WALL = 150.0       # a part whose lowest point is this high hangs on a wall
NEAR_WALL = 80.0      # a part this close to the room's edge stands against that wall
PRIMARY_COUNT = 0x280


def load_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def tokens(name):
    """A part's name as words: 'bm_tv011' -> {'bm', 'tv'}, 'object02_SpaceShuttle' -> {'object', 'spaceshuttle'}."""
    return {t for t in re.split(r"[_\d]+", name.lower()) if t}


PACK_CODE = re.compile(r"^[a-z]\d{3}[a-z]+\d*$")
DEVICE_SCREENS = {"screen", "display"}
DEVICE_TOP = 0.7      # ROOM-PIECES K2: a device's top stands this many cells up (the lowest right one today stands 1.19, the wrong ones 0.40 and 0.43)


def hit_tokens(name, folder):
    """ROOM-PIECES K1: a part's name as the words that count toward a kind: a pack's code (`t002pc01`, `r011g0102`, `t010champ`: an `_`-word of a letter, three digits
    and letters) is no word of the part, nor is the building code that follows a leading `com_` (`com_pc_obj`: the letters of the folder's name, `pc`, `fs`, `gym`)."""
    parts = [w for w in name.lower().split("_") if not PACK_CODE.match(w)]
    code = {w for w in re.findall(r"[a-z]+", folder.lower()) if len(w) > 1}
    if len(parts) > 1 and parts[0] == "com" and parts[1] in code:
        parts = parts[:1] + parts[2:]
    return tokens("_".join(parts))


def building_of(folder):
    """The kind of building a Let's Go room folder is, from Let's Go's own naming: Pokemon Centers (pc), Marts (fs),
    gyms, gates (g), houses and other rooms (r)."""
    if "pc" in folder:
        return "center"
    if "fs" in folder:
        return "mart"
    if "gym" in folder:
        return "gym"
    if re.match(r"^[rt]\d{3}g\d{2}$", folder):
        return "gate"
    if re.match(r"^[rt]\d{3}r\d{2}$", folder):
        return "house"
    return "other"


# ---- FireRed side: the kinds in each room, as the game's room builder reads them -------------------------------

def stairs_kinds_from_plan(kinds, groups, with_tops, laid):
    """D-965: a stairs the kind table calls plain "stairs" goes a way, and rooms.rs plan() says which (FireRed's own directional stair-warp
    behaviours leading onto it): the plan names each such piece "stairs up" or "stairs down" (room-plans.json). The room's stairs cells that a
    directed plan piece stands on become that kind's group; no direction is derived here. A group the plan leaves "stairs" (no stair warp onto
    it: set dressing) stays. `kinds`, `groups` and `with_tops` are room_kinds' results and are changed in place."""
    if "stairs" not in groups:
        return
    pieces = [(p["kind"], {tuple(c) for c in p["cells"]}, tuple(p["size"])) for p in laid if p["kind"] in ("stairs up", "stairs down")]
    keep = []
    for g in groups["stairs"]:
        ways = {k for k, cells, _ in pieces if cells & g}
        if len(ways) > 1:
            raise ValueError(f"stairs: the flight at {sorted(g)[:3]}... is in plan pieces of both {sorted(ways)}")
        if not ways:
            keep.append(g)
            continue
        k = ways.pop()
        groups.setdefault(k, []).append(g)
        # The flight's tops are the cells of its own group and the cells FireRed draws in the row above it: the same rule the box builder
        # reads (a cell (x, z - 1) above a group cell (x, z) in `with_tops`, "the tops FireRed draws in the wall row above the group").
        # ("stairs" is in `groups`, so room_kinds' `with_tops` holds its cells too: a missing entry would be a fault of room_kinds, named by the KeyError)
        with_tops.setdefault(k, set()).update(c for c in with_tops["stairs"] if c in g or (c[0], c[1] + 1) in g)
    # Each directed kind's size is its plan's: the largest piece the plan lays of that kind (the plan's own size, in its side's frame); tall as the
    # stairs of the table are.
    for k in {k for k, _, _ in pieces if k in groups}:
        w, d = max((size for kk, _, size in pieces if kk == k), key=lambda z: z[0] * z[1])
        kinds[k] = (w, d, kinds["stairs"][2])
    if keep:
        groups["stairs"] = keep
    else:
        del groups["stairs"], kinds["stairs"]
        with_tops.pop("stairs", None)


# MB_COUNTER (pokefirered include/constants/metatile_behaviors.h:91; MetatileBehavior_IsCounter, src/metatile_behavior.c:390-396; used by
# GetInteractedObjectEventScript, src/field_control_avatar.c:432-446): the cell one talks across to the person behind it.
MB_COUNTER = 0x80


def kinds_from_plan(kinds, groups, with_tops, laid):
    """walkable-furniture (owner 12-21): every piece rooms.rs lays in the plan is one the importer makes. room_kinds reads FireRed's cells for itself and passed
    some over: furniture on a cell one walks on ("walked sofa", ...), and the cabin door on a cell it calls an exit mat. Each kind of the plan it has not
    read becomes a kind here, its groups and size the plan's own; for a walked kind, the plain kind it read on the same cells (the Rocket warehouse's sofa on a
    cell with a behaviour) goes. Changed in place."""
    for k in sorted({p["kind"] for p in laid if p["kind"] not in kinds}):
        mine = [p for p in laid if p["kind"] == k]
        groups[k] = [{tuple(c) for c in p["cells"]} for p in mine]
        cells = set().union(*groups[k])
        with_tops[k] = cells
        w, d = max((p["size"] for p in mine), key=lambda z: z[0] * z[1])
        kinds[k] = (w, d, False)
        plain = k[len(WALKED):] if k.startswith(WALKED) else None
        if plain in kinds and not any(p["kind"] == plain for p in laid):      # (FireRed's two-cell chair is laid on its foot cell alone: no piece of it is left to make)
            del kinds[plain]
            groups.pop(plain, None)


def room_kinds(world_map, table, corrections):
    """{kind: (largest piece's width, depth in cells, tall)} of the fixture kinds of one map, and the cells with no row
    or not named. Pieces are counted as touching cells of one kind (the room builder's rule); a piece is tall when
    FireRed draws it over two rows or more (its top in the row above, finding 1)."""
    by = {}
    for row in table["rows"]:
        for i in row["ids"]:
            by[(row["tileset"], int(i, 16))] = row["kind"]
    w, h = len(world_map["tiles"][0]), len(world_map["tiles"])
    fixed = {tuple(c["at"]): c.get("kind") for c in corrections if c["map"] == world_map["source"] and c.get("kind")}
    kinds, missing = {}, []
    for z in range(h):
        for x in range(w):
            i = z * w + x
            v = world_map["cells"][i]
            mid = v & 0x3FF
            ts = world_map["tilesets"][1 if mid >= PRIMARY_COUNT else 0]
            if world_map["behaviors"][i] == 0 and (v >> 10) & 3 == 0:
                # RC-15: a rug or a chair at a table is a plain cell, named by its metatile.
                k = by.get((ts, mid))
                # furn-made-by-rule: a door or porthole made by rule on a walkable cell of the plan is its kind too (the S.S. Anne 3F corridor's cabin door at (0, 4)
                # stands on a plain cell: it was skipped here and no door was made, with no log line)
                if k is not None and (table["kinds"].get(k, {}).get("class") in ("cover", "cushion") or table["kinds"].get(k, {}).get("made") in ("door", "doorway", "porthole")):
                    kinds.setdefault(k, set()).add((x, z))
                continue
            # FireRed's behaviour names a counter whatever its picture (MB_COUNTER, 0x80: one talks across it; rooms.rs cell_kind).
            k = fixed.get((x, z)) or ("counter" if world_map["behaviors"][i] == MB_COUNTER else None) or by.get((ts, mid))
            if k is None or table["kinds"].get(k, {}).get("class") in (None, "unclear"):
                missing.append((x, z, "%03x" % mid, k))
                continue
            kinds.setdefault(k, set()).add((x, z))
    # A tall piece's top drawn in the wall row above it is the wall's in three dimensions (the room builder's rule,
    # rooms.rs `top`): its cells are not the piece's.
    at = {}
    for k, cells in kinds.items():
        for c in cells:
            at[c] = k
    blocked = {(i % w, i // w) for i, v in enumerate(world_map["cells"]) if (v >> 10) & 3}
    def base_band(c):
        if not (0 <= c[0] < w and 0 <= c[1] < h):
            return True
        k = at.get(c)
        # FireRed's collision decides wall or floor (rooms.rs `plan`, base_band): a cell called wall or void is wall mass only where
        # FireRed blocks it, and one called floor is wall mass where FireRed blocks it (the Power Plant's cave floor).
        return k == "exit opening" or (k in ("void", "wall", "floor") and c in blocked) or table["kinds"].get(k, {}).get("class") == "wall"
    def base_foot(c):
        return base_band(c) and 0 <= c[1] - 1 and base_band((c[0], c[1] - 1)) and not base_band((c[0], c[1] + 1))
    # Tall: FireRed draws it over two rows or more (finding 1), its top included.
    tall = {k: any((c[0], c[1] + 1) in cells for c in cells) for k, cells in kinds.items()}
    whole_cells = {k: set(v) for k, v in kinds.items()}  # with the tops, for RC-11k's box
    for k in list(kinds):
        if k in ("stairs", "stairs up", "stairs down"):
            kinds[k] = {c for c in kinds[k] if c in blocked}  # the open cell is the landing: floor
        # An escalator is the cells of its metatiles, both of them: the one a player steps on (the warp, MB_UP_ESCALATOR 0x6A or
        # MB_DOWN_ESCALATOR 0x6B, a walkable cell) is part of it, not a landing, so the piece is laid across the pair.
        if table["kinds"].get(k, {}).get("class") in ("piece", "structure"):
            kinds[k] = {c for c in kinds[k] if not (at.get((c[0], c[1] + 1)) == k and base_band((c[0], c[1] - 1)) and not base_foot((c[0], c[1] - 1)))}
    out, groups = {}, {}
    for k, cells in kinds.items():
        if not cells:
            continue
        best = (0, 0, False)
        left = set(cells)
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
            groups.setdefault(k, []).append(group)
            # RC-11: a piece whose cells are not a rectangle is drawn as its rectangles (rooms.rs `rectangles`); its
            # size is its largest one's.
            shapes = rectangles(group) if table["kinds"].get(k, {}).get("class") == "piece" else [group]
            big = max(shapes, key=len)
            xs, zs = [c[0] for c in big], [c[1] for c in big]
            size = (max(xs) - min(xs) + 1, max(zs) - min(zs) + 1, tall.get(k, False))
            if size[0] * size[1] > best[0] * best[1]:
                best = size
        # A chair at a table is drawn tucked against it, on a strip six tenths of a cell deep (FA-8).
        # RC-15a: a seat on an open cell is a flat cushion laid on its own cell.
        out[k] = (1, 1, False) if table["kinds"].get(k, {}).get("class") == "cushion" else best
    room_kinds.groups = groups
    room_kinds.with_tops = whole_cells
    room_kinds.walkable = {(i % w, i // w) for i, v in enumerate(world_map["cells"]) if not (v >> 10) & 3}
    return out, missing


def rectangles(cells):
    """A set of cells as rectangles, as rooms.rs `rectangles` makes them: from the first cell (row by row), as far right
    as the cells go, then as far down as the whole run goes; again with what is left."""
    left = sorted(cells, key=lambda c: (c[1], c[0]))
    out = []
    while left:
        x0, z0 = left[0]
        x1 = x0
        while (x1 + 1, z0) in left:
            x1 += 1
        z1 = z0
        while all((x, z1 + 1) in left for x in range(x0, x1 + 1)):
            z1 += 1
        rect = {(x, z) for z in range(z0, z1 + 1) for x in range(x0, x1 + 1)}
        left = [c for c in left if c not in rect]
        out.append(rect)
    return out


def touching_pairs(groups, a, b):
    """The cells of each piece of kind a with a piece of kind b that touches it, as one bounding size in cells (w, d) per touching pair."""
    out = []
    for ga in groups.get(a, []):
        for gb in groups.get(b, []):
            if any(abs(p[0] - q[0]) + abs(p[1] - q[1]) == 1 for p in ga for q in gb):
                cells = ga | gb
                xs, zs = [c[0] for c in cells], [c[1] for c in cells]
                out.append((max(xs) - min(xs) + 1, max(zs) - min(zs) + 1))
    return out


def neighbours(groups, a, b):
    """The cells of kind a's piece and kind b's piece that touch, as one bounding size in cells (w, d), or None (the first touching pair)."""
    pairs = touching_pairs(groups, a, b)
    return pairs[0] if pairs else None


def partnered(groups, a, b):
    """RC-13a: a piece that is drawn as one with another (a plant on its counter) joins only where every piece of both
    kinds has its partner: the game draws the joined piece where the two touch, and a kind that is joined away is drawn
    nowhere else. True when every piece of kind a touches a piece of kind b and every piece of kind b touches one of a."""
    def touch(ga, gb):
        return any(abs(p[0] - q[0]) + abs(p[1] - q[1]) == 1 for p in ga for q in gb)
    return (all(any(touch(ga, gb) for gb in groups.get(b, [])) for ga in groups.get(a, []))
            and all(any(touch(gb, ga) for ga in groups.get(a, [])) for gb in groups.get(b, [])))


def squeeze(e, quarter, want):
    """RC-11j made whole, RC-11n: a part turned `quarter` quarter turns (so its front looks south, as the game lays
    it, never turned to fit) on `want` cells (width, depth in the side's frame): (sx, sz, fits). Height is never
    scaled; width and depth are each squeezed as far as each must be, never stretched. It fits when neither is
    squeezed past a half and it covers at least half of the cells."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    if (quarter or 0) % 2:
        w, d = d, w
    sx, sz = min(1.0, want[0] / max(w, 0.01)), min(1.0, want[1] / max(d, 0.01))
    fits = min(sx, sz) >= 0.5 and (w * sx) * (d * sz) >= 0.5 * want[0] * want[1]
    return sx, sz, fits


LOW_LUMPS = 2       # furn-never-left-out (B): the lump floor asked for a part that does not come near a cell whole (under a quarter)
QUARTER_FIT = 0.25


def lump_floor(e, size):
    """furn-never-left-out (B): the floor `lump_groups` is asked with for a part of extent `e` on a cell of `size` (width, depth): None (the heap rule's MANY_LUMPS) unless the part,
    whole, comes under a quarter of the cell on both of its turns (a quarter turn swaps its sides): then LOW_LUMPS, so a part of a few lumps (the S.S. Anne Kitchen's food, 0.078) offers
    a lump or two of its own in place of the one piece scaled to a speck."""
    return LOW_LUMPS if all(min(squeeze(e, q, size)[:2]) < QUARTER_FIT for q in (0, 1)) else None


def lay_along(e, quarter, want, wants, shelf=False):
    """furn-never-left-out (B step 2): a standing kind is laid as whole pieces along a run longer than its piece, as a `repeat` kind is, where one piece for every run does not fit
    (`squeeze_every`: a 1 x 1 piece on a 4 x 1 run covers a quarter of it). (sx, sz, fits, along): the squeeze_every answer when it fits (along False), else the repeat layout's worst
    on every run when that fits (along True), else squeeze_every's (no fit, along False)."""
    one = squeeze_every(e, quarter, want, wants)
    if one[2]:
        return one + (False,)
    sqs = [repeat_squeeze(e, quarter, w, shelf) for w in dict.fromkeys([tuple(want[:2])] + [tuple(w) for w in wants])]
    rep_ = (min(x[0] for x in sqs), min(x[1] for x in sqs), all(x[2] for x in sqs))
    return rep_ + (True,) if rep_[2] else one + (False,)


def squeeze_every(e, quarter, want, wants):
    """RC-19: `squeeze` of a part on the largest piece's size `want` (a cut group's whole box is one) and on every other piece's size in
    `wants`: the worst of each side, and it fits only where it fits each (the bound holds for every piece of the kind, as `worst` reads it)."""
    sqs = [squeeze(e, quarter, w) for w in dict.fromkeys([tuple(want[:2])] + [tuple(w) for w in wants])]
    return (min(x[0] for x in sqs), min(x[1] for x in sqs), all(x[2] for x in sqs))


def per_run_picks(runs, tried):
    """furn-never-left-out (B, steps 1 to 3): for EACH run (width, depth) of a kind the piece among `tried` ({"e": extent, "q": quarter turns, "order": rank of the place it came
    from, ...}: the room's own groups and twins, then the same kind of building, then anywhere) that fits THAT run within the bound (`squeeze`), the nearest in size first, the earlier
    place on a tie. {run: tried entry}, or None when some run has none (then the nearest piece is drawn whole, scaled: step 4). One piece for all the runs is no longer asked."""
    picks = {}
    for r in runs:
        fits = [t for t in tried if squeeze(t["e"], t["q"], r)[2]]
        if not fits:
            return None
        picks[r] = min(fits, key=lambda t: (size_cost(t["e"], t["q"], r), t["order"]))
    return picks


def squeeze_pairs(e, quarter, groups, kind, joins_kind):
    """RC-19, RC-13: `squeeze` of a piece joined to another kind on the cells of EVERY touching pair of the two kinds (it is laid over each pair):
    the worst of each side, and it fits only where it fits each. A joined kind with no touching pair stops with a named error."""
    pairs = touching_pairs(groups, kind, joins_kind)
    if not pairs:
        raise KeyError(f"{kind} is joined to {joins_kind} but no piece of the two touches")
    sqs = [squeeze(e, quarter, c) for c in pairs]
    return (min(x[0] for x in sqs), min(x[1] for x in sqs), all(x[2] for x in sqs))


def pin_worst(e, quarter, wants, groups, kind, joins_kind):
    """D-505, RC-19: the worst squeeze of a PINNED piece, on the cells it is laid on: every size the plan lays the kind on, and for a piece the
    release drew as one with another kind (RC-13, the pin's `joins`) the cells of every touching pair, as the pick and `counted` count it."""
    if joins_kind:
        return min(squeeze_pairs(e, quarter, groups, kind, joins_kind)[:2])
    return min(min(squeeze(e, quarter, w)[:2]) for w in wants)


def end_panel(tris, axis, end, at, share=0.4):
    """shelf-whole-cuts: whether the triangles (material, (a, b, c), model) hold a face looking along floor axis `axis` (0 x, 1 z) that stands at `at`, the
    low end (end 0) or the high end of the shelf, in one run over `share` of its height: a glass case's end pane or a board that is no lump of its own."""
    k = 0 if axis == 0 else 2
    tol, spans, lo, hi = 8.0, [], None, None
    for t in tris:
        q = [t[2][0][v] for v in t[1]]
        a = [q[1][i] - q[0][i] for i in range(3)]
        b = [q[2][i] - q[0][i] for i in range(3)]
        n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        ln = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        ys = [p[1] for p in q]
        lo, hi = (min(ys), max(ys)) if lo is None else (min(lo, min(ys)), max(hi, max(ys)))
        if ln > 1e-9 and abs(n[k]) / ln > 0.9 and all((p[k] <= at + tol) if end == 0 else (p[k] >= at - tol) for p in q):
            spans.append((min(ys), max(ys)))
    if lo is None or hi - lo <= 0:
        return False
    runs = []      # the face's spans joined where they touch: one board is one run, a row of book sides at three heights is three short ones
    for a, b in sorted(spans):
        if runs and a <= runs[-1][1] + 3.0:
            runs[-1][1] = max(runs[-1][1], b)
        else:
            runs.append([a, b])
    return max((b - a for a, b in runs), default=0.0) >= share * (hi - lo)


def shelf_cut(group, whole, closed=None):
    """shelf-whole-cuts (Copycat's 2F bookcase): a shelf is never cut through its middle. `group` is the lumps a pick takes of a shelf, `whole` the lumps of
    the shelf they belong to (the lumps that touch, set_components), each (outline (x0, x1, z0, z1), (lowest y, highest y)). Returns None when the group is
    the whole shelf (it spans the whole on both floor axes, to 5 percent) or when each end it cuts at is one of the shelf's own upright boards (a lump as
    high as the group, narrow along that axis, standing at the end, or `closed(axis, end, at)`: both sides are closed) or when no lump of the shelf that the group leaves out runs across the end it cuts at; else the (axis, end) of the first end that cuts through."""
    span = lambda lumps, a: (min(l[0][2 * a] for l in lumps), max(l[0][2 * a + 1] for l in lumps))
    y0, y1 = min(l[1][0] for l in group), max(l[1][1] for l in group)
    for a in (0, 1):
        lo, hi = span(group, a)
        wlo, whi = span(whole, a)
        long = max(whi - wlo, 1e-9)
        if hi - lo >= 0.95 * long:
            continue
        tol = max(3.0, 0.03 * (hi - lo))
        for end, at, kept in ((0, lo, lo <= wlo + 0.05 * long), (1, hi, hi >= whi - 0.05 * long)):
            if kept:
                continue      # this end is the shelf's own end
            board = [l for l in group if l[1][1] - l[1][0] >= 0.5 * (y1 - y0) and l[0][2 * a + 1] - l[0][2 * a] <= 0.15 * (hi - lo)
                     and (l[0][2 * a] <= at + tol if end == 0 else l[0][2 * a + 1] >= at - tol)]
            if board or (closed and closed(a, end, at)):
                continue
            # (a lump of the shelf that the cut leaves out and that runs across the cut's edge: the boards the window sliced through; a window that
            # only parts one case from the next, with nothing across the edge, cuts no shelf)
            across = [l for l in whole if l not in group and l[0][2 * a] < at - tol and l[0][2 * a + 1] > at + tol
                      and l[1][1] > y0 and l[1][0] < y1 and l[0][2 - 2 * a] < max(g[0][3 - 2 * a] for g in group) and l[0][3 - 2 * a] > min(g[0][2 - 2 * a] for g in group)]
            if across:
                return (a, end)
    return None


SHELF_PICK = ("bookshelf", "shelf", "cupboard", "display case")   # shelf-whole-cuts: the kinds whose piece is never cut through its middle nor squeezed past a fifth
NEVER_CUT = SHELF_PICK + ("kitchen",)     # the kinds whose piece is never cut through its middle (a kitchen unit: its sides are its own)
SHELF_SQUEEZE = 0.8     # (a slot narrower than the piece: the piece squeezed by at most a fifth)


def repeat_squeeze(e, quarter, want, shelf=False):
    """RC-19 (i): a kind that repeats (bookshelf, counter, display case, shelf, table) is laid as N whole pieces side by
    side (and in rows) at their true size where its cells are longer than one piece: N = the nearest whole number of pieces,
    each squeezed only by what the rounding leaves. (sx, sz, fits, N across, N deep); fits when neither is below a half."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    if (quarter or 0) % 2:
        w, d = d, w
    w, d = max(w, 0.01), max(d, 0.01)
    # ROOM-PIECES K5 (decided 12-21): along the run (the longer side of `want`, the width on a tie) N = floor(run / piece) whole pieces at true size, centred;
    # what is left is no piece's (the plan's bare cells: the kind's straight bar or the wall picture's block). Across the run the rows are rounded and
    # squeezed as before (RC-11j's 0.5). Only where not one whole piece fits along the run the older rule stands: one piece squeezed to the run.
    # (rooms.rs `run_layout`, room_cover.placed: the same numbers.)
    along_x = want[0] >= want[1]
    la, lb, pa, pb = (want[0], want[1], w, d) if along_x else (want[1], want[0], d, w)
    na = int((la + RUN_SLACK) // pa)
    if na >= 1:
        nb = max(1, round(lb / pb))
        sb = min(1.0, lb / (nb * pb))
        sx, sz, nw, nd = (1.0, sb, na, nb) if along_x else (sb, 1.0, nb, na)
        return sx, sz, min(sx, sz) >= 0.5, nw, nd
    nw, nd = max(1, round(want[0] / w)), max(1, round(want[1] / d))
    sx, sz = min(1.0, want[0] / (nw * w)), min(1.0, want[1] / (nd * d))
    # shelf-whole-cuts: a shelf in a slot narrower than itself is squeezed along its long side by a fifth at most (else another room's whole shelf of the slot's size is the pick)
    return sx, sz, (min(sx, sz) >= 0.5 and (sx if w >= d else sz) >= SHELF_SQUEEZE - 1e-6) if shelf else min(sx, sz) >= 0.5, nw, nd


RUN_SLACK = 0.02      # K5: how far short of a whole piece a run may be and still take it (cells); rooms.rs RUN_SLACK


def cells_under(a, b, lo, hi, cells, held):
    """The cells of `cells` (a list; `held` the same as a set) that a box a..b by lo..hi reaches: each whole cell is its middle and half a cell to each side.
    Asked by the box's own cells where those are fewer than the cells: a triangle of a big group was held against every cell of it."""
    x0, x1 = math.ceil(a - 0.5 - 1e-6), math.floor(b + 0.5 + 1e-6)
    z0, z1 = math.ceil(lo - 0.5 - 1e-6), math.floor(hi + 0.5 + 1e-6)
    if (x1 - x0 + 1) * (z1 - z0 + 1) < len(cells):
        return [(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1) if (x, z) in held]
    return [c for c in cells if x0 <= c[0] <= x1 and z0 <= c[1] <= z1]


def raster_cover(tris, cx, cz, sx, sz, cells, n=10):
    """RC-11k: how much of each cell a part's own solid footprint covers, laid centred on (cx, cz) in cells and
    scaled (sx, sz): its triangles' floor projections sampled n x n per cell."""
    flat = []
    for t in tris:
        ps = [t[2][0][v] for v in t[1]]
        pts = [((p[0] - t_c[0]) * sx / UNIT + cx, (p[2] - t_c[1]) * sz / UNIT + cz) for p in ps for t_c in (raster_cover.centre,)]
        flat.append((pts, min(q[0] for q in pts), max(q[0] for q in pts), min(q[1] for q in pts), max(q[1] for q in pts)))

    def inside(x, z, pts):
        (x1, z1), (x2, z2), (x3, z3) = pts
        d1 = (x - x2) * (z1 - z2) - (x1 - x2) * (z - z2)
        d2 = (x - x3) * (z2 - z3) - (x2 - x3) * (z - z3)
        d3 = (x - x1) * (z3 - z1) - (x3 - x1) * (z - z1)
        return not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0))
    uniq = list(dict.fromkeys(cells))
    samples = {c: ([c[0] - 0.5 + (i + 0.5) / n for i in range(n)], [c[1] - 0.5 + (j + 0.5) / n for j in range(n)]) for c in uniq}
    hits = {c: set() for c in uniq}
    held = set(uniq)
    for pts, a, b, lo, hi in flat:
        for c in cells_under(a, b, lo, hi, uniq, held):      # (the cells the triangle's own span reaches, a sliver of float noise allowed), then the exact tests
            xs, zs = samples[c]
            got = hits[c]
            for i in range(n):
                x = xs[i]
                if not a <= x <= b:
                    continue
                for j in range(n):
                    z = zs[j]
                    if (i, j) not in got and lo <= z <= hi and inside(x, z, pts):
                        got.add((i, j))
    return {c: len(hits[c]) / (n * n) for c in uniq}


raster_cover.centre = (0.0, 0.0)


def covers_half(e, scale, want):
    """The part at that scale covers at least half its cells' floor (a thin frame or a pan is not a piece of them)."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    return (w * scale) * (d * scale) >= 0.5 * want[0] * want[1]


def fit(e, quarter, want):
    """RC-11b: the one scale that fits a part in its cells, the better of its two quarter turns (RC-12: the game turns
    a free-standing piece so its long side lies along its cells')."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    return max(min(want[0] / max(a, 0.01), want[1] / max(b, 0.01)) for a, b in ((w, d), (d, w)))


# ---- Let's Go side ---------------------------------------------------------------------------------------------

# 0.20.0 rooms-kanto-rest (D-903): the rooms the recipe row `rooms-kanto-rest` builds (its `rooms_built`, kept equal to this list by a test; the tools carry no
# recipes.json at Setup, so room_rules.json holds the list). Only they take the rule "a piece the room draws before one it leaves out"; every room that shipped
# before (pinned or not) keeps its nearest pick as shipped, except the six shipped rooms of DRAWN_FIRST_SHIPPED, whose changes were read
# case by case from job k1-r798-rooms2's PICKDIFF (find rooms-drawn-piece-first-changes-six-shipped-picks).
# rooms-drawn-piece-first-changes-six-ship: the reading of the six shipped rooms it changes (job k1-r798-rooms2's PICKDIFF, case by case): seven of the eight pieces it moves are right, a
# piece drawn at its own size in place of one scaled to nothing (Game Corner's slot machine, Silph Co's 1F fountain and plant, 3F plant, 4F boxes, 8F
# computer, 2F plant: seven pieces in six rooms: the six rooms are the list below, the 2F stairs are the eighth change); the 2F stairs turning into the flat kaidan_frame1 is not, a frame is no way up. So the rule takes a way up only when it is one
# (`way_ok`, the 0.17.2 test: it reaches the height it leads to and its body stands over half its cells), and these rooms take the rule too.
_RULES = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "room_rules.json"), encoding="utf-8"))
DRAWN_FIRST = tuple(_RULES["drawn_first"])
DRAWN_FIRST_SHIPPED = tuple(_RULES["drawn_first_shipped"])
# D-1023 (the room's own flight, the single one that fits; no scaling) and D-1104 (a plane-cut piece is allowed): the stairs kinds, by room, whose piece is
# the room's OWN flight of the kind's way laid on the plan's cells unscaled (`cut_to_cells`): whole when it fits them, else cut by vertical planes to
# them from the side one steps on from, the rest dropped, the cut faces capped. BUG-7f8e15da: the S.S. Anne 2F corridor's way down to 1F, (3..4, 2..3).
STAIRS_CUT = {room: tuple(kinds) for room, kinds in _RULES["stairs_cut_to_cells"].items() if not room.startswith("_")}


def is_drawn_first(name, way_ok, drawn):
    """Whether a candidate counts as "a piece the room draws" for the pick: the room takes the rule, the piece is a way up when the kind is one
    (a flat frame is not a way up, however it is scaled), and the room does not leave it out (`draws`)."""
    return takes_the_rule(name) and way_ok and drawn


def takes_the_rule(name):
    """Whether the room takes the rule "a piece the room draws before one it leaves out": a room of DRAWN_FIRST or DRAWN_FIRST_SHIPPED."""
    return name in DRAWN_FIRST or name in DRAWN_FIRST_SHIPPED


def takes_over(name, cost, drawn, held_cost, held_drawn):
    """Whether a candidate (its cost, and whether it counts as drawn) replaces the nearest one the pick holds of the same place: in a room that takes the
    rule a drawn piece comes before one that is not and then the lower cost decides; every other room keeps the plain lower cost as shipped."""
    if takes_the_rule(name):
        return (not drawn, cost) < (not held_drawn, held_cost)
    return cost < held_cost
# RC-11i: a piece scaled below this (squeeze's own 0.5, `min(sx, sz) >= 0.5`) is left out of its room by the pick below (its cells show blocks); at or above
# it the room draws it, even when it covers under half its cells (that is logged, not left out); a way up below it is drawn too when scaled whole to
# STAIRS_BOUND (see `draws`). One name for the bound the pick already used.
LEFT_OUT_BELOW = 0.5
KIT = "buildmodel"   # the field kit's own models (bin/archive/field/buildmodel.gfpak): a Strength boulder, a cut tree


_KIT_PACKS = {}      # romfs -> {first bone: the bytes of the first model that has it}: the kit pack's models, read once in this process


def kit_pack(romfs):
    """The kit pack (buildmodel.gfpak, 11 MB) read ONCE per process, and each model's first bone found once (a model is parsed here and let
    go; a room's model is parsed again from its own entry, as it edits what it parses). Only the models are kept, not the pack's pictures."""
    if romfs not in _KIT_PACKS:
        first = {}
        for _, d in gfpak.read(os.path.join(romfs, "bin", "archive", "field", KIT + ".gfpak")):
            if d[:4] == b"\x20\x00\x00\x00":
                m = gfbmdl.load(d)
                if m["bones"]:
                    first.setdefault(m["bones"][0]["name"], d)
        _KIT_PACKS[romfs] = first
    return _KIT_PACKS[romfs]


# Parts of one thing that a kit model keeps apart: {model: {part: the part it belongs to}}. The Center monitor's lit picture is not under its frame.
KIT_JOINS = {"pc_machine": {"com_pc_display_02": "com_pc_display"}}


def join_kit_parts(name, m):
    """Hang each part KIT_JOINS names under the part it belongs to, so a piece cut as that part takes it too."""
    at = {b["name"]: i for i, b in enumerate(m["bones"])}
    for part, under in KIT_JOINS.get(name, {}).items():
        if part in at and under in at:
            m["bones"][at[part]]["parent"] = at[under]
    return m


def kit_model(romfs, name):
    """The kit model whose first bone is `name` (import_letsgo_kit reads it the same way), loaded like a room's."""
    first = kit_pack(romfs)
    if name not in first:
        raise KeyError("no kit model " + name)
    return join_kit_parts(name, gfbmdl.load(first[name]))


BACK = 0.004 * UNIT      # a wall slab's face that lies on a flight's own side is set this far behind it


def walls_set_back(tris):
    """stairs-jagged-edge (Rocket Hideout B2F): Let's Go's flight and the stairwell's wall behind it have a side face in one plane, and the two were drawn through each
    other in a saw-toothed edge. Where upright faces of two materials lie in one plane (facing the same way) and over each other, those of the taller one are set BACK
    behind it. `tris`: [(material, (vertex, vertex, vertex), columns)], columns 0 the positions; the columns are not changed, a moved face reads its own copy."""
    faces = {}
    for k, t in enumerate(tris):
        p = [t[2][0][v] for v in t[1]]
        u, w = [p[1][i] - p[0][i] for i in range(3)], [p[2][i] - p[0][i] for i in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        size = math.sqrt(sum(c * c for c in n))
        for axis in (0, 2):
            if size and abs(n[axis]) > 0.999 * size:
                along = [q[2 - axis] for q in p]
                box = (min(along), max(along), min(q[1] for q in p), max(q[1] for q in p))
                faces.setdefault((axis, round(p[0][axis] / BACK), n[axis] > 0), {}).setdefault(t[0], []).append((k, box))
    moved = {}
    for (axis, _, outward), by_material in faces.items():
        tall = {m: max(b[3] for _, b in rows) for m, rows in by_material.items()}
        for m, rows in by_material.items():
            lower = [b for o, others in by_material.items() if tall[o] < tall[m] - BACK for _, b in others]
            if any(min(a[1], b[1]) - max(a[0], b[0]) > BACK and min(a[3], b[3]) - max(a[2], b[2]) > BACK for _, a in rows for b in lower):
                for k, _ in rows:
                    moved[k] = (axis, -BACK if outward else BACK)
    out = list(tris)
    for k, (axis, by) in moved.items():
        t = tris[k]
        positions = list(t[2][0])
        for v in t[1]:
            positions[v] = tuple(c + by if i == axis else c for i, c in enumerate(positions[v]))
        cols = t[2].moved(positions) if hasattr(t[2], 'moved') else {**t[2], 0: positions}
        out[k] = (t[0], t[1], cols) + tuple(t[3:])
    return out


def write_piece(mdl, texdir, tris, out, centre):
    """A piece cut from `mdl` written as a GLB (piece_from_tris). A model of the field kit (KIT: the Strength boulder the Power Plant's rock is
    drawn with) counts V from the bottom of its pictures, as every model of that pack does (import_letsgo_kit.whole_model, BUG-ba92c067), so its
    V is written as glTF counts it, from the top; a room's own model, or another room's, counts V from the bottom too and is written as read: the game
    turns it (letsgo_material.rs picture_turn, PICTURES-FROM-THE-BOTTOM-1221).
    Read as the pack counts it, the Power Plant's boulder stood on the plain stone at the top of its picture: a plain grey block (BUG-94a3fac0)."""
    piece_from_tris(mdl.m, texdir, tris, out, centre, v_from_bottom=mdl.folder == KIT, blend_rule=True)      # see-through-solid: a BlendMode 5 material is drawn as its picture is


_PART_NAMES = {}      # (romfs, model key) -> the names of the model's parts; kept for the process (names alone, no mesh)


def may_hold(romfs, key, words, names):
    """False only for a model of which no part has a candidate's name: `find_candidates` takes a part by its name alone (one of `names`, or one of `words`
    among the name's words; `hit_tokens` only drops words from `tokens`), so such a model gives no candidate to any room. The names are read off the file
    without its materials and meshes. A kit model, and a file that cannot be read this way, is read whole as before."""
    known = _PART_NAMES.get((romfs, key))
    if known is None:
        folder, name = key.split("/")
        if folder != KIT:
            try:
                with open(os.path.join(romfs, "bin", "field", "model", folder, name + ".gfbmdl"), "rb") as f:
                    known = _PART_NAMES[(romfs, key)] = gfbmdl.bone_names(f.read())
            except MemoryError:
                raise
            except Exception:
                pass
    return known is None or any(n in names or not tokens(n).isdisjoint(words) for n in known)


def kit_model_names(romfs):
    """The first bone of every model of the kit pack: the names of the models whose files sit in model/anm."""
    return set(kit_pack(romfs))


def model_anim_file(romfs, mdl):
    """The animation file of the model a piece was cut from: a room's or area's own file beside it; a kit model's file in model/anm only when its
    stem is exactly the model's name (an ambient file; suffix clips are events and are never read here). None when there is none."""
    folder, name = mdl.key.split("/")
    path = os.path.join(romfs, "bin", "field", "model", "anm" if folder == KIT else folder, name + ".gfbanm")
    return path if os.path.isfile(path) else None


class Columns(Mapping):
    """A mesh's vertex columns as gf2glb.decode_vertices gives them ({attribute type: [one tuple a vertex]}, in the mesh's order),
    each read from the mesh's data the first time it is asked for (gf2glb.decode_column: the same tuples). rooms-pool-memory-each:
    the search reads the positions of every model it looks at, and a whole decode held every attribute of every vertex as Python
    tuples (83% of a read model's memory, 17 times its file), so a worker that had looked at every room model held 4 GB. Normals,
    UVs and colours are now read only for what a room draws or measures. `moved(positions)`: the same columns with other positions
    (the other columns read from these, once)."""

    def __init__(self, mesh, positions=None, base=None):
        self.mesh, self.base = mesh, base
        self.kinds = list(dict.fromkeys(a["type"] for a in mesh["attrs"]))
        self.cols = {} if positions is None else {0: positions}

    def __getitem__(self, kind):
        if kind not in self.cols:
            if kind not in self.kinds:
                raise KeyError(kind)
            if self.base is not None:
                return self.base[kind]
            self.cols[kind] = gf2glb.decode_column(self.mesh, kind)[1]
        return self.cols[kind]

    def __contains__(self, kind):
        return kind in self.kinds

    def __iter__(self):
        return iter(self.kinds)

    def __len__(self):
        return len(self.kinds)

    def moved(self, positions):
        return Columns(self.mesh, positions, self)


class Normals(Sequence):
    """A list of normals made the first time one is asked for (`make()`): a model looked at only for its shapes never makes them."""

    def __init__(self, make):
        self.make, self.values = make, None

    def _all(self):
        if self.values is None:
            self.values, self.make = self.make(), None
        return self.values

    def __getitem__(self, i):
        return self._all()[i]

    def __len__(self):
        return len(self._all())

    def __iter__(self):
        return iter(self._all())


# What a room-model file IS, apart from what a room does to it (rooms-shared): its parse, bone tables and the vertices decoded and placed from it are a
# pure function of the file, so the rooms one worker makes share them, as the room's own Model (objects, splits, lumps, candidates, extents: what a
# room works out, numbered by how many there were) is made new for each room. Memory (rooms-memory, measured on the real models, tracemalloc): a model
# held with its vertices read costs about 13 times its mesh data (parse 1.2-2x, positions, normals and placed copies 11-13x). The room search reads
# models most rooms never ask for twice (the "anywhere" places), so a model is held only from the SECOND time this worker is asked for it, and the
# table holds at most SHARE_CAP bytes of mesh data (about 80 MB per worker at 6 MB; the oldest goes first). The gate (par.MemoryGate) reads a worker's
# peak commit, and a worker's figure may rise by that much at most: at 24 MB it would have been about 315 MB and a 16 GB PC would have started fewer rooms.
SHARE_MODELS = True
SHARE_CAP = 6 << 20
_SHARED = collections.OrderedDict()      # (romfs, key) -> (data, bytes of mesh data); data = (m, children, meshes, decoded, placed, rests), never changed by a room
_SHARED_BYTES = 0
_ASKED = set()                           # (romfs, key) this worker has been asked for once: held when asked again


class Model:
    """A Let's Go room model: its parts (named bones) with the vertices under each."""

    def __init__(self, romfs, key, data=None):
        """`data`: the model file's bytes where it lies in no room folder (a harbour pier in an area pack)."""
        global _SHARED_BYTES
        folder, name = key.split("/")
        self.key, self.folder = key, folder
        held = _SHARED.get((romfs, key)) if SHARE_MODELS else None
        if held is not None:
            _SHARED.move_to_end((romfs, key))
            self.m, self.children, self.meshes, self.decoded, self.placed, self.rests = held[0]
        else:
            if data is not None:
                self.m = gfbmdl.load(data)
            elif folder == KIT:
                self.m = kit_model(romfs, name)
            else:
                self.m = gfbmdl.load(open(os.path.join(romfs, "bin", "field", "model", folder, name + ".gfbmdl"), "rb").read())
            # Each polygon list's vertex numbers as 2-byte numbers (the file's own 'H'), not a list of Python ints: two thirds of a read
            # model's memory once its vertices are read only when asked for (Columns). The same numbers, read the same way (triangles).
            for mesh in self.m["meshes"]:
                for poly in mesh["polys"]:
                    poly["faces"] = array.array("H", poly["faces"])
            bones = self.m["bones"]
            self.children = {}
            for i, b in enumerate(bones):
                self.children.setdefault(b["parent"], []).append(i)
            self.meshes = {}   # bone -> [(group's mesh index)]
            for g in self.m["groups"]:
                self.meshes.setdefault(g["bone"], []).append(g["mesh"])
            self.decoded = {}
            self.placed, self.rests = {}, {}
            size = sum(len(mesh["data"]) for mesh in self.m["meshes"])
            if SHARE_MODELS and size <= SHARE_CAP:
                if (romfs, key) not in _ASKED:
                    _ASKED.add((romfs, key))       # the first ask: this room has it alone (it may be one no other room asks for)
                else:
                    _SHARED[(romfs, key)] = ((self.m, self.children, self.meshes, self.decoded, self.placed, self.rests), size)
                    _SHARED_BYTES += size
                    while _SHARED_BYTES > SHARE_CAP:
                        _SHARED_BYTES -= _SHARED.popitem(last=False)[1][1]
        if data is None:
            _PART_NAMES[(romfs, key)] = [b["name"] for b in self.m["bones"]]
        # The separate objects of split clusters (RC-11i rule): id -> (part's bone, its triangles, its number).
        self.objects = {}
        self.splits = {}
        # How a lump group was made, for the pin (RC-24): "closed" (boxes within boxes and what stands on it, RC-26) or "boxes".
        self.grouped = {}
        self.group_of = {}      # shelf-whole-cuts: a lump group's object -> (its part, the part's lumps it holds)
        # What is worked out once per model (a part's extent, a surface, the lumps, the candidates) and kept: the
        # search looks at the same parts for every kind of every room. A part's triangles never change once made.
        self.extents = {}
        self.surfaces = {}
        self.lump_cache = {}   # read-only once made: lumps(), lump_tops() and the centres are shared, never changed
        self.near_cache = {}
        self.cand_cache = {}
        self.turned_down = []   # ROOM-PIECES K6: (part, the rule that turned it down), for the log of a kind with no piece
        self.narrow_pairs = set()
        self.narrow_cache = {}
        self.box = None
        self.made_cache = {}

    def name(self, i):
        if i in self.objects:
            bone, _, k = self.objects[i]
            if "," in str(k):
                return str(k)  # parts taken together (RC-12): their own names
            return "%s#%s" % (self.name(bone) if bone in self.objects else self.m["bones"][bone]["name"], k)      # an object cut from an object (K3's front slice of a lump group) is named after its base object
        return self.m["bones"][i]["name"]

    def under(self, i):
        if i in self.objects:
            return [i]
        out = [i]
        for c in self.children.get(i, []):
            out += self.under(c)
        return out

    def mesh(self, mi, bone=None):
        """A mesh's vertices, placed by its bone's rest offsets when its bone chain has any (the importer applies them
        for every model that has them: Pewter Museum 2F's shuttle is the first case)."""
        if mi not in self.decoded:
            mesh = self.m["meshes"][mi]
            cols = Columns(mesh)
            n = len(mesh["data"]) // sum(gf2glb.FS[a["fmt"]][1] * a["count"] for a in mesh["attrs"])
            self.decoded[mi] = (n, cols, Normals(lambda: norms(cols, n)))
        if bone is None or self.rest(bone) is None:
            return self.decoded[mi]
        key = (mi, bone)
        if key not in self.placed:
            n, cols, nr = self.decoded[mi]
            m3, t3 = self.rest(bone)
            c2 = cols.moved([tuple(sum(m3[i][k] * p[k] for k in range(3)) + t3[i] for i in range(3)) + tuple(p[3:]) for p in cols[0]])

            def turned_normals():
                nr2 = []
                for v in nr:
                    x = [sum(m3[i][k] * v[k] for k in range(3)) for i in range(3)]
                    l = math.sqrt(sum(c * c for c in x)) or 1.0
                    nr2.append((x[0] / l, x[1] / l, x[2] / l))
                return nr2
            self.placed[key] = (n, c2, Normals(turned_normals))
        return self.placed[key]

    def rest(self, bone):
        """The bone chain's rest transform (3x3 matrix, translation), or None when every bone of the chain has none."""
        if bone in self.rests:
            return self.rests[bone]
        chain = []
        j = bone
        while j >= 0:
            chain.append(self.m["bones"][j])
            j = self.m["bones"][j]["parent"]
        if all(max(abs(v) for v in b["trans"]) < 1e-3 and max(abs(v) for v in b["rot"]) < 1e-6
               and max(abs(v - 1) for v in b["scale"]) < 1e-6 for b in chain):
            self.rests[bone] = None
            return None
        m3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        t3 = [0.0, 0.0, 0.0]
        for b in chain:  # child first: world = parent * ... * child
            rx, ry, rz = b["rot"]
            cx, sx, cy, sy, cz, sz = math.cos(rx), math.sin(rx), math.cos(ry), math.sin(ry), math.cos(rz), math.sin(rz)
            rot = [[cy * cz, sx * sy * cz - cx * sz, cx * sy * cz + sx * sz],
                   [cy * sz, sx * sy * sz + cx * cz, cx * sy * sz - sx * cz],
                   [-sy, sx * cy, cx * cy]]
            local = [[rot[i][k] * b["scale"][k] for k in range(3)] for i in range(3)]
            m3 = [[sum(local[i][k] * m3[k][j2] for k in range(3)) for j2 in range(3)] for i in range(3)]
            t3 = [sum(local[i][k] * t3[k] for k in range(3)) + b["trans"][i] for i in range(3)]
        self.rests[bone] = (m3, t3)
        return self.rests[bone]

    def narrowed(self, bone, under):
        """RC-13: the support of a device (a TV's stand, a PC's desk) narrowed in width and depth to the device's own,
        about its own middle: the thing a piece is for keeps its proportions, only what it stands on gives way."""
        key = (bone, under)
        if key not in self.narrow_cache:
            part = self.extent([bone])
            tris = self.triangles([under])
            pts = [t[2][0][v] for t in tris for v in t[1]]
            if not part or not pts:
                self.narrow_cache[key] = tris
            else:
                x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
                z0, z1 = min(p[2] for p in pts), max(p[2] for p in pts)
                sx = min(1.0, (part[0][1] - part[0][0]) / max(x1 - x0, 1.0))
                sz = min(1.0, (part[2][1] - part[2][0]) / max(z1 - z0, 1.0))
                cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
                memo, out = {}, []
                for mi, f, cols, nr in tris:
                    if id(cols) not in memo:
                        memo[id(cols)] = cols.moved([((p[0] - cx) * sx + cx, p[1], (p[2] - cz) * sz + cz) + tuple(p[3:]) for p in cols[0]])
                    out.append((mi, f, memo[id(cols)], nr))
                self.narrow_cache[key] = out
        return self.narrow_cache[key]

    def triangles(self, bones, drop=()):
        """[(material, (a, b, c), cols, normals)] of every mesh under these bones, but those under `drop`."""
        if len(bones) == 2 and tuple(bones) in self.narrow_pairs and not drop:
            return self.triangles([bones[0]]) + self.narrowed(bones[0], bones[1])
        out = []
        gone = {j for d in drop for j in self.under(d)}
        for b in bones:
            if b in self.objects:
                out += self.objects[b][1]
                continue
            for j in self.under(b):
                if j in gone:
                    continue
                for mi in self.meshes.get(j, []):
                    mesh = self.m["meshes"][mi]
                    n, cols, nr = self.mesh(mi, j)
                    for poly in mesh["polys"]:
                        if (self.m["materials"][poly["material"]]["shader"] or "") in gf2glb.SKIP_SHADERS:
                            continue
                        f = poly["faces"]
                        for t in range(0, len(f) - 2, 3):
                            out.append((poly["material"], (f[t], f[t + 1], f[t + 2]), cols, nr))
        return out

    def extent(self, bones):
        key = tuple(bones)
        if key not in self.extents:
            pts = [t[2][0][v] for t in self.triangles(bones) for v in t[1]]
            if not pts:
                self.extents[key] = None
            else:
                xs, ys, zs = [p[0] for p in pts], [p[1] for p in pts], [p[2] for p in pts]
                self.extents[key] = ((min(xs), max(xs)), (min(ys), max(ys)), (min(zs), max(zs)))
        return self.extents[key]

    def surface(self, word):
        """The largest part with `word` in its name (the room's floor or wall)."""
        if word not in self.surfaces:
            self.surfaces[word] = self.find_surface(word)
        return self.surfaces[word]

    def find_surface(self, word):
        best, area = None, 0
        for i, b in enumerate(self.m["bones"]):
            if word in tokens(b["name"]) and not (set(STAIR_WORDS) & tokens(b["name"])):
                e = self.extent([i])
                if e and (e[0][1] - e[0][0]) * (e[2][1] - e[2][0]) > area:
                    best, area = i, (e[0][1] - e[0][0]) * (e[2][1] - e[2][0])
        return best

    def split(self, bone):
        """A part that is a cluster of separate objects of one kind (the Pewter Gym's fourteen rocks in one part) as its
        separate objects: the triangles joined by shared vertices, then pieces whose floor outlines touch joined into one
        object, small bits (under a twentieth of the largest's outline) joined to the nearest object. Returns the
        objects' ids (in self.objects) when there are two or more of a size (each at least a fifth of the largest's
        outline), else [] (the part is one object).
        Only a cluster of one kind counts: three or more objects, the smallest at least a quarter of the largest."""
        if bone in self.splits:
            return self.splits[bone]
        self.splits[bone] = []
        tris = self.triangles([bone])
        parent = {}

        def find(v):
            while parent.setdefault(v, v) != v:
                parent[v] = parent[parent[v]]
                v = parent[v]
            return v
        for t in tris:
            a, b, c = ((id(t[2]), v) for v in t[1])
            for x in (b, c):
                ra, rx = find(a), find(x)
                if ra != rx:
                    parent[rx] = ra
        groups = {}
        for t in tris:
            groups.setdefault(find((id(t[2]), t[1][0])), []).append(t)
        boxes = []
        for g in groups.values():
            pts = [t[2][0][v] for t in g for v in t[1]]
            boxes.append([min(p[0] for p in pts), max(p[0] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts), g])
        boxes = merge_touching(boxes)
        area = lambda b: max(b[1] - b[0], 1.0) * max(b[3] - b[2], 1.0)
        if len(boxes) < 2:
            return []
        big = max(area(b) for b in boxes)
        keep = [b for b in boxes if area(b) >= big / 20]
        for b in boxes:
            if area(b) < big / 20:
                cx, cz = (b[0] + b[1]) / 2, (b[2] + b[3]) / 2
                near = min(keep, key=lambda k: ((k[0] + k[1]) / 2 - cx) ** 2 + ((k[2] + k[3]) / 2 - cz) ** 2)
                near[4] = near[4] + b[4]
        # Of one kind: three or more objects of a like size (the smallest at least a quarter of the largest).
        if len(keep) < 3 or min(area(b) for b in keep) < big / 4:
            return []
        keep.sort(key=lambda b: ((b[2] + b[3]) / 2, (b[0] + b[1]) / 2))
        ids = []
        for k, b in enumerate(keep):
            i = len(self.m["bones"]) + len(self.objects)
            self.objects[i] = (bone, b[4], k)
            ids.append(i)
        self.splits[bone] = ids
        return ids

    def outlines(self, bone):
        """D-1290 (Oak's Lab window): the separate things of a part by their floor outlines, west to east, whatever their sizes (`split` wants a
        cluster of three or more like ones; a wall part is thin and holds a band of glass and a window, which are two). A hand row names one as
        'part#outlineN'. The triangles joined by shared vertices, then outlines that touch (within 2) are one."""
        key = ("outlines", bone)
        if key in self.splits:
            return self.splits[key]
        boxes = [[l[0][0], l[0][1], l[0][2], l[0][3], list(l[1])] for l in self.lumps(bone)]
        boxes = merge_touching(boxes)
        ids = []
        for k, b in enumerate(sorted(boxes, key=lambda b: (b[0] + b[1]) / 2)):
            i = len(self.m["bones"]) + len(self.objects)
            self.objects[i] = (bone, b[4], "outline%d" % k)
            ids.append(i)
        self.splits[key] = ids
        return ids

    def pieces_of(self, bone):
        """The separate pieces of a part: [(triangles, centre x)], the triangles joined by shared vertices (per mesh)."""
        key = ("pieces", bone)
        if key not in self.lump_cache:
            parent = {}

            def find(v):
                while parent.setdefault(v, v) != v:
                    parent[v] = parent[parent[v]]
                    v = parent[v]
                return v
            tris = self.triangles([bone])
            for t in tris:
                a = (id(t[2]), t[1][0])
                for v in t[1][1:]:
                    ra, rv = find(a), find((id(t[2]), v))
                    if ra != rv:
                        parent[rv] = ra
            groups = {}
            for t in tris:
                groups.setdefault(find((id(t[2]), t[1][0])), []).append(t)
            out = []
            for g in groups.values():
                xs = [t[2][0][v][0] for t in g for v in t[1]]
                out.append((g, (min(xs) + max(xs)) / 2, min(xs), max(xs)))
            self.lump_cache[key] = out
        return self.lump_cache[key]

    def twin_cut(self, bone):
        """BILL's machine (0.12.0): a part that holds two mirror twins side by side (the Sea Cottage's two machines in one
        part, with the tubes that join them in the middle, each twin keeping its half): the x of its mirror plane, the middle of
        the part's extent (stray single triangles do not count)."""
        spans = [(lo, hi) for g, _, lo, hi in self.pieces_of(bone) if len(g) >= 4]
        if not spans:
            raise SystemExit(f"rooms: {self.m['bones'][bone]['name']} has no pieces to cut into twins")
        return (min(lo for lo, _ in spans) + max(hi for _, hi in spans)) / 2

    @staticmethod
    def joint_pieces(pieces, cut):
        """The pieces (by id of their triangles) that join the two twins of a part of mirror twins, by one rule and no measured number (the hand row's "joint" of #1043 is gone):
        a piece that REACHES the mirror plane x = `cut` (lo <= cut <= hi) is part of the joint, and so is a piece that shares a vertex POSITION (the exact x, y, z of a vertex, not its index
        and not a range) with a piece that reaches the plane. One step, not a closure. Route25_SeaCottage's pod part by the probe of 12-13: one piece reaches the plane (720.943..796.811,
        36 triangles), exactly one other shares a vertex position with it (the tube's left half, 645.075..720.943, 36 triangles); no body piece and no end wall does. A part with no piece
        on the plane (Route 11's binoculars) has no joint."""
        verts = lambda g: {tuple(t[2][0][v]) for t in g for v in t[1]}
        reach = [g for g, cx, lo, hi in pieces if lo <= cut <= hi]
        if not reach:
            return set()
        on_plane = set().union(*(verts(g) for g in reach))
        return {id(g) for g, cx, lo, hi in pieces if lo <= cut <= hi or verts(g) & on_plane}

    def half(self, bone, side, cut, only=(), leave=(), via=None):
        """The triangles of the twin on `side` ("left": smaller x) of x = `cut` in the part `bone` (or in `via`, another
        part cut at the same x), keeping only the materials named in `only` or leaving those named in `leave`."""
        out = []
        pieces = self.pieces_of(bone if via is None else via)
        joint = self.joint_pieces(pieces, cut)
        for g, cx, lo, hi in pieces:
            if (cx < cut) != (side == "left") or id(g) in joint:
                continue    # (the other twin's, or a tube that joins the two: it reaches the plane or shares a vertex position with a piece that does; left to the cable)
            for t in g:
                mat = self.m["materials"][t[0]]["name"]
                if (only and mat not in only) or mat in leave:
                    continue
                out.append(t)
        return out

    def half_object(self, bone, side, leave=()):
        """One twin of a part as an object of its own (an id in self.objects, named 'part#left'), made once."""
        key = ("half", bone, side, tuple(leave))
        if key not in self.splits:
            i = len(self.m["bones"]) + len(self.objects)
            self.objects[i] = (bone, self.half(bone, side, self.twin_cut(bone), leave=leave), side)
            self.splits[key] = i
        return self.splits[key]

    def twins(self, bone):
        """A part that is two mirror twins side by side and nothing else (the Saffron gates' one counter part, counter02 and
        counter03, holds both of the gate's long side counters): its two twins as objects of their own ('part#left',
        'part#right', as half_object makes them), else []. Twins: every piece of the part lies wholly on one side of the
        mirror plane, except the tubes BILL's machine joins its twins with (the pieces that reach the plane and the pieces that share a vertex position with one of them, `joint_pieces`; they lie between the twins: neither twin's), and the two sides hold the same
        number of triangles over an outline of the same width, height and depth."""
        key = ("twins", bone)
        if key not in self.splits:
            self.splits[key] = []
            pieces = self.pieces_of(bone)
            if not [g for g, _, _, _ in pieces if len(g) >= 4]:
                return []   # no piece twin_cut counts: nothing to cut
            cut = self.twin_cut(bone)
            # A piece that reaches the plane, or shares a vertex position with one that does (`joint_pieces`), is a tube that joins the twins (BILL's machine): neither twin's, as `half`
            # leaves it out. Every other piece lies wholly on one side of the plane.
            joint = self.joint_pieces(pieces, cut)
            twin_pieces = [(g, cx, lo, hi) for g, cx, lo, hi in pieces if id(g) not in joint]
            tubes = [(lo, hi) for g, cx, lo, hi in pieces if id(g) in joint]
            lefts = [hi for _, _, lo, hi in twin_pieces if hi < cut]
            rights = [lo for _, _, lo, hi in twin_pieces if lo > cut]
            # ...and a tube must lie BETWEEN the twins (right of the left twin's far edge, left of the right twin's near edge): one that reaches
            # into either twin's extent is a body, not a joint. A side with no piece has no twin.
            if lefts and rights and all(lo >= max(lefts) and hi <= min(rights) for lo, hi in tubes):
                left = sum(len(g) for g, cx, _, _ in twin_pieces if cx < cut)
                right = sum(len(g) for g, cx, _, _ in twin_pieces if cx > cut)
                if left and left == right:
                    ids = [self.half_object(bone, "left"), self.half_object(bone, "right")]
                    (lx0, lx1), ly, lz = self.extent([ids[0]])
                    (rx0, rx1), ry, rz = self.extent([ids[1]])
                    if lx1 - lx0 == rx1 - rx0 and ly == ry and lz == rz:
                        self.splits[key] = ids
        return self.splits[key]

    def together(self, ids):
        """RC-12: things that share one support are one piece. Objects of one part that stand on the same support (a
        PC's tower, monitor, keyboard and mouse on their desk) and are unlike (not copies of one object) are taken
        together as one object, never as rivals of which one wins; copies of one object (four TVs, whichever stands
        on a shared table) and objects with no support stay rivals. Returns the ids, the group as one new id."""
        if len(ids) < 2:
            return ids
        under_of, groups = {}, {}
        for o in ids:
            e = self.extent([o])
            under_of[o] = support(self, o, e) if e else None
            groups.setdefault(under_of[o], []).append(o)
        out, merged = [], {}
        for o in ids:
            g = groups[under_of[o]]
            if under_of[o] is None or len(g) < 2 or len({len(self.triangles([x])) for x in g}) == 1:
                out.append(o)
            elif under_of[o] not in merged:
                merged[under_of[o]] = len(self.m["bones"]) + len(self.objects)
                first = self.objects[g[0]][0] if g[0] in self.objects else g[0]
                self.objects[merged[under_of[o]]] = (first, [t for x in g for t in self.triangles([x])], ",".join(self.name(x).replace("+", "-").replace(":", "-") for x in g))
                out.append(merged[under_of[o]])
        return out

    def lumps(self, bone):
        """The part's lumps: its triangles joined by shared vertices, each with its floor outline (x0, x1, z0, z1)."""
        if bone not in self.lump_cache:
            self.lump_cache[bone] = self.find_lumps(bone)
        return self.lump_cache[bone]

    def find_lumps(self, bone):
        tris = self.triangles([bone])
        parent = {}

        def find(v):
            while parent.setdefault(v, v) != v:
                parent[v] = parent[parent[v]]
                v = parent[v]
            return v
        for t in tris:
            a = (id(t[2]), t[1][0])
            for v in t[1][1:]:
                ra, rb = find(a), find((id(t[2]), v))
                if ra != rb:
                    parent[rb] = ra
        groups = {}
        for t in tris:
            groups.setdefault(find((id(t[2]), t[1][0])), []).append(t)
        out = []
        for g in groups.values():
            pts = [t[2][0][v] for t in g for v in t[1]]
            out.append(([min(p[0] for p in pts), max(p[0] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts)], g))
        return out

    def figure_copies(self, bone):
        """A part that is two or more identical whole figures side by side (the Champion room's `statue_set`: two statues, each a body of
        loose lumps standing on its pedestal) as the figures, one object each: the floor outlines of its lumps joined where they touch
        (`outlines`), every one with the same number of triangles and the same width, height and depth. Else [] (a heap of rocks differs:
        its objects are not copies of one). Only a part of MANY_LUMPS lumps or more is asked."""
        key = ("figures", bone)
        if key not in self.splits:
            self.splits[key] = []
            ids = self.outlines(bone)
            if len(ids) >= 2:
                sizes = []
                for i in ids:
                    e = self.extent([i])
                    sizes.append((len(self.objects[i][1]),) + tuple(round((hi - lo) / 2) for lo, hi in e))
                if len(set(sizes)) == 1:
                    self.splits[key] = list(ids)
        return self.splits[key]

    def groups_cut_the_figures(self, groups, copies):
        """Whether no lump group of `groups` holds a whole figure of `copies` (as many triangles as one copy): every group is a cut one."""
        return not any(len(self.objects[g][1]) >= len(self.objects[copies[0]][1]) for g in groups)

    def lump_groups(self, bone, want, most=12, contain=True, close=True, figures=True, many=None):
        """The Pewter rock ruling, as a rule for any cluster part: a piece of `want` cells takes one lump, or a small
        group of lumps side by side, of the part: its floor outline within the cells' size (a quarter more at most)
        and covering at least half of them. Returns up to `most` such groups as new objects (in self.objects), the
        fullest first (outline times height)."""
        many = MANY_LUMPS if many is None else many      # furn-never-left-out (B): a kind whose nearest piece is under a quarter asks a part of fewer lumps (the Kitchen's food)
        key = (bone, tuple(want), contain, close, figures, many)
        if key in self.splits:
            return self.splits[key]
        lumps = self.lumps(bone)
        if len(lumps) < many:
            self.splits[key] = []
            return []
        wmax, dmax = want[0] * UNIT * 1.25, want[1] * UNIT * 1.25
        need = 0.5 * want[0] * want[1] * UNIT * UNIT
        found, spare = [], []
        boxes = [lump[0] for lump in lumps]
        for i, (box, tris) in enumerate(lumps):
            if box[1] - box[0] > wmax or box[3] - box[2] > dmax:
                continue
            members, b, extra = [i], list(box), []
            # Add the nearest lumps while the outline stays within the cells, until it covers half of them.
            reach = (wmax * wmax + dmax * dmax) * (1 + 1e-9) + 1e-6
            near, dist = self.nearest_lumps(bone, i, reach)
            joined = {i}
            bx0, bx1, bz0, bz1 = b
            filled = (bx1 - bx0) * (bz1 - bz0) >= need
            for j, d2 in zip(near, dist):
                if filled:
                    break
                if d2 > reach:
                    break   # this lump and every later one lies beyond what the cells allow: none can join
                if j in joined:
                    continue
                o = boxes[j]
                x0 = o[0] if o[0] < bx0 else bx0
                x1 = o[1] if o[1] > bx1 else bx1
                z0 = o[2] if o[2] < bz0 else bz0
                z1 = o[3] if o[3] > bz1 else bz1
                if x1 - x0 <= wmax and z1 - z0 <= dmax:
                    members.append(j)
                    joined.add(j)
                    bx0, bx1, bz0, bz1 = x0, x1, z0, z1
                    filled = (bx1 - bx0) * (bz1 - bz0) >= need
            b = [bx0, bx1, bz0, bz1]
            if (b[1] - b[0]) * (b[3] - b[2]) >= need:
                # RC-22: what lies within the group's outline at any height (a statue's upper part over its base) is part of
                # it: the piece is not cut in half.
                for j, ob in enumerate(boxes if contain else ()):
                    if j not in joined and ob[0] >= b[0] - 5 and ob[1] <= b[1] + 5 and ob[2] >= b[2] - 5 and ob[3] <= b[3] + 5:
                        members.append(j)
                        joined.add(j)
                if contain and close:
                    # RC-26: a piece goes with what it stands on, and a support with what stands on it: lumps that touch the
                    # group's lumps from above or below (a monitor on its desk, a desk's legs under its top, books on a shelf)
                    # are one piece with them, for placing and for the footprint. A group that then no longer fits its cells
                    # is not taken (and when no group fits at all, the groups without the closure are).
                    before, before_joined = list(members), set(joined)
                    stack = list(members)
                    while stack:
                        m = stack.pop()
                        for j in self.lump_stack(bone)[m]:
                            if j not in joined:
                                members.append(j)
                                joined.add(j)
                                stack.append(j)
                    b = [min(boxes[m][0] for m in members), max(boxes[m][1] for m in members), min(boxes[m][2] for m in members), max(boxes[m][3] for m in members)]
                    if b[1] - b[0] > wmax or b[3] - b[2] > dmax:
                        # What stands on it does not fit the cells with it: this group is not taken (kept apart in case no group fits).
                        spare.append((frozenset(before), [min(boxes[m][0] for m in before), max(boxes[m][1] for m in before), min(boxes[m][2] for m in before), max(boxes[m][3] for m in before)], []))
                        continue
                    # RC-29: and what it is made with: a shelf's frame is another part of the same set than its books, a cloth another
                    # than its table. Every lump of the set (the parts under the same parent, but no floor or wall) that touches the
                    # group's lumps, and what touches those, is part of it. All of it or none: when the whole does not fit the
                    # cells, the group stays as it is (no cut frame, no loose panel).
                    comps = self.set_components(bone)
                    take = {comps[0][(bone, m)] for m in members if (bone, m) in comps[0]}
                    whole = [k for c in take for k in comps[1][c]]
                    if len(whole) > len(members):
                        own = {k[1] for k in whole if k[0] == bone}
                        others = [k for k in whole if k[0] != bone]
                        ex_boxes = [self.lumps(k[0])[k[1]][0] for k in others]
                        nb = [min([boxes[m][0] for m in own] + [e[0] for e in ex_boxes]), max([boxes[m][1] for m in own] + [e[1] for e in ex_boxes]),
                              min([boxes[m][2] for m in own] + [e[2] for e in ex_boxes]), max([boxes[m][3] for m in own] + [e[3] for e in ex_boxes])]
                        if nb[1] - nb[0] <= wmax and nb[3] - nb[2] <= dmax:
                            members, b = sorted(own), nb
                            extra = [tr for k in others for tr in self.lumps(k[0])[k[1]][1]]
                found.append((frozenset(members), b, extra))
        if contain and close:
            # RC-29: a whole unit of the set (a bookcase: its frame, its books, what lies on it) that fits the cells is a group of its
            # own, whatever lumps the nearest-first groups above started from.
            comps = self.set_components(bone)
            for c, keys in comps[1].items():
                own = sorted(k[1] for k in keys if k[0] == bone)
                others = [k for k in keys if k[0] != bone]
                if not own or not others:
                    continue
                cb = [boxes[m] for m in own] + [self.lumps(k[0])[k[1]][0] for k in others]
                b = [min(x[0] for x in cb), max(x[1] for x in cb), min(x[2] for x in cb), max(x[3] for x in cb)]
                if b[1] - b[0] <= wmax and b[3] - b[2] <= dmax and (b[1] - b[0]) * (b[3] - b[2]) >= need / 2:
                    found.append((frozenset(own), b, [tr for k in others for tr in self.lumps(k[0])[k[1]][1]]))
        if not found:
            found = spare   # no closed group fits (a Mart's whole counter set): the groups as they were before the closure
        # The fullest first: outline times height (a rock, not the flat rubble at its foot).
        tops = self.lump_tops(bone)
        top = lambda members: max(tops[j] for j in members)
        ids, seen = [], set()
        for members, b, extra in sorted(found, key=lambda f: -(f[1][1] - f[1][0]) * (f[1][3] - f[1][2]) * max(top(f[0]), 1.0)):
            if members in seen:
                continue
            seen.add(members)
            i = len(self.m["bones"]) + len(self.objects)
            self.objects[i] = (bone, [t for j in sorted(members) for t in lumps[j][1]] + list(extra), "lumps%d" % len(ids))
            if contain:
                self.grouped[i] = "closed" if close else "boxes"
            self.group_of[i] = (bone, tuple(sorted(members)))
            ids.append(i)
            if len(ids) >= most:
                break
        copies = self.figure_copies(bone) if (contain and close and figures) else []
        if copies and self.groups_cut_the_figures(ids, copies):
            # statues-body: a part of identical whole figures (the Champion room's two statues: each 52 loose lumps of one body on its
            # pedestal) is no heap of rocks when no group of its lumps holds a whole figure: the groups cut a body to the cell's outline and
            # kept its feet, arms and horns. Each figure whole instead. (A group that is a whole figure, a plant of a pair, stays as it was.)
            self.splits[key] = copies
            return copies
        self.splits[key] = ids
        return ids

    def whole_of_group(self, i):
        """The object a lump group `i` is cut from, whole: the group's lumps and every lump joined to them through lump_stack (overlapping on
        the floor plan and touching from above or below), however far that goes: the steps of a flight touch one another, so a window of
        the flight takes the whole flight and never half of it. A new object (the group itself is shared and stays as it is); the same
        name. A group whose lumps touch nothing outside it comes back as it is."""
        if ("whole", i) in self.splits:
            return self.splits[("whole", i)]
        bone, tris, k = self.objects[i]
        lumps, stack = self.lumps(bone), self.lump_stack(bone)
        have = {id(t) for t in tris}
        members = {j for j, (_, trs) in enumerate(lumps) if any(id(t) in have for t in trs)}
        seen, todo = set(members), list(members)
        while todo:
            for j in stack[todo.pop()]:
                if j not in seen:
                    seen.add(j)
                    todo.append(j)
        n = i
        if seen != members:
            n = len(self.m["bones"]) + len(self.objects)
            self.objects[n] = (bone, [t for j in sorted(seen) for t in lumps[j][1]], k)
            if i in self.grouped:
                self.grouped[n] = self.grouped[i]
        self.splits[("whole", i)] = n
        return n

    def lump_stack(self, bone):
        """For each of the part's lumps, the lumps that overlap it on the floor plan and touch it from above or below."""
        key = ("stack", bone)
        if key not in self.near_cache:
            boxes = [lump[0] for lump in self.lumps(bone)]
            ys = self.lump_ys(bone)
            order = sorted(range(len(boxes)), key=lambda j: boxes[j][0])
            out = [[] for _ in boxes]
            for oi, i in enumerate(order):
                bi = boxes[i]
                for j in order[oi + 1:]:
                    bj = boxes[j]
                    if bj[0] >= bi[1]:
                        break
                    if (bi[2] < bj[3] and bj[2] < bi[3] and ys[i][0] != ys[j][0]
                            and (abs(ys[i][0] - ys[j][1]) <= 15 or abs(ys[j][0] - ys[i][1]) <= 15)):
                        out[i].append(j)
                        out[j].append(i)
            self.near_cache[key] = out
        return self.near_cache[key]

    def set_components(self, bone):
        """The lumps of the set a part belongs to (the parts under its parent, but no floor, wall or other surface) joined where
        they touch (outlines within 3 units, heights within 3): (lump (part, number) -> its group's number, group -> lumps)."""
        parent = self.m["bones"][bone]["parent"]
        key = ("set", parent)
        if key not in self.near_cache:
            items = []
            for c in self.children.get(parent, []):
                if c != bone and tokens(self.m["bones"][c]["name"]) & SURFACE:
                    continue
                ys = self.lump_ys(c)
                for n, (box, _) in enumerate(self.lumps(c)):
                    items.append(((c, n), box, ys[n]))
            order = sorted(range(len(items)), key=lambda i: items[i][1][0])
            up = list(range(len(items)))

            def find(i):
                while up[i] != i:
                    up[i] = up[up[i]]
                    i = up[i]
                return i
            pad = 3
            for oi, i in enumerate(order):
                a, ya = items[i][1], items[i][2]
                for j in order[oi + 1:]:
                    b, yb = items[j][1], items[j][2]
                    if b[0] > a[1] + pad:
                        break
                    if a[2] <= b[3] + pad and b[2] <= a[3] + pad and ya[0] <= yb[1] + pad and yb[0] <= ya[1] + pad:
                        up[find(i)] = find(j)
            of, groups = {}, {}
            for i in range(len(items)):
                g = find(i)
                of[items[i][0]] = g
                groups.setdefault(g, []).append(items[i][0])
            self.near_cache[key] = (of, groups)
        return self.near_cache[key]

    def lump_ys(self, bone):
        """The lowest and highest point of each of the part's lumps."""
        key = ("ys", bone)
        if key not in self.near_cache:
            self.near_cache[key] = [(min(t[2][0][v][1] for t in tris for v in t[1]), max(t[2][0][v][1] for t in tris for v in t[1])) for _, tris in self.lumps(bone)]
        return self.near_cache[key]

    def cut_through_middle(self, o):
        """shelf-whole-cuts: whether the lump group `o` is a shelf cut through its middle (see shelf_cut). False for anything that is no lump group
        of a part, and for a group that is the whole of the lumps it touches."""
        if o not in self.group_of:
            return False
        bone, members = self.group_of[o]
        comps = self.set_components(bone)
        take = {comps[0][(bone, m)] for m in members if (bone, m) in comps[0]}
        keys = sorted({k for c in take for k in comps[1][c]} | {(bone, m) for m in members})
        item = lambda k: (self.lumps(k[0])[k[1]][0], self.lump_ys(k[0])[k[1]])
        tris = self.objects[o][1]
        return shelf_cut([item((bone, m)) for m in members], [item(k) for k in keys], lambda a, end, at: end_panel(tris, a, end, at)) is not None

    def whole_of(self, i):
        """Rule 2 (design/ROOMS-WHOLE-1222): the thing `i` with what holds it, covers it and lies on it (held_by), whatever its height: a new
        object, or `i` itself where nothing does."""
        extra = self.held_by(i)
        if extra is None:
            return i
        if ("all", i) not in self.splits:
            raw, k = i, "whole"
            if i in self.objects:
                raw, _, k = self.objects[i]
                while raw in self.objects:
                    raw = self.objects[raw][0]
            n = len(self.m["bones"]) + len(self.objects)
            mine = self.objects[i][1] if i in self.objects else self.triangles([i])
            self.objects[n] = (raw, list(mine) + self.objects[extra][1], k)
            self.splits[("all", i)] = n
        return self.splits[("all", i)]

    def held_by(self, i):
        """What HOLDS a thing beside what rides on it: the lumps of the other parts of its set that hang together with it (set_components) and lie
        within its own outline, a quarter cell more at most (a bookcase's case round its books; a rail along the whole wall is no case of one). A new
        object holding them, or None."""
        if ("held", i) in self.splits:
            return self.splits[("held", i)]
        raw, mine = i, None
        same = lambda t: (id(t[2]), t[1])      # (a triangle read twice is two tuples of the same mesh and corners)
        while raw in self.objects:
            mine = mine if mine is not None else {same(t) for t in self.objects[raw][1]}
            raw = self.objects[raw][0]
        lumps = self.lumps(raw)
        members = [n for n, (_, tris) in enumerate(lumps) if mine is None or any(same(t) in mine for t in tris)]
        extra = []
        if members and self.m["bones"][raw]["parent"] >= 0:
            of, groups = self.set_components(raw)
            pad = 0.25 * UNIT
            boxes = [lumps[n][0] for n in members]
            x0, x1 = min(b[0] for b in boxes) - pad, max(b[1] for b in boxes) + pad
            z0, z1 = min(b[2] for b in boxes) - pad, max(b[3] for b in boxes) + pad
            for c, n in sorted({k for g in {of[(raw, m)] for m in members if (raw, m) in of} for k in groups[g]}):
                if c == raw:
                    continue
                box, tris = self.lumps(c)[n]
                if box[0] >= x0 and box[1] <= x1 and box[2] >= z0 and box[3] <= z1:
                    extra += tris
        n = None
        if extra:
            n = len(self.m["bones"]) + len(self.objects)
            self.objects[n] = (raw, extra, "case")
        self.splits[("held", i)] = n
        return n

    def lump_tops(self, bone):
        """The highest point of each of the part's lumps."""
        key = ("tops", bone)
        if key not in self.near_cache:
            self.near_cache[key] = [max(t[2][0][v][1] for t in tris for v in t[1]) for _, tris in self.lumps(bone)]
        return self.near_cache[key]

    def nearest_lumps(self, bone, i, reach):
        """The part's lumps whose middles lie within sqrt(reach) of lump i's, nearest first (ties by index), with the
        squared distances in that order. Memory stays linear in the part's lumps: only the middles, and their order
        along x, are kept; the window of an x-range is cut out of that order and sorted for the one lump asked."""
        ckey = ("centres", bone)
        if ckey not in self.near_cache:
            cs = [((b[0] + b[1]) / 2, (b[2] + b[3]) / 2) for b, _ in self.lumps(bone)]
            along = sorted(range(len(cs)), key=lambda j: cs[j][0])
            self.near_cache[ckey] = (cs, along, [cs[j][0] for j in along])
        cs, along, xs = self.near_cache[ckey]
        cx, cz = cs[i]
        r = math.sqrt(reach) * (1 + 1e-9) + 1e-6   # a lump farther along x than this is farther than the reach
        out = []
        for j in along[bisect.bisect_left(xs, cx - r):bisect.bisect_right(xs, cx + r)]:
            d2 = (cs[j][0] - cx) ** 2 + (cs[j][1] - cz) ** 2
            if d2 <= reach:
                out.append((d2, j))
        out.sort()
        return [j for _, j in out], [d for d, _ in out]

    def candidates(self, words, stairs, names=(), device=False, scene=False):
        """Parts whose name has one of the words (the topmost bone of each match), or that the kind table names for
        this kind of room, with their extents. Worked out once for a set of words; each caller gets its own list."""
        key = (tuple(words), bool(stairs), tuple(names), bool(device), bool(scene))
        if key not in self.cand_cache:
            self.cand_cache[key] = self.find_candidates(words, stairs, names, device, scene)
        return [c for c in self.cand_cache[key] if not TAKEN_BASES[0] or (self.key, self.name(c[1])) not in TAKEN_BASES[0]]

    def find_candidates(self, words, stairs, names=(), device=False, scene=False):
        out = []
        bones = self.m["bones"]
        for i, b in enumerate(bones):
            name = b["name"]
            if name in names:
                e = self.extent([i])
                if e:
                    out.append((0, i, e))
                continue
            # The model's own root is no piece; another part at the top (the Pewter Gym's `rock`) may be.
            if HASH.match(name) or (b["parent"] < 0 and name.lower().startswith(self.folder[:4])):
                continue
            # A part inside another Let's Go piece (the utensils of a bm_kitchenware piece) is not a piece of its own.
            p = b["parent"]
            inside = False
            while p >= 0:
                if bones[p]["name"].startswith("bm_"):
                    inside = True
                p = bones[p]["parent"]
            if inside and not name.startswith("bm_"):
                continue
            tk = tokens(name)
            # ROOM-PIECES K1 (RC-30 is this rule): a pack's code and a building's code are no word of the part. (A room released with such a part keeps it: scene=True.)
            hit = [w for w in words if w in (tk if scene else hit_tokens(name, self.folder))]
            if not hit:
                continue
            if not stairs and tk & SURFACE - {"base"} and not (tk & set(words)):
                continue
            p, dup = b["parent"], False
            while p >= 0:
                if [w for w in words if w in tokens(bones[p]["name"])]:
                    dup = True
                p = bones[p]["parent"]
            if dup:
                continue
            # A cluster of separate objects is never one candidate: each object is (the rule of RC-11i's ruling).
            for o in self.together(self.split(i) or [i]):
                e = self.extent([o])
                if e:
                    out.append((words.index(hit[0]), o, e))
        # A glass top is a part of its table, not a rival of it: Let's Go names a table's two parts `<stem>_base_<n>` and `<stem>_glass_<n>`
        # under one parent (the Safari Office's table01), and the pick drew the base alone, leaving the top out. They are one piece.
        n_bones = len(bones)
        base_of = {(bones[o]["parent"], bones[o]["name"]): k for k, (_, o, _) in enumerate(out) if o < n_bones}
        joined, merged_out = set(), {}
        for k, (_, o, _) in enumerate(out):
            m = re.fullmatch(r"(.+)_glass_(\d+)", bones[o]["name"]) if o < n_bones else None
            base_k = base_of.get((bones[o]["parent"], f"{m.group(1)}_base_{m.group(2)}")) if m else None
            if base_k is not None:
                joined.add(k)
                merged_out.setdefault(base_k, []).append(o)
        if joined:
            rebuilt = []
            for k, (rank, o, e) in enumerate(out):
                if k in joined:
                    continue
                if k in merged_out:
                    ids = [o] + merged_out[k]
                    i = n_bones + len(self.objects)
                    self.objects[i] = (o, [t for x in ids for t in self.triangles([x])], ",".join(self.name(x).replace("+", "-").replace(":", "-") for x in ids))
                    o, e = i, self.extent([i])
                rebuilt.append((rank, o, e))
            out = rebuilt
        if device and not scene:
            # ROOM-PIECES K2: a device holds a screen (a material whose first word is a word of the kind, or screen, display) and its top stands DEVICE_TOP up
            mats = self.m["materials"]
            first = lambda mi: next(iter(re.split(r"[_\d]+", re.sub(r"^bm_", "", (mats[mi]["name"] or "").lower()))), "")
            keep = []
            for c in out:
                is_dev = any(first(t[0]) in set(words) | DEVICE_SCREENS for t in self.triangles([c[1]])) and c[2][1][1] >= DEVICE_TOP * UNIT
                if is_dev:
                    keep.append(c)
                else:
                    self.turned_down.append((self.name(c[1]), "K2: a device holds a screen and stands 0.7 high"))
            out = keep
        if device and len(out) > 1:
            # RC-12, RC-13: a device's parts that stand on one support and are unlike are one piece (a console with its
            # Joy-Con on their table).
            rank_of = {o: r for r, o, _ in out}
            out = [(rank_of.get(o, min(rank_of.values())), o, self.extent([o])) for o in self.together([o for _, o, _ in out])]
        return out


def hand_part(mdl, part_name, cells, contain=True):
    """The part a correction row names (0.17.1): a part of the model by its own name, one lump group of a cluster part
    ('part#lumpsN') or one separate object of a cluster part ('part#N', the names the search itself gives, RC-11i). One
    rule for every row: a name the search can produce is a name a row can use."""
    by_name = {b["name"]: i for i, b in enumerate(mdl.m["bones"])}
    if part_name in by_name:
        return by_name[part_name]
    lump = re.fullmatch(r"(.+)#lumps(\d+)", part_name)
    if lump and lump.group(1) in by_name:
        groups = mdl.lump_groups(by_name[lump.group(1)], cells, contain=contain, figures=False)   # a row names the groups the heap rule makes, as it did
    else:
        obj = re.fullmatch(r"(.+)#(\d+)", part_name)
        groups = mdl.split(by_name[obj.group(1)]) if obj and obj.group(1) in by_name else []
        outline = re.fullmatch(r"(.+)#outline(\d+)", part_name)
        if outline and outline.group(1) in by_name:
            groups = mdl.outlines(by_name[outline.group(1)])
    for i in groups:
        if mdl.name(i) == part_name:
            # A window of lumps is never half a thing: what touches the window's lumps comes with it (a flight of stairs: its steps).
            return mdl.whole_of_group(i) if lump else i
    raise SystemExit(f"rooms: a correction names the part {part_name} of {mdl.key}, and that model has no such part, lump group or object")


def front_of(model, e, room_box, stairs=None):
    """The side a part faces in its own room (as a turn to apply so it faces south, in quarter turns): away from the
    wall it stands against; stairs: toward the side one steps on from."""
    (x0, x1), (y0, y1), (z0, z1) = e
    if stairs is not None:
        return stairs
    (rx0, rx1), (rz0, rz1) = room_box
    gaps = {"south": z0 - rz0, "west": rx1 - x1, "east": x0 - rx0, "north": rz1 - z1}
    side, gap = min(gaps.items(), key=lambda kv: kv[1])
    q = 0 if gap > NEAR_WALL else {"south": 0, "east": 1, "west": 3, "north": 2}[side]
    # RC-11n: a piece's front is across its thin side (a screen, a shelf, a cupboard face the way they are thin).
    # Facing along its long side (less than half as wide as deep), it faces across instead: toward the room's middle.
    w, d = x1 - x0, z1 - z0
    if q % 2:
        w, d = d, w
    if w < 0.5 * d:
        mx, mz = (rx0 + rx1) / 2, (rz0 + rz1) / 2
        if q % 2:  # it was turned to face +-x; the thin side is along z
            q = 0 if mz > (z0 + z1) / 2 else 2
        else:
            q = 1 if mx > (x0 + x1) / 2 else 3
    # Against the back wall (low z) it faces +z already; against the left wall (low x) it faces +x, and so on.
    return q


COLLECT = True   # stop-named-not-fatal: every room that stops is listed and the others are made (make_one_room), Setup too; no memory and a full disk still stop the run
ROOM_STOPS = []   # [(room, message)] of the last import_rooms: the main program ends with them, exit code 3
WAY_NOTES = []   # D-956: each flight whose way by its whole part differs from its way as made (written by `made`, logged by `make_rooms`)
ROOM = [None]   # the map whose room is being made (set by make_rooms as each room begins)
QUARTER = {}    # (map, model key, part name) -> the quarter turns a hand row (`"quarter"`) fixes for that part in that map's room only (a released room that uses the same part keeps its own turn): 0.17.2, the Mart's counter bar is laid as modelled (long side along its depth)
TAKEN_BASES = [frozenset()]   # RC-13a, set per kind by the selection: (model, part) the room's earlier pieces stand on; no candidate is one of them
TIDY = [False]   # set per kind by the selection: a floor piece's triangles are tidied (RC-22, RC-20)
TRIM = [False]   # set per kind by the selection: a counter is cut to its roofed part (without_open_bay, store-counters)
SHELF_KINDS = ("shelf", "bookshelf")    # store-counters: the kinds whose free-standing pieces are closed at the back (room_cover.close_back)
OPEN_BACK_KINDS = ("machine", "computer", "lab machine", "network machine", "records machine", "record machine")    # loose-room-pieces: the kinds whose model piece may be open at the back (a computer, a machine's service side)


def free_standing_kind(plan, kind):
    """loose-room-pieces: whether the room's plan (room-plans.json) stands a piece of `kind` with no wall behind it (no `against_wall`): its back shows to the room."""
    return any(q["kind"] == kind and not q.get("against_wall") for q in plan)


def open_back_of(mdl, bone, under, q, e):
    """loose-room-pieces: whether the candidate `bone` (with its support `under`), made turned `q` quarter turns as the room lays it (facing south, the file's +z), is open at its back
    (room_cover.open_backed): the same measure close_back makes on the written file, on the same positions (counted from the piece's middle, in tiles)."""
    centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
    tris = turned(mdl.triangles([bone] + ([under] if under is not None else [])), q, centre)
    return room_cover.open_backed([tuple(tuple(x / UNIT for x in t[2][0][v][:3]) for v in t[1]) for t in tris])


BODIED_KINDS = ("machine", "kitchen")      # the kinds whose part stands on a body of its own, or the piece is made


def bodied(mdl, bone, under, q, e):
    """Whether the candidate `bone` (with its support `under`), turned as the room lays it, is a whole piece with a body (room_cover.has_body)."""
    centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
    tris = turned(mdl.triangles([bone] + ([under] if under is not None else [])), q, centre)
    return room_cover.has_body([tuple(tuple(t[2][0][v][:3]) for v in t[1]) for t in tris])


COVER_WORDS = {"cloth", "tablecloth", "futon", "quilt", "blanket", "bed", "mat", "sofa", "cushion"}
CHIP = 20.0      # a loose bit lying on the floor under this high and under this wide (units) is a chip, not the piece
BIT = 8.0        # a part whose lowest point is this far above the floor, with nothing of its piece under it, floats
ADRIFT = 40.0    # parts farther than this from all the rest of their piece (units: 0.4 m) hang in the air beside it


def merge_touching(boxes):
    """`split`'s and `outlines`' joining: the first pair of boxes (the lowest i, then the lowest j after it) whose outlines touch within 2 units
    is one box (i's place, the two's triangles in that order), again until none touch. The same pairs in the same order as testing every pair
    after each join, but a row is one numpy comparison of a box with all after it, and after a join only what the grown box can newly touch is
    looked at: the boxes before it touched nothing, so they are compared with it alone."""
    import numpy as np
    start, recheck = 0, None
    while len(boxes) > 1:
        a = np.array([b[:4] for b in boxes], dtype=np.float64)
        found = None
        if recheck:
            g = a[recheck]
            before = (a[:recheck, 0] <= g[1] + 2) & (g[0] <= a[:recheck, 1] + 2) & (a[:recheck, 2] <= g[3] + 2) & (g[2] <= a[:recheck, 3] + 2)
            if before.any():
                found = (int(before.argmax()), recheck)
        if found is None:
            for i in range(start, len(boxes) - 1):
                r = slice(i + 1, None)
                hit = (a[i, 0] <= a[r, 1] + 2) & (a[r, 0] <= a[i, 1] + 2) & (a[i, 2] <= a[r, 3] + 2) & (a[r, 2] <= a[i, 3] + 2)
                if hit.any():
                    found = (i, i + 1 + int(hit.argmax()))
                    break
        if found is None:
            break
        i, j = found
        x, y = boxes[i], boxes[j]
        boxes[i] = [min(x[0], y[0]), max(x[1], y[1]), min(x[2], y[2]), max(x[3], y[3]), x[4] + y[4]]
        del boxes[j]
        start, recheck = i, i
    return boxes


def adrift(boxes, vol):
    """BL-3290: parts are judged together with what is near them, not one by one: a pile of books hanging over a desk is
    several parts that each seem to hold the next one up, and one of them may be the largest single part of a desk made of
    many small ones. Boxes closer than ADRIFT to one another are one cluster; a cluster off the floor and under a quarter of
    the largest cluster's box is left off whole. Returns the boxes that stay."""
    import numpy as np
    n = len(boxes)
    a = np.array([b[:6] for b in boxes], dtype=np.float64).reshape(-1, 6)
    owner = np.full(n, -1, dtype=np.int64)      # the cluster each box seen so far is in
    held, made = [], 0      # the clusters in the order the one by one version keeps them: (id, the boxes' places)
    for k in range(n):
        hit = np.ones(k, dtype=bool)
        for i in (0, 2, 4):
            hit &= (a[k, i] <= a[:k, i + 1] + ADRIFT) & (a[:k, i] <= a[k, i + 1] + ADRIFT)
        hit_ids = set(owner[:k][hit].tolist())
        mine, rest = [k], []
        for cid, members in held:
            if cid in hit_ids:
                mine += members
            else:
                rest.append((cid, members))
        owner[mine] = made
        held = rest + [(made, mine)]
        made += 1
    clusters = [[boxes[i] for i in members] for _, members in held]
    spans = [[(max if i % 2 else min)(b[i] for b in c) for i in range(6)] for c in clusters]
    main = max(vol(s) for s in spans)
    return [b for c, s in zip(clusters, spans) if s[2] <= BIT or vol(s) >= main / 4 for b in c]


def under_flags(boxes):
    """For each box, whether another box lies under it (tidy's test): the same comparisons as one `any` over every other box, made for all of
    them at once (a middle-sized room's one by one answer was 72 million steps)."""
    import numpy as np
    a = np.array([b[:6] for b in boxes], dtype=np.float64).reshape(-1, 6)
    flags = []
    for i, b in enumerate(boxes):
        hit = (a[:, 0] < b[1]) & (b[0] < a[:, 1]) & (a[:, 4] < b[5]) & (b[4] < a[:, 5]) & (a[:, 2] <= b[2] + 2) & (a[:, 3] >= b[2] - 15)
        hit[i] = False
        flags.append(bool(hit.any()))
    return flags


def tidy(tris):
    """RC-22, RC-20: a piece is its body. Of its connected parts (triangles joined by shared vertices) the small ones
    that float (nothing of the piece under them: the blue book piles Let's Go stands on a PC that is another piece) or are
    loose chips lying on the floor (a table's small things) are left off; what hangs together stays together, or goes
    with nothing. A part is small when its box is under a quarter of the body's."""
    parent = {}

    def find(v):
        while parent.setdefault(v, v) != v:
            parent[v] = parent[parent[v]]
            v = parent[v]
        return v
    for t in tris:
        a, b, c = ((id(t[2]), v) for v in t[1])
        for x in (b, c):
            ra, rx = find(a), find(x)
            if ra != rx:
                parent[rx] = ra
    groups = {}
    for t in tris:
        groups.setdefault(find((id(t[2]), t[1][0])), []).append(t)
    if len(groups) < 2:
        return tris
    boxes = []
    for g in groups.values():
        pts = [t[2][0][v] for t in g for v in t[1]]
        boxes.append([min(p[0] for p in pts), max(p[0] for p in pts), min(p[1] for p in pts), max(p[1] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts), g])
    vol = lambda b: max(b[1] - b[0], 1.0) * max(b[3] - b[2], 1.0) * max(b[5] - b[4], 1.0)
    body = max(boxes, key=vol)
    stays = {id(b) for b in adrift(boxes, vol)}
    out = []
    below = under_flags(boxes)
    for k, b in enumerate(boxes):
        if id(b) not in stays:
            continue                                   # BL-3290: even the largest part, where it hangs adrift
        if b is body or vol(b) >= vol(body) / 4:
            out += b[6]
            continue
        under = below[k]
        floating = b[2] > BIT and not under
        chip = b[3] < CHIP and max(b[1] - b[0], b[5] - b[4]) < 2 * CHIP and body[3] >= 40
        if not (floating or chip):
            out += b[6]
    return out


def material_name(mdl, index):
    """The name of a model's material by its index ("" for an index the model has none at)."""
    materials = mdl.m.get("materials", [])
    return materials[index]["name"] if 0 <= index < len(materials) else ""


def without_open_bay(tris, unit=None):
    """store-counters (3F of the Celadon Department Store): a counter laid in a run is whole pieces side by side along it, so each must be roofed from end
    to end. Let's Go's 3F counter is a bay one cell long with its top plus a second cell of open floor behind a partition (a clerk's space: 1.0 x 1.8, top over
    0.11 to 0.88 of it): laid every 1.8 along a run it left every second cell open, a box with no top. The piece is cut to its roofed part: when the
    counter's flat top covers the piece's whole width and one stretch of its length that touches one end, and the other end of the length is open for
    0.3 cell or more (and the near end for less than 0.1), the triangles that lie in the open end are left off; the partition that closes the roofed
    part stays. A counter that is a frame (a Pokemon Center's, a Mart's L: top covers the length too, round a well) or has a top all over is not touched.
    Triangles are (material, (a, b, c), model), the vertices t[2][0]; y is up, a cell is `unit`."""
    unit = UNIT if unit is None else unit
    ps = [[t[2][0][v] for v in t[1]] for t in tris]
    if not ps:
        return tris
    ymax = max(p[1] for q in ps for p in q)
    top = []
    for q in ps:
        a = [q[1][k] - q[0][k] for k in range(3)]
        b = [q[2][k] - q[0][k] for k in range(3)]
        n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        ln = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        if ln > 1e-9 and abs(n[1]) / ln > 0.9 and min(p[1] for p in q) >= ymax - 0.12 * unit:
            top.append(q)
    if not top:
        return tris

    def covered(spans, lo, hi):
        """The share of lo..hi the spans cover."""
        spans = sorted((max(a, lo), min(b, hi)) for a, b in spans if b > lo and a < hi)
        got, reach = 0.0, lo
        for a, b in spans:
            if b > max(a, reach):
                got += b - max(a, reach)
                reach = b
        return got / max(hi - lo, 1e-9)
    for axis, across in ((0, 2), (2, 0)):
        lo, hi = min(p[axis] for q in ps for p in q), max(p[axis] for q in ps for p in q)
        wlo, whi = min(p[across] for q in ps for p in q), max(p[across] for q in ps for p in q)
        if covered([(min(p[across] for p in q), max(p[across] for p in q)) for q in top], wlo, whi) < 0.95:
            continue
        along = [(min(p[axis] for p in q), max(p[axis] for p in q)) for q in top]
        t0, t1 = min(a for a, _ in along), max(b for _, b in along)
        if t1 - t0 < 0.5 * unit or covered(along, t0, t1) < 0.9:
            continue
        (gap_lo, gap_hi) = (t0 - lo, hi - t1)
        if gap_lo > 0.3 * unit and gap_hi < 0.1 * unit:
            return [t for t, q in zip(tris, ps) if sum(p[axis] for p in q) / 3 >= t0 - 0.03 * unit]
        if gap_hi > 0.3 * unit and gap_lo < 0.1 * unit:
            return [t for t, q in zip(tris, ps) if sum(p[axis] for p in q) / 3 <= t1 + 0.03 * unit]
    return tris


def without_tray_sheets(tris, name_of):
    """G22 (decided for the owner 12-21): a tray sheet and the shadow quad of it are drawn over a counter's top as flat panels (the Pewter Museum's
    counter, Let's Go's t007r05 r0502_counter, hangs blue sheets off it). A material named tray... whose `_shadow` quad is in the part too is left off,
    with the quad; a tray sheet alone (Celadon's ground floor) and any other shadow (a poster's, a champion counter's own top) stay. `name_of`: a
    triangle's material index to its name."""
    names = {t[0]: name_of(t[0]) for t in tris}
    present = set(names.values())
    gone = {m for m, n in names.items() if n.startswith("tray") and (n + "_shadow" in present or (n.endswith("_shadow") and n[:-7] in present))}
    return [t for t in tris if t[0] not in gone]


FLAT_TOP_BAND = 0.05    # BUG-00b2c402 (counter sheets): up-facing layers this many cells under a counter's top are the top (Indigo's counter: 0.646 under flaps at 0.688)


def flat_counter_top(tris, unit=None):
    """BUG-00b2c402, the counters drawn as thin layered sheets: a counter's top is one level. Every vertex of an up-facing triangle that lies under the counter's highest
    surface by less than FLAT_TOP_BAND (a cell's share) is lifted to it, so a flap laid 0.04 over the top (Let's Go's Indigo Pokemon Center counter: 88 triangles at 0.646, 40 at
    0.688) no longer shows as a second sheet with a toothed edge. Triangles are (material, (a, b, c), columns, normals), the positions columns[0] (y up); `columns.moved(positions)`
    is the same columns with other positions. The underside is not closed here (a counter stands on the floor, which hides it; the vertex columns cannot grow)."""
    unit = UNIT if unit is None else unit
    ups = []
    for t in tris:
        q = [t[2][0][v] for v in t[1]]
        a = [q[1][k] - q[0][k] for k in range(3)]
        b = [q[2][k] - q[0][k] for k in range(3)]
        n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        ln = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        if ln > 1e-9 and n[1] / ln > 0.9:
            ups.append((t, q))
    if not ups:
        return tris
    ymax = max(p[1] for _, q in ups for p in q)
    lift = {}
    for t, q in ups:
        for v, p in zip(t[1], q):
            if ymax - FLAT_TOP_BAND * unit <= p[1] < ymax:
                lift.setdefault(id(t[2]), (t[2], set()))[1].add(v)
    if not lift:
        return tris
    moved = {}
    for key, (cols, vs) in lift.items():
        pos = list(cols[0])
        for v in vs:
            p = pos[v]
            pos[v] = (p[0], ymax) + tuple(p[2:])
        moved[key] = cols.moved(pos)
    return [(t[0], t[1], moved.get(id(t[2]), t[2]), t[3]) + tuple(t[4:]) for t in tris]


FLOAT_OVER = 1.0     # room-part-picks: a lump that starts higher than this many cells over the piece's floor ...
FLOAT_THIN = 0.3     # ... and every lump of what hangs there is thinner than this (a sheet, a wedge: a crate in the air is a crate)
FLOAT_NEAR = 0.4     # ... with nothing of its piece within this many cells below it or beside it, and its materials no other lump's, hangs in the air


def floating_lumps(items, other_material=True):
    """room-part-picks (12-21): the indices of the triangles that are a lump hanging in the air. `items`: (material, three (x, y, z) points) per
    triangle, in model units. Lumps join by shared points. A lump is left off the piece when it starts over FLOAT_OVER cells above the piece's
    lowest point, no other lump of the piece comes within FLOAT_NEAR cells of its box, and it uses none of the materials the other lumps use (when other_material)
    (the Cinnabar Lab machine's dark red wedge, 1.8 high over a body that ends at 1.1). A piece of one lump, or of lumps that touch, loses nothing."""
    parent = {}

    def find(v):
        while parent.setdefault(v, v) != v:
            parent[v] = parent[parent[v]]
            v = parent[v]
        return v
    key = lambda p: (round(p[0], 2), round(p[1], 2), round(p[2], 2))
    for _, pts in items:
        a = find(key(pts[0]))
        for q in pts[1:]:
            r = find(key(q))
            if r != a:
                parent[r] = a
    lumps = {}
    for i, (m, pts) in enumerate(items):
        lumps.setdefault(find(key(pts[0])), []).append(i)
    if len(lumps) < 2:
        return set()
    info = []
    for idx in lumps.values():
        ps = [q for i in idx for q in items[i][1]]
        info.append((idx, [min(q[a] for q in ps) for a in range(3)], [max(q[a] for q in ps) for a in range(3)], {items[i][0] for i in idx}))
    floor = min(lo[1] for _, lo, _, _ in info)
    near = FLOAT_NEAR * UNIT
    reach = lambda p, q: all(q[1][a] - near <= p[2][a] and p[1][a] <= q[2][a] + near for a in range(3))
    kept = [k for k, o in enumerate(info) if o[1][1] - floor <= FLOAT_OVER * UNIT]     # the lumps that stand on the floor, and what is within reach of them, and of that
    stack = list(kept)
    seen = set(kept)
    while stack:
        k = stack.pop()
        for j, o in enumerate(info):
            if j not in seen and reach(info[k], o):
                seen.add(j)
                stack.append(j)
    gone = set()
    for k, (idx, lo, hi, mats) in enumerate(info):
        if k not in seen and hi[1] - lo[1] < FLOAT_THIN * UNIT and not (other_material and any(mats & o[3] for j, o in enumerate(info) if j != k)):
            gone.update(idx)
    return gone


def without_floating(tris):
    """`floating_lumps` over a piece's Model triangles (material, (a, b, c), cols, normals)."""
    gone = floating_lumps([(t[0], [t[2][0][v] for v in t[1]]) for t in tris], other_material=False)
    return [t for i, t in enumerate(tris) if i not in gone] if gone else tris


def without_foreign_paper(tris, name_of):
    """G17 (vp-lab-table-paper): a sheet of paper (a material named paper...) whose room code, the name after its last underscore, is no part of any
    other material's code in the piece is another room's sheet: Oak's Lab's table piece (t001r0301) carries paper01_r025r01, a printed-paper atlas of
    another building, and it drew as a white folded slab on the table. It is left off. A sheet of the piece's own room (the same code) stays, and so
    does a piece with nothing but paper. `name_of`: a triangle's material index to its name."""
    names = {t[0]: name_of(t[0]) for t in tris}
    code = lambda n: n.rsplit("_", 1)[-1]
    others = [code(n) for n in names.values() if n and not n.startswith("paper") and not n.startswith("tray") and not n.endswith("_shadow")]
    gone = {m for m, n in names.items() if n.startswith("paper") and others and all(code(n) not in o and o not in code(n) for o in others)}
    return [t for t in tris if t[0] not in gone]


def with_glass(mdl, bones):
    """G18: the triangles of the glass beside a piece's parts (`glass_beside`) and, of a showcase, what stands in it (`contents_beside`), none when there is none."""
    glass = glass_beside(mdl, bones, mdl.extent(list(bones)) or ((0, 0), (0, 0), (0, 0)))
    glass = list(glass) + [i for i in contents_beside(mdl, bones, mdl.extent(list(bones)) or ((0, 0), (0, 0), (0, 0))) if i not in glass]
    return mdl.triangles(glass) if glass else []


GLASS_SLACK = 1.0      # model units: how far a glass part may stand outside the piece's box and still be the piece's own glass


def glass_beside(mdl, bones, e):
    """G18 (museum-case-glass): the glass parts of a piece's own model that its part leaves out. A model draws a glass case as a frame part and a separate
    tree of glass parts (the Pewter Museum's t003r0101: `t003r0101_showcase_01` is the frame; `showcase_glass` and its children, the glass01 material, stand
    beside it, not under it), so a cut by the frame alone is a bare frame. By the rule, never by a model's name: the topmost parts of the model not under the
    piece and not above it, every triangle of whose tree is a glass material (scenery_kinds.is_glass), whose box lies inside the piece's box `e` (to
    GLASS_SLACK), go with the piece. Returns their bones (empty when the model has none)."""
    held = mdl.__dict__.setdefault("glass_trees", None)
    if held is None:
        held = []
        bs = mdl.m["bones"]
        glassy = {}
        for i in range(len(bs)):
            tris = mdl.triangles([i])
            glassy[i] = bool(tris) and all(scenery_kinds.is_glass(material_name(mdl, t[0])) for t in tris)
        for i, b in enumerate(bs):
            if not glassy[i] or (b["parent"] >= 0 and glassy.get(b["parent"])):
                continue
            f = mdl.extent([i])
            if f:
                held.append((i, f))
        mdl.glass_trees = held
    own = {j for b in bones for j in mdl.under(b)}
    out = []
    for i, f in held:
        if i in own or any(i in mdl.under(b) or b in mdl.under(i) for b in bones):
            continue
        if all(e[a][0] - GLASS_SLACK <= f[a][0] and f[a][1] <= e[a][1] + GLASS_SLACK for a in range(3)):
            out.append(i)
    return out


TOUCH = 2.0      # model units: a thing stands ON a stand when its lowest point is this close to the stand's top


def is_showcase(mdl, bones):
    """A piece whose frame is a showcase: one of the materials of its own parts is named showcase... (the Pewter Museum's showcase03_t003r01, the Marts' and
    the Warden's house's display cases)."""
    return any(material_name(mdl, t[0]).lower().startswith("showcase") for t in mdl.triangles(list(bones)))


def contents_beside(mdl, bones, e):
    """museum-cases: what stands in a showcase, which the frame's cut leaves out (the Pewter Museum's t003r0101 draws a fossil, a stone set, a pokemon on a stand as
    parts of their own, none under the frame). By the rule, never by a model's name: for a piece whose frame is a showcase (`is_showcase`), the topmost parts of the
    model not under the piece and not above it, no frame or glass of a showcase themselves, that lie INSIDE the piece's box `e` (to GLASS_SLACK), or STAND ON it (their
    ground plan inside its plan, their lowest point within TOUCH of its top: a pokemon on its stand), go with the piece, whatever their material. Returns their bones."""
    if not is_showcase(mdl, bones):
        return []
    bs = mdl.m["bones"]
    own = {j for b in bones for j in mdl.under(b)}
    out = []

    def inside(f):
        return all(e[a][0] - GLASS_SLACK <= f[a][0] and f[a][1] <= e[a][1] + GLASS_SLACK for a in range(3))

    def on_top(f):
        return (all(e[a][0] - GLASS_SLACK <= f[a][0] and f[a][1] <= e[a][1] + GLASS_SLACK for a in (0, 2))
                and abs(f[1][0] - e[1][1]) <= TOUCH and f[1][1] > e[1][1])

    def walk(i):
        if i in own:
            return
        above = any(i in mdl.under(b) or b in mdl.under(i) for b in bones)      # a part above the piece is never taken whole, its other children are looked at
        tris = [] if above else mdl.triangles([i])
        if tris:
            if hit_tokens(mdl.name(i), mdl.folder) & getattr(mdl, "claimed_words", frozenset()):
                return      # a piece of its own in this room (the Museum 2F's shuttle): it is made once, by its own kind
            names = [material_name(mdl, t[0]).lower() for t in tris]
            if any(n.startswith("showcase") for n in names) or all(scenery_kinds.is_glass(n) for n in names):
                return      # another case's frame or glass: its own piece's
            f = mdl.extent([i])
            if f and (inside(f) or on_top(f)):
                out.append(i)
                return
        for j, b in enumerate(bs):
            if b["parent"] == i:
                walk(j)

    for i, b in enumerate(bs):
        if b["parent"] < 0:
            walk(i)
    return out


WALL_DEEP = 0.5       # ROOM-PIECES K3: a thing on a wall deeper than this many cells is offered as its front slice (every other wall thing today is 0.21 deep or less)
WALL_SLICE = 0.3      # ... the slice is the 0.3 cell behind its front face
PANE_TRIANGLES = 4    # ROOM-PIECES K4: a pane of at most this many triangles whose picture is only its animation is no piece


COUNTER_TOP_MIN = 0.10     # room-part-picks (12-21): a counter's flat top covers at least this much of its plan, or the part is no counter
COUNTER_TOP_BAND = 0.25    # ... "top" is the upward-facing triangles whose lowest point is within this many cells of its highest


def top_share(tris):
    """The share of a piece's plan (its floor outline's box) that its top covers: the projected area of the triangles that face up
    and lie within COUNTER_TOP_BAND of the piece's highest point. `tris` are the Model's (material, (a, b, c), cols, normals)."""
    pts = [[cols[0][v] for v in f] for _, f, cols, _ in tris]
    if not pts:
        return 1.0
    top = max(p[1] for q in pts for p in q)
    if top - min(p[1] for q in pts for p in q) < COUNTER_TOP_BAND * UNIT:
        return 0.0      # a sheet, not a body: it has no top over anything
    xs = [p[0] for q in pts for p in q]
    zs = [p[2] for q in pts for p in q]
    plan = (max(xs) - min(xs)) * (max(zs) - min(zs))
    if plan <= 0:
        return 1.0
    area = 0.0
    for a, b, c in pts:
        ux, uy, uz = (b[i] - a[i] for i in range(3))
        wx, wy, wz = (c[i] - a[i] for i in range(3))
        n = (uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx)
        ln = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        if ln and abs(n[1]) / ln > 0.7 and min(a[1], b[1], c[1]) >= top - COUNTER_TOP_BAND * UNIT:
            area += abs(n[1]) / 2
    return area / plan


def is_no_counter(mdl, bone):
    """A part named counter whose top covers under COUNTER_TOP_MIN of its plan is no counter (the Safari rest houses' `counter` is the zone's
    ground layers and four tilted wall panels, the Celadon restaurant's and the Warden's house's likewise): turned down, listed (K7)."""
    if top_share(mdl.triangles([bone])) < COUNTER_TOP_MIN:
        mdl.turned_down.append((mdl.name(bone), "K7: a counter has a flat top over most of its plan"))
        return True
    return False


def front_slice(mdl, bone, e, box):
    """ROOM-PIECES K3: a thing on a wall is flat. For a part deeper (across the wall it stands on) than WALL_DEEP cell: its FRONT SLICE, the WALL_SLICE cell behind the face
    `front_of` gives, cut by a plane (`clip_to_window`) and capped, as an object of the model; counted only when its front-facing triangles cover at least half of the part's
    front outline (width x height). Returns (bone, extent) unchanged for a shallow part, (the slice, its extent) for a deep one, None when the slice is no candidate."""
    q = front_of(mdl, e, box)
    (x0, x1), (y0, y1), (z0, z1) = e
    across_x = bool(q % 2)
    if ((x1 - x0) if across_x else (z1 - z0)) <= WALL_DEEP * UNIT:
        return bone, e
    cache = mdl.__dict__.setdefault("slice_cache", {})
    if (bone, q) not in cache:
        cut = WALL_SLICE * UNIT
        front = {0: z1, 1: x1, 2: z0, 3: x0}[q]
        lo, hi = (front - cut, front + 1) if q in (0, 1) else (front - 1, front + cut)      # the plane beyond the front face is clear of it: the front is never cut or capped
        window = ((lo, hi), (z0 - 1, z1 + 1)) if across_x else ((x0 - 1, x1 + 1), (lo, hi))
        tris, _, _ = clip_to_window(mdl.triangles([bone]), window)
        got = None
        if tris:
            axis = 0 if across_x else 2
            other = 2 if across_x else 0
            area = 0.0
            toward = 1.0 if q in (0, 1) else -1.0
            for mi, f, cols, nr in tris:
                ps = [cols[0][v] for v in f]
                # FURNITURE-NOT-DROPPED D: every triangle that looks into the room counts, by its area on the front plane, wherever it lies in the slice (an elevator's leaves
                # stand a little behind their frame); one that looks at the wall or lies edge-on adds nothing.
                if nr[f[0]][axis] * toward > 0.2:
                    area += abs((ps[1][other] - ps[0][other]) * (ps[2][1] - ps[0][1]) - (ps[2][other] - ps[0][other]) * (ps[1][1] - ps[0][1])) / 2
            if area >= 0.5 * ((z1 - z0) if across_x else (x1 - x0)) * (y1 - y0):
                i = len(mdl.m["bones"]) + len(mdl.objects)
                mdl.objects[i] = (bone, tris, "front")
                got = (i, mdl.extent([i]))
        cache[(bone, q)] = got
        if got is None:
            mdl.turned_down.append((mdl.name(bone), "K3: a thing on a wall is flat, and its front covers under half of its outline"))
    return cache[(bone, q)]


def pane_of_animation(romfs, mdl, bone):
    """ROOM-PIECES K4 (a): a candidate of PANE_TRIANGLES triangles or fewer, of one material, whose model's animation file plays that material's transparency (`Transparent`):
    the picture of a screen that is only its animation (the Trainer Tower's lobby monitor), no piece."""
    tris = mdl.triangles([bone])
    if not tris or len(tris) > PANE_TRIANGLES or len({t[0] for t in tris}) != 1:
        return False
    path = model_anim_file(romfs, mdl)
    if not path:
        return False
    try:
        with open(path, "rb") as fh:
            moving = material_anim.decode(fh.read())["materials"]
    except MemoryError:
        raise
    except Exception:      # a file that does not decode is the importer's own business elsewhere; here it gives no reason to pass the part over
        return False
    name = mdl.m["materials"][tris[0][0]]["name"]
    return "Transparent" in moving.get(name, {})


FRAME_DEPTH = 2.0      # model units (100 a cell): the thinnest window frame the release wears is over 5


def window_with_frame(mdl, bone):
    """ROOM-PIECES K4 (b): a window candidate holds a triangle that is not glass. A lump of glass alone is offered as its whole part (frame and glass) when that part holds one,
    else it is passed over. Returns the bone to use, or None. A frame stands out of the wall: a part flat as a sheet holds none, whatever its material is named
    (BUG-4cb5a46b: Lavender's volunteer house drew a black sheet for its window)."""
    def has_frame(b):
        e = mdl.extent([b])
        return e is not None and min(e[0][1] - e[0][0], e[2][1] - e[2][0]) >= FRAME_DEPTH and any(
            not scenery_kinds.is_glass(material_name(mdl, t[0])) for t in mdl.triangles([b]))
    if has_frame(bone):
        return bone
    part = mdl.objects[bone][0] if bone in mdl.objects else mdl.m["bones"][bone]["parent"]
    return part if part is not None and part >= 0 and has_frame(part) and mdl.name(part) != mdl.m["bones"][0]["name"] else None


def body_of(mdl, bones):
    """BUG-c0f42b3f (machines-loose-panels): Let's Go draws an animated machine as two parts side by side, `<name>_anm_<n>` (the panes and the moving picture) and
    `<name>_body_<n>` (what holds them): taken alone, the first stands as loose curved glass. The triangles of the bodies the taken parts lack."""
    out = []
    by_name = {b["name"]: i for i, b in enumerate(mdl.m["bones"])}
    for b in bones:
        if b in mdl.objects:
            continue
        m = re.fullmatch(r"(.+)_anm_(\d+)", mdl.m["bones"][b]["name"])
        body = by_name.get(f"{m[1]}_body_{m[2]}") if m else None
        if body is not None and body not in bones:
            out += mdl.triangles([body])
    return out


def made(mdl, bones, stairs, tris_wanted=True, leave=()):
    """RC-11n, the one place the importer decides how a part is made: its triangles (stairs without their home
    room's wall, RC-16b), their extent, and the quarter turns that make its front (stairs: its entry) look south.
    The side it then faces in the room is the plan's (room-plans.json), never decided here. Selection, the count and
    the cut all call this, so the part is fitted in the frame it is made in. The shape is worked out once for a part
    set; the triangles come back only when asked for (the cut), None otherwise (the selection reads the shape)."""
    key = (tuple(bones), bool(stairs), TIDY[0], TRIM[0], tuple(leave))
    if key not in mdl.made_cache:
        drop = tuple(wall_parts(mdl, bones[0])) if stairs else ()
        tris = mdl.triangles(bones, drop + tuple(leave))
        if not stairs:
            tris += with_glass(mdl, bones)     # G18: the glass beside the frame
            tris += body_of(mdl, bones)        # an animated machine stands on its body
            tris = without_tray_sheets(tris, lambda m: material_name(mdl, m))
            tris = without_foreign_paper(tris, lambda m: material_name(mdl, m))
            tris = without_floating(tris)
            if TRIM[0]:
                tris = without_open_bay(tris)
                tris = flat_counter_top(tris)
        if TIDY[0]:
            tris = tidy(tris)
        pts = [t[2][0][v] for t in tris for v in t[1]]
        if not pts:
            mdl.made_cache[key] = (None, 0, drop)
        else:
            e = ((min(p[0] for p in pts), max(p[0] for p in pts)), (min(p[1] for p in pts), max(p[1] for p in pts)),
                 (min(p[2] for p in pts), max(p[2] for p in pts)))
            # D-956: a flight's way is read on the WHOLE part (`mdl.extent`, its wall panel included), the one extent the pick reads it on; the piece as made (`e`) has the
            # panel left out and can read the other way (PewterCity_Museum_1F stairs_03: -213.4 to 294.0 whole, -213.4 to 70.0 as made).
            q = stairs_entry(mdl, tris, e, flight_way(mdl.extent([bones[0]]))) if stairs else front_of(mdl, e, room_box(mdl))
            if stairs and flight_way(mdl.extent([bones[0]])) != flight_way(e):
                WAY_NOTES.append(f"rooms: {ROOM[0]}: {mdl.name(bones[0])}: a way {flight_way(mdl.extent([bones[0]]))} by its whole extent {mdl.extent([bones[0]])[1]} and {flight_way(e)} as made {e[1]}: the whole part's way is the one used")
            q = QUARTER.get((ROOM[0], mdl.key, mdl.name(bones[0])), q)
            mdl.made_cache[key] = (e, q, drop)
    e, q, drop = mdl.made_cache[key]
    if not tris_wanted:
        return None, e, q, drop
    gone = drop + tuple(leave)
    tris = mdl.triangles(bones, gone)
    if not stairs:
        tris += with_glass(mdl, bones)     # G18: the glass beside the frame
        tris = without_tray_sheets(tris, lambda m: material_name(mdl, m))
        tris = without_foreign_paper(tris, lambda m: material_name(mdl, m))
        tris = without_floating(tris)
        if TRIM[0]:
            tris = without_open_bay(tris)
            tris = flat_counter_top(tris)
    return (tidy(tris) if TIDY[0] else tris), e, q, drop


def flight_way(e):
    """D-956: which way a flight of stairs goes, from its model's two extents against the floor (height 0): it is a way down
    when it descends (its lowest point, below the floor) by more than it rises (its highest point), a way up when it rises
    by more than it descends. A flight that descends and rises by the same is neither: None, and the caller names it."""
    descends, rises = max(-e[1][0], 0), max(e[1][1], 0)
    if descends > rises:
        return "down"
    if rises > descends:
        return "up"
    return None


def way_up_whole(mdl, bone, kind, sq, side, group):
    """0.17.2: a way up (stairs, not an escalator, not a way down) is a way up when it reaches the height it leads to (STAIRS_REACH) and
    its own treads and body stand over at least half of the cells it is laid on: a part that is only a rail or a pole (the Museum's
    landing pole) is neither. (RC-19 ii keeps the full height; this only asks for what is drawn to be stairs.)"""
    _, e, _, _ = made(mdl, [bone], True, False)
    if e is None or e[1][1] - e[1][0] < STAIRS_REACH or not group:
        return False
    return stands_over(mdl, bone, sq, side, group) >= 0.5


def stands_over(mdl, bone, sq, side, group):
    """The share of the cells of `group` a part's own treads and body stand over, laid on the group's box scaled by `sq` facing `side`
    (`raster_cover`, the part made as `made` makes it)."""
    tris, e, q, _ = made(mdl, [bone], True)
    centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
    tris = turned(tris, q, centre)
    pts = [t[2][0][v] for t in tris for v in t[1]]
    raster_cover.centre = ((min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2)
    bx, bz = (sq[0], sq[1]) if side in ("south", "north") else (sq[1], sq[0])
    cx = (min(c[0] for c in group) + max(c[0] for c in group)) / 2
    cz = (min(c[1] for c in group) + max(c[1] for c in group)) / 2
    cov = raster_cover(tris, cx, cz, bx, bz, sorted(group))
    return sum(cov.values()) / len(cov)


def stairs_entry(model, tris, e, way):
    """Quarter turns so the side one steps on from faces south: for stairs going up the lowest edge, for stairs
    going down (below the floor) the highest. `way`: the flight's way, `flight_way` of the whole part's extent (the pick's own reading); `e` is the extent of the piece as made."""
    if way is None:
        raise ValueError(f"stairs_entry: a flight that descends and rises by the same (its whole part's heights; the piece as made runs {e[1][0]} to {e[1][1]}) has no way up or down, so no side to step on from")
    down = way == "down"
    mean = edge_means(tris, e)
    edge = max(mean, key=mean.get) if down else min(mean, key=mean.get)
    # edge 0 (+z) already faces south; +x needs a quarter turn one way, -x the other, -z a half turn.
    return {0: 0, 1: 1, 2: 2, 3: 3}[edge]


def edge_means(tris, e):
    """The mean height of each outer quarter of a piece: edge 0 the +z side, 1 the +x side, 2 the -z side, 3 the -x side."""
    (x0, x1), (y0, y1), (z0, z1) = e
    strips = {0: [], 1: [], 2: [], 3: []}
    for t in tris:
        for v in t[1]:
            p = t[2][0][v]
            if p[2] > z1 - (z1 - z0) * 0.25:
                strips[0].append(p[1])     # +z edge
            if p[0] > x1 - (x1 - x0) * 0.25:
                strips[1].append(p[1])     # +x edge
            if p[2] < z0 + (z1 - z0) * 0.25:
                strips[2].append(p[1])     # -z edge
            if p[0] < x0 + (x1 - x0) * 0.25:
                strips[3].append(p[1])     # -x edge
    return {k: (sum(v) / len(v) if v else 0.0) for k, v in strips.items()}


def placed_way(tris, e, quarter):
    """D-956: the way a flight goes AS PLACED: the side one steps on from is the one the quarter turns to face south (edge `quarter`, as
    `stairs_entry` numbers them); the flight is a way up when that side is lower than the far side (edge `quarter` + 2), a way down when it
    is higher, None when both are level."""
    mean = edge_means(tris, e)
    near, far = mean[quarter % 4], mean[(quarter + 2) % 4]
    return "up" if near < far else "down" if near > far else None


BACKING_DARK = 0.62      # vermilion-gym-machines: a wall picture's backing panel is darker than this share of its median brightness,
BACKING_AREA = (0.04, 0.45)      # takes this share of the picture, in a block with its edge on the picture's edge (a rivet is no panel)


def plain_wall(source, target):
    """vermilion-gym-machines (census R6, the dark slabs): a wall picture of Let's Go's that holds a dark backing panel (t006gym01's pillar01: a rectangle in a
    corner for a machine to stand in front of) is copied with the panel filled from the plain wall beside it, vertically; any other picture is copied as it is.
    The room's wall is that picture repeated all along, so the panel showed on every wall as a dark slab where no machine stands."""
    from PIL import Image
    im = Image.open(source)
    rgb = im.convert('RGB')
    w, h = rgb.size
    k = max(1, min(w, h) // 64)
    small = rgb.reduce(k).convert('L')
    sw, sh = small.size
    lum = list(small.getdata())
    med = sorted(lum)[len(lum) // 2]
    dark = [(i % sw, i // sw) for i, v in enumerate(lum) if v < BACKING_DARK * med]
    if dark:
        x0, x1 = min(p[0] for p in dark), max(p[0] for p in dark) + 1
        y0, y1 = min(p[1] for p in dark), max(p[1] for p in dark) + 1
        box = (x1 - x0) * (y1 - y0)
        share = box / (sw * sh)
        edge = x0 == 0 or y0 == 0 or x1 == sw or y1 == sh
        part = (x1 - x0) <= 0.75 * sw and (y1 - y0) <= 0.75 * sh      # a skirting along the whole picture is the wall's own, not a panel
        if edge and part and BACKING_AREA[0] <= share <= BACKING_AREA[1] and len(dark) >= 0.85 * box:
            marked = set(dark)
            cols = [x for x in range(x0, x1) if sum((x, y) in marked for y in range(y0, y1)) >= 0.8 * (y1 - y0)]      # the panel itself: its soft shadow
            rows = [y for y in range(y0, y1) if sum((x, y) in marked for x in range(x0, x1)) >= 0.8 * (x1 - x0)]      # round it is not part of it
            rx0, rx1 = min(cols) * k, min(w, (max(cols) + 1) * k)
            ry0, ry1 = max(0, (min(rows) - 1) * k), min(h, (max(rows) + 1) * k)      # one step more above it
            band = ry1 - ry0
            out = im.copy()
            if ry0 - band >= 0:
                out.paste(im.crop((rx0, ry0 - band, rx1, ry0)), (rx0, ry0))
            elif ry1 + band <= h:
                out.paste(im.crop((rx0, ry1, rx1, ry1 + band)), (rx0, ry0))
            else:
                shutil.copy2(source, target)
                return
            gf2glb.save_picture(out, target)
            return
    shutil.copy2(source, target)


HUNG_FROM = 1.5 * UNIT      # vermilion-gym-machines: a unit of a borrowed piece whose lowest point is this high over the piece's floor ...
HUNG_GAP = 0.5 * UNIT       # ... with no unit of the piece within this far under it hangs from its own scene's ceiling
HANGING_KINDS = ("machine",)      # the pieces it is cut from: a machine stands on the floor (a vent or a flight of stairs has parts high over nothing by design)


def without_hanging(tris, floor):
    """vermilion-gym-machines (census R6): the units of a piece taken from another building's model (a piece of one room is cut from a whole scene) that hang
    from that scene's ceiling are left out. A unit is a set of triangles that share vertex positions; it hangs when its lowest point is HUNG_FROM or more over
    `floor` and no other unit under its footprint ends within HUNG_GAP under it (a unit stacked on another, or a poster at a wall's height, stays).
    Returns (the triangles kept, [the lowest y of each unit left out])."""
    pos = lambda t, k: t[2][0][t[1][k]]
    key = lambda p: (round(p[0], 2), round(p[1], 2), round(p[2], 2))
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    for t in tris:
        ks = [key(pos(t, k)) for k in range(3)]
        for k in ks[1:]:
            parent[find(k)] = find(ks[0])
    units = {}
    for t in tris:
        units.setdefault(find(key(pos(t, 0))), []).append(t)
    boxes = {}
    for u, ts in units.items():
        ps = [pos(t, k) for t in ts for k in range(3)]
        boxes[u] = (min(p[0] for p in ps), max(p[0] for p in ps), min(p[1] for p in ps), max(p[1] for p in ps), min(p[2] for p in ps), max(p[2] for p in ps))
    hung = set()
    for u, b in boxes.items():
        if b[2] - floor < HUNG_FROM:
            continue
        under = [o[3] for v, o in boxes.items() if v != u and o[0] < b[1] and o[1] > b[0] and o[4] < b[5] and o[5] > b[4] and o[3] <= b[2] + 1e-6]
        if b[2] - max(under, default=floor) >= HUNG_GAP:
            hung.add(u)
    if not hung:
        return tris, []
    return [t for u, ts in units.items() if u not in hung for t in ts], [boxes[u][2] for u in sorted(hung)]


def raised(tris, reach):
    """N5 (gate-1f-stair): triangles stretched upward about their lowest point until they stand `reach` high (a flight lower than the floor it leads to); the
    plan is not touched. `tris` itself where they reach it."""
    used = [t[2][0][v][1] for t in tris for v in t[1]]
    low, high = min(used), max(used)
    if high - low >= reach - 1e-9 or high - low <= 1e-9:
        return tris
    k = reach / (high - low)

    def upright(n, k=k):
        x, y, z = n[0], n[1] / k, n[2]
        length = math.sqrt(x * x + y * y + z * z) or 1.0
        return (x / length, y / length, z / length)
    memo, out = {}, []
    for mi, f, cols, nr in tris:
        if id(cols) not in memo:
            pos = [(p[0], low + (p[1] - low) * k, p[2]) + tuple(p[3:]) for p in cols[0]]
            memo[id(cols)] = (cols.moved(pos) if hasattr(cols, 'moved') else {**cols, 0: pos}, Normals(lambda nr=nr: [upright(n) for n in nr]))
        c2, nn = memo[id(cols)]
        out.append((mi, f, c2, nn))
    return out


def turned(tris, quarter, centre):
    """Triangles with positions and normals turned about y by `quarter` quarter turns (+x -> +z for 1) about the
    centre, with fresh columns per source mesh."""
    if quarter % 4 == 0:
        return tris
    a = quarter * math.pi / 2
    ca, sa = round(math.cos(a)), round(math.sin(a))
    cx, cz = centre
    memo, out = {}, []
    for mi, f, cols, nr in tris:
        key = id(cols)
        if key not in memo:
            pos = []
            for p in cols[0]:
                x, z = p[0] - cx, p[2] - cz
                pos.append((x * ca - z * sa + cx, p[1], x * sa + z * ca + cz) + tuple(p[3:]))
            memo[key] = (cols.moved(pos), Normals(lambda nr=nr: [(n[0] * ca - n[2] * sa, n[1], n[0] * sa + n[2] * ca) for n in nr]))
        c2, nn = memo[key]
        out.append((mi, f, c2, nn))
    return out


class CutColumns(Mapping):
    """The vertex columns of the triangles a cut made (`clip_to_window`): {kind: [one tuple a vertex]}, positions under 0, and only the
    columns a piece is written with besides its normals (piece_from_tris: UVs 3 and 4, colours 7). `moved` as Columns' (`turned`)."""

    def __init__(self, cols):
        self.cols = cols

    def __getitem__(self, kind):
        return self.cols[kind]

    def __iter__(self):
        return iter(self.cols)

    def __len__(self):
        return len(self.cols)

    def moved(self, positions):
        return CutColumns({**self.cols, 0: positions})


CUT_KINDS = (3, 4, 7)


BODY_KINDS = ("kitchen",)    # kitchen-needs-body: the kinds whose piece is a body with fronts; a row of doors alone is no piece of them


def has_top(tris, outline, share=0.25):
    """kitchen-needs-body: whether the triangles (as `Model.triangles` gives them) hold upward-facing surface of at least `share` of the outline's floor area
    (outline (x0, x1, z0, z1)): a unit with a counter top or a lid has its body, a row of doors has none."""
    flat = 0.0
    for _, f, cols, _nr in tris:
        a, b, c = (cols[0][v] for v in f)
        u, w = (b[0] - a[0], b[1] - a[1], b[2] - a[2]), (c[0] - a[0], c[1] - a[1], c[2] - a[2])
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        length = math.sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
        if length > 0 and abs(n[1]) / length > 0.7:
            flat += abs(n[1]) / 2
    return flat > 0 and flat >= share * (outline[1] - outline[0]) * (outline[3] - outline[2])      # (a flat sheet of doors has an outline of no area)


def bodied_groups(mdl, groups, kind, fixed):
    """kitchen-needs-body: of the lump groups a part offers a piece of `kind`, a kitchen's keep only those with a body (a top over their outline): a kitchen
    piece without a body is no kitchen, and the room's next place (another building's, the kit's) gives its cells a whole one. A room the newest release
    shipped (`fixed`) keeps its pieces as shipped."""
    if kind not in BODY_KINDS or fixed:
        return groups
    return [g for g in groups if group_has_top(mdl, g)]


def group_has_top(mdl, g):
    """kitchen-needs-body: whether the lump group `g` (an object made by `lump_groups`) has a top over the outline of its lumps; a whole figure (`figure_copies`: a part made of the
    same unit twice) was made of no lumps and is asked by its own outline."""
    if g not in mdl.group_of:
        (x0, x1), _, (z0, z1) = mdl.extent([g])
        return has_top(mdl.objects[g][1], (x0, x1, z0, z1))
    bone, members = mdl.group_of[g]
    boxes = [mdl.lumps(bone)[j][0] for j in members]
    outline = (min(b[0] for b in boxes), max(b[1] for b in boxes), min(b[2] for b in boxes), max(b[3] for b in boxes))
    return has_top(mdl.objects[g][1], outline)


def clip_to_window(tris, window):
    """D-1104: triangles cut by four vertical planes to `window` ((x0, x1), (z0, z1), the model's units; height is never cut). A triangle wholly
    inside is kept as it is, its own vertices untouched; one wholly outside is dropped; one that crosses a plane is clipped (room_cover._clip_poly,
    Sutherland-Hodgman) and fanned into triangles, whose new vertices lie on the plane, each column (position, normal, UVs, colour) interpolated
    along the triangle's own edge: no vertex is moved or scaled.
    The cut faces are capped, so the inside of the steps never shows: each edge a clipped face leaves on a plane (the steps' outline in that plane:
    tread tops, nosings, risers) is closed by an upright quad in the plane down to the piece's lowest point, in that face's own material, its
    colours and UVs those of the edge (carried straight down), facing out of the window.
    Returns the triangles (caps included), how many were clipped and how many cap quads were made."""
    (x0, x1), (z0, z1) = window
    planes = ((0, x0, False), (0, x1, True), (2, z0, False), (2, z1, True))
    outward = ((-1.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 0.0, 1.0))
    out, clipped, made_cols, edges = [], 0, {}, []

    def columns_for(cols, kinds):
        if id(cols) not in made_cols:
            made_cols[id(cols)] = (CutColumns({0: [], **{k: [] for k in kinds}}), [])
        return made_cols[id(cols)]

    def add(cut, normals, kinds, widths, recs, normal=None):
        first = len(normals)
        for r in recs:
            cut.cols[0].append(r[0:3])
            n = normal or r[3:6]
            length = math.sqrt(sum(c * c for c in n)) or 1.0
            normals.append(tuple(c / length for c in n))
            at = 6
            for k, wdt in zip(kinds, widths):
                cut.cols[k].append(r[at:at + wdt])
                at += wdt
        return first

    def area(poly):
        n = [0.0, 0.0, 0.0]
        for i in range(1, len(poly) - 1):
            u = [poly[i][k] - poly[0][k] for k in range(3)]
            w = [poly[i + 1][k] - poly[0][k] for k in range(3)]
            n = [n[0] + u[1] * w[2] - u[2] * w[1], n[1] + u[2] * w[0] - u[0] * w[2], n[2] + u[0] * w[1] - u[1] * w[0]]
        return math.sqrt(sum(c * c for c in n)) / 2
    for mi, f, cols, nr in tris:
        ps = [cols[0][v] for v in f]
        if all(x0 <= p[0] <= x1 and z0 <= p[2] <= z1 for p in ps):
            out.append((mi, f, cols, nr))
            continue
        kinds = [k for k in CUT_KINDS if k in cols]
        widths = [len(cols[k][f[0]]) for k in kinds]
        poly = [tuple(cols[0][v][:3]) + tuple(nr[v]) + tuple(float(x) for k in kinds for x in cols[k][v]) for v in f]
        for axis, bound, below in planes:
            poly = room_cover._clip_poly(poly, axis, bound, below)
            if len(poly) < 3:
                break
        if len(poly) < 3 or area(poly) < 1e-6:
            continue   # wholly outside, or only an edge or a point of it on a plane
        clipped += 1
        cut, normals = columns_for(cols, kinds)
        first = add(cut, normals, kinds, widths, poly)
        for i in range(1, len(poly) - 1):
            out.append((mi, (first, first + i, first + i + 1), cut, normals))
        for i, a in enumerate(poly):
            b = poly[(i + 1) % len(poly)]
            for pl, (axis, bound, _) in enumerate(planes):
                if abs(a[axis] - bound) < 1e-3 and abs(b[axis] - bound) < 1e-3 and (abs(a[0] - b[0]) + abs(a[2] - b[2])) > 1e-6:
                    edges.append((pl, a, b, mi, cols, kinds, widths))
    capped = 0
    if edges:
        floor = min(t[2][0][v][1] for t in out for v in t[1])
        for pl, a, b, mi, cols, kinds, widths in edges:
            if a[1] - floor < 1e-6 and b[1] - floor < 1e-6:
                continue   # an edge on the floor closes nothing
            down = [r[:1] + (floor,) + r[2:] for r in (b, a)]
            quad = [a, b] + down
            # wound to face out of the window as its normal does (room_cover.open_low_end reads a face's way from its winding)
            u = [down[0][k] - a[k] for k in range(3)]    # the quad's two diagonals: its facing even where one corner is on the floor
            w = [down[1][k] - b[k] for k in range(3)]
            facing = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
            if sum(f * o for f, o in zip(facing, outward[pl])) < 0:
                quad.reverse()
            cut, normals = columns_for(cols, kinds)
            first = add(cut, normals, kinds, widths, quad, outward[pl])
            for i, j, k in ((0, 1, 2), (0, 2, 3)):
                if area([quad[i], quad[j], quad[k]]) > 1e-6:   # (an edge with one end on the floor closes a triangle, not a quad)
                    out.append((mi, (first + i, first + j, first + k), cut, normals))
            capped += 1
    return out, clipped, capped


def treads_of(tris):
    """The up-facing faces of a flight (its tread tops, a landing, a rail's top): [(points, height)], a face whose normal is within about 25 degrees
    of straight up."""
    out = []
    for t in tris:
        p = [t[2][0][v] for v in t[1]]
        u = [p[1][k] - p[0][k] for k in range(3)]
        w = [p[2][k] - p[0][k] for k in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        length = math.sqrt(sum(c * c for c in n)) or 1.0
        if n[1] / length > 0.9:
            out.append((p, sum(q[1] for q in p) / 3))
    return out


def plan_cells(laid, kind):
    """The cells the plan lays a kind's pieces on: each piece's box of cells in the frame of the side it is stepped on from (across, along), the
    set of them. Its own cells only: the plan's `size` of a stairs also counts its first step (RC-31: the warp cell beside it), which the game
    draws as floor or as a riser of its own, never as the piece (presentation.rs lays a stairs piece on its cells' box)."""
    out = set()
    for p in laid:
        if p["kind"] == kind:
            xs, zs = [c[0] for c in p["cells"]], [c[1] for c in p["cells"]]
            w, d = max(xs) - min(xs) + 1, max(zs) - min(zs) + 1
            out.add((w, d) if p["side"] in ("south", "north") else (d, w))
    return out


def cells_window(tris, e, entry, cells):
    """D-1104: the floor window of a flight laid on `cells` (across, along: in cells) unscaled. `entry` is the side one steps on from, numbered as
    edge_means numbers the sides (0 the +z side, 1 +x, 2 -z, 3 -x; `made`'s quarter for a stairs). Along the run: from the flight's own end at its
    entry, as many cells in as the plan has (all of it where it is no longer). Across: as many cells as the plan has about the middle of its steps
    (all of it where it is no wider): the median of the middles of its up-facing levels that reach into the run kept (the treads, each level once;
    a rail beside them does not move it). ((x0, x1), (z0, z1)), the model's units."""
    run = 2 if entry in (0, 2) else 0
    across = 2 - run
    lo, hi = e[run]
    length = cells[1] * UNIT
    span_run = (lo, hi) if hi - lo <= length + 1e-6 else (hi - length, hi) if entry in (0, 1) else (lo, lo + length)
    a0, a1 = e[across]
    width = cells[0] * UNIT
    if a1 - a0 <= width + 1e-6:
        span_across = (a0, a1)
    else:
        levels = {}
        for p, y in treads_of(tris):
            if max(q[run] for q in p) > span_run[0] + 1e-6 and min(q[run] for q in p) < span_run[1] - 1e-6:
                lv = levels.setdefault(round(y, 1), [math.inf, -math.inf])
                lv[0], lv[1] = min(lv[0], min(q[across] for q in p)), max(lv[1], max(q[across] for q in p))
        if not levels:
            raise ValueError("cells_window: a flight with no tread in the run it is cut to")
        mids = sorted((a + b) / 2 for a, b in levels.values())
        mid = (mids[(len(mids) - 1) // 2] + mids[len(mids) // 2]) / 2
        span_across = (mid - width / 2, mid + width / 2)
    return (span_run, span_across) if run == 0 else (span_across, span_run)


FLIGHT_LEVELS = 4          # a flight of stairs has treads at four heights or more; a rail, a frame, a wall panel's top has three at most
FLIGHT_GAP = 0.5 * UNIT    # the flights one part holds apart stand at least this far from each other on the floor (`flights_apart`)


def tread_levels(tris):
    """D-1023: the heights a part's treads stand at: its up-facing faces (`treads_of`), counted at a height (to 2 cm) where they cover 0.15 m2 or
    more (a tread a metre wide and 15 cm deep; a rail's or a frame's top is narrower). Sorted, in the model's units."""
    area = {}
    for p, y in treads_of(tris):
        u = [p[1][k] - p[0][k] for k in range(3)]
        w = [p[2][k] - p[0][k] for k in range(3)]
        a = math.sqrt((u[1] * w[2] - u[2] * w[1]) ** 2 + (u[2] * w[0] - u[0] * w[2]) ** 2 + (u[0] * w[1] - u[1] * w[0]) ** 2) / 2
        level = round(y / 2) * 2
        area[level] = area.get(level, 0.0) + a
    return sorted(y for y, a in area.items() if a >= 0.15 * UNIT * UNIT)


def is_flight(tris):
    """D-1023: whether triangles are a flight of stairs: treads at FLIGHT_LEVELS heights or more (Silph Co.'s stair set holds a frame, a wall
    panel and a rail beside its two flights; none of them is one)."""
    return len(tread_levels(tris)) >= FLIGHT_LEVELS


def flights_apart(tris):
    """D-1023, D-1104: the flights one part holds apart on the floor (the Pokemon Tower's stair0N_00 is one mesh: the way up at one end of the
    room, the well down at the other): its up-facing faces grouped by where they stand (faces FLIGHT_GAP or less apart on the floor are of one
    group), a group whose treads stand at FLIGHT_LEVELS heights or more a flight; each flight is the part cut by vertical planes
    (`clip_to_window`) to its group's floor box widened by half FLIGHT_GAP. [] when the part holds fewer than two flights."""
    ups = []
    for t in tris:
        p = [t[2][0][v] for v in t[1]]
        u = [p[1][k] - p[0][k] for k in range(3)]
        w = [p[2][k] - p[0][k] for k in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        if n[1] / (math.sqrt(sum(c * c for c in n)) or 1.0) > 0.9:
            ups.append((t, (min(q[0] for q in p), max(q[0] for q in p), min(q[2] for q in p), max(q[2] for q in p))))
    head = list(range(len(ups)))

    def top(i):
        while head[i] != i:
            head[i] = head[head[i]]
            i = head[i]
        return i
    grid = {}
    for i, (_, (x0, x1, z0, z1)) in enumerate(ups):
        for gx in range(math.floor(x0 / FLIGHT_GAP), math.floor(x1 / FLIGHT_GAP) + 1):
            for gz in range(math.floor(z0 / FLIGHT_GAP), math.floor(z1 / FLIGHT_GAP) + 1):
                grid.setdefault((gx, gz), []).append(i)
    for (gx, gz), here in grid.items():
        near = {j for dx in (-1, 0, 1) for dz in (-1, 0, 1) for j in grid.get((gx + dx, gz + dz), ())}
        for i in here:
            a = ups[i][1]
            for j in near:
                b = ups[j][1]
                if top(i) != top(j) and max(a[0] - b[1], b[0] - a[1]) <= FLIGHT_GAP and max(a[2] - b[3], b[2] - a[3]) <= FLIGHT_GAP:
                    head[top(i)] = top(j)
    groups = {}
    for i in range(len(ups)):
        groups.setdefault(top(i), []).append(i)
    flights = [g for g in groups.values() if is_flight([ups[i][0] for i in g])]
    if len(flights) < 2:
        return []
    out = []
    for g in sorted(flights, key=lambda g: min((ups[i][1][0], ups[i][1][2]) for i in g)):
        x0, z0 = min(ups[i][1][0] for i in g) - FLIGHT_GAP / 2, min(ups[i][1][2] for i in g) - FLIGHT_GAP / 2
        x1, z1 = max(ups[i][1][1] for i in g) + FLIGHT_GAP / 2, max(ups[i][1][3] for i in g) + FLIGHT_GAP / 2
        out.append(clip_to_window(tris, ((x0, x1), (z0, z1)))[0])
    return out


def pictured_stairs(own, words, held):
    """BUG-491ee0d8: the room's stairs parts that Let's Go names only by their pictures. A part whose name is a hash (HASH: no name of its own,
    so the candidate search never reads it) and that no named part holds (it hangs from one of the model's top nodes, as the Underground Path
    tunnels' flights hang from underground0N_00_model) is a stairs part when a material of its triangles names stairs (`words`: the tunnels'
    stair01_com_chika, their two flights up at the tunnel's two ends). A hashed part under a named part is that part's, read by its name or
    not at all (the Celadon Condominiums' flights under t007r010N_step01, the Pokemon Tower's under stair0N_00, Silph Co.'s under stairsup_N);
    and a part a stairs part already counted holds (`held`: the bones under those parts) is never read twice. [bone], in the model's order."""
    bones = own.m["bones"]
    out = []
    for i, b in enumerate(bones):
        if i in held or not HASH.match(b["name"]) or i not in own.meshes:
            continue
        if b["parent"] >= 0 and bones[b["parent"]]["parent"] >= 0:
            continue      # a named part holds it
        mats = {own.m["materials"][t[0]]["name"] or "" for t in own.triangles([i])}
        if any(set(words) & tokens(n) for n in mats):
            out.append(i)
    return out


def own_flights(own, words):
    """D-1023: the room's own flights, each with its way: [(object, way)], and the stairs parts they were read from (for a stop's message).
    Each stairs part of the room's model (`candidates`) is a flight, or holds several: a part holding flights apart on the floor
    (`flights_apart`: the Pokemon Tower's stair0N_00, its way up at one end of the room and its well down at the other, casing and rails with
    each) gives each of them, cut out of it as an object of the model ('part#flightN'), and so does a part RC-16 leaves out whole as the
    room's wall when it is the room's flights (the S.S. Anne 1F corridor's one mesh, its way up as tall as the wall); else a part with two
    flights or more under it (Silph Co.'s kaidan_set_N: its stairsup_N and stairsdown_N, beside its frame and wall panel) gives each of them;
    else the part is one flight, or none (a frame, a rail: treads at fewer than FLIGHT_LEVELS heights). A part's way is its whole part's
    (D-956, `flight_way` of its extent); a flight cut out of a part has its own. The parts are the stairs candidates and, after them, the parts
    Let's Go names only by their pictures (`pictured_stairs`, BUG-491ee0d8). Worked out once per model."""
    if getattr(own, "own_flights_cache", None) is not None:
        return own.own_flights_cache
    flights, parts = [], []

    def under(b):
        out = []
        for c in own.children.get(b, []):
            tris, e, _, _ = made(own, [c], True)
            out += [c] if e is not None and is_flight(tris) else under(c)
        return out
    named = [o for _, o, _ in own.candidates(words, True)]
    held = {j for o in named for j in own.under(own.objects[o][0] if o in own.objects else o)}
    for o in named + pictured_stairs(own, words, held):
        tris, e_m, _, _ = made(own, [o], True)
        walled = e_m is None   # RC-16 left all of it out as the room's wall: a part as tall as the wall may still be the room's flights
        apart = flights_apart(own.triangles([o]) if walled else tris)
        sub = under(o) if o not in own.objects and not walled else []
        if apart:
            # (the S.S. Anne 1F corridor's one mesh holds its way up and its way down, the way up as tall as the wall: they are its flights, no wall)
            bone, _, k = own.objects[o] if o in own.objects else (o, None, None)
            got = []
            for i, kept in enumerate(apart):
                obj = len(own.m["bones"]) + len(own.objects)
                own.objects[obj] = (bone, kept, f"flight{i}" if k is None else f"{k}flight{i}")
                got.append((obj, flight_way(own.extent([obj]))))
            parts.append(f"{own.name(o)} (holds {len(got)} flights apart: " + ", ".join(f"{own.name(c)} a way {w}" for c, w in got) + ")")
        elif len(sub) >= 2:
            got = [(c, flight_way(own.extent([c]))) for c in sub]
            parts.append(f"{own.name(o)} (a set of {len(sub)} flights: " + ", ".join(f"{own.name(c)} a way {w}" for c, w in got) + ")")
        elif walled or not is_flight(tris):
            why = "nothing as made: RC-16 leaves it out as the room's wall" if walled else f"no flight: treads at {len(tread_levels(tris))} heights"
            parts.append(f"{own.name(o)} ({why})")
            continue
        else:
            got = [(o, flight_way(own.extent([o])))]      # (a candidate's extent is this one: `find_candidates`)
            parts.append(f"{own.name(o)} (a way {got[0][1]})")
        flights += got
    own.own_flights_cache = (flights, parts)
    return flights, parts


def alike(own, objs):
    """Whether flights are one flight made again (Rocket Hideout B1F's two wells, one per way down): the same steps (treads at the same heights,
    `tread_levels`), the same size on the floor as made, to a centimetre, and the same count of triangles. How high the flight stands over its
    top tread may differ: Rocket Hideout B2F's two flights up are one flight, vertex for vertex, but for the six corners of their casing's top
    (2.94 m in one, 2.77 m in the other)."""
    shapes = set()
    for o in objs:
        tris, e, q, _ = made(own, [o], True)
        shapes.add((len(tris), round(e[0][1] - e[0][0]), round(e[2][1] - e[2][0]), tuple(tread_levels(tris))))
    return len(shapes) == 1


def without_door_frame(tris, materials, run, floor):
    """ROOMS row 11 (the Pokemon Tower's tall frame behind the stair): a flight's stairwell has its side walls, and at one end of the run a thin door frame that stands
    far higher than they do. A cut flight keeps the side walls and loses the frame: where the wall-named triangles that reach above two cells all lie in one thin slab of
    the run (0.25 cell), every wall-named triangle wholly inside that slab is left out. `run`: the axis of the run (0 x, 2 z); `floor`: the flight's lowest height."""
    def walled(t):
        return t[0] < len(materials) and 'wall' in (materials[t[0]].get('name') or '').lower()

    def along(t):
        return [t[2][0][v][run] for v in t[1]]
    high = [c for t in tris if walled(t) and max(t[2][0][v][1] for v in t[1]) > floor + 2 * UNIT for c in along(t)]
    if not high:
        return tris
    # (the frame's jambs stand at one end: a wall that high along the whole run is the room's own, and stays)
    low, top = min(high), max(high)
    if top - low > 0.25 * UNIT:
        return tris
    return [t for t in tris if not (walled(t) and min(along(t)) >= low - 0.5 and max(along(t)) <= top + 0.5)]


def cut_to_cells(own, name, kind, laid, words):
    """D-1023, D-1104: the piece of a stairs kind of STAIRS_CUT: the room's own flight of the kind's way (`own_flights`: its one flight that goes
    that way, or one of flights alike) on the plan's cells (`plan_cells`; where the plan lays the kind on cells of more than one size, the least
    of them on each axis, which fits every one unscaled), never scaled: whole where it fits them as made (its entry looking south, `made`), else
    cut by vertical planes to them (`cells_window`, `clip_to_window`) from its entry and kept as a new object of the model ('part#Ncut'), made
    with the flight's own quarter turns. It is checked to lie within its cells and to go the kind's way from the side it is stepped on from.
    Stops by name when the room's model has no flight of that way, or more than one that are not alike (D-1023: that row comes back with its
    parts), or its cut fails a check. Returns the pick's `found` and the manifest's record of the cut (None for a flight taken whole)."""
    way = "down" if kind.endswith("down") else "up"
    sizes = plan_cells(laid, kind)
    if not sizes:
        raise SystemExit(f"rooms: {name}: {kind}: the plan lays no piece of it (D-1023)")
    cells = (min(s[0] for s in sizes), min(s[1] for s in sizes))
    flights, parts = own_flights(own, words)
    mine = [o for o, w in flights if w == way]
    if not mine or not alike(own, mine):
        raise SystemExit(f"rooms: {name}: {kind}: the room's own model {own.key} has {len(mine)} flights that go {way}, not one; its stairs parts: {', '.join(parts) or 'none'} (D-1023)")
    flight = mine[0]
    tris, e, q, _ = made(own, [flight], True)
    run = 2 if q in (0, 2) else 0
    size = ((e[2 - run][1] - e[2 - run][0]) / UNIT, (e[1][1] - e[1][0]) / UNIT, (e[run][1] - e[run][0]) / UNIT)
    record = {"flight": own.name(flight), "way": way, "flight_size": [round(v, 3) for v in size], "cells": [cells[0], cells[1]]}
    fits = size[0] <= cells[0] + 1e-6 and size[2] <= cells[1] + 1e-6
    low_one = way == "up" and e[1][1] - e[1][0] < STAIRS_REACH      # N5: the room's own flight, raised to the floor it leads to, never another room's
    if fits and not low_one:
        how = f"own room, D-1023: its flight {own.name(flight)} ({size[0]:.2f} wide, {size[2]:.2f} long, a way {way}) fits its {cells[0]} x {cells[1]} cells unscaled"
        return (own, flight, own.extent([flight]), None, None, 1.0, how), None
    if fits:
        window, kept, clipped, capped = ((e[0][0], e[0][1]), (e[2][0], e[2][1])), tris, 0, 0
    else:
        window = cells_window(tris, e, q, cells)
        kept, clipped, capped = clip_to_window(tris, window)
    if not kept:
        raise SystemExit(f"rooms: {name}: {kind}: {own.name(flight)} keeps no triangle in its cells' window {window} (D-1104)")
    kept = without_door_frame(kept, own.m.get("materials", ()), run, e[1][0])
    if way == "up":      # after the cut, which may take the flight's top: what is kept stands to the reach
        lower = raised(kept, STAIRS_REACH)
        low_one, kept = low_one or lower is not kept, lower
    bone, _, k = own.objects[flight] if flight in own.objects else (flight, None, None)
    obj = len(own.m["bones"]) + len(own.objects)
    own.objects[obj] = (bone, kept, "cut" if k is None else f"{k}cut")
    QUARTER[(name, own.key, own.name(obj))] = q
    cut, e_c, q_c, _ = made(own, [obj], True)
    w, d = (e_c[2 - run][1] - e_c[2 - run][0]) / UNIT, (e_c[run][1] - e_c[run][0]) / UNIT
    if w > cells[0] + 1e-6 or d > cells[1] + 1e-6:
        raise SystemExit(f"rooms: {name}: {kind}: the cut of {own.name(flight)} is {w:.3f} x {d:.3f} cells, more than its {cells[0]} x {cells[1]} (D-1104)")
    placed = turned(cut, q_c, ((e_c[0][0] + e_c[0][1]) / 2, (e_c[2][0] + e_c[2][1]) / 2))
    pts = [t[2][0][v] for t in placed for v in t[1]]
    if placed_way(placed, tuple((min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3)), 0) != way:
        raise SystemExit(f"rooms: {name}: {kind}: the cut of {own.name(flight)} does not go {way} from the side it is stepped on from (D-1104)")
    record.update({"window": [[round(v / UNIT, 3) for v in window[0]], [round(v / UNIT, 3) for v in window[1]]], "entry": q, "clipped": clipped, "caps": capped})
    how = (f"own room, D-1104: its flight {own.name(flight)} ({size[0]:.2f} wide, {size[2]:.2f} long, a way {way}) does not fit its {cells[0]} x {cells[1]} "
           f"cells: cut to them from its entry, unscaled: {clipped} triangles clipped on the planes, {capped} cap quads close the cut faces")
    if low_one:
        how += f"; raised to the {STAIRS_REACH / UNIT:.2f} it leads to (N5)"
    return (own, obj, own.extent([obj]), None, None, 1.0, how), record


def fitting_flight(kind, cells, words, places, model, side, group):
    """D-1023 when the room's own model has no flight of the kind's way to cut: a flight of another room that fits the cells (across, along)
    whole and unscaled, as made (its entry looking south). Places in RC-3's order after the room's own (`places`: the field kit, the same
    kind of building, every other); in the first with one, the nearest in size (`size_cost`). It is a flight (`is_flight`) of the kind's
    way (D-956) that stands over at least half its cells (`stands_over`); a way up also reaches the height it leads to (`way_up_whole`, the
    0.17.2 test of a flight taken whole). Returns (model, part, place, (wide, long)) or None."""
    way = "down" if kind.endswith("down") else "up"
    for place, keys in places:
        best = None
        for key in keys:
            if not getattr(model, "may_hold", lambda key, words: True)(key, words):
                continue      # no part of it can be a flight's candidate: not read
            try:
                mdl = model(key)
            except MemoryError:
                raise
            except Exception:
                continue
            for _, bone, e in mdl.candidates(words, True):
                if flight_way(e) != way:
                    continue
                tris, e_m, q, _ = made(mdl, [bone], True)
                if e_m is None:
                    continue
                run = 2 if q in (0, 2) else 0
                w, d = (e_m[2 - run][1] - e_m[2 - run][0]) / UNIT, (e_m[run][1] - e_m[run][0]) / UNIT
                if w > cells[0] + 1e-6 or d > cells[1] + 1e-6 or not is_flight(tris):
                    continue
                if not (way_up_whole(mdl, bone, kind, (1.0, 1.0), side, group) if way == "up" else group and stands_over(mdl, bone, (1.0, 1.0), side, group) >= 0.5):
                    continue
                cost = size_cost(e_m, q, cells)
                if best is None or cost < best[0]:
                    best = (cost, mdl, bone, (round(w, 3), round(d, 3)))
        if best:
            return best[1], best[2], place, best[3]
    return None


def stairs_on_cells(own, name, kind, laid, words, places, model, side, group):
    """D-1023, D-1104: a stairs kind of STAIRS_CUT is drawn on the plan's own cells, never scaled: the room's own flight of its way cut to them
    (`cut_to_cells`); where the room has none to cut, a flight of another room that fits them whole (`fitting_flight`); where none fits, no
    flight: the caller then keeps the line's own pick if the game draws it at half or more on the cells (#1104, `line_kept`), else no piece:
    its cells keep the room's floor (the game closes a way down's well with it, rooms.rs close_undrawn_stairwells) and the manifest lists the
    kind with the room's stairs parts (`left_out`). Returns the pick's `found` (None when no flight fits) and the manifest's record: the cut's
    (cut_to_cells), None for a flight taken whole, or the no-flight record (why, cells, parts)."""
    try:
        return cut_to_cells(own, name, kind, laid, words)
    except SystemExit as stop:
        why = str(stop).replace(f"rooms: {name}: {kind}: ", "")
    sizes = plan_cells(laid, kind)
    cells = (min(s[0] for s in sizes), min(s[1] for s in sizes)) if sizes else (0, 0)
    other = fitting_flight(kind, cells, words, places, model, side, group)
    if other:
        mdl, bone, place, (w, d) = other
        how = f"{place}, D-1023: {why}; {mdl.name(bone)} ({w:.2f} wide, {d:.2f} long) fits its {cells[0]} x {cells[1]} cells whole, unscaled"
        return (mdl, bone, mdl.extent([bone]), None, None, 1.0, how), None
    _, parts = own_flights(own, words)
    return None, {"why": f"D-1023: {why}; no flight of another room fits its {cells[0]} x {cells[1]} cells whole", "cells": [cells[0], cells[1]], "parts": parts}


SEE_THROUGH_SKIPPED = True   # lorelei-glass-walls: the rule can be read off (the count of the rooms it changes asks both ways)
GREY = 12   # the widest spread between a picture's red, green and blue (0..255) that still reads as grey


_GREY = {}      # (path, its time and size) -> is_grey's answer: `see_through` asks it for every triangle of a blended material (28,900 in the Saffron Gym)


def is_grey(path):
    """Whether the picture at `path` is a grey pane: grey (a reflection map, no colour) and covering its surface (no fully clear pixel: a decal such as
    a Center's bubble panel has clear pixels around its drawing), judged on a 32 by 32 sample. A missing picture is not."""
    try:
        from PIL import Image
        now = os.stat(path)
        key = (path, now.st_mtime_ns, now.st_size)
        if key not in _GREY:
            with Image.open(path) as im:
                px = list(im.convert("RGBA").resize((32, 32)).getdata())
            _GREY[key] = max(max(c[:3]) - min(c[:3]) for c in px) <= GREY and min(c[3] for c in px) > 0
    except (OSError, ImportError):
        return False
    return _GREY[key]


def see_through(mat, model=None, texdir=None):
    """lorelei-glass-walls: a window's glass is no picture of a wall, a floor or a skirting: a material drawn by the window shader (FieldWindowShader), or
    drawn blended (BlendMode other than 0) with a grey picture that covers its surface (a reflection map: the grey bands of Lorelei's house, the black quilting of the gates'
    upper floors). A blended picture with colour (the Hall of Fame's floor) or with clear pixels (a Center's bubble panel, a decal) is a surface and stays. By how the material is drawn
    and what its picture is, never by its name."""
    if not SEE_THROUGH_SKIPPED:
        return False
    if (mat.get("shader") or "") == "FieldWindowShader":
        return True
    if (mat.get("values") or {}).get("BlendMode", 0) == 0 or model is None or texdir is None:
        return False
    sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
    t = gf2glb.tex_name(model.m, mat, sh) if sh else None
    return bool(t) and is_grey(os.path.join(texdir, t + ".png"))


def base_texture(model, texdir, bone, level=False, sampler=None):
    """The picture most of a surface's triangles use, and how many cells one repeat of it covers. `sampler` names the picture slot to read when the
    material's shader has no base picture of the kinds gf2glb.choose knows (a water shader: its first slot, gf2glb.SLOTS)."""
    count = {}
    up = {}
    span = {}
    for mi, f, cols, nr in model.triangles([bone]):
        mat = model.m["materials"][mi]
        if sampler is None and see_through(mat, model, texdir):
            continue
        s = sampler or gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)[0]
        t = gf2glb.tex_name(model.m, mat, s) if s else None
        if not t or not os.path.exists(os.path.join(texdir, t + ".png")):
            continue
        count[t] = count.get(t, 0) + 1
        if level:
            # RC-31: what a player stands on is what the part's upward faces are (the Viridian Gym's floor part holds its
            # ramp stripes in most of its triangles, and its tiles under the feet).
            pa, pb, pc = (cols[0][v] for v in f)
            ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
            vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
            nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
            size = math.sqrt(nx * nx + ny * ny + nz * nz)
            if size > 1e-6 and ny / size >= 0.95 and (pa[1] + pb[1] + pc[1]) / 3 < 100:
                up[t] = up.get(t, 0.0) + size / 2
        uv = cols.get(3)
        if not uv:
            continue
        for a, b in ((f[0], f[1]), (f[1], f[2])):
            pa, pb = cols[0][a], cols[0][b]
            d = math.dist(pa[:3], pb[:3])
            du = math.dist(uv[a][:2], uv[b][:2])
            if d > 1 and du > 1e-4:
                span.setdefault(t, []).append(du / d)
    if not count:
        return None, None
    t = max(up, key=up.get) if up else max(count, key=count.get)
    rates = sorted(span.get(t, [0.01]))
    per_unit = rates[len(rates) // 2]
    return t, round(1.0 / (per_unit * UNIT), 3) if per_unit > 0 else 1.0


def face_rates(pa, pb, pc, ua, ub, uc):
    """room-wall-rows-thresholds: how fast the picture runs over one wall face, read exactly: the face's own two axes are its level direction
    along it (the cross product of up with its normal) and its up-the-wall direction (in the face's plane); the picture's coordinates are a
    linear function of the face's points, so its rates along and up are the lengths of the derivatives of (u, v) in those two directions.
    Returns (along, up) in picture repeats per model unit, or None for a face with no area (in position or picture coordinates)."""
    e1 = tuple(pb[k] - pa[k] for k in range(3))
    e2 = tuple(pc[k] - pa[k] for k in range(3))
    n = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
    nl = math.sqrt(sum(x * x for x in n))
    if nl == 0.0:
        return None
    n = tuple(x / nl for x in n)
    along = (n[2], 0.0, -n[0])                       # up x n: level, in the face's plane
    al = math.sqrt(along[0] ** 2 + along[2] ** 2)
    if al == 0.0:
        return None                                   # a face lying flat has no along or up
    along = (along[0] / al, 0.0, along[2] / al)
    up = (n[1] * along[2] - n[2] * along[1], n[2] * along[0] - n[0] * along[2], n[0] * along[1] - n[1] * along[0])
    g11, g12, g22 = sum(x * x for x in e1), sum(a * b for a, b in zip(e1, e2)), sum(x * x for x in e2)
    det = g11 * g22 - g12 * g12
    if det == 0.0:
        return None
    du, dv = (ub[0] - ua[0], ub[1] - ua[1]), (uc[0] - ua[0], uc[1] - ua[1])

    def rate(d):
        r1, r2 = sum(a * b for a, b in zip(d, e1)), sum(a * b for a, b in zip(d, e2))
        alpha, beta = (g22 * r1 - g12 * r2) / det, (g11 * r2 - g12 * r1) / det
        return math.hypot(alpha * du[0] + beta * dv[0], alpha * du[1] + beta * dv[1])
    return rate(along), rate(up)


NO_WALL_WORDS = frozenset(("comlight", "entrance", "flame", "floor", "light"))      # O2: things on or before a wall that no kind asks for
WALL_EDGE = 0.5 * UNIT      # O2 (b): how far a wall's face may lie from the floor box's edge line on its side


@functools.lru_cache(maxsize=None)
def thing_words():
    """O2 (a): the words a part is a candidate by (room-kinds.json's `letsgo` words): a part with one in its name or material is a thing, never wall."""
    kinds = load_json(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "room-kinds.json"))["kinds"]
    return frozenset(w for v in kinds.values() for w in v.get("letsgo", [])) | NO_WALL_WORDS


def unpacked(name, model):
    """A name without the building code after a `com_` wherever it stands (`wall01_com_pc`: a Center's wall, no PC)."""
    codes = re.findall(r"[a-z]+", getattr(model, "folder", "").lower())
    return re.sub(r"_com_(?:%s)(?=_|$)" % "|".join(c for c in codes if len(c) > 1), "", name.lower()) if any(len(c) > 1 for c in codes) else name


def wall_faces(model, texdir):
    """The model's upright faces at its bounds that wear a picture, as room_shell.Face."""
    (x0, x1), (z0, z1) = room_box(model)
    if x0 < -1e8:
        return []
    near = 40.0
    bones = model.m["bones"]
    named = {}
    out = []
    for j in range(len(bones)):
        above = j
        while above >= 0:
            named.setdefault(j, set()).update(hit_tokens(unpacked(bones[above].get("name", ""), model), getattr(model, "folder", "")))
            above = bones[above]["parent"]
        kids = [c for c, b in enumerate(bones) if b["parent"] == j]
        for mi, f, cols, nr in (model.triangles([j], drop=kids) if kids else model.triangles([j])):
            pa, pb, pc = (cols[0][v] for v in f)
            ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
            vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
            nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
            size = math.sqrt(nx * nx + ny * ny + nz * nz)
            if size < 1e-6 or abs(ny) / size > 0.3:
                continue  # not upright
            cx, cz = (pa[0] + pb[0] + pc[0]) / 3, (pa[2] + pb[2] + pc[2]) / 3
            if not (x0 - WALL_EDGE <= cx <= x1 + WALL_EDGE and z0 - WALL_EDGE <= cz <= z1 + WALL_EDGE):
                continue
            mat = model.m["materials"][mi]
            if see_through(mat, model, texdir):
                continue
            sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
            t = gf2glb.tex_name(model.m, mat, sh) if sh else None
            if not t or not os.path.exists(os.path.join(texdir, t + ".png")):
                continue
            sides = (("W", abs(cx - x0), nx, pa[2], pb[2], pc[2]), ("E", abs(cx - x1), -nx, pa[2], pb[2], pc[2]),
                     ("N", abs(cz - z0), nz, pa[0], pb[0], pc[0]), ("S", abs(cz - z1), -nz, pa[0], pb[0], pc[0]))
            proud = 0.2 * UNIT if min(pa[1], pb[1], pc[1]) >= FLOOR_Y + 1.5 * UNIT else 0.0      # a header stands a little proud of its wall
            side, run = next(((s, (min(q), max(q))) for s, d, inward, *q in sides if d <= WALL_EDGE + proud and inward / size > 0.7), (None, None))
            if side is None and min(abs(cx - x0), abs(cx - x1), abs(cz - z0), abs(cz - z1)) > near:
                continue
            pictured = hit_tokens(unpacked(t, model), getattr(model, "folder", ""))
            thing = bool((own_room.words(named.get(j, set()), mat.get("name", "")) | pictured) & (thing_words() - {"frame"}))      # (by its part, material or picture)
            wall = any(n.startswith("wall") for n in named.get(j, set())) or mat.get("name", "").lower().startswith("wall")
            out.append(room_shell.Face(t, size / 2, min(pa[1], pb[1], pc[1]), max(pa[1], pb[1], pc[1]), side, run, j, thing, f, cols, wall))
    return out


def side_lengths(model):
    (x0, x1), (z0, z1) = room_box(model)
    return {"W": z1 - z0, "E": z1 - z0, "N": x1 - x0, "S": x1 - x0}


def wall_rates(faces):
    """(the picture's rates along the wall, its rates up it) over these faces (wall_faces), each {picture: [rate]}."""
    span, up, plumb = {}, {}, {}
    for face in faces:
        t, f, cols = face.picture, face.tri, face.cols
        uv = cols.get(3)
        if not uv:
            continue
        rates = face_rates(cols[0][f[0]][:3], cols[0][f[1]][:3], cols[0][f[2]][:3], uv[f[0]][:2], uv[f[1]][:2], uv[f[2]][:2])
        if rates is not None:   # a face with an area has its up rate, a measured zero as well
            up.setdefault(t, []).append(rates[1])
        # The rate ALONG the wall (what wall.cells is made of) is read on the level edges.
        for a, b in ((f[0], f[1]), (f[1], f[2]), (f[2], f[0])):
            d = math.dist(cols[0][a][:3], cols[0][b][:3])
            du = math.dist(uv[a][:2], uv[b][:2])
            if d > 1 and du > 1e-4:
                # Let's Go maps a wall picture on its own span along the wall and its own up it, so the rate is read on the
                # edges that run along (level) and on the edges that run up (plumb) apart; a slanting edge is neither.
                lean = abs(cols[0][a][1] - cols[0][b][1]) / d
                if lean <= 0.2:
                    span.setdefault(t, []).append(du / d)
                elif lean >= 0.8:
                    plumb.setdefault(t, []).append(du / d)
    for t in plumb:
        span.setdefault(t, list(plumb[t]))  # a wall with no level edge in its faces: the plumb ones are all there is
    return span, up


def repeating(faces):
    """`faces` without the pictures that have no repeat up the wall (a backdrop's one stretched row: Route 22's gate, bm_combg01): no wall to lay."""
    up = wall_rates(faces)[1]
    return [f for f in faces if f.picture in up and sorted(up[f.picture])[len(up[f.picture]) // 2] > 0.0]


def wall_measure(model, texdir):
    """What wall_texture reads of the model's wall: the area of each material, the picture's rate along an edge, the band each material's faces cover
    (lowest and highest vertex, in the model's units), and the rates up the wall (the fourth), each face's own, read exactly (face_rates). O2: the wall
    is what (a) is no thing, (b) lies along a side of the floor box facing the room, (c) runs along at least half of that side, of the storey one
    stands in; with no such face, the faces at the bounds that reach four fifths of the tallest, as before. (None with no upright faces at its bounds.)"""
    faces = room_shell.wall_first(wall_faces(model, texdir))
    lengths = side_lengths(model) if faces else {}
    low, top = room_shell.storey([f for f in faces if f.side and not f.thing], FLOOR_Y, UNIT)
    kept = repeating(room_shell.along_the_side(low, lengths))
    if not kept:
        tallest = max((f.high for f in faces), default=0.0)
        kept, top = [f for f in faces if f.high >= 0.8 * tallest], tallest
        kept = [f for f in kept if not f.thing] or kept      # a thing is no wall here either
        kept = repeating(kept) or kept
    area, band = {}, {}
    # the wall is the picture the faces show at RED's height, not the one with the most area (a header over it, a gallery's wall)
    at_red = [f for f in kept if f.low <= FLOOR_Y + UNIT <= f.high]
    for f in kept:
        area[f.picture] = area.get(f.picture, 0.0) + (f.area if not at_red or f in at_red else 0.0)
        lo, hi = band.get(f.picture, (1e30, -1e30))
        band[f.picture] = (min(lo, f.low), max(hi, min(f.high, top)))
    area = {t: a for t, a in area.items() if a > 0} or area
    span, up = wall_rates(kept)
    return (area, span, band, up) if area else None


# 0.17.1 (the Champion's room): a floor picture is a tile; one whose measured repeat is wider than any shipped room's (7.2 cells) was mapped ONCE
# over a whole stage (stage64: 109.8 cells), and shows a tenth of itself, stretched. It is tiled by its own size, 64 pixels to a cell.
MAX_REPEAT = 8.0
PIXELS_PER_CELL = 64.0


def water_texture(model, texdir):
    """stills10-cerulean-gym-no-pool: the picture of the room's own water and how many cells one repeat of it covers: the largest part named water
    (Model.surface) whose triangles are of a water material (scenery_kinds: Misty's pool, t004gym01_00's water_01 of water_com). (None, None)
    when the room's model has no such part."""
    bone = model.surface("water")
    if bone is None:
        return None, None
    if not any(scenery_kinds.is_water(model.m["materials"][mi]["name"] or "") for mi, _, _, _ in model.triangles([bone])):
        return None, None
    # FieldWaterShader01 has no base picture to choose (gf2glb.choose gives none: its maps are overlays); the water's picture is the first slot the
    # game lays for a water kind (gf2glb.SLOTS[KIND_WATER][0], WaterNetTex01: sea02_com in t004gym01_00).
    return base_texture(model, texdir, bone, sampler=gf2glb.SLOTS[gf2glb.KIND_WATER][0])


def water_entry(own, texture, cells, source):
    """The `water` record of a room's rooms.json: its picture, the cells one repeat covers, the body colour and the net colour (water_colors), and its source."""
    body, net = water_colors(own)
    return {"texture": texture, "cells": cells, "color": body, "net_color": net, "source": source}


def water_colors(model):
    """look-cerulean-gym-pool-water-black: the colours of the room's own water material (the one water_texture found): its flat body colour
    (Base_Color2, the colour gf2glb writes as the material's colour: "flat Base_Color reads correctly") and the colour of the net map laid over
    it (WaterNetTex01_Color). A water material that lacks either stops the import by name: the game never draws the net alone (black)."""
    bone = model.surface("water")
    for mi, _, _, _ in model.triangles([bone]):
        mat = model.m["materials"][mi]
        if not scenery_kinds.is_water(mat["name"] or ""):
            continue
        have = mat["colors"]
        lacks = [k for k in ("Base_Color2", "WaterNetTex01_Color") if k not in have]
        if lacks:
            raise SystemExit(f"rooms: {model.key}: the water material {mat['name']} has no {lacks}: the pool cannot be coloured (stop and ask)")
        return [round(float(v), 4) for v in have["Base_Color2"][:3]], [round(float(v), 4) for v in have["WaterNetTex01_Color"][:3]]
    raise SystemExit(f"rooms: {model.key}: the water part has no water material to colour")


def repeat_by_size(path, cells):
    if cells is None or cells <= MAX_REPEAT:
        return cells
    from PIL import Image
    with Image.open(path) as im:
        return round(min(MAX_REPEAT, max(1.0, im.size[0] / PIXELS_PER_CELL)), 3)


def cells_per_repeat(span, t):
    rates = sorted(span.get(t) or [])
    if not rates:
        raise ValueError(f"the wall picture {t}: no face measured the rate of its repeat")
    per_unit = rates[len(rates) // 2]
    if per_unit <= 0.0:
        raise ValueError(f"the wall picture {t}: its repeat has a measured rate of {per_unit} (the middle of {len(rates)} face(s)), no repeat to count in cells")
    return round(1.0 / (per_unit * UNIT), 3)


def wall_rows(model, texdir, t):
    """How many cells one repeat of wall picture `t` covers UP the wall, read on the faces wall_texture read, each face's own up axis
    (face_rates; None when the model gives none). The room's entry always carries it."""
    m = wall_measure(model, texdir)
    if m is None or not m[3].get(t):
        return None
    return cells_per_repeat(m[3], t)


def wall_rows_of(name, model, texdir, t):
    """The wall rows of room `name`'s wall picture `t`: every room's entry carries them. A wall picture none of whose faces gives a measure
    (no face with an area and a picture) stops the import by name."""
    rows = wall_rows(model, texdir, t)
    if not rows:
        raise ValueError(f"{name}: the wall picture {t} has no face that measures its rows up the wall (wall.rows)")
    return rows


def side_walls(model, texdir, wall):
    """BUG-45abca52: {side letter (n, e, s, w): (picture, cells along, cells up)} of the sides of the room's model whose faces wear another wall picture
    than `wall` at RED's height; the measured rates are that side's own faces'."""
    faces = [f for f in room_shell.wall_first(wall_faces(model, texdir)) if not f.thing and f.side and f.low <= FLOOR_Y + UNIT <= f.high]
    out = {}
    for side in "NESW":
        area = {}
        for f in faces:
            if f.side == side:
                area[f.picture] = area.get(f.picture, 0.0) + f.area
        picture = max(area, key=area.get) if area else wall
        if picture == wall:
            continue
        span, up = wall_rates(repeating([f for f in faces if f.picture == picture]))
        if picture in span and up.get(picture):
            out[side.lower()] = (picture, cells_per_repeat(span, picture), cells_per_repeat(up, picture))
    return out


def pillar_records(model):
    """room-wall-corner-posts (D-1008): where Let's Go's own pillar parts stand in the room's model. Each part with `pillar` in its name (a part
    under another pillar part is part of it) gives {part, at: [x, z] its middle, size: [w, h, d] its extent, room: [w, d] the room's floor},
    all in cells from the floor's near corner (the model's own frame, x and z as the model has them). The game draws a post exactly where one
    is recorded; a model with no pillar part gives none, and none is made up."""
    bones = model.m["bones"]
    if not any("pillar" in tokens(b["name"]) for b in bones):
        return []          # a model with no pillar part gives none, and none is made up
    (x0, x1), (z0, z1) = room_box(model)
    if x0 < -1e8:
        raise SystemExit(f"rooms: {model.key} has pillar parts but no floor, wall or level face to count their places from (stop and ask)")
    out = []

    def under_a_pillar(b):
        # a part anywhere below another pillar part (not only its direct child) is part of that pillar
        while b["parent"] >= 0:
            b = bones[b["parent"]]
            if "pillar" in tokens(b["name"]):
                return True
        return False
    for i, b in enumerate(bones):
        if "pillar" not in tokens(b["name"]) or under_a_pillar(b):
            continue
        e = model.extent(model.under(i))
        if e is None:
            raise SystemExit(f"rooms: the pillar part {b['name']} of {model.key} has no faces to measure (stop and ask)")
        out.append({"part": b["name"],
                    "at": [round(((e[0][0] + e[0][1]) / 2 - x0) / UNIT, 3), round(((e[2][0] + e[2][1]) / 2 - z0) / UNIT, 3)],
                    "size": [round((e[0][1] - e[0][0]) / UNIT, 3), round((e[1][1] - e[1][0]) / UNIT, 3), round((e[2][1] - e[2][0]) / UNIT, 3)],
                    "room": [round((x1 - x0) / UNIT, 3), round((z1 - z0) / UNIT, 3)]})
    return sorted(out, key=lambda r: (r["at"][1], r["at"][0], r["part"]))


def wall_trim(model, texdir):
    """O2: the wall's bands (a wainscot, a cornice, a cabin's wood frame): the pictures beside wall_texture's that run along a side of the room
    (room_shell.bands). [{texture, cells, share, band: [low, high] (cells above the wall's foot), post: 0}], lowest first, or None."""
    faces = wall_faces(model, texdir)
    m = wall_measure(model, texdir)
    if m is None:
        return None
    wall = max(m[0], key=m[0].get)
    _, top = room_shell.storey([f for f in faces if f.side and not f.thing], FLOOR_Y, UNIT)
    found = room_shell.bands(faces, wall, FLOOR_Y, top, side_lengths(model), UNIT)
    base = min([lo for lo, _ in m[2].values()] + [lo for _, lo, _, _ in found])      # a wainscot may start under the wall over it
    span, _ = wall_rates([f for f in faces if f.low < top or f.picture in {t for t, *_ in found}])
    out = [{"texture": t, "cells": cells_per_repeat(span, t), "share": round(share, 2), "band": [round((lo - base) / UNIT, 3), round((hi - base) / UNIT, 3)], "post": 0}
           for t, lo, hi, share in found if t in span and "pillar" not in t]      # (gamecorner-corner-post: a pillar's picture is no wall frame)
    return out or None


def shown_rows(faces, height):
    """lorelei-glass-walls: the rows (0 at the top) of a picture `height` rows high that `faces` ((three positions, three picture coordinates)) show while they carry
    it upright, v running up the face. A face that carries it turned shows no row from end to end and is not counted."""
    got = [False] * height
    for p, uv in faces:
        rates = face_rates(p[0], p[1], p[2], (uv[0][0], 0.0), (uv[1][0], 0.0), (uv[2][0], 0.0))
        upright = face_rates(p[0], p[1], p[2], (0.0, uv[0][1]), (0.0, uv[1][1]), (0.0, uv[2][1]))
        if upright is None or (rates is not None and rates[1] >= upright[1]):
            continue
        rows = [1.0 - v for _, v in uv]      # (gf2glb's reading: picture coordinates run up)
        lo, hi = min(rows), max(rows)
        for i in range(height):
            r = (i + 0.5) / height
            if math.floor(hi - r) >= math.ceil(lo - r):
                got[i] = True
    return got


def thin_line(im, y):
    """Row `y` lies in a thin line across a flat field: lighter (or darker) than the rows a 32nd of the picture above and below, which are about alike."""
    step = max(im.height // 32, 1)
    above, here, below = (sum(im.crop((0, at % im.height, im.width, at % im.height + 1)).convert("RGB").resize((1, 1), 2).getpixel((0, 0))) for at in (y - step, y, y + step))
    return abs(above - below) <= 60 and (here - above) * (here - below) > 0 and min(abs(here - above), abs(here - below)) >= 18


def paint_unshown(src, dst, shown):
    """`src` written to `dst` with every row `shown` does not name taken from the nearest row it names (round the picture's repeat, the upper one half way).
    False, and nothing written, when every row or no row is shown."""
    if all(shown) or not any(shown):
        return False
    from PIL import Image
    with Image.open(src) as opened:
        im = opened.convert("RGBA" if "A" in opened.getbands() else "RGB")
    out, h = im.copy(), len(shown)
    for y in range(h):
        if not shown[y]:
            near = next((y + d) % h for n in range(1, h) for d in (-n, n) if shown[(y + d) % h])
            out.paste(im.crop((0, near, im.width, near + 1)), (0, y))
    lines = [y for y in range(h) if thin_line(out, y)]      # a sheet's border light is no paint of the wall (read on the painted strip: its flanks are shown rows)
    for y in lines:
        near = next((y + d) % h for n in range(1, h) for d in (-n, n) if (y + d) % h not in lines)
        out.paste(out.crop((0, near, out.width, near + 1)), (0, y))
    out.save(dst)
    return True


def trim_faces(model, texdir, t):
    """The upright faces at the model's bounds that wear picture `t`, each (three positions, three picture coordinates): what `shown_rows` reads."""
    (x0, x1), (z0, z1) = room_box(model)
    near, out = 40.0, []
    roots = [i for i, b in enumerate(model.m["bones"]) if b["parent"] < 0]
    for mi, f, cols, _ in model.triangles(roots):
        mat = model.m["materials"][mi]
        sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
        if not sh or gf2glb.tex_name(model.m, mat, sh) != t or 3 not in cols:
            continue
        p = [cols[0][v][:3] for v in f]
        cx, cz = sum(q[0] for q in p) / 3, sum(q[2] for q in p) / 3
        if x0 - near <= cx <= x1 + near and z0 - near <= cz <= z1 + near and min(abs(cx - x0), abs(cx - x1), abs(cz - z0), abs(cz - z1)) <= near:
            out.append((p, [cols[3][v][:2] for v in f]))
    return out


def wall_texture(model, texdir):
    """RC-2, by shape: the wall picture is the material covering the most area of the model's own upright faces at
    the room's outer bounds that reach its wall height (four fifths of the tallest there or more; the walls the model
    really has, not what stands against them; the floor part's outline is the bounds). Returns
    (texture, cells per repeat, area share) or (None, None, 0) when the model has no upright faces at its bounds."""
    m = wall_measure(model, texdir)
    if m is None:
        return None, None, 0.0
    area, span, _, _ = m
    t = max(area, key=area.get)
    return t, cells_per_repeat(span, t), round(area[t] / sum(area.values()), 2)


WALL_DARK = 0.6         # a wall picture under this share of the brightness of FireRed's own wall tiles is not that wall
WALL_SHARE = 0.05       # a picture with less of the upright faces than this is no wall of the room
WALL_GREY = 20          # a dark picture with less colour than this (greatest channel less least) is a grey block; a wooden panel has more and stays


def wall_by_colour(area, pick, texdir, want, named=None):
    """walls-as-plain-dark-blocks (BUG-7a7a3d19): `pick`, the wall picture by shape (most area), unless its mean colour is nearly grey and far darker than FireRed's wall tiles
    (`want`, rgb): then the picture of the model's part called wall (`named`) where that is light enough, else the picture of `area` (wall-height area by
    picture) nearest that colour."""
    if want is None:
        return pick
    from PIL import Image

    def mean(t):
        path = os.path.join(texdir, t + ".png")
        return Image.open(path).convert("RGB").resize((1, 1), Image.BOX).getpixel((0, 0)) if os.path.exists(path) else None
    light = lambda c: 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
    now = mean(pick)
    if now is None or light(now) >= WALL_DARK * light(want) or max(now) - min(now) >= WALL_GREY:
        return pick
    called = mean(named) if named else None
    if called is not None and light(called) >= WALL_DARK * light(want):
        return named
    far = lambda c: sum((a - b) ** 2 for a, b in zip(c, want))
    total = sum(area.values())
    near = [(far(c), t) for t in area for c in [mean(t)] if c is not None and area[t] >= WALL_SHARE * total]
    return min(near + [(far(now), pick)])[1]


def fr_wall_tone(proto, fr, plan):
    """FireRed's colour of a room's walls: the mean over the blocked cells no piece holds that stand with an open cell to their south (the faces one sees)."""
    if not fr:
        return None
    w, h = len(fr["tiles"][0]), len(fr["tiles"])
    held = {tuple(c) for p in plan for c in p["cells"]}
    solid = lambda x, z: fr["cells"][z * w + x] >> 10 & 3
    tones = [cell_tone(proto, fr, [(x, z)]) for z in range(h - 1) for x in range(w) if solid(x, z) and not solid(x, z + 1) and (x, z) not in held]
    tones = [t for t in tones if t]
    return tuple(255 * sum(t[i] for t in tones) / len(tones) for i in range(3)) if tones else None      # (cell_tone is 0..1, a picture 0..255)


def fr_skirting(proto, fr, plan):
    """The skirting FireRed draws on a room's walls: the one most of its wall faces wear (fr_wall_tone's cells), [r, g, b, pixel rows], or None."""
    if not fr:
        return None
    w, h = len(fr["tiles"][0]), len(fr["tiles"])
    held = {tuple(c) for p in plan for c in p["cells"]}
    solid = lambda x, z: fr["cells"][z * w + x] >> 10 & 3
    faces = [tile_colour.foot_of(proto, fr["tilesets"], fr["cells"][z * w + x] & 0x3FF) for z in range(h - 1) for x in range(w)
             if solid(x, z) and not solid(x, z + 1) and (x, z) not in held]
    got = collections.Counter(tuple(f) for f in faces if f).most_common(1)
    return list(got[0][0]) if got and 2 * sum(f is not None for f in faces) > len(faces) else None


def with_skirting(trim, band):
    """A room's wall bands with FireRed's skirting `band` under them, where none of Let's Go's own stands at the wall's foot."""
    if band is None or any(one["band"][0] <= 0.05 for one in trim or ()):
        return trim
    return [band] + list(trim or ())


def skirting_band(foot, texdir, dest, copies):
    """The band record of FireRed's skirting `foot` [r, g, b, pixel rows of a cell's sixteen], its flat picture written and listed to be copied."""
    if foot is None:
        return None
    from PIL import Image
    rgb = tuple(round(v * 255) for v in foot[:3])
    file = "made_skirting_%02x%02x%02x.png" % rgb
    os.makedirs(texdir, exist_ok=True)
    Image.new("RGB", (4, 4), rgb).save(os.path.join(texdir, file))
    copies.append((os.path.join(texdir, file), os.path.join(dest, file)))
    return {"texture": "letsgo/rooms/" + file, "cells": 1.0, "share": 0.0, "band": [0.0, round(foot[3] / 16.0, 3)], "post": 0}


def lift_surfaces(entry, proto, fr, plan, texdir, dest, copies):
    """A lift's floor and walls in FireRed's own colours (the mean of its floor cells, and of its wall faces), in place of the lent room's pictures."""
    from PIL import Image
    w, h = len(fr["tiles"][0]), len(fr["tiles"])
    floor = [t for t in (cell_tone(proto, fr, [(x, z)]) for z in range(h) for x in range(w) if not fr["cells"][z * w + x] >> 10 & 3) if t]
    tones = (tuple(sum(t[i] for t in floor) / len(floor) for i in range(3)) if floor else None, fr_wall_tone(proto, fr, plan))
    os.makedirs(texdir, exist_ok=True)
    for part, rgb in (("floor", tones[0] and tuple(round(v * 255) for v in tones[0])), ("wall", tones[1] and tuple(round(v) for v in tones[1]))):
        if rgb is None:
            continue
        file = "made_%s_%02x%02x%02x.png" % ((part,) + rgb)
        Image.new("RGB", (4, 4), rgb).save(os.path.join(texdir, file))
        copies.append((os.path.join(texdir, file), os.path.join(dest, file)))
        entry[part] = {"texture": "letsgo/rooms/" + file, "cells": 1.0, "source": "FireRed's own colour (a lift)"}
        if part == "wall":
            entry[part]["rows"] = 1.0


def textures_for(romfs, folder, work):
    texdir = os.path.join(work, "tex", "rooms_" + folder)
    pack = os.path.join(romfs, "bin", "archive", "field", folder + ".gfpak")
    bntx.export_once([d for _, d in gfpak.read(pack)] if os.path.isdir(texdir) is False and os.path.exists(pack) else [], texdir)
    return texdir


def lent_textures(romfs, own, folder, work):
    """The pictures of a piece of pack `folder` placed in a room of pack `own`: a folder of that pair alone, exported from the two packs
    (the room's own pictures, then the piece's, so the piece's own picture of a name is the one kept). A piece from another room may use
    pictures of the own room's pack too. Neither pack's own folder (`textures_for`) is written into, so what a room finds in its own
    folder is its pack's pictures and what it made from them, never what an earlier room of the same process lent there
    (rooms-pool-memory-each: a room's files depend on that room alone)."""
    out = os.path.join(work, "tex", "lent_%s_%s" % (own, folder))
    if not os.path.isdir(out):
        blobs = []
        for f in (own, folder):
            pack = os.path.join(romfs, "bin", "archive", "field", f + ".gfpak")
            if os.path.exists(pack):
                blobs += [d for _, d in gfpak.read(pack)]
        bntx.export_once(blobs, out)
    return out


def size_cost(e, quarter, want):
    """How far a part's floor size (turned) is from the FireRed piece's, in cells, and one more when FireRed's is tall
    and the part is not (its top under a metre)."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    tall = e[1][1] >= UNIT
    miss = 1.0 if len(want) > 2 and want[2] and not tall else 0.0
    if quarter % 2:
        w, d = d, w
    return miss + abs(math.log(max(w, 0.05) / max(want[0], 0.05))) + abs(math.log(max(d, 0.05) / max(want[1], 0.05)))


def object_of(name):
    """The object a part belongs to, from Let's Go's own naming: its parts end '<object><NN>_<part>_<N>', after the pack's own word when the
    model has one ('t002pc01_table01_glass_1' and 't002pc01_table01_base_1', as the Safari Zone Office's rooms.log names them, are the glass top
    and the base of table01; so are 'table01_glass_1' and 'table01_base_1'). A name that does not end so ('plant16', 'bm_tv011') has none."""
    words = name.lower().split("_")
    if len(words) >= 3 and words[-1].isdigit() and words[-2].isalpha() and re.match(r"^[a-z]+[0-9]+$", words[-3]) and not words[-3].startswith("objset"):
        return words[-3]      # (an `objset<NN>_a_01` / `objset<NN>_b_01` is the pack's SET of separate objects, the marts' shelves of room-kinds.json: no one object)
    return None


def support(model, bone, e):
    """The part a raised part stands on (a PC on its desk, a TV on its stand): the named part under its middle
    whose top is just below its bottom. A part of the same Let's Go object as the raised part ('table01_base_1' under
    'table01_glass_1') is its support before any other part, whatever its word ('base' is a room surface for other parts but
    the foot of its own object here); the tallest of the other parts only when the object has none, so a plant standing under
    the glass top is not taken for the table's foot."""
    (x0, x1), (y0, y1), (z0, z1) = e
    if y0 < 20:
        return None
    mx, mz = (x0 + x1) / 2, (z0 + z1) / 2
    owner, objects = bone, getattr(model, "objects", {})
    while owner in objects:
        owner = objects[owner][0]      # a lump, a twin or a group cut from a part is of the part's object (its name there is 'part#lumps0')
    mine = object_of(model.m["bones"][owner]["name"])
    best, own = None, None
    for i, b in enumerate(model.m["bones"]):
        if i == bone or HASH.match(b["name"]) or b["parent"] < 0:
            continue
        kin = mine is not None and object_of(b["name"]) == mine
        if not kin and tokens(b["name"]) & SURFACE:
            continue
        if bone in model.under(i) or i in model.under(bone):
            continue
        f = model.extent([i])
        if not f:
            continue
        if f[0][0] <= mx <= f[0][1] and f[2][0] <= mz <= f[2][1] and abs(f[1][1] - y0) < 15 and f[1][0] < 5:
            tall = f[1][1] - f[1][0]
            if kin:
                if own is None or tall > own[1]:
                    own = (i, tall)
            elif best is None or tall > best[1]:
                best = (i, tall)
    if own:
        return own[0]
    return best[0] if best else None


def wall_parts(model, bone):
    """RC-16: the parts of a piece that are a wall of its home room (the panel behind the stairs): sub-parts reaching
    nine tenths of the room's wall height or more (as tall as the wall: it is the wall). Returns the bones to leave out."""
    w = model.surface("wall")
    top = model.extent([w])[1][1] if w is not None else 260.0
    out = []
    for c in model.children.get(bone, []):
        e = model.extent([c])
        if e and e[1][1] >= 0.9 * top:
            out.append(c)
    return out


def mirrored(tris, cx):
    """Triangles mirrored across x = cx (faces turned so they still face out)."""
    memo, out = {}, []
    for mi, (a, b, c), cols, nr in tris:
        key = id(cols)
        if key not in memo:
            memo[key] = (cols.moved([(2 * cx - p[0],) + tuple(p[1:]) for p in cols[0]]), Normals(lambda nr=nr: [(-n[0], n[1], n[2]) for n in nr]))
        c2, nn = memo[key]
        out.append((mi, (a, c, b), c2, nn))
    return out


def taken_bases(chosen):
    """RC-13a: the bases the pieces already picked for a room stand on, as (model, part): the next kind takes another candidate."""
    return frozenset((c["mdl"].key, c["mdl"].name(c["under"])) for c in chosen.values() if c.get("under") is not None)


SHEET = 0.05      # a standing thing's part under this deep (metres) is a flat sheet: no furniture


def stands_as_a_sheet(info, stairs, extent):
    """Whether the pick for a standing kind is a sheet with no depth (the Celadon Department Store 2F's counter part, 1.194 x 0.65 x 0.016): it is not taken."""
    return info["class"] == "piece" and not stairs and bool(extent) and min(extent[0][1] - extent[0][0], extent[2][1] - extent[2][0]) / UNIT < SHEET


def draws_a_part_twice(mdl, under, chosen):
    """RC-13a: whether a pick standing on `under` of `mdl` would draw a part twice: an earlier pick of the room already is that part, or stands on it."""
    if under is None:
        return False
    base = (mdl.key, mdl.name(under))
    return base in taken_bases(chosen) or any((c["mdl"].key, c["mdl"].name(c["bone"])) == base for c in chosen.values())


def end_checks(manifest):
    """The checks made over the made rooms: [(room, what is wrong)]. A fault names its room and never ends the run (stop-named-not-fatal): the list of rooms
    is written for all of them, and the run ends with exit code 3."""
    out = []
    for name, model, part, one, other in doubled_bases(manifest):
        out.append((name, f"a base is drawn twice in one room (RC-13a): {model}:{part} by {one} and {other}"))
    return out


def doubled_bases(manifest):
    """RC-13a: bases drawn twice in one room: a base two pieces stand on, or a base that is also a piece of its own.
    Wants none. (Two kinds may each take the same Let's Go piece: two cuts of one model, nothing drawn twice.)"""
    out = []
    for name, room in manifest["rooms"].items():
        parts, bases = {}, {}
        for kind, item in room["pieces"].items():
            if "joined_into" in item:
                continue
            model, bones = item["source"].split(":")
            names = bones.split("+")
            parts.setdefault((model, names[0]), kind)
            for b in names[1:]:
                if (model, b) in bases:
                    out.append((name, model, b, bases[(model, b)], kind))
                bases[(model, b)] = kind
        for key, kind in bases.items():
            if key in parts and parts[key] != kind:
                out.append((name, key[0], key[1], parts[key], kind))
    return out


FLOOR_Y = 0.0  # Let's Go's floor level in a room model (BUG-0ebaef92): the floor parts' tops lie at y = 0


def level_faces(model, at=None):
    """The model's level faces at its floor's height (RC-2a's rule for walls, applied to floors): upward faces whose
    height is within 15 units of `at`, or, with none given, of the height most of the upward area lies at (room_box's bounds of a
    model with no floor or wall part). [(material, face, cols, area)]."""
    roots = [i for i, b in enumerate(model.m["bones"]) if b["parent"] < 0]
    ups, by_height = [], {}
    for mi, f, cols, nr in model.triangles(roots):
        pa, pb, pc = (cols[0][v] for v in f)
        ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
        vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
        nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        size = math.sqrt(nx * nx + ny * ny + nz * nz)
        if size < 1e-6 or abs(ny) / size < 0.95:
            continue
        y = (pa[1] + pb[1] + pc[1]) / 3
        ups.append((mi, f, cols, size / 2, y))
        by_height[round(y / 10)] = by_height.get(round(y / 10), 0.0) + size / 2
    if not ups:
        return []
    floor_y = max(by_height, key=by_height.get) * 10 if at is None else at
    return [(mi, f, cols, a) for mi, f, cols, a, y in ups if abs(y - floor_y) <= 15]


FLOOR_REACH = 0.15 * UNIT      # O1: how far a floor part's top may lie from FLOOR_Y and still be the floor one walks


def floor_parts_of(model):
    """O1: the model's floor parts at the level one walks (own_room.floor_parts)."""
    is_floor = lambda n: "floor" in tokens(n) and not (set(STAIR_WORDS) & tokens(n))
    # (the level one walks: the top of the largest floor under one cell high; Indigo's Center and the League's rooms walk 0.2 up)
    low = own_room.floor_parts(model, is_floor, FLOOR_Y, UNIT)
    level = own_room.extent_top(model, low) if len(low) > 1 else low[0][1][1][1] if low else FLOOR_Y
    return own_room.floor_parts(model, is_floor, level, FLOOR_REACH)


def room_box(model):

    if model.box is None:
        model.box = own_room.floor_box(floor_parts_of(model))
    if model.box is None:
        f = model.surface("floor")
        if f is None:
            f = model.surface("wall")
        e = model.extent([f]) if f is not None else None
        if e is not None:
            model.box = ((e[0][0], e[0][1]), (e[2][0], e[2][1]))
        else:
            # No floor or wall part by name: the bounds of its level faces at the floor's height.
            pts = [t[2][0][v] for t in level_faces(model) for v in t[1]]
            model.box = ((min(p[0] for p in pts), max(p[0] for p in pts)), (min(p[2] for p in pts), max(p[2] for p in pts))) if pts else ((-1e9, 1e9), (-1e9, 1e9))
    return model.box


def tint_of(model, texture):
    """The colour Let's Go multiplies a surface's picture by: the vertex colours of the faces that use it, weighted by area
    (the Pewter Gym's wall and floor are deep blue-grey, drawn bright when the picture is laid alone). None when it is white."""
    roots = [i for i, b in enumerate(model.m["bones"]) if b["parent"] < 0]
    total, acc = 0.0, [0.0, 0.0, 0.0]
    for mi, f, cols, nr in model.triangles(roots):
        if 7 not in cols:
            continue
        mat = model.m["materials"][mi]
        sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
        if not sh or gf2glb.tex_name(model.m, mat, sh) != texture:
            continue
        pa, pb, pc = (cols[0][v] for v in f)
        ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
        vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
        a = math.sqrt((uy * vz - uz * vy) ** 2 + (uz * vx - ux * vz) ** 2 + (ux * vy - uy * vx) ** 2) / 2
        for k in range(3):
            acc[k] += a * sum(cols[7][v][k] for v in f) / 3 / 255.0
        total += a
    if total <= 0:
        return None
    t = [x / total for x in acc]
    if min(t) < 0.3 * max(max(t), 1e-6):
        return None  # RC-29: a channel baked near zero (the Fan Club's floor: blue 0 on most faces) is shading data, not a colour cast: drawn as a tint it made the floor neon
    # Only the hue: Let's Go's vertex colours are mostly baked shading (a darkening of 0.4 to 0.9 everywhere), which the game's
    # own indoor light stands for; the colour cast is kept (normalised by its brightest channel).
    t = [round(x / max(max(t), 1e-6), 3) for x in t]
    return None if min(t) >= 0.97 else t


def ground_texture(model, texdir, above=-1e9):
    """BL-3235: what a player stands on. Where the room model has a ground of its own (a surface under the ground shader,
    near the floor: the Pewter Gym's arena field the rocks stand on), its picture is the floor, not the picture of the
    room shell's floor part (which there is a reflecting, glowing floor that reads as pool water when drawn flat).
    BUG-7dd05917: only a ground inside the room counts (its face's middle within room_box). The lawn Let's Go lays round a
    house, seen through its door, is outside the room: taken for the floor, it laid grass inside the Celadon Condominiums 1F
    and Fuchsia's House 2. The census over the 252 rooms: of the 3 rooms whose own model has a ground face at the floor, the
    Pewter Gym's faces are all inside, those two rooms' all outside.
    Returns (texture, cells per repeat) or (None, None)."""
    roots = [i for i, b in enumerate(model.m["bones"]) if b["parent"] < 0]
    (x0, x1), (z0, z1) = room_box(model)
    area, span = {}, {}
    for mi, f, cols, nr in model.triangles(roots):
        mat = model.m["materials"][mi]
        if not (mat["shader"] or "").startswith("FieldGroundShader"):
            continue
        pa, pb, pc = (cols[0][v] for v in f)
        if not (x0 <= (pa[0] + pb[0] + pc[0]) / 3 <= x1 and z0 <= (pa[2] + pb[2] + pc[2]) / 3 <= z1):
            continue
        ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
        vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
        nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        size = math.sqrt(nx * nx + ny * ny + nz * nz)
        if size < 1e-6 or abs(ny) / size < 0.95 or (pa[1] + pb[1] + pc[1]) / 3 > 50 or (pa[1] + pb[1] + pc[1]) / 3 < above:
            continue
        sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
        t = gf2glb.tex_name(model.m, mat, sh) if sh else None
        if not t or not os.path.exists(os.path.join(texdir, t + ".png")):
            continue
        area[t] = area.get(t, 0.0) + size / 2
        uv = cols.get(3)
        if uv:
            for x, y in ((f[0], f[1]), (f[1], f[2])):
                d = math.dist(cols[0][x][:3], cols[0][y][:3])
                du = math.dist(uv[x][:2], uv[y][:2])
                if d > 1 and du > 1e-4:
                    span.setdefault(t, []).append(du / d)
    if not area:
        return None, None
    t = max(area, key=area.get)
    rates = sorted(span.get(t, [0.01]))
    per_unit = rates[len(rates) // 2]
    return t, (round(1.0 / (per_unit * UNIT), 3) if per_unit > 0 else 1.0)


def outside_below(model, faces):
    """BUG-0ebaef92: whether level faces are the world outside seen below the room, not its floor: their most area is the field's
    ground (scenery_kinds.is_ground: the city's lawn) and they lie more than a metre under Let's Go's floor level (FLOOR_Y). A lawn
    seen below the floor is not stood on (ground_texture's rule)."""
    area, high = {}, {}
    for mi, f, cols, a in faces:
        name = model.m["materials"][mi]["name"] or ""
        area[name] = area.get(name, 0.0) + a
        high[name] = sum(cols[0][v][1] for v in f) / 3
    if not area:
        return False
    most = max(area, key=area.get)
    return scenery_kinds.is_ground(most) and high[most] < FLOOR_Y - 100


def floor_texture(model, texdir, at=None):
    """The floor picture when the room has no floor part by name: the material with the most area among its level
    faces at the floor's height, and how many cells one repeat covers. BUG-0ebaef92: where those faces are the world outside below
    the room (`outside_below`), the floor is read at Let's Go's floor level (FLOOR_Y) instead. A roof's model holds the city below it,
    whose lawn (17.5 and 31 metres down) holds the most upward area: the Celadon Condominiums' and Department Store's roofs and the
    Trainer Tower's took it for their floor and had grass. The census over every room model with no floor or wall part: those two
    models alone (the Saffron Gym's backdrop under its rooms is no field ground, and keeps its floor)."""
    faces = level_faces(model, at)
    if at is None and outside_below(model, faces):
        faces = level_faces(model, FLOOR_Y)
    area, span = {}, {}
    for mi, f, cols, a in faces:
        mat = model.m["materials"][mi]
        if see_through(mat, model, texdir):
            continue
        sh, _ = gf2glb.choose(mat["shader"] or "", mat, model.m, 1.0, 0.0)
        t = gf2glb.tex_name(model.m, mat, sh) if sh else None
        if not t or not os.path.exists(os.path.join(texdir, t + ".png")):
            continue
        area[t] = area.get(t, 0.0) + a
        uv = cols.get(3)
        if uv:
            for x, y in ((f[0], f[1]), (f[1], f[2])):
                d = math.dist(cols[0][x][:3], cols[0][y][:3])
                du = math.dist(uv[x][:2], uv[y][:2])
                if d > 1 and du > 1e-4:
                    span.setdefault(t, []).append(du / d)
    if not area:
        return None, None
    t = max(area, key=area.get)
    rates = sorted(span.get(t, [0.01]))
    per_unit = rates[len(rates) // 2]
    return t, (round(1.0 / (per_unit * UNIT), 3) if per_unit > 0 else 1.0)


def beam_piece(out, w, d):
    """RC-28: the Vermilion Gym's barrier is two glowing beams between its posts, and Let's Go's model of the Gym has none (its
    barrier is an effect, not a part): the piece is made here by rule, one thin beam along each row of FireRed's cells, as wide as
    the cells less a post's reach, at the height of a hand. `w`, `d` are the plan's width and depth in cells; the piece is
    centred on its cells, floor at y = 0, one cell to a metre (as every piece of the rooms). Returns its size and y range."""
    g = gf2glb.GLB()
    pos, nr, idx = [], [], []
    half, thick, height = max(w - 0.3, 0.2) / 2, 0.05, 0.95
    for row in range(max(int(round(d)), 1)):
        cz = row + 0.5 - d / 2
        lo, hi = (-half, height - thick, cz - thick), (half, height + thick, cz + thick)
        for axis, sign in ((0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)):
            n = [0.0, 0.0, 0.0]
            n[axis] = float(sign)
            a, b = [i for i in range(3) if i != axis]
            face = lo[axis] if sign < 0 else hi[axis]
            corners = []
            for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
                p = [0.0, 0.0, 0.0]
                p[axis], p[a], p[b] = face, (lo[a], hi[a])[u], (lo[b], hi[b])[v]
                corners.append(tuple(p))
            base = len(pos)
            pos += corners
            nr += [tuple(n)] * 4
            order = (0, 1, 2, 0, 2, 3) if sign > 0 else (0, 2, 1, 0, 3, 2)
            idx += [base + i for i in order]
    mid = g.material("beam", None, False, True, (0.55, 0.95, 1.0, 1.0))
    g.j["materials"][mid]["emissiveFactor"] = [0.45, 0.9, 1.0]
    g.j["meshes"].append(dict(name=os.path.basename(out)[:-4], primitives=[dict(
        attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc(nr, "VEC3")),
        indices=g.acc(idx, "SCALAR", comp=5125, target=34963), material=mid)]))
    g.j["nodes"].append(dict(name=os.path.basename(out)[:-4], mesh=0))
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    g.save(out)
    ys = [p[1] for p in pos]
    return [round(2 * half, 3), round(max(ys) - min(ys), 3), round(max(p[2] for p in pos) - min(p[2] for p in pos), 3)], [round(min(ys), 3), round(max(ys), 3)]


SKIN = [None]   # rule 1 (ROOMS-WHOLE): the pictures of the room being made, {role: png}, that its made pieces wear (`room_skins`)
BEVEL = 0.03    # the cut on a made box's four top edges, in cells


def skin_for(mdl, texdir, role):
    """The picture of the room's own model's material with the most surface among those whose name holds a word of `role` (room_rules.json made_skins);
    None where the model has none (the piece then keeps FireRed's tile colour)."""
    words = _RULES["made_skins"][role]["words"]
    named = lambda name: any(t == w or (len(w) > 3 and t.startswith(w)) for t in re.findall("[a-z]+", name.lower()) for w in words)
    area = collections.defaultdict(float)
    for tri in mdl.triangles(range(len(mdl.m["bones"]))):
        area[tri[0]] += surface_area([tri])
    for mi in sorted(area, key=lambda m: -area[m]):
        mat = mdl.m["materials"][mi]
        if not named(mat.get("name", "")):
            continue
        sampler = gf2glb.choose(mat["shader"] or "", mat, mdl.m, 1.0, 0.0)[0]
        picture = gf2glb.tex_name(mdl.m, mat, sampler) if sampler else None
        if picture and os.path.exists(os.path.join(texdir, picture + ".png")):
            return os.path.join(texdir, picture + ".png")
    return None


def room_skins(mdl, texdir):
    """{role: png} of the roles the room's model has a material for."""
    found = {role: skin_for(mdl, texdir, role) for role in _RULES["made_skins"] if role != "_comment"}
    return {role: picture for role, picture in found.items() if picture}


def _skinned(parts, skin):
    """`parts` with each part of a role the room has a picture for laid with it, the parts of one role keeping how light they are beside each other."""
    role = {key: r for r, v in _RULES["made_skins"].items() if r != "_comment" for key in v["parts"]}
    light = lambda rgba: 0.299 * rgba[0] + 0.587 * rgba[1] + 0.114 * rgba[2]
    top = {}
    for key, rgba, *_ in parts:
        top[role.get(key)] = max(top.get(role.get(key), 0.0), light(rgba))
    out = []
    for part in parts:
        key, rgba, solids, *picture = part
        r = role.get(key)
        if picture or r not in skin:
            out.append(part)
            continue
        k = max(0.4, light(rgba) / top[r]) if top[r] else 1.0
        out.append((key, (k, k, k, rgba[3]), solids, skin[r]))
    return out


def _bevelled(lo, hi):
    """The faces [(corners, normal)] of a box whose four top edges are cut BEVEL wide: bottom, sides up to the cut, the four cuts, the top inside them."""
    (x0, y0, z0), (x1, y1, z1), b = lo, hi, BEVEL
    low = [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]
    mid = [(x, y1 - b, z) for x, _, z in low]
    top = [(x0 + b, y1, z0 + b), (x1 - b, y1, z0 + b), (x1 - b, y1, z1 - b), (x0 + b, y1, z1 - b)]
    out = [(low, (0.0, -1.0, 0.0)), (top, (0.0, 1.0, 0.0))]
    r = math.sqrt(0.5)
    for i, (nx, nz) in enumerate(((0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0))):
        j = (i + 1) % 4
        out.append(([low[i], low[j], mid[j], mid[i]], (nx, 0.0, nz)))
        out.append(([mid[i], mid[j], top[j], top[i]], (nx * r, r, nz * r)))
    return out


def _made_parts(out, parts, tops_out=False, skin=None):
    """The pieces of the rooms that Let's Go has no part for: one glb of flat-coloured solids. `parts` is a list of
    (material key, rgba, [(lo, hi) boxes] or [("disc", cx, cy, cz, radius, depth, sides)]) made facing south (+z front), centred on
    x and z, one cell to a metre. Returns the size and the y range, as `beam_piece` does."""
    skin = SKIN[0] if skin is None else skin
    if skin:
        parts = _skinned(parts, skin)
    g = gf2glb.GLB()
    prims = []
    allpos = []
    for key, rgba, solids, *picture in parts:      # (a fourth entry: the picture laid over the solids, one to a cell; the colour then only tints it)
        pos, nr, idx = [], [], []
        laid = {}      # a rounded body lays its picture round itself: {vertex: (u, v)}
        for solid in solids:
            if solid[0] == "disc":
                _, cx, cy, cz, rad, depth, sides = solid
                z0, z1 = cz - depth / 2, cz + depth / 2
                ring = [(cx + rad * math.cos(2 * math.pi * i / sides), cy + rad * math.sin(2 * math.pi * i / sides)) for i in range(sides)]
                for z, nz in ((z1, 1.0), (z0, -1.0)):
                    base = len(pos)
                    pos.append((cx, cy, z))
                    nr.append((0.0, 0.0, nz))
                    for x, y in ring:
                        pos.append((x, y, z))
                        nr.append((0.0, 0.0, nz))
                    for i in range(sides):
                        a, b = base + 1 + i, base + 1 + (i + 1) % sides
                        idx += [base, a, b] if nz > 0 else [base, b, a]
                for i in range(sides):
                    (xa, ya), (xb, yb) = ring[i], ring[(i + 1) % sides]
                    base = len(pos)
                    mx, my = (xa + xb) / 2 - cx, (ya + yb) / 2 - cy
                    ln = math.hypot(mx, my) or 1.0
                    nn = (mx / ln, my / ln, 0.0)
                    pos += [(xa, ya, z0), (xb, yb, z0), (xb, yb, z1), (xa, ya, z1)]
                    nr += [nn] * 4
                    idx += [base, base + 1, base + 2, base, base + 2, base + 3]
                continue
            if solid[0] == "taper":      # a four-sided body narrowing upward: centre cx, half widths (hx0, hz0) at y0 and (hx1, hz1) at y1, its top closed
                _, cx, y0, hx0, hz0, y1, hx1, hz1 = solid
                c = [(cx + sx * hx, y, sz * hz) for y, hx, hz in ((y0, hx0, hz0), (y1, hx1, hz1)) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                for face in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)):
                    q = [c[i] for i in face]
                    u, v = [q[2][k] - q[0][k] for k in range(3)], [q[3][k] - q[1][k] for k in range(3)]
                    nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                    mid = [sum(p[k] for p in q) / 4 - sum(p[k] for p in c) / 8 for k in range(3)]
                    if sum(a * b for a, b in zip(nn, mid)) < 0:
                        q, nn = q[::-1], [-a for a in nn]
                    ln = math.hypot(*nn) or 1.0
                    base = len(pos)
                    pos += q
                    nr += [tuple(a / ln for a in nn)] * 4
                    idx += [base, base + 1, base + 2, base, base + 2, base + 3]
                continue
            if solid[0] == "prism":      # a box sheared in y: from z `za` (bottom ya0, top ya1) to z `zb` (bottom yb0, top yb1), x0 to x1
                _, x0, x1, za, ya0, ya1, zb, yb0, yb1 = solid
                c = [(x, y, z) for x in (x0, x1) for z, ys in ((za, (ya0, ya1)), (zb, (yb0, yb1))) for y in ys]      # index 4*x + 2*z + y
                for face in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (1, 5, 7, 3), (0, 2, 6, 4)):
                    q = [c[i] for i in face]
                    u, v = [q[2][k] - q[0][k] for k in range(3)], [q[3][k] - q[1][k] for k in range(3)]
                    nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                    mid = [sum(p[k] for p in q) / 4 - sum(p[k] for p in c) / 8 for k in range(3)]
                    if sum(a * b for a, b in zip(nn, mid)) < 0:
                        q, nn = q[::-1], [-a for a in nn]
                    ln = math.hypot(*nn) or 1.0
                    base = len(pos)
                    pos += q
                    nr += [tuple(a / ln for a in nn)] * 4
                    idx += [base, base + 1, base + 2, base, base + 2, base + 3]
                continue
            if solid[0] == "body":      # a smooth body of revolution about the cell's middle: `rings` of (y, radius) from the ground up, closed at the top (y apex)
                _, rings, apex, sides, *at = solid
                cx, cz = at or (0.0, 0.0)
                first = len(pos)
                for k, (y, r) in enumerate(rings):
                    (ya, ra), (yb, rb) = rings[max(k - 1, 0)], rings[min(k + 1, len(rings) - 1)]
                    ny, nx = ra - rb, yb - ya      # across the profile's slope, outwards
                    ln = math.hypot(nx, ny) or 1.0
                    for i in range(sides + 1):
                        c, s = math.cos(2 * math.pi * i / sides), math.sin(2 * math.pi * i / sides)
                        laid[len(pos)] = (2.0 * i / sides, y * 1.6)
                        pos.append((cx + r * c, y, cz + r * s))
                        nr.append((nx / ln * c, ny / ln, nx / ln * s))
                for k in range(len(rings) - 1):
                    for i in range(sides):
                        a = first + k * (sides + 1) + i
                        b = a + sides + 1
                        idx += [a, b, a + 1, a + 1, b, b + 1]
                top = first + (len(rings) - 1) * (sides + 1)
                for i in range(sides):
                    laid[len(pos)] = (2.0 * (i + 0.5) / sides, apex * 1.6)
                    pos.append((cx, apex, cz))
                    nr.append((0.0, 1.0, 0.0))
                    idx += [top + i, len(pos) - 1, top + i + 1]
                continue
            if solid[0] == "mesh":      # a surface already worked out: positions, normals, picture places, triangles
                _, vs, ns, uvs, tris = solid
                base = len(pos)
                laid.update((base + k, u) for k, u in enumerate(uvs))
                pos += vs
                nr += ns
                idx += [base + i for i in tris]
                continue
            lo, hi = solid
            if hi[0] - lo[0] > 0.2 and hi[2] - lo[2] > 2 * BEVEL and hi[1] - lo[1] > 2 * BEVEL:
                for corners, n in _bevelled(lo, hi):
                    u, v = [corners[1][k] - corners[0][k] for k in range(3)], [corners[2][k] - corners[0][k] for k in range(3)]
                    facing = sum(c * a for c, a in zip((u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]), n))
                    base = len(pos)
                    pos += corners if facing > 0 else corners[::-1]
                    nr += [n] * 4
                    idx += [base, base + 1, base + 2, base, base + 2, base + 3]
                continue
            for axis, sign in ((0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)):
                n = [0.0, 0.0, 0.0]
                n[axis] = float(sign)
                a, b = [i for i in range(3) if i != axis]
                face = lo[axis] if sign < 0 else hi[axis]
                corners = []
                for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    q = [0.0, 0.0, 0.0]
                    q[axis], q[a], q[b] = face, (lo[a], hi[a])[u], (lo[b], hi[b])[v]
                    corners.append(tuple(q))
                base = len(pos)
                pos += corners
                nr += [tuple(n)] * 4
                # (a box's y faces come out wound the other way round; `tops_out` winds them outwards. The rooms' pieces stand as they are.)
                order = (0, 1, 2, 0, 2, 3) if (sign > 0) != (tops_out and axis == 1) else (0, 2, 1, 0, 3, 2)
                idx += [base + i for i in order]
        mid = g.material(key, picture[0] if picture else None, False, True, rgba)
        attributes = dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc(nr, "VEC3"))
        if picture:      # laid flat on each face: the two axes the face does not look along
            attributes["TEXCOORD_0"] = g.acc([laid.get(k) or tuple(q[i] for i in range(3) if i != max(range(3), key=lambda a: abs(m[a]))) for k, (q, m) in enumerate(zip(pos, nr))], "VEC2")
        g.j["meshes"].append(dict(name=os.path.basename(out)[:-4] + "_" + key, primitives=[dict(
            attributes=attributes, indices=g.acc(idx, "SCALAR", comp=5125, target=34963), material=mid)]))
        g.j["nodes"].append(dict(name=os.path.basename(out)[:-4] + "_" + key, mesh=len(g.j["meshes"]) - 1))
        allpos += pos
    g.j["scenes"][0]["nodes"] = list(range(len(g.j["nodes"])))
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    g.save(out)
    ys = [q[1] for q in allpos]
    return ([round(max(q[0] for q in allpos) - min(q[0] for q in allpos), 3), round(max(ys) - min(ys), 3),
             round(max(q[2] for q in allpos) - min(q[2] for q in allpos), 3)], [round(min(ys), 3), round(max(ys), 3)])


def door_piece(out, w, d):
    """S1 (the owner, 2026-12-07: a cabin's way out has a warp but no door): a ship's cabin door hung on the wall at the warp: a dark
    frame, a wooden leaf with two raised panels, a brass handle; one cell wide, about two high (a person's height and a little more)."""
    t = 0.06
    frame = [((-0.46, 0.0, -t), (-0.40, 2.02, t)), ((0.40, 0.0, -t), (0.46, 2.02, t)), ((-0.46, 1.96, -t), (0.46, 2.02, t))]
    leaf = [((-0.40, 0.0, -t * 0.6), (0.40, 1.96, t * 0.6))]
    panels = [((-0.30, 0.18, t * 0.6), (0.30, 0.90, t * 0.6 + 0.02)), ((-0.30, 1.04, t * 0.6), (0.30, 1.78, t * 0.6 + 0.02))]
    handle = [("disc", 0.28, 1.0, t * 0.6 + 0.03, 0.045, 0.06, 10)]
    return _made_parts(out, [("frame", (0.26, 0.17, 0.10, 1.0), frame), ("leaf", (0.52, 0.34, 0.18, 1.0), leaf),
                             ("panel", (0.44, 0.28, 0.15, 1.0), panels), ("brass", (0.85, 0.68, 0.25, 1.0), handle)])


def doorway_piece(out, w, d, colour=None):
    """back-doorway-not-drawn: the doorway FireRed draws in a back wall with no way through it (the Four Island Day Care, the Two Island Game Corner): a grey
    frame standing out from the wall round the dark of the opening, `w` cells wide, a door's height. The colours are linear light: FireRed's opening is
    (82, 81, 106), which written as it reads came out a pale panel (BUG-ea96b250)."""
    hx, t, deep = max(w, 1.0) / 2 - 0.05, 0.05, 0.2
    frame = [((-hx - 0.09, 0.0, -t), (-hx, 2.12, deep)), ((hx, 0.0, -t), (hx + 0.09, 2.12, deep)), ((-hx - 0.09, 2.03, -t), (hx + 0.09, 2.12, deep))]
    dark = [((-hx, 0.0, -t), (hx, 2.03, 0.01))]
    return _made_parts(out, [("frame", (0.40, 0.40, 0.38, 1.0), frame), ("dark", (0.03, 0.028, 0.05, 1.0), dark)])


def shelf_piece(out, w, d):
    """dept5f-shelves-loose: a shop's double shelf unit, one cell deep and `w` wide, closed on a middle wall with goods on both its long sides; the game lays
    whole copies down a run (`made_repeats`), so a run of them is one closed unit (Let's Go's arched `bm_shelf12` stood as loose panels on grey floor slabs)."""
    hx = max(w, 1.0) / 2 - 0.05
    white = [((-hx, 0.0, -0.5), (hx, 0.18, 0.5)), ((-0.06, 0.18, -0.5), (0.06, 1.55, 0.5)), ((-hx, 1.55, -0.5), (hx, 1.62, 0.5))]
    boards = [((-hx, y, -0.5), (hx, y + 0.05, 0.5)) for y in (0.62, 1.08)]
    goods = {name: [] for name in ("red", "green", "yellow")}
    for level, y in enumerate((0.18, 0.67, 1.13)):
        for k, z in enumerate((-0.46, -0.14, 0.18)):
            for side, (x0, x1) in enumerate(((0.06, hx - 0.08), (-hx + 0.08, -0.06))):
                goods[("red", "green", "yellow")[(level + k + side) % 3]].append(((x0, y, z), (x1, y + 0.3, z + 0.28)))
    return _made_parts(out, [("case", (0.93, 0.94, 0.95, 1.0), white), ("board", (0.45, 0.62, 0.85, 1.0), boards), ("red", (0.86, 0.34, 0.28, 1.0), goods["red"]),
                             ("green", (0.44, 0.72, 0.40, 1.0), goods["green"]), ("yellow", (0.93, 0.80, 0.34, 1.0), goods["yellow"])])


def _cells_across(w):
    """The middles (x) of the cells a made piece `w` wide covers, one a cell."""
    n = max(int(round(w)), 1)
    return [(i - (n - 1) / 2) * (w / n) for i in range(n)], w / n


def console_piece(out, w, d, colour=None):
    """pieces-another-thing: FireRed's computer cabinets (Silph Co., the Hideout): one to a cell, white-topped, a dark screen over two rows of buttons on its south face."""
    xs, cw = _cells_across(w)
    hx, hz = min(cw, 1.0) / 2 - 0.04, max(min(d, 1.0) - 0.15, 0.3) / 2
    body = [((x - hx, 0.0, -hz), (x + hx, 1.3, hz)) for x in xs]
    top = [((x - hx, 1.3, -hz), (x + hx, 1.38, hz)) for x in xs]
    screen = [((x - hx * 0.75, 0.78, hz), (x + hx * 0.75, 1.18, hz + 0.02)) for x in xs]
    red = [((x - hx * 0.6, 0.55, hz), (x - hx * 0.2, 0.66, hz + 0.02)) for x in xs]
    blue = [((x + hx * 0.2, 0.55, hz), (x + hx * 0.6, 0.66, hz + 0.02)) for x in xs]
    return _made_parts(out, [("body", tone(colour, (0.72, 0.70, 0.78, 1.0)), body), ("top", (0.95, 0.95, 0.97, 1.0), top), ("screen", (0.12, 0.16, 0.22, 1.0), screen),
                             ("red", (0.86, 0.34, 0.32, 1.0), red), ("blue", (0.36, 0.56, 0.86, 1.0), blue)])


def table_computer_piece(out, w, d, colour=None):
    """pieces-another-thing (the Celadon Condominiums): FireRed's small computers on the yellow table: the table under them (`colour`) and one computer a cell."""
    xs, cw = _cells_across(w)
    hx, hz = w / 2, max(d, 0.3) / 2
    top = [((-hx, 0.39, -hz), (hx, 0.45, hz))]
    legs = [((s * (hx - 0.09) - 0.05, 0.0, t * (hz - 0.09) - 0.05), (s * (hx - 0.09) + 0.05, 0.39, t * (hz - 0.09) + 0.05)) for s in (-1, 1) for t in (-1, 1)]
    case = [((x - 0.24, 0.45, -0.18), (x + 0.24, 0.85, 0.1)) for x in xs]
    screen = [((x - 0.18, 0.52, 0.1), (x + 0.18, 0.79, 0.12)) for x in xs]
    keys = [((x - 0.2, 0.45, 0.14), (x + 0.2, 0.48, 0.3)) for x in xs]
    return _made_parts(out, [("top", tone(colour, (0.88, 0.78, 0.40, 1.0)), top), ("legs", tone(colour, (0.88, 0.78, 0.40, 1.0), 0.6), legs),
                             ("case", (0.93, 0.93, 0.95, 1.0), case), ("screen", (0.36, 0.62, 0.90, 1.0), screen), ("keys", (0.80, 0.80, 0.78, 1.0), keys)])


def game_box_piece(out, w, d, colour=None):
    """pieces-another-thing (the Copycat's room): FireRed's small game console on the rug: a low white box, a dark slot and its pad on a cord."""
    box = [((-0.24, 0.0, -0.2), (0.24, 0.16, 0.16))]
    slot = [((-0.14, 0.16, -0.1), (0.14, 0.18, 0.02))]
    pad = [((-0.3, 0.0, 0.3), (-0.02, 0.07, 0.44))]
    cord = [((-0.17, 0.0, 0.16), (-0.15, 0.03, 0.3))]
    return _made_parts(out, [("box", tone(colour, (0.90, 0.89, 0.94, 1.0)), box), ("slot", (0.30, 0.30, 0.38, 1.0), slot), ("pad", (0.84, 0.82, 0.90, 1.0), pad),
                             ("cord", (0.25, 0.25, 0.30, 1.0), cord)])


def microscope_piece(out, w, d):
    """rooms-read-c: FireRed's microscope on its small stand (Let's Go has none): a wooden stand with four legs, and on it in Let's Go's lab greys a foot, an arm
    at the back, a tube over the stage and an eyepiece. Floor at y = 0, one cell."""
    top = [((-0.4, 0.5, -0.36), (0.4, 0.58, 0.36))]
    legs = [((x - 0.04, 0.0, z - 0.04), (x + 0.04, 0.5, z + 0.04)) for x in (-0.34, 0.34) for z in (-0.3, 0.3)]
    foot = [((-0.18, 0.58, -0.2), (0.18, 0.65, 0.18))]
    arm = [((-0.06, 0.65, -0.2), (0.06, 1.0, -0.1)), ((-0.06, 0.94, -0.1), (0.06, 1.0, 0.0))]
    stage = [((-0.13, 0.76, -0.1), (0.13, 0.79, 0.14))]
    tube = [((-0.07, 0.86, -0.02), (0.07, 1.1, 0.12))]
    eyepiece = [((-0.05, 1.1, 0.0), (0.05, 1.18, 0.1))]
    return _made_parts(out, [("top", (0.78, 0.55, 0.32, 1.0), top), ("legs", (0.55, 0.38, 0.22, 1.0), legs), ("foot", (0.38, 0.40, 0.45, 1.0), foot),
                             ("arm", (0.70, 0.72, 0.76, 1.0), arm), ("stage", (0.25, 0.26, 0.30, 1.0), stage), ("tube", (0.55, 0.57, 0.62, 1.0), tube),
                             ("eyepiece", (0.25, 0.26, 0.30, 1.0), eyepiece)])


def rack_piece(out, w, d, colour=None):
    """pieces-another-thing: FireRed's metal shelving (the Pokemon Mansion, the Bike Shop's racks): posts, four boards and a back, as wide as its run."""
    hx, hz = max(w - 0.08, 0.6) / 2, max(min(d, 1.0) - 0.3, 0.3) / 2
    posts = [((s * hx - 0.04, 0.0, t * hz - 0.04), (s * hx + 0.04, 1.55, t * hz + 0.04)) for s in (-1, 1) for t in (-1, 1)]
    boards = [((-hx, y, -hz), (hx, y + 0.06, hz)) for y in (0.12, 0.57, 1.02, 1.47)]
    back = [((-hx, 0.12, -hz), (hx, 1.5, -hz + 0.03))]
    return _made_parts(out, [("posts", tone(colour, (0.55, 0.57, 0.62, 1.0), 0.7), posts), ("boards", tone(colour, (0.70, 0.72, 0.76, 1.0), 1.15), boards),
                             ("back", tone(colour, (0.40, 0.42, 0.48, 1.0), 0.55), back)])


def made_colour(rooms_data, name, kind):
    """The colour a `made_by_rule` row gives this kind of this room, read off FireRed's drawing (where the cell's mean colour is the floor's or the trim's), or None."""
    for r in rooms_data.get("made_by_rule", []):
        if r.get("map") == name and r.get("kind") == kind and r.get("colour"):
            return tuple(r["colour"])
    return None


def made_repeats(how):
    """Whether a piece made by this maker is laid as whole copies down its run (the maker makes one cell of its depth)."""
    return how == "shelf"


def wall_lamp_piece(out, w, d):
    """underpass-wall-lamps: FireRed's lamp on the back wall (the Underground Path's): a plate, a short arm and a lit glass above a person's head, flat against the
    back of its cell (-z); not a table lamp on a chest of drawers."""
    z = -max(d, 0.1) / 2
    plate = [((-0.14, 1.52, z), (0.14, 1.86, z + 0.04))]
    arm = [((-0.04, 1.62, z + 0.04), (0.04, 1.68, z + 0.16))]
    glass = [((-0.17, 1.62, z + 0.10), (0.17, 1.90, z + 0.30))]
    return _made_parts(out, [("plate", (0.62, 0.63, 0.55, 1.0), plate), ("arm", (0.45, 0.46, 0.50, 1.0), arm), ("glass", (1.0, 0.96, 0.62, 1.0), glass)])


def plaque_piece(out, w, d):
    """BUG-c35956a7 (the Pewter Museum's small framed plaques): flat on the back wall, a gold frame and a darker picture; Let's Go's pamphlet is a thing half a cell
    deep and lay as a brown square on the ledge."""
    z = -0.5
    frame = [((-0.28, 1.05, z), (0.28, 1.43, z + 0.03))]
    face = [((-0.21, 1.11, z + 0.03), (0.21, 1.37, z + 0.04))]
    return _made_parts(out, [("frame", (0.88, 0.76, 0.28, 1.0), frame), ("face", (0.56, 0.46, 0.22, 1.0), face)])


def menu_slips_piece(out, w, d):
    """The restaurant's menu boards: four pink paper slips with a mark each, hung across FireRed's cells flat on the back wall."""
    z = -0.5
    slips, marks = [], []
    for i in range(4):
        x = -w / 2 + (i + 0.5) * w / 4
        slips.append(((x - 0.1, 1.0, z), (x + 0.1, 1.55, z + 0.02)))
        marks.append(((x - 0.025, 1.1, z + 0.02), (x + 0.025, 1.45, z + 0.03)))
    return _made_parts(out, [("slip", (0.95, 0.52, 0.68, 1.0), slips), ("mark", (0.45, 0.20, 0.32, 1.0), marks)])


def book_table_piece(out, w, d, colour=None):
    """The roof room's table: FireRed draws an open book and a red pen on it; a run one cell wide is the same table bare (the small one beside it)."""
    hx, hz = max(w, 1.0) / 2 - 0.1, max(d, 1.0) / 2 - 0.15
    top = [((-hx, 0.62, -hz), (hx, 0.72, hz))]
    legs = [((x, 0.0, z), (x + 0.1, 0.62, z + 0.1)) for x in (-hx + 0.04, hx - 0.14) for z in (-hz + 0.04, hz - 0.14)]
    parts = [("top", tone(colour, (0.90, 0.80, 0.48, 1.0)), top), ("legs", (0.45, 0.46, 0.50, 1.0), legs)]
    if w >= 1.5:
        parts += [("cover", (0.25, 0.55, 0.85, 1.0), [((-0.66, 0.72, -0.22), (0.14, 0.745, 0.22))]),
                  ("pages", (0.97, 0.97, 0.94, 1.0), [((-0.62, 0.745, -0.19), (-0.28, 0.78, 0.19)), ((-0.24, 0.745, -0.19), (0.10, 0.78, 0.19))]),
                  ("pen", (0.88, 0.25, 0.20, 1.0), [((0.28, 0.72, -0.2), (0.34, 0.76, 0.2))])]
    return _made_parts(out, parts)


def slim_bin_piece(out, w, d):
    """The slim white bin FireRed draws beside a cupboard, in the same tile as the cupboard's edge (the Vermilion houses')."""
    return _made_parts(out, [("bin", (0.93, 0.94, 0.95, 1.0), [((-0.14, 0.0, -0.14), (0.14, 0.55, 0.14))]),
                             ("lid", (0.55, 0.57, 0.62, 1.0), [((-0.16, 0.55, -0.16), (0.16, 0.62, 0.16))])])


def added_things(rows, name, dest, stem, first):
    """[extra] of the rooms table's `added` rows for room `name`: a thing FireRed draws inside another thing's tile, so it has no cell of its own."""
    got = []
    for n, row in enumerate(r for r in rows if r["map"] == name):
        file = f"{stem}_added{first + n}.glb"
        MAKERS[row["how"]](os.path.join(dest, file), 1, 1)
        got.append({"path": "letsgo/rooms/" + file, "at": list(row["at"]), "turn": 0, "scale": 1.0, "source": "made:" + row["how"]})
    return got


def plinth_piece(out, w, d, colour=None):
    """BUG-c35956a7 (the Pewter Museum's OLD AMBER): FireRed draws the amber on a low gold stand, not on an office chair; its top is a seat's height, where the
    game lays the thing."""
    stand = [((-0.34, 0.0, -0.3), (0.34, 0.4, 0.3))]
    top = [((-0.37, 0.4, -0.33), (0.37, 0.45, 0.33))]
    card = [((-0.16, 0.08, 0.3), (0.16, 0.2, 0.31))]
    return _made_parts(out, [("stand", tone(colour, (0.85, 0.72, 0.30, 1.0), 0.8), stand), ("top", tone(colour, (0.85, 0.72, 0.30, 1.0)), top),
                             ("card", (0.95, 0.95, 0.92, 1.0), card)])


def lamp_post_piece(out, w, d):
    """roof-lamp-posts-thick: FireRed's aerial on the Trainer Tower's roof, at FireRed's own measure (of a 16 pixel cell: the pole 4 wide, 19 high, on a foot a little wider),
    whatever cells it is drawn over (the grey 0.8 pillar filled half a view from the door)."""
    return _made_parts(out, [("foot", (0.55, 0.57, 0.62, 1.0), [((-0.19, 0.0, -0.19), (0.19, 0.08, 0.19))]),
                             ("pole", (0.88, 0.89, 0.92, 1.0), [((-0.12, 0.08, -0.12), (0.12, 1.12, 0.12))]),
                             ("head", (0.45, 0.46, 0.52, 1.0), [((-0.12, 1.12, -0.12), (0.12, 1.2, 0.12))])])


def porthole_piece(out, w, d):
    """S1: a ship's porthole is a small round window (0.55 of a cell across) in a brass ring, at the height of the corridor's eye line, not
    the Champion's room's tall window the kind took before: a ring, a dark blue glass and a cross of brass bars."""
    cy, ring, glass, depth = 1.55, 0.30, 0.22, 0.10
    return _made_parts(out, [("brass", (0.80, 0.62, 0.22, 1.0), [("disc", 0.0, cy, 0.0, ring, depth, 20)]),
                             ("glass", (0.20, 0.34, 0.48, 1.0), [("disc", 0.0, cy, 0.0, glass, depth + 0.012, 20)])])


def tone(colour, default, k=1.0):
    """furn-made-by-rule (owner pick 12-21 16:29): a made piece's colour is FireRed's own, the mean of the metatile picture on its cell (`tile_colour.cell_rgb`), `k` lighter or darker for a
    part of the piece; with no tile colour (None) the maker's own default."""
    if colour is None:
        return default
    return tuple(min(1.0, c * k) for c in colour[:3]) + (1.0,)      # red, green, blue of a colour that may carry its alpha already


def cell_tone(proto, fr, cells):
    """The tile colour of the first of a piece's `cells` on map `fr` (None where its picture is all clear or there is no map)."""
    if not fr or not cells:
        return None
    return tile_colour.cell_rgb(proto, fr, tuple(cells[0]))


def machine_piece(out, w, d, colour=None):
    """kp-room-furniture: a machine made by rule where the room's own model has none (the Vermilion Gym, the Rocket Hideout): on FireRed's cells (`w` x `d` cells less
    a hand's width each side), a dark plinth, a cabinet under a sloped hood with a grille on it, a screen with a lit strip and three lamps on the south face and louvres
    on the other three, so that no side reads as a plain grey box (BUG-c0f42b3f). Floor at y = 0, one cell to a metre."""
    hx, hz = max(w - 0.2, 0.3) / 2, max(d - 0.2, 0.3) / 2
    bx, bz = hx - 0.06, hz - 0.06      # the cabinet, set in from the plinth so the face things stay inside the cells
    plinth = [((-hx, 0.0, -hz), (hx, 0.12, hz))]
    body = [((-bx, 0.12, -bz), (bx, 0.98, bz))]
    hood = [("taper", 0.0, 0.98, bx, bz, 1.14, bx * 0.72, bz * 0.72)]
    top = [((-bx * 0.5, 1.14, -bz * 0.5 + i * bz * 0.3), (bx * 0.5, 1.17, -bz * 0.5 + i * bz * 0.3 + bz * 0.14)) for i in range(4)]
    panel = [((-bx * 0.8, 0.52, bz), (bx * 0.8, 0.90, bz + 0.02))]
    strip = [((-bx * 0.64, 0.66 + 0.11 * i, bz + 0.02), (bx * (0.64 - 0.3 * i), 0.71 + 0.11 * i, bz + 0.03)) for i in range(2)]
    lamps = [[("disc", bx * x, 0.32, bz + 0.015, min(0.06, bx * 0.14), 0.03, 10)] for x in (-0.5, 0.0, 0.5)]
    louvres = []
    for y in (0.34, 0.50, 0.66):
        louvres += [((-bx - 0.02, y, -bz * 0.7), (-bx, y + 0.07, bz * 0.7)), ((bx, y, -bz * 0.7), (bx + 0.02, y + 0.07, bz * 0.7)), ((-bx * 0.7, y, -bz - 0.02), (bx * 0.7, y + 0.07, -bz))]
    dark = tone(colour, (0.30, 0.32, 0.36, 1.0), 0.45)
    return _made_parts(out, [("plinth", dark, plinth), ("body", tone(colour, (0.62, 0.64, 0.68, 1.0)), body), ("hood", tone(colour, (0.50, 0.52, 0.57, 1.0), 0.8), hood),
                             ("vent", dark, top), ("louvres", dark, louvres), ("panel", (0.12, 0.14, 0.18, 1.0), panel), ("strip", (0.45, 0.95, 0.60, 1.0), strip),
                             ("lamp_red", (0.90, 0.25, 0.20, 1.0), lamps[0]), ("lamp_amber", (0.95, 0.75, 0.20, 1.0), lamps[1]), ("lamp_blue", (0.30, 0.60, 0.95, 1.0), lamps[2])])


LAB_DRUM, LAB_RED = (0.92, 0.93, 0.94, 1.0), (0.86, 0.13, 0.16, 1.0)


def machine_shades(picture):
    """(white, red) of Let's Go's own machine picture: the mean of its near-white pixels and of its red ones; a default for what it holds none of (or no file)."""
    if not picture or not os.path.isfile(picture):
        return LAB_DRUM, LAB_RED
    from PIL import Image
    with Image.open(picture) as im:
        px = list(im.convert("RGBA").resize((64, 64)).getdata())
    def mean(of, default):
        got = [p for p in px if p[3] > 200 and of(p)]
        return tuple(sum(p[i] for p in got) / len(got) / 255 for i in range(3)) + (1.0,) if got else default
    return mean(lambda p: min(p[:3]) > 200, LAB_DRUM), mean(lambda p: p[0] > 120 and p[0] - max(p[1], p[2]) > 70, LAB_RED)


def lab_machine_picture(mdl, texdir):
    """The colour picture of the machine material (`machine01...`) of the room's own model, or None."""
    for mat in mdl.m["materials"]:
        if mat["name"].startswith("machine01"):
            sh, _ = gf2glb.choose(mat["shader"] or "", mat, mdl.m, 1.0, 0.0)
            tx = gf2glb.tex_name(mdl.m, mat, sh) if sh else None
            if tx:
                return os.path.join(texdir, tx + ".png")
    return None


def lab_machine_piece(out, w, d, shades=None):
    """BUG-c0f42b3f: Oak's Lab's ball machine made by rule on its cells (Let's Go's `anm_machine` is panes and a moving picture alone, with no body), in Let's Go's look: a white
    drum under a red lid on a low plinth, a red band round it, and a lit teal tray of red-and-white balls in front with its two hoses. Its white and red are those of Let's Go's
    own machine picture (`shades`). Floor at y = 0."""
    drum, red = shades or (LAB_DRUM, LAB_RED)
    hx, hz = max(w - 0.3, 0.4) / 2, max(d - 0.3, 0.4) / 2
    r = min(hx, hz) * 0.66
    plinth = [((-hx, 0.0, -hz), (hx, 0.12, hz))]
    body = [("body", [(0.12, r * 0.94), (0.20, r), (0.78, r), (0.86, r * 0.96)], 0.87, 16)]
    lid = [("body", [(0.86, r * 1.05), (1.0, r * 1.02), (1.1, r * 0.7), (1.15, r * 0.35)], 1.17, 16)]
    band = [("body", [(0.60, r * 1.02), (0.68, r * 1.02)], 0.68, 16)]
    tray = [((-hx * 0.8, 0.30, hz * 0.62), (hx * 0.8, 0.40, hz))]
    legs = [((sx * hx * 0.7 - 0.04, 0.12, hz * 0.8 - 0.04), (sx * hx * 0.7 + 0.04, 0.30, hz * 0.8 + 0.04)) for sx in (-1, 1)]
    hoses = [((sx * hx * 0.5 - 0.04, 0.40, r * 0.6), (sx * hx * 0.5 + 0.04, 0.48, hz * 0.7)) for sx in (-1, 1)]
    at = [(x * hx * 0.5, hz * 0.83) for x in (-1, 0, 1)]
    whites = [((x - 0.07, 0.40, z - 0.07), (x + 0.07, 0.46, z + 0.07)) for x, z in at]
    reds = [((x - 0.07, 0.46, z - 0.07), (x + 0.07, 0.52, z + 0.07)) for x, z in at]
    return _made_parts(out, [("plinth", (0.55, 0.57, 0.61, 1.0), plinth), ("drum", drum, body), ("lid", red, lid), ("band", red, band), ("tray", (0.25, 0.80, 0.76, 1.0), tray),
                             ("metal", (0.38, 0.40, 0.45, 1.0), legs + hoses), ("ball_white", drum, whites), ("ball_red", red, reds)])


def rug_piece(out, w, d, colour=None, centre=None):
    """ROOMS-WHOLE rule 3: a rug FireRed draws where the room's own model has no carpet: a slab 0.012 high on its cells, a border band 0.12 cell wide in the colour of
    FireRed's edge tile (`colour`) round a field in the colour of its middle tile (`centre`)."""
    hx, hz, h, b = max(w, 0.5) / 2, max(d, 0.5) / 2, 0.012, 0.12
    band = [((-hx, 0.0, -hz), (hx, h, -hz + b)), ((-hx, 0.0, hz - b), (hx, h, hz)), ((-hx, 0.0, -hz + b), (-hx + b, h, hz - b)), ((hx - b, 0.0, -hz + b), (hx, h, hz - b))]
    field = [((-hx + b, 0.0, -hz + b), (hx - b, h, hz - b))]
    return _made_parts(out, [("border", tone(colour, (0.32, 0.42, 0.66, 1.0)), band), ("field", tone(centre, (0.45, 0.56, 0.80, 1.0)), field)])


def middle_cell(cells):
    """The cell of `cells` nearest the middle of their box (a rug's middle tile; the cells under its table are not the rug's)."""
    mx, mz = ((min(c[i] for c in cells) + max(c[i] for c in cells)) / 2 for i in (0, 1))
    return min((tuple(c) for c in cells), key=lambda c: ((c[0] - mx) ** 2 + (c[1] - mz) ** 2, c))


def firstaid_piece(out, w, d, colour=None):
    """The Pokemon Centers' first-aid box (FireRed's red-cross box on the counter; Let's Go has none, D-1288 drew nothing, the owner 16:15 reversed it): made by rule on
    its cell, a white case 0.6 of the cell wide and 0.3 high standing on the counter (0.9 up), a red cross on its south face and a darker lid. `w`, `d` are the cells."""
    hx, hz = min(max(w, 1.0) * 0.3, 0.4), min(max(d, 1.0) * 0.2, 0.3)
    y0, y1 = 0.9, 1.2
    case = [((-hx, y0, -hz), (hx, y1, hz))]
    lid = [((-hx * 1.04, y1, -hz * 1.04), (hx * 1.04, y1 + 0.03, hz * 1.04))]
    cross = [((-0.04, y0 + 0.05, hz), (0.04, y1 - 0.05, hz + 0.01)), ((-0.11, y0 + 0.11, hz), (0.11, y0 + 0.19, hz + 0.01))]
    return _made_parts(out, [("case", tone(colour, (0.93, 0.93, 0.90, 1.0), 1.1), case), ("lid", tone(colour, (0.70, 0.70, 0.68, 1.0), 0.75), lid), ("cross", (0.80, 0.10, 0.10, 1.0), cross)])


def elevator_door_piece(out, w, d, colour=None):
    """furn-made-by-rule (cause D's last step): an elevator's doors where the building's model has none (or none passes K3): a steel frame and two sliding leaves, across the
    wider side of its cells (`w` x `d`, three of them in the department stores), 2.1 high. Faces south (+z); a side turns it."""
    span = min(max(w, d), 3.0)
    hx, t = span / 2 - 0.1, 0.05
    frame = [((-hx - 0.06, 0.0, -t), (-hx, 2.1, t)), ((hx, 0.0, -t), (hx + 0.06, 2.1, t)), ((-hx - 0.06, 2.04, -t), (hx + 0.06, 2.1, t))]
    leaves = [((-hx, 0.0, -t * 0.6), (-0.01, 2.04, t * 0.6)), ((0.01, 0.0, -t * 0.6), (hx, 2.04, t * 0.6))]
    seam = [((-0.01, 0.0, t * 0.6), (0.01, 2.04, t * 0.6 + 0.01))]
    return _made_parts(out, [("frame", tone(colour, (0.30, 0.31, 0.34, 1.0), 0.6), frame), ("leaf", tone(colour, (0.72, 0.74, 0.78, 1.0)), leaves), ("seam", tone(colour, (0.22, 0.23, 0.25, 1.0), 0.4), seam)])


def lift_house_piece(out, w, d, colour=None):
    """trainer-tower-roof-block: FireRed's lift on an open roof: the lift's doors in a house of their own, two cells deep, as high as its doors and a lintel over them.
    Faces south (+z)."""
    span = min(max(w, d), 3.0)
    hx, t = span / 2 - 0.1, 0.05
    walls = [((-hx - 0.3, 0.0, -1.6), (hx + 0.3, 2.3, -t))]
    cap = [((-hx - 0.36, 2.3, -1.66), (hx + 0.36, 2.42, 0.04))]
    sides = [((-hx - 0.3, 0.0, -t), (-hx - 0.06, 2.3, 0.0)), ((hx + 0.06, 0.0, -t), (hx + 0.3, 2.3, 0.0)), ((-hx - 0.06, 2.1, -t), (hx + 0.06, 2.3, 0.0))]
    frame = [((-hx - 0.06, 0.0, -t), (-hx, 2.1, t)), ((hx, 0.0, -t), (hx + 0.06, 2.1, t)), ((-hx - 0.06, 2.04, -t), (hx + 0.06, 2.1, t))]
    leaves = [((-hx, 0.0, -t * 0.6), (-0.01, 2.04, t * 0.6)), ((0.01, 0.0, -t * 0.6), (hx, 2.04, t * 0.6))]
    seam = [((-0.01, 0.0, t * 0.6), (0.01, 2.04, t * 0.6 + 0.01))]
    return _made_parts(out, [("house", (0.55, 0.60, 0.36, 1.0), walls + sides), ("cap", (0.62, 0.63, 0.66, 1.0), cap), ("frame", (0.62, 0.36, 0.28, 1.0), frame),
                             ("leaf", (0.82, 0.28, 0.13, 1.0), leaves), ("seam", (0.30, 0.14, 0.10, 1.0), seam)])


def barrel_piece(out, w, d, colour=None):
    """furn-made-by-rule: a barrel made by rule where no part of Let's Go's is one (the S.S. Anne's deck): a wooden drum on its cell (0.85 of the smaller side), three iron
    hoops, a lid. Floor at y = 0, one cell to a metre."""
    r = max(min(w, d) * 0.85, 0.3) / 2
    h = 0.9
    body = [((-r, 0.0, -r), (r, h, r))]
    hoops = [((-r * 1.03, y, -r * 1.03), (r * 1.03, y + 0.05, r * 1.03)) for y in (0.1, 0.43, 0.75)]
    lid = [((-r * 0.9, h, -r * 0.9), (r * 0.9, h + 0.03, r * 0.9))]
    return _made_parts(out, [("wood", tone(colour, (0.45, 0.30, 0.16, 1.0)), body), ("hoop", tone(colour, (0.25, 0.25, 0.27, 1.0), 0.5), hoops), ("lid", tone(colour, (0.55, 0.38, 0.22, 1.0), 1.15), lid)])


def crate_piece(out, w, d, colour=None):
    """furn-made-by-rule: a crate (or a stack of them over `w` x `d` cells) made by rule: a wooden box 0.9 high on the cells less a hand's width, a darker batten round its
    top and foot. Floor at y = 0."""
    hx, hz, h = max(w - 0.08, 0.3) / 2, max(d - 0.08, 0.3) / 2, 0.9
    body = [((-hx, 0.0, -hz), (hx, h, hz))]
    battens = [((-hx * 1.02, y, -hz * 1.02), (hx * 1.02, y + 0.06, hz * 1.02)) for y in (0.0, h - 0.06)]
    return _made_parts(out, [("planks", tone(colour, (0.62, 0.46, 0.27, 1.0)), body), ("batten", tone(colour, (0.38, 0.27, 0.15, 1.0), 0.6), battens)])


def block_piece(out, w, d, colour=None):
    """furn-made-by-rule: a kind no rule gives a shape of its own (a counter-height cabinet) is made as a plain case on its cells, 0.9 high: a piece of furniture standing on
    FireRed's cells, never nothing and never the wall's block."""
    hx, hz, h = max(w - 0.1, 0.3) / 2, max(d - 0.1, 0.3) / 2, 0.9
    body = [((-hx, 0.0, -hz), (hx, h, hz))]
    top = [((-hx * 1.02, h, -hz * 1.02), (hx * 1.02, h + 0.04, hz * 1.02))]
    return _made_parts(out, [("case", tone(colour, (0.66, 0.60, 0.50, 1.0)), body), ("top", tone(colour, (0.48, 0.43, 0.36, 1.0), 0.75), top)])


def _along(w, d):
    """The centres (x, z) of the cells a piece of `w` by `d` cells covers, about its middle."""
    nx, nz = max(int(round(w)), 1), max(int(round(d)), 1)
    return [(i - (nx - 1) / 2, j - (nz - 1) / 2) for i in range(nx) for j in range(nz)]


def plant_piece(out, w, d, colour=None):
    """room-thing-makers: a potted plant on each of its cells where no part serves: a pot, a stem and a crown of leaves in three tiers."""
    pots, stems, leaves = [], [], []
    for x, z in _along(w, d):
        pots.append(((x - 0.2, 0.0, z - 0.2), (x + 0.2, 0.34, z + 0.2)))
        stems.append(((x - 0.04, 0.34, z - 0.04), (x + 0.04, 0.6, z + 0.04)))
        leaves += [((x - 0.34, 0.55, z - 0.2), (x + 0.34, 0.75, z + 0.2)), ((x - 0.2, 0.7, z - 0.34), (x + 0.2, 0.92, z + 0.34)), ((x - 0.18, 0.92, z - 0.18), (x + 0.18, 1.15, z + 0.18))]
    return _made_parts(out, [("pot", (0.62, 0.36, 0.24, 1.0), pots), ("stem", (0.36, 0.26, 0.16, 1.0), stems), ("leaf", tone(colour, (0.24, 0.55, 0.28, 1.0)), leaves)])


def shutter_piece(out, w, d, colour=None):
    """room-thing-makers: a rolled-down shutter on the wall over its cells: slats one above the other in a frame, a little proud of the wall."""
    hx, h = max(w - 0.04, 0.3) / 2, 2.0
    slats = [((-hx, 0.04 + 0.16 * n, -0.03), (hx, 0.04 + 0.16 * n + 0.13, 0.03)) for n in range(11)]
    frame = [((-hx - 0.02, 0.0, -0.05), (-hx + 0.05, h, 0.05)), ((hx - 0.05, 0.0, -0.05), (hx + 0.02, h, 0.05)), ((-hx - 0.02, h - 0.14, -0.06), (hx + 0.02, h, 0.06))]
    return _made_parts(out, [("slat", tone(colour, (0.66, 0.68, 0.72, 1.0)), slats), ("frame", tone(colour, (0.40, 0.42, 0.46, 1.0), 0.7), frame)])


def binoculars_piece(out, w, d, colour=None):
    """room-thing-makers: a viewer on a post for each two cells of its run (FireRed's is two wide): the post, its foot, and two tubes looking north out of the room."""
    feet, posts, tubes = [], [], []
    for n in range(max(int(round(w / 2)), 1)):
        x = (n - (max(int(round(w / 2)), 1) - 1) / 2) * 2.0
        feet.append(((x - 0.2, 0.0, -0.2), (x + 0.2, 0.08, 0.2)))
        posts.append(((x - 0.06, 0.08, -0.06), (x + 0.06, 0.9, 0.06)))
        tubes += [((x - 0.24, 0.9, -0.28), (x - 0.04, 1.08, 0.24)), ((x + 0.04, 0.9, -0.28), (x + 0.24, 1.08, 0.24))]
    return _made_parts(out, [("foot", (0.30, 0.32, 0.36, 1.0), feet), ("post", (0.55, 0.57, 0.62, 1.0), posts), ("tube", tone(colour, (0.72, 0.24, 0.22, 1.0)), tubes)])


def diary_piece(out, w, d, colour=None):
    """The Pokemon Mansion's diaries, which no part of Let's Go's names: an open book on a small wooden stand on FireRed's cell (a plain block before)."""
    stand = [((-0.3, 0.62, -0.24), (0.3, 0.7, 0.24)), ((-0.07, 0.04, -0.07), (0.07, 0.62, 0.07)), ((-0.22, 0.0, -0.18), (0.22, 0.04, 0.18))]
    cover = [((-0.27, 0.7, -0.19), (0.27, 0.73, 0.19))]
    pages = [((-0.25, 0.73, -0.17), (-0.01, 0.77, 0.17)), ((0.01, 0.73, -0.17), (0.25, 0.77, 0.17))]
    return _made_parts(out, [("stand", (0.45, 0.30, 0.18, 1.0), stand), ("cover", (0.55, 0.16, 0.14, 1.0), cover), ("pages", (0.93, 0.90, 0.80, 1.0), pages)])


def gold_grave_piece(out, w, d, colour=None):
    """rooms-causes row 19: FireRed's gold grave (the Pokemon Tower), one to a cell: a low base, an upright stone with a rounded head and a darker plate on its face."""
    base, stone, plate = [], [], []
    for x, z in _along(w, d):
        base.append(((x - 0.42, 0.0, z - 0.3), (x + 0.42, 0.18, z + 0.34)))
        stone += [((x - 0.3, 0.18, z - 0.14), (x + 0.3, 0.86, z + 0.1)), ("disc", x, 0.86, z - 0.02, 0.3, 0.24, 20)]
        plate.append(((x - 0.18, 0.38, z + 0.1), (x + 0.18, 0.78, z + 0.12)))
    return _made_parts(out, [("base", (0.66, 0.52, 0.20, 1.0), base), ("stone", (0.93, 0.74, 0.22, 1.0), stone), ("plate", (0.55, 0.40, 0.10, 1.0), plate)])


def rubble_piece(out, w, d, colour=None):
    """room-thing-makers: broken stone on each of its cells: three blocks of unlike sizes, turned about cell by cell so no two neighbours are the same."""
    big, small = [], []
    for n, (x, z) in enumerate(_along(w, d)):
        sx, sz = (1, -1)[n % 2], (1, 1, -1)[n % 3]
        big.append(((x - 0.3, 0.0, z - 0.24), (x + 0.16, 0.34, z + 0.22)) if sx > 0 else ((x - 0.18, 0.0, z - 0.3), (x + 0.3, 0.28, z + 0.12)))
        small += [((x + 0.12 * sx, 0.0, z + 0.18 * sz - 0.14), (x + 0.12 * sx + 0.24, 0.2, z + 0.18 * sz + 0.1)), ((x - 0.34, 0.0, z + 0.14), (x - 0.12, 0.14, z + 0.38))]
    return _made_parts(out, [("stone", tone(colour, (0.56, 0.52, 0.46, 1.0)), big), ("chip", tone(colour, (0.44, 0.40, 0.36, 1.0), 0.8), small)])


def food_piece(out, w, d, colour=None):
    """room-thing-makers: a meal laid on its cells: a low cloth-covered stand, a plate on each cell with something on it."""
    hx, hz = max(w - 0.16, 0.3) / 2, max(d - 0.16, 0.3) / 2
    stand = [((-hx, 0.0, -hz), (hx, 0.55, hz))]
    plates = [("disc_y", x, z) for x, z in _along(w, d)]
    dish = [((x - 0.24, 0.55, z - 0.24), (x + 0.24, 0.58, z + 0.24)) for _, x, z in plates]
    meal = [((x - 0.13, 0.58, z - 0.13), (x + 0.13, 0.7, z + 0.13)) for _, x, z in plates]
    return _made_parts(out, [("cloth", tone(colour, (0.90, 0.88, 0.82, 1.0)), stand), ("plate", (0.95, 0.96, 0.98, 1.0), dish), ("meal", (0.80, 0.45, 0.20, 1.0), meal)])


def sign_piece(out, w, d, colour=None):
    """room-thing-makers: a standing board: two short posts and the board between them, its face to the front."""
    hx = max(w - 0.2, 0.3) / 2
    posts = [((-hx + 0.04, 0.0, -0.05), (-hx + 0.12, 0.55, 0.05)), ((hx - 0.12, 0.0, -0.05), (hx - 0.04, 0.55, 0.05))]
    board = [((-hx, 0.55, -0.05), (hx, 1.05, 0.05))]
    face = [((-hx + 0.07, 0.62, 0.05), (hx - 0.07, 0.98, 0.065))]
    return _made_parts(out, [("post", (0.40, 0.28, 0.16, 1.0), posts), ("board", tone(colour, (0.62, 0.46, 0.26, 1.0), 0.75), board), ("face", tone(colour, (0.94, 0.90, 0.78, 1.0), 1.25), face)])


def pc_piece(out, w, d, colour=None, without=()):
    """rooms-wrong-furniture (the Day Care's PC): a computer made where the room's own model has none, so that none is cut from another house together with that
    house's desk (Cerulean's pc01 + bm_desk02): one to each cell FireRed draws it on (two cabinets in the Mansion are two, not one small thing in the middle), each a
    low stand 0.75 of the cell, a cream case on it with a dark screen on its south face, a keyboard slab in front. `without`: the cells along the run (0 its west one) where the
    room's own thing stands already (Let's Go's machine in Oak's Lab). Floor at y = 0."""
    nx, nz = max(1, round(w)), max(1, round(d))
    hx, hz = max(min(w, 1.0) - 0.25, 0.3) / 2, max(min(d, 1.0) - 0.25, 0.3) / 2
    stand, case, screen, keys = [], [], [], []
    for x in (i - (nx - 1) / 2 for i in range(nx) if i not in without):
        for z in (j - (nz - 1) / 2 for j in range(nz)):
            stand.append(((x - hx, 0.0, z - hz), (x + hx, 0.55, z + hz)))
            case.append(((x - hx * 0.9, 0.55, z - hz * 0.8), (x + hx * 0.9, 1.0, z + hz * 0.8)))
            screen.append(((x - hx * 0.7, 0.62, z + hz * 0.8), (x + hx * 0.7, 0.93, z + hz * 0.8 + 0.02)))
            keys.append(((x - hx * 0.7, 0.55, z + hz * 0.8), (x + hx * 0.7, 0.58, z + hz * 0.8 + 0.18)))
    return _made_parts(out, [("stand", tone(colour, (0.62, 0.55, 0.42, 1.0), 0.8), stand), ("case", tone(colour, (0.93, 0.90, 0.80, 1.0), 1.3), case),
                             ("screen", (0.10, 0.18, 0.22, 1.0), screen), ("keys", tone(colour, (0.55, 0.55, 0.52, 1.0), 0.9), keys)])


def papers_piece(out, w, d, colour=None):
    """rooms-next: FireRed's table with a stack of papers (Silph Co., the Hideout, the Warehouse): a table over its cells and on it a stack of white sheets with a buff
    folder, one stack to each two cells of its long side. Floor at y = 0."""
    hx, hz = max(w - 0.15, 0.3) / 2, max(d - 0.15, 0.3) / 2
    top = [((-hx, 0.39, -hz), (hx, 0.45, hz))]
    legs = [((sx * (hx - 0.04) - 0.05, 0.0, sz * (hz - 0.04) - 0.05), (sx * (hx - 0.04) + 0.05, 0.39, sz * (hz - 0.04) + 0.05)) for sx in (-1, 1) for sz in (-1, 1)]
    long = max(w, d)
    n = max(1, round(long / 2))
    sheets, folder = [], []
    for c in (long / n * (i + 0.5) - long / 2 for i in range(n)):
        x, z = (c, 0.0) if w >= d else (0.0, c)
        sheets += [((x - 0.24, 0.45 + 0.05 * k, z - 0.18), (x + 0.20 + 0.02 * k, 0.49 + 0.05 * k, z + 0.18)) for k in range(3)]
        folder.append(((x - 0.20, 0.60, z - 0.15), (x + 0.18, 0.63, z + 0.15)))
    return _made_parts(out, [("top", tone(colour, (0.92, 0.92, 0.90, 1.0), 1.2), top), ("legs", (0.45, 0.46, 0.50, 1.0), legs),
                             ("sheets", (0.97, 0.97, 0.93, 1.0), sheets), ("folder", (0.82, 0.72, 0.45, 1.0), folder)])


def table_piece(out, w, d, colour=None):
    """rooms-wrong-furniture (the Day Care's table): a low table made over its cells (`w` x `d`, a hand's width less) where the room's own model has none, so that none is
    taken from another house: a top 0.06 thick at 0.45, four legs. Floor at y = 0."""
    hx, hz = max(w - 0.15, 0.3) / 2, max(d - 0.15, 0.3) / 2
    top = [((-hx, 0.39, -hz), (hx, 0.45, hz))]
    lx, lz = 0.05, 0.05
    legs = [((sx * (hx - 0.04) - lx, 0.0, sz * (hz - 0.04) - lz), (sx * (hx - 0.04) + lx, 0.39, sz * (hz - 0.04) + lz)) for sx in (-1, 1) for sz in (-1, 1)]
    return _made_parts(out, [("top", tone(colour, (0.66, 0.48, 0.30, 1.0)), top), ("legs", tone(colour, (0.48, 0.34, 0.20, 1.0), 0.7), legs)])


def office_desk_piece(out, w, d, colour=None):
    """silph-desks-blocks (BUG-0d2e0eb3): FireRed's office table over its cells (`w` x `d`, a hand's width less): a light top with a yellow edge under it, a panel on each
    short end and a computer at its back (-z). Floor at y = 0. FireRed's tile colour for the top."""
    hx, hz = max(w - 0.15, 0.3) / 2, max(d - 0.15, 0.3) / 2
    top = [((-hx, 0.66, -hz), (hx, 0.72, hz))]
    edge = [((-hx, 0.62, -hz), (hx, 0.66, hz))]
    ends = [((x, 0.0, -hz + 0.05), (x + 0.06, 0.62, hz - 0.05)) for x in (-hx + 0.04, hx - 0.1)]
    # a computer for every two cells of the top, papers beside it
    n = max(int(round(w / 2.0)), 1)
    xs = [(i - (n - 1) / 2) * (w / n) for i in range(n)]
    base = [((x - 0.14, 0.72, -hz + 0.08), (x + 0.14, 0.76, -hz + 0.22)) for x in xs]
    screen = [((x - 0.2, 0.76, -hz + 0.11), (x + 0.2, 1.02, -hz + 0.16)) for x in xs]
    paper = [((x - 0.14, 0.72, hz - 0.32), (x + 0.1, 0.735, hz - 0.08)) for x in xs]
    return _made_parts(out, [("top", tone(colour, (0.80, 0.80, 0.84, 1.0)), top), ("edge", (0.86, 0.72, 0.28, 1.0), edge),
                             ("ends", tone(colour, (0.62, 0.63, 0.68, 1.0), 0.75), ends + base), ("screen", (0.25, 0.42, 0.55, 1.0), screen),
                             ("paper", (0.96, 0.96, 0.93, 1.0), paper)])


def pool_piece(out, w, d, colour=None):
    """silph-fountains (BUG-2969836b): one run of a fountain's pool (`w` x `d` cells): a low white basin with its water on top, to its very edges, so that the runs side
    by side read as one pool."""
    hx, hz = w / 2, d / 2
    return _made_parts(out, [("basin", (0.90, 0.91, 0.92, 1.0), [((-hx, 0.0, -hz), (hx, 0.24, hz))]),
                             ("water", (0.38, 0.62, 0.82, 1.0), [((-hx, 0.24, -hz), (hx, 0.27, hz))])])


def made_by_run(how, kind=None):
    """Whether a made kind takes a file for each size of run the room lays (BUG-c0f42b3f: one machine stretched or shrunk over another run read as loose panels).
    rooms-read-b: so does rubble made under another kind's name (the Power Plant's rock: one 6.6 cell strip squeezed onto each run); the Mansion's own
    `rubble` kind is made a heap of each run further on."""
    return how in ("pool", "office_desk", "rail", "conveyor", "machine", "drum", "pc", "papers") or how == "rubble" and kind != "rubble"


def made_runs_of(entry, plan, kind, maker, dest, stem, **colour):
    """A made kind laid as runs of several sizes takes a file for each (`fitted`, the game lays the one of the run), in place of its one file."""
    runs = sorted({(round(p["size"][0], 3), round(p["size"][1], 3)) for p in plan if p["kind"] == kind}, key=lambda r: (-r[0] * r[1], r))
    os.remove(os.path.join(dest, os.path.basename(entry["path"])))
    fitted = []
    for r in runs:
        file = f"{stem}_run_{round(r[0] * 100)}x{round(r[1] * 100)}.glb"
        size, _ = maker(os.path.join(dest, file), r[0], r[1], **colour)
        fitted.append({"want": [r[0], r[1]], "path": "letsgo/rooms/" + file, "size": size})
    entry.update(path=fitted[0]["path"], size=fitted[0]["size"], want=fitted[0]["want"], fitted=fitted)


def cabinet_piece(out, w, d, colour=None):
    """Family R (the class maker for a cupboard, a bookshelf, a dresser, a display case): a closed case on its cells (`w` x `d`, a hand's width less) 1.5 high, a cap
    on top and a door a cell along its south face, each with a knob. Floor at y = 0."""
    hx, hz, h = max(w - 0.1, 0.3) / 2, max(d - 0.2, 0.3) / 2, 1.5
    body = [((-hx, 0.0, -hz), (hx, h, hz))]
    cap = [((-hx * 1.02, h, -hz * 1.02), (hx * 1.02, h + 0.06, hz * 1.02))]
    n = max(int(round(w)), 1)
    each = 2 * hx / n
    doors = [((-hx + i * each + 0.05, 0.1, hz), (-hx + (i + 1) * each - 0.05, h - 0.1, hz + 0.02)) for i in range(n)]
    knobs = [((-hx + (i + 1) * each - 0.17, 0.72, hz + 0.02), (-hx + (i + 1) * each - 0.11, 0.80, hz + 0.05)) for i in range(n)]
    return _made_parts(out, [("case", tone(colour, (0.62, 0.46, 0.30, 1.0), 0.85), body), ("cap", tone(colour, (0.46, 0.33, 0.20, 1.0), 0.65), cap),
                             ("door", tone(colour, (0.70, 0.54, 0.36, 1.0)), doors), ("knob", (0.86, 0.80, 0.55, 1.0), knobs)])


def fridge_piece(out, w, d, colour=None):
    """borrowed-furn-b (the Marts' drinks fridge): a cooler made over its cells (`w` x `d`, a hand's width less) where the Mart's own model has none, so none is taken from a
    house: a tall case 1.7 high, a glass door panel on its south face with a handle bar, a cap on top. Floor at y = 0. FireRed's tile colour, as the other makers."""
    hx, hz, h = max(w - 0.2, 0.3) / 2, max(d - 0.2, 0.3) / 2, 1.7
    body = [((-hx, 0.0, -hz), (hx, h, hz))]
    door = [((-hx * 0.85, 0.12, hz), (hx * 0.85, h - 0.15, hz + 0.02))]
    bar = [((hx * 0.6, 0.6, hz + 0.02), (hx * 0.72, 1.2, hz + 0.05))]
    cap = [((-hx * 1.02, h, -hz * 1.02), (hx * 1.02, h + 0.05, hz * 1.02))]
    return _made_parts(out, [("case", tone(colour, (0.80, 0.84, 0.86, 1.0)), body), ("glass", (0.55, 0.72, 0.80, 1.0), door),
                             ("handle", tone(colour, (0.35, 0.35, 0.38, 1.0), 0.5), bar), ("cap", tone(colour, (0.62, 0.66, 0.68, 1.0), 0.8), cap)])


# BUG-6804e1f8: the badge on each gym's crest, drawn here pixel by pixel after the one FireRed draws there (9 x 9; a letter per colour, '.' the plaque).
GYM_BADGES = {
    'PewterCity_Gym': ({'a': (0.45, 0.47, 0.52), 'b': (0.70, 0.72, 0.77)},      # Boulder: a grey octagon
                       ('..aaaaa..', '.abbbbba.', 'abbbbbbba', 'abbbbbbba', 'abbbbbbba', 'abbbbbbba', 'abbbbbbba', '.abbbbba.', '..aaaaa..')),
    'CeruleanCity_Gym': ({'a': (0.22, 0.45, 0.85), 'b': (0.62, 0.82, 0.98)},      # Cascade: a blue drop
                         ('....a....', '....a....', '...aaa...', '..aaaaa..', '.aabaaaa.', '.abbaaaa.', '.aabaaaa.', '..aaaaa..', '...aaa...')),
    'VermilionCity_Gym': ({'a': (0.98, 0.80, 0.20), 'b': (0.93, 0.48, 0.16)},      # Thunder: a sun's points round an orange heart
                          ('....a....', '.a..a..a.', '..aaaaa..', '..abbba..', 'aaabbbaaa', '..abbba..', '..aaaaa..', '.a..a..a.', '....a....')),
    'CeladonCity_Gym': ({'a': (0.90, 0.30, 0.32), 'b': (0.95, 0.66, 0.22), 'c': (0.35, 0.72, 0.38), 'd': (0.30, 0.55, 0.90), 'e': (0.98, 0.92, 0.45)},      # Rainbow: a flower
                        ('...aaa...', '...aaa...', 'bb.aaa.cc', 'bbbeeeccc', 'bbbeeeccc', '.bbeeecc.', '..dd.dd..', '.ddd.ddd.', '.dd...dd.')),
    'FuchsiaCity_Gym': ({'a': (0.93, 0.36, 0.62), 'b': (0.99, 0.70, 0.84)},      # Soul: a pink heart
                        ('.........', '.aa...aa.', 'abbaaaaaa', 'abaaaaaaa', 'aaaaaaaaa', '.aaaaaaa.', '..aaaaa..', '...aaa...', '....a....')),
    'SaffronCity_Gym': ({'a': (0.90, 0.68, 0.16), 'b': (0.99, 0.87, 0.36)},      # Marsh: a gold ring round a gold dot
                        ('..aaaaa..', '.a.....a.', 'a..bbb..a', 'a.bbbbb.a', 'a.bbbbb.a', 'a.bbbbb.a', 'a..bbb..a', '.a.....a.', '..aaaaa..')),
    'CinnabarIsland_Gym': ({'a': (0.90, 0.28, 0.12), 'b': (0.99, 0.62, 0.15), 'c': (0.99, 0.88, 0.35)},      # Volcano: a flame
                           ('....a....', '...aa....', '...aaa.a.', '.a.abaaa.', '.aaabbaa.', 'aaabcbbaa', 'aabbccbaa', '.abbccba.', '..aaaaa..')),
    'ViridianCity_Gym': ({'a': (0.10, 0.52, 0.46), 'b': (0.40, 0.82, 0.62)},      # Earth: a teal leaf
                         ('......aaa', '....aabba', '...abbbaa', '..abbbab.', '.abbbabba', '.abbabbba', '.abaabba.', '.aabbaa..', 'aaaaa....')),
}
BADGE_PIXEL = 0.044


def crest_piece(out, w, d, colour=None, badge=None):
    """A gym's badge sign (BUG-6804e1f8): a round plaque on the wall in a darker ring, in its tile's colour, with the gym's own badge (`badge`, a map of GYM_BADGES)
    raised on it pixel by pixel in the badge's colours; with none, a plain boss."""
    cy, back = 1.45, -max(d, 0.1) / 2
    parts = [("ring", tone(colour, (0.55, 0.57, 0.60, 1.0), 0.7), [("disc", 0.0, cy, back + 0.02, 0.36, 0.04, 24)]),
             ("face", tone(colour, (0.82, 0.84, 0.86, 1.0), 1.2), [("disc", 0.0, cy, back + 0.035, 0.28, 0.07, 24)])]
    if badge not in GYM_BADGES:
        parts.append(("boss", tone(colour, (0.95, 0.96, 0.97, 1.0), 1.4), [("disc", 0.0, cy, back + 0.05, 0.13, 0.10, 24)]))
        return _made_parts(out, parts)
    colours, rows = GYM_BADGES[badge]
    for n, (letter, rgb) in enumerate(sorted(colours.items())):
        boxes = []
        for r, row in enumerate(rows):
            for c, got in enumerate(row):
                if got == letter:
                    x, y = (c - len(row) / 2) * BADGE_PIXEL, cy + (len(rows) / 2 - r - 1) * BADGE_PIXEL
                    boxes.append(((round(x, 4), round(y, 4), back + 0.07), (round(x + BADGE_PIXEL, 4), round(y + BADGE_PIXEL, 4), back + 0.095)))
        parts.append((f"emblem{n}", rgb + (1.0,), boxes))
    return _made_parts(out, parts)


def orb_lamp_piece(out, w, d, colour=None):
    """D-1397: the Champion room's lamps, on cells one walks on: a post with a green orb, at the back edge of the lower of its two rows (z 0 to 0.25 from the
    footprint's middle), whole in height."""
    return _made_parts(out, [("foot", tone(colour, (0.45, 0.47, 0.55, 1.0), 0.8), [((-0.22, 0.0, 0.01), (0.22, 0.2, 0.24))]),
                             ("post", tone(colour, (0.75, 0.76, 0.80, 1.0)), [((-0.14, 0.2, 0.06), (0.14, 1.1, 0.19))]),
                             ("cap", (0.93, 0.83, 0.40, 1.0), [((-0.2, 1.1, 0.03), (0.2, 1.28, 0.22))]),
                             ("orb", (0.30, 0.80, 0.45, 1.0), [("disc", 0.0, 1.38, 0.125, 0.1, 0.18, 12)])])


def glass_screen_piece(out, w, d, colour=None):
    """D-1397: Silph Co.'s blue glass on cells one walks on: framed panes as wide as its footprint, at the back edge of its lower row."""
    hx = max(w - 0.1, 0.4) / 2
    frame = [((-hx, 0.0, 0.04), (hx, 0.15, 0.2)), ((-hx, 1.15, 0.04), (hx, 1.25, 0.2))]
    frame += [((x - 0.04, 0.15, 0.04), (x + 0.04, 1.15, 0.2)) for x in (-hx + 0.04, 0.0, hx - 0.04)]
    return _made_parts(out, [("frame", (0.38, 0.46, 0.66, 1.0), frame), ("glass", (0.62, 0.80, 0.95, 1.0), [((-hx + 0.08, 0.15, 0.09), (hx - 0.08, 1.15, 0.13))])])


def conveyor_piece(out, w, d, colour=None):
    """BUG-ed97c4ce: FireRed's orange unit: a flat orange top with a bolt in each corner over a row of upright grey slats in an orange frame, on FireRed's cells."""
    hx, hz = max(w - 0.1, 0.3) / 2, max(d - 0.1, 0.3) / 2
    top = [((-hx, 0.62, -hz), (hx, 0.74, hz))]
    bolts = [((x - 0.04, 0.74, z - 0.04), (x + 0.04, 0.76, z + 0.04)) for x in (-hx + 0.12, hx - 0.12) for z in (-hz + 0.12, hz - 0.12)]
    frame = [((-hx, 0.0, -hz), (hx, 0.1, hz)), ((-hx, 0.1, -hz), (hx, 0.62, hz - 0.14))]
    count = max(4, int(2 * hx / 0.16))
    slats = [((-hx + 2 * hx * (i + 0.25) / count, 0.1, hz - 0.14), (-hx + 2 * hx * (i + 0.75) / count, 0.62, hz - 0.06)) for i in range(count)]
    return _made_parts(out, [("top", (0.91, 0.62, 0.28, 1.0), top), ("frame", (0.66, 0.36, 0.12, 1.0), frame), ("slats", (0.55, 0.55, 0.58, 1.0), slats + bolts)])


def fish_tank_piece(out, w, d, colour=None):
    """BUG-57c4942e: FireRed's fish tank: a blue-grey stand, the water in a pale frame on it and three tufts of weed in the water, on FireRed's cells."""
    hx, hz = max(w - 0.16, 0.3) / 2, max(d - 0.16, 0.3) / 2
    stand = [((-hx, 0.0, -hz), (hx, 0.45, hz))]
    water = [((-hx * 0.9, 0.45, -hz * 0.9), (hx * 0.9, 1.0, hz * 0.9))]
    rim = [((-hx, 1.0, -hz), (hx, 1.08, hz))]
    weed = [((-0.1, 1.08, z - 0.1), (0.1, 1.11, z + 0.1)) for z in (-hz * 0.55, 0.0, hz * 0.55)]
    return _made_parts(out, [("stand", (0.40, 0.62, 0.80, 1.0), stand), ("water", (0.62, 0.86, 0.95, 1.0), water), ("rim", (0.85, 0.94, 0.97, 1.0), rim),
                             ("weed", (0.45, 0.78, 0.32, 1.0), weed)])


def network_machine_piece(out, w, d, colour=None):
    """Celio's Network Machine (One Island), made by rule: Let's Go's ring is a flat grey platform. FireRed draws a tall blue machine over its cells: a console
    along the front, a big pale screen standing at the back and a bank at each side."""
    hx, hz = max(w - 0.2, 1.0) / 2, max(d - 0.2, 1.0) / 2
    base = [((-hx, 0.0, -hz * 0.4), (hx, 0.7, hz))]
    keys = [((-hx * 0.2, 0.7, hz * 0.55), (hx * 0.2, 0.76, hz * 0.85))]
    frame = [((-hx * 0.8, 0.0, -hz), (hx * 0.8, 2.6, -hz * 0.6))]
    screen = [((-hx * 0.7, 0.9, -hz * 0.6), (hx * 0.7, 2.4, -hz * 0.55))]
    banks = [((x0, 0.0, -hz), (x1, 1.5, hz * 0.3)) for x0, x1 in ((-hx, -hx * 0.8), (hx * 0.8, hx))]
    return _made_parts(out, [("base", (0.24, 0.45, 0.55, 1.0), base), ("frame", (0.45, 0.65, 0.75, 1.0), frame + banks), ("screen", (0.72, 0.85, 0.92, 1.0), screen),
                             ("keys", (0.80, 0.80, 0.78, 1.0), keys)])


def rail_piece(out, w, d, colour=None):
    """FireRed's fences and railings: posts every half cell under a top bar and a middle bar, along the longer side of FireRed's cells."""
    along_x = w >= d
    long, parts = max(w if along_x else d, 1.0), []
    count = max(2, int(round(long * 2)))
    posts = [(-long / 2 + long * (i + 0.5) / count - 0.04, -long / 2 + long * (i + 0.5) / count + 0.04, 0.0, 0.7, 0.05) for i in range(count)]
    bars = [(-long / 2, long / 2, 0.7, 0.78, 0.07), (-long / 2, long / 2, 0.34, 0.4, 0.04)]
    for boxes in (posts, bars):
        parts.append([((a, y0, -t), (b, y1, t)) if along_x else ((-t, y0, a), (t, y1, b)) for a, b, y0, y1, t in boxes])
    return _made_parts(out, [("posts", tone(colour, (0.55, 0.60, 0.62, 1.0), 0.8), parts[0]), ("bars", tone(colour, (0.70, 0.74, 0.76, 1.0)), parts[1])])


def flower_vase_piece(out, w, d, colour=None):
    """D-1397: the Dojo's flower in its vase, on a cell one walks on: at the back edge of its cell."""
    return _made_parts(out, [("vase", tone(colour, (0.30, 0.50, 0.70, 1.0)), [((-0.11, 0.0, 0.03), (0.11, 0.35, 0.22))]),
                             ("stem", (0.25, 0.55, 0.25, 1.0), [((-0.02, 0.35, 0.11), (0.02, 0.72, 0.14)), ((-0.16, 0.5, 0.1), (0.16, 0.55, 0.15))]),
                             ("flower", (0.95, 0.95, 0.90, 1.0), [("disc", 0.0, 0.8, 0.125, 0.11, 0.1, 10)])])


def panel_piece(out, w, d, colour=None):
    """borrowed-furn-b (a Mart's poster, a Gym's picture): a flat panel hung on the wall behind its cells where the room's own model has none: a frame a hand's width in from the
    cell's sides, 0.8 high at 1.0, 0.04 deep against the wall (its back, -z). Facing south like the other makers."""
    hx, hz = max(w - 0.2, 0.3) / 2, max(d, 0.1) / 2
    frame = [((-hx, 1.0, -hz), (hx, 1.8, -hz + 0.04))]
    inner = [((-hx * 0.88, 1.06, -hz + 0.04), (hx * 0.88, 1.74, -hz + 0.06))]
    return _made_parts(out, [("frame", tone(colour, (0.45, 0.34, 0.22, 1.0), 0.7), frame), ("face", tone(colour, (0.85, 0.80, 0.68, 1.0), 1.2), inner)])


def pillar_piece(out, w, d, colour=None):
    """borrowed-furn-b (the Trainer Tower's pillars, a lamp post): a square column on its cell, a hand's width in, floor to the ceiling (2.8) with a wider foot and cap."""
    r = min(max(w - 0.3, 0.3), max(d - 0.3, 0.3)) / 2
    shaft = [((-r, 0.0, -r), (r, 2.8, r))]
    foot = [((-r * 1.3, 0.0, -r * 1.3), (r * 1.3, 0.2, r * 1.3))]
    cap = [((-r * 1.3, 2.6, -r * 1.3), (r * 1.3, 2.8, r * 1.3))]
    return _made_parts(out, [("shaft", tone(colour, (0.70, 0.68, 0.64, 1.0)), shaft), ("ends", tone(colour, (0.60, 0.58, 0.54, 1.0), 0.85), foot + cap)])


def drum_piece(out, w, d, colour=None):
    """rooms-read-b (the Trainer Tower's posts): a low white drum on each cell, as FireRed draws them: a grey body, an orange band, a white domed top."""
    body = [("body", [(0.0, 0.31), (0.46, 0.31)], 0.46, 16, x, z) for x, z in _along(w, d)]
    band = [("body", [(0.46, 0.33), (0.56, 0.33)], 0.56, 16, x, z) for x, z in _along(w, d)]
    top = [("body", [(0.56, 0.31), (0.74, 0.29), (0.86, 0.19)], 0.92, 16, x, z) for x, z in _along(w, d)]
    return _made_parts(out, [("body", (0.72, 0.73, 0.70, 1.0), body), ("band", (0.90, 0.46, 0.18, 1.0), band), ("top", (0.97, 0.97, 0.97, 1.0), top)])


def vent_piece(out, w, d, colour=None):
    """borrowed-furn-b (the Mansion's and the Warehouse's vents): a grille on the wall behind its cells where the room's own model has none: a frame 0.7 wide and 0.5 high at 1.9,
    0.04 deep against the wall, with four slats across it."""
    hx, hz = min(max(w - 0.3, 0.3), 0.7) / 2, max(d, 0.1) / 2
    frame = [((-hx, 1.9, -hz), (hx, 2.4, -hz + 0.04))]
    slats = [((-hx * 0.85, 1.95 + 0.11 * i, -hz + 0.04), (hx * 0.85, 1.98 + 0.11 * i, -hz + 0.07)) for i in range(4)]
    return _made_parts(out, [("frame", tone(colour, (0.50, 0.50, 0.52, 1.0)), frame), ("slats", tone(colour, (0.22, 0.22, 0.24, 1.0), 0.5), slats)])


def cable_piece(out, w, d, colour=None):
    """borrowed-furn-b (the Cable Club's link on the One Island Center): FireRed draws the cable on its cell (a wire machine's picture), so it is made: a low link box on the floor
    with a cord loop beside it, a hand's width in from the cell's sides."""
    hx, hz = max(w - 0.3, 0.3) / 2, max(d - 0.3, 0.3) / 2
    box = [((-hx, 0.0, -hz), (hx, 0.25, hz))]
    cord = [((-hx * 0.9, 0.25, hz * 0.2), (hx * 0.9, 0.29, hz * 0.4))]
    return _made_parts(out, [("box", tone(colour, (0.55, 0.55, 0.58, 1.0)), box), ("cord", tone(colour, (0.15, 0.15, 0.17, 1.0), 0.4), cord)])


ESCALATOR_RISE = 2.6      # an escalator reaches what it leads to: 0.9 of the wall's 2.8 and a little more (room_cover REACH)
ESCALATOR_TREADS = 13


def _escalator(out, w, d, colour, up, treads=None, rise=None, picture=None):
    """borrowed-furn-b (the Pokemon Centers' escalators): Let's Go's Center is one floor and no model draws a way between floors, so none is taken from a house or a gate (a flight of
    stairs is another kind of thing): a belt of 13 treads made on FireRed's cells (`w` wide, `d` long, a hand's width less across), rising (up) from the front (+z, y = 0) to the back
    to ESCALATOR_RISE, or (down) sinking from y = 0 to -ESCALATOR_RISE; a rail on each side stepped with the treads. Facing south."""
    hx, hz = max(w - 0.2, 0.3) / 2, d / 2
    n = treads or ESCALATOR_TREADS
    dz = d / n
    sign = 1.0 if up else -1.0
    if up:
        # BUG-1f1cbd9d: the treads between two smooth sides that slope with the flight, a rail over each. Blocks to the floor with a rail block over
        # each tread stood as a bare saw tooth.
        high = rise or ESCALATOR_RISE
        step = high / n
        treads = [((-hx * 0.8, max(0.0, step * i - 0.04), hz - (i + 1) * dz), (hx * 0.8, step * (i + 1), hz - i * dz)) for i in range(n)]
        front, back = step + 0.02, high + step + 0.02      # the sides' tops: a line over every tread's nose
        sides = [("prism", x - 0.06, x + 0.06, hz, 0.0, front, -hz, 0.0, back) for x in (-hx * 0.9, hx * 0.9)]
        rails = [("prism", x - 0.06, x + 0.06, hz, front + 0.55, front + 0.65, -hz, back + 0.55, back + 0.65) for x in (-hx * 0.9, hx * 0.9)]
        rails += [((x - 0.03, front - 0.05, hz - 0.08), (x + 0.03, front + 0.56, hz - 0.02)) for x in (-hx * 0.9, hx * 0.9)]
        rails += [((x - 0.03, back - 0.05, -hz + 0.02), (x + 0.03, back + 0.56, -hz + 0.08)) for x in (-hx * 0.9, hx * 0.9)]
        if rise is None:      # rule 1: an escalator is glass sides as high as its rail, a dark handrail on them, no grey body; a flight of stairs is as it was
            sides = [("prism", x - 0.02, x + 0.02, hz, 0.0, front + 0.55, -hz, 0.0, back + 0.55) for x in (-hx * 0.9, hx * 0.9)]
            rails = [("prism", x - 0.04, x + 0.04, hz, front + 0.55, front + 0.65, -hz, back + 0.55, back + 0.65) for x in (-hx * 0.9, hx * 0.9)]
        parts = [("treads", tone(colour, (0.72, 0.72, 0.76, 1.0), 1.15), treads),
                 ("glass" if rise is None else "sides", tone(colour, (0.42, 0.42, 0.46, 1.0), 0.65), sides),
                 ("handrail" if rise is None else "rails", tone(colour, (0.20, 0.20, 0.24, 1.0), 0.4), rails)]
        if picture:      # BUG-1f1cbd9d: the room's own picture on the flight; the colour only shades it
            parts = [(key, (k, k, k, 1.0), solids, picture) for (key, _, solids), k in zip(parts, (1.0, 0.7, 0.5))]
        return _made_parts(out, parts)
    high = rise or ESCALATOR_RISE
    treads = []
    for i in range(n):
        z1 = hz - i * dz
        top = sign * high * (i + 1) / n
        lo = min(0.0, top - 0.12) if up else top - 0.12
        treads.append(((-hx * 0.8, lo if up else top - 0.12, z1 - dz), (hx * 0.8, top, z1)))
    front, back = sign * high / n, sign * high      # the treads' line, front to back
    glass = [("prism", x - 0.02, x + 0.02, hz, front - 0.12, 0.55, -hz, back - 0.12, back + 0.55) for x in (-hx * 0.9, hx * 0.9)]
    rails = [("prism", x - 0.04, x + 0.04, hz, 0.55, 0.65, -hz, back + 0.55, back + 0.65) for x in (-hx * 0.9, hx * 0.9)]
    return _made_parts(out, [("treads", tone(colour, (0.62, 0.62, 0.66, 1.0), 0.9), treads), ("glass", tone(colour, (0.42, 0.42, 0.46, 1.0), 0.65), glass),
                             ("handrail", tone(colour, (0.20, 0.20, 0.24, 1.0), 0.4), rails)])


def escalator_up_piece(out, w, d, colour=None):
    """borrowed-furn-b: the escalator up, see `_escalator`."""
    return _escalator(out, w, d, colour, True)


def escalator_down_piece(out, w, d, colour=None):
    """borrowed-furn-b: the escalator down, see `_escalator`."""
    return _escalator(out, w, d, colour, False)


def stairs_down_piece(out, w, d, colour=None, picture=None):
    """Family R (the class maker for a way down): solid steps going down from the floor at its front (+z), a step to every 0.45 of its run and no deeper than its run,
    each standing on the flight's bottom; a side each whole from that bottom to a hand's breadth over the steps, and a wall closing the deep end. Thin slabs with
    rails hung over them read as a ladder."""
    hx, hz = max(w - 0.2, 0.3) / 2, d / 2
    n = max(4, round(d / 0.45))
    deep = min(ESCALATOR_RISE, d)
    dz, step = d / n, deep / n
    low = -deep - 0.04
    treads = [((-hx + 0.08, low, hz - (i + 1) * dz), (hx - 0.08, -step * (i + 1), hz - i * dz)) for i in range(n)]
    sides = [("prism", x0, x0 + 0.08, hz, low, 0.1, -hz, low, -deep + 0.1) for x0 in (-hx, hx - 0.08)]
    end = [((-hx, low, -hz - 0.0), (hx, 0.1, -hz + 0.04))]
    parts = [("treads", tone(colour, (0.62, 0.62, 0.66, 1.0), 0.9), treads), ("sides", tone(colour, (0.42, 0.42, 0.46, 1.0), 0.65), sides),
             ("end", tone(colour, (0.30, 0.30, 0.34, 1.0), 0.5), end)]
    if picture:      # room-stairs-grey (BUG-1f1cbd9d): the room's own wall picture, the sides and the end darker
        parts = [(key, (k, k, k, 1.0), solids, picture) for (key, _, solids), k in zip(parts, (0.85, 0.35, 0.25))]
    return _made_parts(out, parts)


def counter_piece(out, w, d, colour=None, h=0.70, long=1.0, deep=None, skin=None):
    """borrowed-furn (12-21): a counter made by rule where the room's own model has none that fits its rows (a Center's upper floor, a gate, the Pokemon Tower): ONE straight cell of it,
    which a kind that repeats lays side by side along each run (RC-19 i), `h` high (0.7): a body the cell's depth less a hand's width (the cell's whole width, so the pieces meet), a top
    slab a little proud of it. Floor at y = 0."""
    hz = max(min(d, 1.0) - 0.1, 0.3) / 2 if deep is None else deep / 2 / 1.06      # (`deep`: the whole depth of a run, its top slab to the run's edges)
    hx = long / 2
    body = [((-hx, 0.0, -hz), (hx, h - 0.04, hz))]
    top = [((-hx, h - 0.04, -hz * 1.06), (hx, h, hz * 1.06))]
    return _made_parts(out, [("body", tone(colour, (0.66, 0.50, 0.32, 1.0), 0.85), body), ("top", tone(colour, (0.78, 0.62, 0.40, 1.0), 1.1), top)], skin=skin)


def counter_runs(dest, stem, sizes, colour=None):
    """BUG-cba16f4a: a counter made by rule is ONE piece a run, as long as the run and, where the run is two cells deep or more, as deep: cells laid side by side or one behind
    another stood as separate bars. `sizes`: (width, depth) of each run in its side's frame. Returns the manifest's `fitted`."""
    out = []
    for w, d in dict.fromkeys((round(s[0], 3), round(s[1], 3)) for s in sizes):
        file = f"{stem}_fit_{round(w * 100)}x{round(d * 100)}.glb"
        size, _ = counter_piece(os.path.join(dest, file), w, d, colour=colour, long=w, deep=d if d > 1.5 else None)
        out.append({"want": [w, d], "path": "letsgo/rooms/" + file, "size": list(size)})
    return out


def monitor_piece(out, w, d, colour=None):
    """borrowed-furn (12-21): a wall monitor made by rule where the room's own model has none (the harbors, the Trainer Tower): a dark frame on its cell facing south, 0.85 of the cell
    wide, 0.55 high and 1.0 up, with a lit screen set into its south face. Floor at y = 0."""
    hx, hz = max(min(w, 1.0) * 0.85, 0.3) / 2, 0.05
    y0, y1 = 1.0, 1.55
    frame = [((-hx, y0, -hz), (hx, y1, hz))]
    screen = [((-hx * 0.88, y0 + 0.05, hz), (hx * 0.88, y1 - 0.05, hz + 0.01))]
    return _made_parts(out, [("frame", tone(colour, (0.20, 0.21, 0.24, 1.0), 0.7), frame), ("screen", (0.30, 0.62, 0.72, 1.0), screen)])


def flight_instead_of_floor(kind):
    """furn-made-by-rule: a stairs kind (not one leading down) the rule finds no flight for is made as a flight (`stairs_up_piece`) on its cells, not left to show the floor or blocks."""
    return kind.startswith("stairs") and not kind.endswith("down")


MAKERS = {"beam": None, "door": None, "doorway": None, "porthole": None}   # filled below, once every maker is defined


BORROWED_MADE_KINDS = ("shutter", "machine", "plant", "lab machine", "diary", "desk", "record machine", "quiz machine")


def made_instead_of_anywhere(kind, place, klass, stairs, released):
    """borrowed-furn-b (after the own-building step, borrowed-furn): a piece the search would take from "anywhere" (another kind of building than the room's own and than any like it:
    the Mansion's shutter from a hideout, a Rocket machine in a Gym, a house's plant and shelf in one) is made by rule on FireRed's cells instead, for the kinds read in the 1.3.1 rooms
    (BORROWED_MADE_KINDS); never a way between floors, never a piece of a released room (it keeps what it shipped with). The room's own piece, fitted to its runs, and the same kind of
    building's, come before this."""
    if place.split(",")[0] == "anywhere" and kind == "rug" and not released:
        return True      # ROOMS-WHOLE rule 3: a carpet of another kind of building is not this room's rug
    if place.split(",")[0] == "anywhere" and (kind.startswith(WALKED) or klass == "cushion") and made_how_for(kind):
        return True      # walkable-furniture: the room's own piece or its family's, else made by rule
    return place.split(",")[0] == "anywhere" and kind in BORROWED_MADE_KINDS and klass in ("piece", "wall") and not stairs and not released


def stairs_up_piece(out, w, d, colour=None, picture=None):
    """borrowed-furn-b (the Route gates' stairs, 1F): the gate's own model draws no flight that fits and a house's stairs are another kind of building's, so none is taken: a flight made
    over FireRed's cells (`w` wide, `d` long), a step to every 0.45 of its run, rising from the front (+z, where one steps on, y = 0) to the height it leads to (ESCALATOR_RISE), a
    banister each side stepped with the treads. Facing south. A flight rises no more than its run (BUG-d147ac5c: 2.6 in the one cell of the
    Celadon Hotel's flight stood as a ladder, taller than the wall)."""
    return _escalator(out, w, d, colour, True, treads=max(4, round(d / 0.45)), rise=min(ESCALATOR_RISE, d), picture=picture)


def flight_picture(how, entry, copies, dest):
    """room-stairs-grey (BUG-1f1cbd9d): the picture a made flight of stairs wears, the room's own wall picture (the file `copies` puts there for `entry["wall"]`), or None."""
    if how not in ("stairs_up", "stairs_down") or not entry.get("wall"):
        return None
    worn = os.path.join(dest, os.path.basename(entry["wall"]["texture"]))
    return next((src for src, dst, *_ in copies if dst == worn), None)


APART_KINDS = ("plant", "rail")      # things that stand one by one, or run along a line: never one piece over a group's box


def offered_one_piece(klass, kind, stairs, group):
    """RC-11k: whether a group of one kind that is no rectangle (`group`: its cells) is offered ONE piece over its bounding box. silph-4f-plants (BUG-90e88e5d): never potted
    plants, which stand one by one (Silph Co. 4F's row took another room's low flower bed over its box and read as a strip of grass)."""
    if klass != "piece" or stairs or kind in APART_KINDS or not group:
        return False
    w = max(c[0] for c in group) - min(c[0] for c in group) + 1
    d = max(c[1] for c in group) - min(c[1] for c in group) + 1
    return len(group) < w * d


def made_when_unbound(info, kind, stairs, released):
    """furn-made-by-rule slice 2: whether a kind whose nearest piece fits no run within the bound (RC-19, which the game drops: its cells show blocks) is made by rule instead: a
    furniture kind of class piece, in a room that is not released (a released room keeps what it shipped with), never a way up and never the counter (its own straight bar draws it)."""
    return info["class"] == "piece" and not stairs and not released and kind != "counter"


COLOURED = ("papers", "book_table", "rug", "plinth", "console", "table_computer", "game_box", "rack", "stair_panel", "office_desk", "armchair", "settee", "lounger", "register", "stool", "telephone", "low_bed", "machine", "statue", "firstaid", "barrel", "crate", "block", "elevator", "pc", "table", "counter", "monitor", "fridge", "panel", "crest", "pillar", "vent", "cable", "escalator_up", "escalator_down", "stairs_up",
            "plant", "shutter", "binoculars", "rubble", "food", "sign", "lamp_rail", "cabinet", "stairs_down", "stove", "rail")      # the makers that take FireRed's tile colour (the S1 door and porthole, and the beam, keep their own)

FLAT_WALL = ("panel", "lamp_rail", "crest", "porthole")      # indoor-wall-details: the makers of a thing flat on a wall


def made_when_unfound(info, kind, stairs):
    """Whether a kind no part of any room names is made by rule: a piece that is no way between floors (furn-made-by-rule), a lift's door, a wall thing with a flat maker."""
    walked = (kind.startswith(WALKED) or info["class"] == "cushion") and bool(made_how_for(kind))
    return (info["class"] == "piece" and not stairs) or "elevator" in kind or (info["class"] == "wall" and info.get("made") in FLAT_WALL) or walked or (info["class"] == "cover" and info.get("made") == "rug")


def lamp_rail_piece(out, w, d, colour=None):
    """indoor-wall-details: a lift car's wall: three lamp strips over a hand rail on two posts, against the wall (its back, -z). Facing south like the other makers."""
    hx, hz = max(w - 0.2, 0.3) / 2, max(d, 0.1) / 2
    step = hx * 2 / 3
    lamps = [((-hx + step * i + 0.08, 1.55, -hz), (-hx + step * (i + 1) - 0.08, 1.67, -hz + 0.04)) for i in range(3)]
    rail = [((-hx, 0.9, -hz + 0.08), (hx, 0.98, -hz + 0.14))]
    posts = [((x, 0.9, -hz), (x + 0.06, 0.96, -hz + 0.1)) for x in (-hx + 0.05, hx - 0.11)]
    return _made_parts(out, [("lamps", (0.95, 0.94, 0.86, 1.0), lamps), ("rail", tone(colour, (0.75, 0.58, 0.20, 1.0)), rail + posts)])


def maker_for(info, kind):
    """The maker of `kind` by its table entry `info`: the entry's own `made` first, else the one its name gives."""
    return info.get("made") or made_how_for(kind)


def made_how_for(kind):
    """furn-made-by-rule: the maker for a kind that no part of Let's Go's, no field kit and no named piece gives (cause A of design FURNITURE-NOT-DROPPED): by the kind's name."""
    k = kind.lower()
    if k == "microscope":      # rooms-read-c: Let's Go has none
        return "microscope"
    if k == "diary":
        return "diary"
    if k == "stair panel":
        return "stair_panel"
    if k in ("armchair", "settee"):
        return k
    if k.startswith("lounger "):
        return "lounger"
    if k.endswith("register"):
        return "register"
    if k.startswith(WALKED):
        k = k[len(WALKED):]
        k = {"chair": "armchair", "stool": "armchair", "yellow stool": "stool", "blue stool": "stool", "sofa": "settee", "deck chair": "lounger", "bed": "low_bed"}.get(k, k)
        if k in ("armchair", "settee", "lounger", "stool", "telephone", "low_bed"):
            return k
    if "first-aid" in k:
        return "firstaid"
    if "elevator" in k:
        return "elevator"
    if "barrel" in k:
        return "barrel"
    if "crate" in k or k.endswith("boxes") or k == "boxes":
        return "crate"
    if k in ("plant", "shutter", "binoculars", "rubble", "food", "sign"):
        return k
    if k in ("cabinet", "cupboard", "bookshelf", "shelf", "dresser", "display case"):
        return "cabinet"
    if "machine" in k:
        return "machine"
    if "statue" in k:
        return "statue"
    if k == "pc" or k.endswith(" pc"):
        return "pc"
    if k == "table" or k == "desk":
        return "table"
    if k == "stairs up":
        return "stairs_up"
    if k == "stairs down":
        return "stairs_down"
    if k == "escalator up":
        return "escalator_up"
    if k == "escalator down":
        return "escalator_down"
    if "fridge" in k:
        return "fridge"
    if k in ("poster", "picture"):
        return "panel"
    if "pillar" in k or "lamp post" in k:
        return "pillar"
    if k == "vent":
        return "vent"
    if k == "cable":
        return "cable"
    if k == "counter":
        return "counter"
    if k == "monitor":
        return "monitor"
    if k == "computer":
        return "pc"
    if k == "kitchen":
        return "stove"
    if k == "rail":
        return "rail"
    return "block"


def stove_piece(out, w, d, colour=None):
    """A stove made by rule, where no part of a kitchen has a body: a cupboard body to the floor on FireRed's cells, a steel top on it and a dark ring for each cell."""
    hx, hz = max(w - 0.08, 0.3) / 2, max(d - 0.08, 0.3) / 2
    body = [((-hx, 0.0, -hz), (hx, 0.62, hz))]
    top = [((-hx, 0.62, -hz), (hx, 0.7, hz))]
    cells = max(1, round(w))
    rings = []
    for i in range(cells):
        x = -hx + (2 * hx) * (i + 0.5) / cells
        r = min(hx / cells, hz) * 0.55
        rings.append(((x - r, 0.7, -r), (x + r, 0.74, r)))
    return _made_parts(out, [("body", tone(colour, (0.78, 0.78, 0.76, 1.0)), body), ("top", (0.62, 0.64, 0.66, 1.0), top), ("rings", (0.12, 0.12, 0.13, 1.0), rings)])


def statue_piece(out, w, d, colour=None):
    """kp-room-furniture: a statue made by rule where the room's own model has none (the Trainer Tower lobby's, on its plinth): a stone plinth on FireRed's
    cells (`w` x `d` cells less a hand's width), a stone figure on it, shoulders and head, a metre and a half over the plinth. Floor at y = 0."""
    hx, hz = max(w - 0.2, 0.3) / 2, max(d - 0.2, 0.3) / 2
    plinth = [((-hx, 0.0, -hz), (hx, 0.45, hz))]
    fx, fz = min(hx, hz) * 0.5, min(hx, hz) * 0.35
    figure = [((-fx, 0.45, -fz), (fx, 1.35, fz)), ((-fx * 1.3, 1.0, -fz), (fx * 1.3, 1.35, fz)), ((-fx * 0.45, 1.35, -fz * 0.8), (fx * 0.45, 1.75, fz * 0.8))]
    return _made_parts(out, [("plinth", tone(colour, (0.58, 0.56, 0.52, 1.0), 0.8), plinth), ("figure", tone(colour, (0.72, 0.70, 0.66, 1.0), 1.1), figure)])


HEDGE_GREEN = (0.28, 0.52, 0.20, 1.0)      # the kit hedge's green (the map's hedge bush when no colour is given)
LEAF_GREENS = ((52, 108, 40), (84, 148, 52), (118, 182, 66), (150, 206, 84))      # the leaf picture's greens, dark gaps to lit leaf


HEDGE_LEAF_GREENS = ((84, 140, 56), (120, 186, 76), (156, 216, 96), (188, 236, 120))      # FireRed's clipped hedge is a light green


def leaf_picture(folder, side=64, greens=LEAF_GREENS, name="made_leaves.png"):
    """BUG-b8ba6bc4: a picture of small leaves that tiles, the same every run, written into `folder`: the made hedge and bush were flat dark blocks."""
    import random
    from PIL import Image
    rng = random.Random(5)
    px = [[greens[0]] * side for _ in range(side)]
    for shade, count in ((1, 90), (2, 70), (3, 30)):
        for _ in range(count):
            cx, cy, turn = rng.randrange(side), rng.randrange(side), rng.choice((-1, 1))
            for dy in range(-4, 5):
                for dx in range(-4, 5):
                    if (dx + turn * dy) ** 2 / 32.0 + (dx - turn * dy) ** 2 / 10.0 <= 1.0:      # a pointed oval, on one slant or the other
                        px[(cy + dy) % side][(cx + dx) % side] = greens[shade]
    im = Image.new("RGB", (side, side))
    im.putdata([c for row in px for c in row])
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, name)
    gf2glb.save_picture(im, path)
    return path


def leaves(out, key, colour, boxes):
    """A part of leaves: the leaf picture, tinted only when the map gives its own colour (tone against HEDGE_GREEN)."""
    tint = tuple(min(1.0, c / g) for c, g in zip(colour, HEDGE_GREEN)) if colour else (1.0, 1.0, 1.0, 1.0)
    return (key, tint, boxes, leaf_picture(os.path.dirname(os.path.abspath(out))))


def hedge_piece(out, w, d, colour=None, joined=""):
    """R15 (vermilion-quay-wedge, D-1313): the made-by-rule hedge of one blocked cell: a rounded clipped roll, 0.45 high, in light leaves. A side named in
    `joined` (n, e, s, w: a hedge cell lies beyond it) runs on at full height into the neighbour; an open side rounds down (BUG-b8ba6bc4, seen 12-22: blocks
    with steps read as flat dark slabs)."""
    high, skirt, turn, steps = 0.45, 0.2, 0.3, 10
    open_ = [s for s in "nesw" if s not in joined]
    edge = dict(n=lambda x, z: z + 0.5, s=lambda x, z: 0.5 - z, w=lambda x, z: x + 0.5, e=lambda x, z: 0.5 - x)

    def height(x, z):
        y = high
        for side in open_:
            t = max(0.0, min(edge[side](x, z), turn)) / turn
            y = min(y, skirt + (high - skirt) * math.sqrt(1.0 - (1.0 - t) ** 2))
        return y

    at = [-0.5 + k / steps for k in range(steps + 1)]
    pos, nr, uv, idx = [], [], [], []
    for z in at:
        for x in at:
            gx, gz = (height(x + 0.01, z) - height(x - 0.01, z)) / 0.02, (height(x, z + 0.01) - height(x, z - 0.01)) / 0.02
            ln = math.sqrt(gx * gx + 1.0 + gz * gz)
            pos.append((x, height(x, z), z))
            nr.append((-gx / ln, 1.0 / ln, -gz / ln))
            uv.append((x, z))
    row = steps + 1
    for j in range(steps):
        for i in range(steps):
            a = j * row + i
            idx += [a, a + row, a + 1, a + 1, a + row, a + row + 1]
    for side in "nsew":      # (a joined side too: its face is hidden where a made hedge follows, and closes the roll where a lower model hedge does)
        out_n = dict(n=(0.0, 0.0, -1.0), s=(0.0, 0.0, 1.0), w=(-1.0, 0.0, 0.0), e=(1.0, 0.0, 0.0))[side]
        line = [dict(n=(t, -0.5), s=(t, 0.5), w=(-0.5, t), e=(0.5, t))[side] for t in at]
        first = len(pos)
        for x, z in line:
            for y in (0.0, height(x, z)):
                pos.append((x, y, z))
                nr.append(out_n)
                uv.append((x + z, y))
        for k in range(steps):
            a = first + 2 * k
            quad = (a, a + 2, a + 3, a + 1)
            if side in "ne":      # (wound to face outwards)
                quad = quad[::-1]
            idx += [quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]
    tint = tuple(min(1.0, c / g) for c, g in zip(colour, HEDGE_GREEN)) if colour else (1.0, 1.0, 1.0, 1.0)
    picture = leaf_picture(os.path.dirname(os.path.abspath(out)), greens=HEDGE_LEAF_GREENS, name="made_hedge_leaves.png")
    return _made_parts(out, [("hedge", tint, [("mesh", pos, nr, uv, idx)], picture)])


def sea_rock_piece(out, w, d, colour=None):
    """BUG-9f8873ae: a rock in the sea: a grey boulder of three lumps, its foot 0.4 under the water's surface (y 0) and its top over it. Its materials
    are named as Let's Go names a sea rock's (the water kind): a name read as rock is ground to the wet step, which cut it off above the water."""
    low = [((-0.38, -0.4, -0.3), (0.3, 0.14, 0.3))]
    high = [((-0.22, 0.14, -0.2), (0.14, 0.34, 0.16))]
    side = [((0.14, -0.4, -0.18), (0.42, 0.08, 0.22))]
    return _made_parts(out, [("sea_rock", tuple(colour) if colour else (0.60, 0.63, 0.68, 1.0), low + side), ("sea_rock_top", (0.74, 0.77, 0.82, 1.0), high)])


def cave_rock_piece(out, size, colour=None):
    """sevii-cave-things: a cave's rock on its cell's floor (foot at y 0): a 'boulder' of three lumps 0.7 high, or 'rubble', four stones up to a quarter."""
    if size == 'boulder':
        low = [((-0.4, 0.0, -0.34), (0.4, 0.38, 0.36))]
        high = [((-0.3, 0.38, -0.26), (0.22, 0.58, 0.24)), ((-0.18, 0.58, -0.16), (0.1, 0.7, 0.12))]
    else:
        low = [((-0.36, 0.0, -0.1), (-0.06, 0.2, 0.2)), ((0.04, 0.0, -0.34), (0.3, 0.16, -0.08)), ((0.1, 0.0, 0.1), (0.38, 0.12, 0.36))]
        high = [((-0.3, 0.2, -0.04), (-0.12, 0.26, 0.14))]
    base = tuple(colour) if colour else (0.55, 0.50, 0.46, 1.0)
    return _made_parts(out, [("cave_rock", base, low), ("cave_rock_top", tone(base, base, 1.15), high)])

MAILBOX_FRONT = 0.62      # tiles south of its cell's middle (Saffron (40, 38): the house's wall pieces reach 0.47)


def mailbox_piece(out, w, d, colour=None):
    """every-thing-has-maker: FireRed's postbox (beside FireRed's drawing, 12-22): a cell wide and a cell and a half high, a pale blue body on a grey foot
    under a grey-white stepped top, a dark slot. FireRed draws it before a house, and Let's Go's house may reach over the cell: it stands at the cell's front edge."""
    f, h = MAILBOX_FRONT, 0.13      # (h: half its depth, the back clear of a wall that reaches 0.47)
    foot = [((-0.40, 0.0, f - h), (0.40, 0.14, f + h))]
    body = [((-0.40, 0.14, f - h), (0.40, 1.10, f + h - 0.01))]
    top = [((-0.38, 1.10, f - h), (0.38, 1.26, f + h)), ((-0.30, 1.26, f - h), (0.30, 1.40, f + h)), ((-0.18, 1.40, f - 0.10), (0.18, 1.50, f + 0.10))]
    slot = [((-0.24, 0.86, f + h - 0.02), (0.24, 0.94, f + h))]
    return _made_parts(out, [("mailbox_foot", (0.50, 0.54, 0.60, 1.0), foot), ("mailbox", tone(colour, (0.68, 0.80, 0.92, 1.0)), body),
                             ("mailbox_top", (0.90, 0.92, 0.94, 1.0), top), ("mailbox_slot", (0.20, 0.24, 0.32, 1.0), slot)])


def kerb_piece(out, w, d, colour=None):
    """kerb-mounds: one cell of a low stone wall: a grey run the cell's width, 0.4 high with a paler cap."""
    wall = [((-0.5, 0.0, -0.25), (0.5, 0.32, 0.25))]
    cap = [((-0.5, 0.32, -0.28), (0.5, 0.40, 0.28))]
    return _made_parts(out, [("kerb", tone(colour, (0.62, 0.64, 0.68, 1.0)), wall), ("cap", tone(colour, (0.78, 0.80, 0.84, 1.0), 1.25), cap)])


def post_piece(out, w, d, colour=None):
    """outdoor-things: FireRed's short white round pillar (the road to the League): one smooth round post, knee high, with a paler rounded cap (two crossed
    blocks read as grey faceted steps, seen 12-22)."""
    shaft = ((0.0, 0.26), (0.02, 0.26), (0.43, 0.26), (0.45, 0.26))
    cap = ((0.45, 0.30), (0.49, 0.30), (0.54, 0.27), (0.57, 0.18))
    return _made_parts(out, [("post", tone(colour, (0.88, 0.89, 0.92, 1.0)), [("body", shaft, 0.45, 16)]),
                             ("cap", tone(colour, (0.95, 0.96, 0.98, 1.0), 1.2), [("body", cap, 0.59, 16)])])


def posts_piece(out, w, d, colour=None, down=False):
    """outdoor-things: FireRed's brown wooden posts, two in a cell: along it, or down it (`down`). Knee high, each with a paler head."""
    at = lambda s, r, lo, hi: (((-r, lo, s - r), (r, hi, s + r)) if down else ((s - r, lo, -r), (s + r, hi, r)))
    return _made_parts(out, [("post", tone(colour, (0.45, 0.27, 0.22, 1.0)), [at(s, 0.13, 0.0, 0.55) for s in (-0.25, 0.25)]),
                             ("head", tone(colour, (0.62, 0.45, 0.34, 1.0), 1.35), [at(s, 0.14, 0.55, 0.63) for s in (-0.25, 0.25)])])


def obelisk_piece(out, w, d, colour=None):
    """outdoor-things: one of Ruin Valley's two pillars beside the sealed door: a thick stone column, over a person's height, on a wider foot."""
    return _made_parts(out, [("shaft", tone(colour, (0.72, 0.74, 0.80, 1.0)), [((-0.3, 0.15, -0.3), (0.3, 2.0, 0.3))]),
                             ("ends", tone(colour, (0.60, 0.62, 0.68, 1.0), 0.85), [((-0.4, 0.0, -0.4), (0.4, 0.15, 0.4)), ((-0.26, 2.0, -0.26), (0.26, 2.15, 0.26))])])


STONE_TONES = ((128, 130, 140), (152, 154, 164), (168, 170, 180), (112, 114, 124))
SAND_TONES = ((214, 192, 132), (226, 206, 146), (236, 218, 160), (200, 178, 120))
# FireRed's patch of sand round the Memorial Pillar (primary/general's edges and the Sevii set's two), beside the stone's own six cells
MEMORIAL_SAND = (0xD0, 0xD2, 0xD8, 0xDA, 0xE1, 0xE2, 0x2C2, 0x2CA, 0x30A, 0x2C8, 0x2C9, 0x2D0, 0x2D1, 0x2D8, 0x2D9)


def speckle_picture(folder, name, tones, side=64):
    """A picture of fine grain that tiles, the same every run: `tones[0]` with specks of the others."""
    import random
    from PIL import Image
    rng = random.Random(7)
    px = [[tones[0]] * side for _ in range(side)]
    for k in range(700):
        cx, cy, shade, r = rng.randrange(side), rng.randrange(side), tones[1 + k % (len(tones) - 1)], rng.choice((0, 1, 1, 2))
        for dy in range(-r, r + 1):
            for dx in range(-r, r + 1):
                if dx * dx + dy * dy <= r * r:
                    px[(cy + dy) % side][(cx + dx) % side] = shade
    im = Image.new("RGB", (side, side))
    im.putdata([c for row in px for c in row])
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, "made_%s.png" % name)
    gf2glb.save_picture(im, path)
    return path


def memorial_piece(out, w, d, colour=None, sand=()):
    """outdoor-things, BUG-11fe8806: the Memorial Pillar of Five Isle: one tall tapering stone over two cells by three, its origin the middle left cell's
    middle, on FireRed's patch of sand (`sand`: the patch's cells, from the origin)."""
    folder = os.path.dirname(os.path.abspath(out))
    stone = [("taper", 0.5, 0.0, 0.95, 1.45, 0.45, 0.8, 1.2), ("taper", 0.5, 0.45, 0.8, 1.2, 2.6, 0.42, 0.55), ("taper", 0.5, 2.6, 0.42, 0.55, 3.0, 0.1, 0.14)]
    parts = [("stone", (1.0, 1.0, 1.0, 1.0), stone, speckle_picture(folder, "stone", STONE_TONES))]
    if sand:
        cells = set(sand)
        edge = lambda x, z, dx, dz: 0.45 if (x + dx, z + dz) not in cells else 0.5      # a finger inside the patch's edge
        slabs = [((x - edge(x, z, -1, 0), 0.0, z - edge(x, z, 0, -1)), (x + edge(x, z, 1, 0), 0.03, z + edge(x, z, 0, 1))) for x, z in sorted(cells)]
        parts.append(("sand", (1.0, 1.0, 1.0, 1.0), slabs, speckle_picture(folder, "sand", SAND_TONES)))
    return _made_parts(out, parts)


def memorial_sand(fm, cell):
    """The cells of FireRed's sand round the memorial whose middle left cell is `cell`, from that cell."""
    w = len(fm["tiles"][0])
    return [(x - cell[0], z - cell[1]) for z in range(max(0, cell[1] - 2), min(len(fm["tiles"]), cell[1] + 3))
            for x in range(max(0, cell[0] - 1), min(w, cell[0] + 3)) if fm["cells"][z * w + x] & 0x3ff in MEMORIAL_SAND]


def awning_piece(out, w, d, colour=None):
    """outdoor-things: one cell of Two Island's stall: a counter, two thin legs and the awning over it."""
    return _made_parts(out, [("counter", tone(colour, (0.80, 0.60, 0.20, 1.0), 0.8), [((-0.5, 0.0, -0.2), (0.5, 0.5, 0.3))]),
                             ("legs", (0.55, 0.45, 0.35, 1.0), [((s - 0.03, 0.5, -0.19), (s + 0.03, 1.6, -0.13)) for s in (-0.45, 0.45)]),
                             ("roof", tone(colour, (0.95, 0.85, 0.25, 1.0), 1.15), [((-0.5, 1.6, -0.5), (0.5, 1.72, 0.5))])])


def pole_piece(out, w, d, colour=None):
    """outdoor-things: an awning's pole: thin, pale blue-grey, on its pink foot."""
    return _made_parts(out, [("pole", tone(colour, (0.70, 0.76, 0.85, 1.0)), [((-0.06, 0.1, -0.06), (0.06, 1.6, 0.06))]),
                             ("foot", (0.86, 0.50, 0.62, 1.0), [((-0.16, 0.0, -0.16), (0.16, 0.14, 0.16))])])


def pot_piece(out, w, d, colour=None):
    """outdoor-things: the stall's jar: round, dark red-brown, a dark mouth."""
    jar = ((0.0, 0.22), (0.10, 0.34), (0.28, 0.42), (0.46, 0.38), (0.60, 0.26), (0.68, 0.24), (0.72, 0.28))
    return _made_parts(out, [("pot", tone(colour, (0.46, 0.18, 0.12, 1.0)), [("body", jar, 0.72, 16)]),
                             ("pot_mouth", (0.10, 0.05, 0.04, 1.0), [("body", ((0.72, 0.19), (0.735, 0.17)), 0.735, 16)])])


def basket_piece(out, w, d, colour=None):
    """outdoor-things: a basket of the stall: round, filled white, blue and orange."""
    wall = ((0.0, 0.30), (0.06, 0.36), (0.28, 0.42), (0.34, 0.43))
    heap = lambda x, z: [((x - 0.14, 0.34, z - 0.14), (x + 0.14, 0.46, z + 0.14))]
    return _made_parts(out, [("basket", (0.62, 0.45, 0.28, 1.0), [("body", wall, 0.34, 16)]), ("fill_white", (0.94, 0.94, 0.90, 1.0), heap(-0.14, -0.10)),
                             ("fill_blue", (0.36, 0.56, 0.86, 1.0), heap(0.16, -0.06)), ("fill_orange", (0.93, 0.56, 0.20, 1.0), heap(0.0, 0.17))])


# outdoor-things: Let's Go's own statue (a ball on its plinth, one cell wide and a cell and a half high) stands in Route 23's gate model: the one statue of the node
# `statue01` at this place of the model (cells from its origin) is cut from it.
LETSGO_STATUE = dict(area='area01', model='road023_2_00', node='statue01', at=(8.5, 12.83), middle=(8.5, 12.5), near=0.8)      # `at`: where its parts' centres lie; `middle`: its plinth's


def letsgo_statue(out, models, unit=None):
    """Let's Go's statue written to `out`, its foot at height 0 and its middle at the origin. False when the model or the node is not there."""
    s = LETSGO_STATUE
    if models is None:
        return False
    import import_letsgo_field as field
    try:
        rec = models.get(s['area'], s['model'], (0.0, 0.0, field.SCALE))
    except (OSError, KeyError, SystemExit) as error:
        print(f"rooms: Let's Go's statue cannot be read ({type(error).__name__}: {error}): made by rule", flush=True)
        return False
    keep = {(p['group'], p['first']) for p in rec['wparts']
            if s['node'] in p['path'] and abs(p['centre'][0] - s['at'][0]) < s['near'] and abs(p['centre'][-1] - s['at'][1]) < s['near']}
    if not keep:
        return False
    gf2glb.convert(rec['tmp'], rec['texdir'], out, root=(-s['middle'][0], -s['middle'][1], field.SCALE), skip_parts={(p['group'], p['first']) for p in rec['wparts']} - keep,
                   lift=lambda x, z: 0.0, stand=lambda x, z: 0.0, authored=lambda x, z: 0.0)
    return True


def hedge_sides(fm, cell):
    """The sides (n, e, s, w) of a made hedge's cell with another cell of a flat hedge beyond them."""
    import area_rules  # (lazily: area_rules imports this module the same way)
    x, z = cell
    got = ""
    for side, (dx, dz) in (("n", (0, -1)), ("e", (1, 0)), ("s", (0, 1)), ("w", (-1, 0))):
        a, b = x + dx, z + dz
        if 0 <= b < len(fm["tiles"]) and 0 <= a < len(fm["tiles"][0]) and fm["tiles"][b][a] == "X" and area_rules.line_kind(fm, a, b) == "hedge" \
                and not area_rules.round_bush(fm, a, b):
            got += side
    return got


def made_fill(made, out, fm, cell, models=None):
    """One cell of a made fill (`made`, area_rules.MADE_LINES) written to `out`: a hedge in its green; a kerb or a statue in the colour of FireRed's metatile
    on `cell` (tile-colours.json). A statue is Let's Go's own where the models can be read."""
    if made == 'hedge':
        import area_rules  # (lazily: area_rules imports this module the same way)
        x, z = cell
        bush = area_rules.round_bush(fm, x, z) or (not area_rules.line_kind(fm, x, z) and fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff in (fm.get('bush_metatiles') or ()))
        return bush_piece(out, 1.0, 1.0) if bush else hedge_piece(out, 1.0, 1.0, joined=hedge_sides(fm, cell))
    if made == 'memorial':
        return memorial_piece(out, 1.0, 1.0, sand=memorial_sand(fm, cell))
    if made == 'statue' and letsgo_statue(out, models):
        return None
    maker = {'kerb': kerb_piece, 'statue': statue_piece, 'pillar': post_piece, 'obelisk': obelisk_piece, 'mailbox': mailbox_piece, 'memorial': memorial_piece, 'awning': awning_piece,
             'pole': pole_piece, 'crate': crate_piece, 'pot': pot_piece, 'basket': basket_piece,
             'post': posts_piece, 'post column': lambda *a, **k: posts_piece(*a, down=True, **k)}[made]
    size = 0.8 if made in ('crate', 'pot') else 1.0      # a crate or a pot stands inside its cell, the ground showing round it
    # BUG-747379c7: a stall's things wear their kind's own colours: the tile's average is mostly the grass round them (grey boxes at Two Island).
    # BUG-023393bd: a thin thing's tile average is grass: the wooden posts, the white pillar and the mailbox too
    colour = None if made in ('crate', 'pot', 'basket', 'awning', 'pole', 'pillar', 'mailbox', 'post', 'post column') else tile_colour.cell_rgb(PROTO, fm, cell)
    return maker(out, size, size, colour=colour)


def bush_piece(out, w, d, colour=None):
    """BUG-a03647f9: FireRed's round bush made by rule: one smooth rounded body 0.9 wide and 0.64 high, in the leaf picture (four layers of boxes read as a
    stack of cubes, seen 12-22)."""
    rings = ((0.0, 0.33), (0.07, 0.42), (0.18, 0.45), (0.31, 0.435), (0.43, 0.375), (0.53, 0.275), (0.59, 0.17))
    return _made_parts(out, [leaves(out, "bush", colour, [("body", rings, 0.64, 16)])])


# How far beyond FireRed's grid a thing may wholly lie and still be of the room (its walls' own thickness).
WALL_REACH = 1.0


def beyond_the_walls(extras, size, box_of):
    """(kept, gone): an extra that lies wholly more than WALL_REACH outside the grid of `size` (width, depth) is Let's Go's surroundings. FireRed's room ends at
    its walls with black round it, so it is not made. (A roof has no walls, and keeps them: the caller's.) `box_of(path)`: the glb's (min, max) corners."""
    kept, gone = [], []
    for e in extras:
        lo, hi = box_of(e["path"])
        x0, x1, z0, z1 = (e["at"][k // 2] + v * e.get("scale", 1.0) for k, v in enumerate((lo[0], hi[0], lo[2], hi[2])))
        away = max(-x1, x0 - size[0], -z1, z0 - size[1])
        (gone if away > WALL_REACH else kept).append(e)
    return kept, gone


def glb_box(path):
    """The (min, max) corners of every position a glb holds, in its own units."""
    import struct
    data = open(path, "rb").read()
    j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    lo, hi = [1e30] * 3, [-1e30] * 3
    used = {nd["mesh"] for nd in j.get("nodes", []) if "mesh" in nd}
    for mi, mesh in enumerate(j["meshes"]):
        if used and mi not in used:
            continue        # S8.3: a mesh no node draws (a left-out part) is not in the box
        for prim in mesh["primitives"]:
            a = j["accessors"][prim["attributes"]["POSITION"]]
            lo = [min(x, y) for x, y in zip(lo, a["min"])]
            hi = [max(x, y) for x, y in zip(hi, a["max"])]
    return lo, hi


# S8.3: the deck scene's loose furniture: the plan's pieces draw these on FireRed's cells. BUG-dea40d13: Let's Go names the deck's six chairs
# t006r0301_00_ship_chair_001..006 (under t006r0301_00_ship_chair_group), with an underscore the pattern once lacked: they stayed in the
# scene, over walkable cells (14, 11) and (13, 13) where FireRed's people stand and walk. FireRed's deck has no chair.
# BUG-eb16ea34: `back_plane1..5` are the backdrop cards of Let's Go's fixed camera (light cards up to 100 cells tall): behind the player they stood
# as a dark panel with straight edges in the sky.
LOOSE_DECK = re.compile(r"table|ship_?chair|cafejuice|dish|glass|^back_plane", re.I)


# "glass" means the drinking glasses on the tables. The ship's own windows (`glass2`, `glassframe`: tens of cells long) carry the word too; a
# drinking glass is under this many units (a cell is 100).
GLASS_MOST = 200.0


def _the_ships_own(j, i):
    """Whether node `i` matched only the word "glass" and draws something far bigger than a drinking glass."""
    nd = j["nodes"][i]
    name = nd.get("name", "")
    if not LOOSE_DECK.search(name) or LOOSE_DECK.sub("", name) == name or re.search(r"table|ship_?chair|cafejuice|dish|^back_plane", name, re.I):
        return False
    spans = [a["max"][k] - a["min"][k] for m in scene_pieces.subtree_meshes(j, i) for pr in j["meshes"][j["nodes"][m]["mesh"]]["primitives"]
             for a in [j["accessors"][pr["attributes"]["POSITION"]]] if "max" in a for k in (0, 2)]
    return bool(spans) and max(spans) > GLASS_MOST


def leave_out_nodes(path, pattern=LOOSE_DECK, names=()):
    """S8.3: the nodes of a glb whose name matches `pattern` (and the nodes under them) no longer draw a mesh: the scene's loose furniture is left out
    (the room plan's own pieces are made and drawn on FireRed's cells), and so are the nodes named in `names` (the parts the deck's cut pieces were taken
    from, whatever their kind: a taken part is never drawn twice). The glb is rewritten in place (its JSON chunk only); returns the names left out."""
    data = bytearray(open(path, "rb").read())
    jlen = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(bytes(data[20:20 + jlen]))
    nodes = j["nodes"]
    gone, out = set(), []

    def mark(i):
        if i in gone:
            return
        gone.add(i)
        for c in nodes[i].get("children", []):
            mark(c)
    for i, nd in enumerate(nodes):
        if (pattern.search(nd.get("name", "")) and not (pattern is LOOSE_DECK and _the_ships_own(j, i))) or nd.get("name") in names:
            mark(i)
    for i in sorted(gone):
        if "mesh" in nodes[i]:
            del nodes[i]["mesh"]
            out.append(nodes[i].get("name", ""))
    if not out:
        return []
    body = json.dumps(j, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    rest = bytes(data[20 + jlen:])
    new = bytearray(data[:12]) + struct.pack("<I", len(body)) + bytes(data[16:20]) + body + rest
    struct.pack_into("<I", new, 8, len(new))
    glb_stage.put(path, bytes(new))
    return out


DECK_SIDE_TURN = {"south": 0, "east": 90, "north": 180, "west": 270}      # a made piece faces south (+z); the turn about y that has it face its side (the game turns it about its cells' middle)
DECK_SIDE_STEP = {"south": (0, 1), "east": (1, 0), "north": (0, -1), "west": (-1, 0)}
DECK_FACE = 0.54      # cells from a wall cell's middle to where a piece with no depth (a door, a porthole) hangs: a hair before the cell's face


def deck_pieces(dst, dest, map_name, plan, kinds, log, turn=0, colour_of=None):
    """Deck rule 3: FireRed's plan pieces (tables, crates, barrels...) cut from the scene's own parts, one glb each, placed by FireRed's cell
    (`scene_pieces`) over the scene file `dst` BEFORE its parts are left out (`leave_out_nodes`); `turn` is the scene's turn to FireRed's cells. A piece with no part of its kind in this scene is listed
    in the log, never guessed. Returns the manifest list (`deck_pieces`)."""
    if plan and kinds is None:
        raise scene_pieces.PiecesError(f"deck_pieces: {map_name} has a plan but room-kinds.json's kinds were not given")
    boxes = scene_pieces.node_boxes(dst)
    taken, listed = scene_pieces.take(plan or [], kinds, boxes, turn)
    # Family R: the deck asks the one choice too (run_fit): a part that does not fit the piece's cells is not shrunk onto them, the piece is made by rule.
    keep = []
    for piece in taken:
        if run_fit.fits(piece["footprint"], piece["size"]):
            keep.append(piece)
        else:
            row = next(p for p in plan if p["kind"] == piece["kind"] and p["cells"] == piece["cells"])
            listed.append({"kind": piece["kind"], "cells": piece["cells"], "size": piece["size"], "side": row.get("side", "south"),
                           "why": f"the scene's {piece['part']} of {piece['footprint']} does not fit {piece['size']}"})
    taken = keep
    out = []
    for i, piece in enumerate(taken):
        name = f"{map_name}_piece_{i:02d}_{piece['kind']}.glb"
        cut = scene_pieces.cut_part(dst, piece["part"], os.path.join(dest, name))
        entry = scene_pieces.place(piece, cut, turn)
        entry["path"] = "letsgo/rooms/" + name
        out.append(entry)
        log(f"rooms: {map_name}: piece {piece['kind']} at {piece['cells']} from the scene's {piece['part']}, scale {entry['scale']}")
    for j, x in enumerate(listed):
        # furn-made-by-rule: a piece the scene has no part for is made by rule on its cells (a porthole, a cabin door, a barrel, a crate), turned to its side; never left out.
        how = maker_for((kinds or {}).get(x["kind"], {}), x["kind"])
        name = f"{map_name}_made_{j:02d}_{re.sub(r'[^a-z0-9]+', '_', x['kind'].lower())}.glb"
        w, d = x["size"]
        how = how or "block"
        maker = MAKERS[how]
        maker(os.path.join(dest, name), w, d, **({"colour": colour_of(x["cells"])} if colour_of and how in COLOURED else {}))
        cells = x["cells"]
        at = [(min(c[0] for c in cells) + max(c[0] for c in cells)) / 2, (min(c[1] for c in cells) + max(c[1] for c in cells)) / 2]
        if min(w, d) == 0:      # it hangs on the wall's face, not in its cell's middle: the S.S. Anne's cabin doors stood half a cell inside the cabin's wall
            sx, sz = DECK_SIDE_STEP[x.get("side", "south")]
            at = [round(at[0] + sx * DECK_FACE, 3), round(at[1] + sz * DECK_FACE, 3)]
        out.append({"kind": x["kind"], "cells": cells, "part": "made:" + how, "at": at, "turn": DECK_SIDE_TURN.get(x.get("side", "south"), 0), "scale": 1.0,
                    "path": "letsgo/rooms/" + name, "source": "made:" + how})
        log(f"rooms: {map_name}: {x['kind']} at {x['cells']}: no part of the scene is named for it ({x['why']}): made by rule ({how}) on its cells")
    log(f"rooms: {map_name}: census: FireRed pieces drawn {len(taken) + len(listed)} of {len(taken) + len(listed)} ({len(listed)} made by rule)")
    return out


def scene_room(romfs, room, fr, dest, work, log=print, plan=None, table=None, corrections=(), kinds=None, proto=None):
    """The S.S. Anne's deck (rooms.json `"scene": true`), built on FireRed's own cells (design SSANNE-DECK-1222): of Let's Go's scene only what lies a cell or more
    under the planks stays (the sea, its rocks, the pier, the terrain); the planks, the hull, the rail and the cabin are made on the cells from what the ship lends
    (ship_deck.py, ship_deck_glb.py), and FireRed's pieces stand on them (`deck_pieces`). `at` is where the kept scene's origin stands, in cells: its pier's middle
    on the middle of FireRed's pier cells, its planks on the floor, its north side on the deck's, unless the row says (`scene_at`)."""
    folder, name = room["letsgo"].split("/")
    texdir = textures_for(romfs, folder, work)
    dst = os.path.join(dest, room["map"] + "_scene.glb")
    gf2glb.convert(os.path.join(romfs, "bin", "field", "model", folder, name + ".gfbmdl"), texdir, dst, root=(0.0, 0.0, 1.0 / UNIT), soft=scenery_kinds.is_glass)   # G18: glass is blended
    anim = material_anim.write_sidecar(os.path.join(romfs, "bin", "field", "model", folder, name + ".gfbanm"), dst, log)
    whole = os.path.join(work, room["map"] + "_whole.glb")      # the scene as converted: what the deck borrows is cut from it
    shutil.copyfile(dst, whole)
    left = leave_out_nodes(dst)
    sea = scene_ground.sea_to_horizon(dst)      # BUG-eb16ea34: the sea reaches the horizon
    lo, hi = glb_box(dst)
    w = len(fr["tiles"][0])
    h = len(fr["tiles"])
    turn = room.get("scene_turn") or 0
    pieces = deck_pieces(whole, dest, room["map"], _one_stack_a_cell(plan), kinds, log, turn, colour_of=(lambda cells: cell_tone(proto, fr, cells)) if proto else None)
    left += leave_out_nodes(dst, names={x["part"] for x in pieces})      # a part a piece was cut from is not drawn in the whole scene too

    def kind_at(c):
        if not (0 <= c[0] < w and 0 <= c[1] < h):
            return None
        return fr_kind_at(fr, table, c, corrections, fr.get("source")) if table else None
    walk = ship_deck.walked(fr)
    at = room.get("scene_at")
    without, built = 0, []
    if walk:
        _, floor_y = scene_fit.ground_cells(whole)
        floor_y = floor_y if floor_y is not None else 0.0
        lowered = ship_deck_glb.keep_below(dst, floor_y - UNIT)
        left += lowered
        floor = ship_deck.floor_cells(fr, plan, kinds, kind_at)
        cabin = ship_deck.cabin_cells(fr, floor, kind_at)
        poly, open_sides = ship_deck.run_on(ship_deck.outline(floor | cabin), w, h)
        runs = ship_deck.cabin_runs(cabin, poly)
        if not at:
            if turn % 360:
                raise SystemExit(f"rooms: {room['map']}: the deck's place is read with no turn; give the row a scene_at with its scene_turn")
            at = _deck_at(whole, fr, kind_at, poly, floor_y)
        sea_y = _sea_height(dst) + at[1]
        ship_file = room["map"] + "_ship.glb"
        ship_deck_glb.ship(whole, os.path.join(dest, ship_file), poly, runs, open_sides, sea_y)
        built.append(_deck_entry("ship", ship_file))
        rail_file = _deck_rail_file(whole, work, dest, room["map"], floor_y, ship_deck.rail_lines(poly, open_sides, cabin), log)
        built.append(_deck_entry("railing", rail_file))
        if any(kind_at((x, z)) == "pier" for z in range(h) for x in range(w)):
            file = room["map"] + "_pier.glb"
            if ship_deck_glb.pier(whole, os.path.join(dest, file), at, min(p[1] for p in poly) - ship_deck_glb.LEDGE):
                built.append(_deck_entry("pier", file))
        roof = _roof_tone(proto, fr, cabin)
        for i, run in enumerate(runs):
            file = f"{room['map']}_cabin_{i}.glb"
            ship_deck_glb.cabin(whole, os.path.join(dest, file), run, DECK_CABIN_HIGH, roof)
            built.append(_deck_entry("cabin", file, cut=[run[0], run[2], run[1], run[3]]))
        west = min((r[0] for r in runs), default=None)
        for i, run in enumerate(r for r in runs if r[0] == west):
            file = f"{room['map']}_window_{i}.glb"
            cabin_window_piece(os.path.join(dest, file))
            entry = _deck_entry("cabin window", file, cut=[run[0], run[2], run[1], run[3]])
            entry.update(at=[round(run[0] - 0.04, 3), round((run[2] + run[3]) / 2, 3)], turn=DECK_SIDE_TURN["west"])
            built.append(entry)
        for e in pieces:      # a door or a porthole goes with the box it hangs on when the camera cuts it
            if (kinds or {}).get(e["kind"], {}).get("class") == "wall":
                c = e["cells"][0]
                run = next((r for r in runs if r[0] <= c[0] <= r[1] and r[2] <= c[1] <= r[3]), None)
                if run:
                    e["cut"] = [run[0], run[2], run[1], run[3]]
        parts = ship_deck_glb.plank_parts(poly, runs)
        without = sum(1 for x, z in walk if not all(_on_planks(parts, (x + dx, z + dz)) for dx in (-0.5, 0.5) for dz in (-0.5, 0.5)))
        log(f"rooms: {room['map']}: the deck on FireRed's cells: {len(walk)} walked, outline {poly}, cabin {runs}; census: walkable cells without planks {without}")
    at = at or [0.0, 0.0, 0.0]
    if anim:
        anim = material_anim.keep_drawn(anim, dst, log)      # the clip only names materials a mesh of the finished scene draws
    log(f"rooms: {room['map']}: parts of the scene left out: {len(left)} {sorted(set(left))[:12]}")
    log(f"rooms: {room['map']}: whole scene {name}: extent {[round((b - a) / UNIT, 2) for a, b in zip(lo, hi)]} cells, at {at}, turn {turn}")
    entry = {
        "scene": {"path": "letsgo/rooms/" + os.path.basename(dst), "source": f"bin/field/model/{room['letsgo']}.gfbmdl", "at": at,
                  "turn": turn, "without_ground": without, "sha256": hashlib.sha256(open(dst, "rb").read()).hexdigest()},
        "pieces": {},
        "deck_pieces": pieces + built,
    }
    if anim:
        entry["scene"]["anim"] = {"path": "letsgo/rooms/" + os.path.basename(anim), "sha256": hashlib.sha256(open(anim, "rb").read()).hexdigest()}
    return entry


def _one_stack_a_cell(plan):
    """The deck's cargo, one stack a cell: FireRed draws each of its six as its own, and the plan joins neighbours of a kind into one long piece."""
    out = []
    for row in plan or []:
        if row["kind"] == "crates" and len(row["cells"]) > 1:
            out += [dict(row, cells=[c], size=[min(row["size"])] * 2) for c in row["cells"]]
        else:
            out.append(row)
    return out


DECK_CABIN_HIGH = 3.0      # FireRed draws the cabin's south wall three rows tall


def _deck_entry(kind, file, cut=None):
    out = {"kind": kind, "cells": [], "part": "made:" + kind.split()[-1], "at": [0, 0], "turn": 0, "scale": 1.0,
           "path": "letsgo/rooms/" + file, "source": "made:" + kind.split()[-1]}
    if cut:
        out["cut"] = cut
    return out


def _deck_at(whole, fr, kind_at, poly, floor_y):
    """[x, y, z] of the kept scene's origin: the pier's middle (the node of its bollards) on the middle of FireRed's pier cells (a map with no pier cell: the planks'
    west end on the outline's), the planks at 0, the ship's north side on the outline's."""
    boxes = scene_pieces.node_boxes(whole)
    piers = [c for c in ((x, z) for z in range(len(fr["tiles"])) for x in range(len(fr["tiles"][0]))) if kind_at(c) == "pier"]
    floor_box = ship_deck_glb.floor_box(whole)
    pier = [b for n, b in sorted(boxes.items()) if "bollard" in n]
    if piers and pier:
        ax = (min(c[0] for c in piers) + max(c[0] for c in piers)) / 2 - (min(b[0][0] for b in pier) + max(b[1][0] for b in pier)) / 2
    else:
        ax = min(p[0] for p in poly) - floor_box[0][0]
    return [round(ax, 3), round(-floor_y / UNIT, 3), round(min(p[1] for p in poly) - floor_box[0][2], 3)]


def _sea_height(dst):
    """The sea sheet's height in the scene's cells (negative: under the planks)."""
    data = open(dst, "rb").read()
    j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    ys = [j["accessors"][p["attributes"]["POSITION"]]["max"][1] for nd in j["nodes"] if "mesh" in nd for p in j["meshes"][nd["mesh"]]["primitives"]
          if j["materials"][p["material"]].get("name", "").split("|")[0] == scene_ground.SEA_MATERIAL]
    return max(ys) / UNIT if ys else -7.22


def _deck_rail_file(whole, work, dest, map_name, floor_y, lines, log):
    """One cell of the straight run of Let's Go's handrail and its end post (cut as ever), laid along `lines` into one file."""
    meshes = handrail_meshes(whole)
    box = room_cover.rail_box(whole, meshes, 1.0 / UNIT) if meshes else None
    bar, post = os.path.join(work, map_name + "_span.glb"), os.path.join(work, map_name + "_post.glb")
    floor = floor_y / UNIT
    size = room_cover.straight_run(whole, bar, meshes=meshes, box=box, scale=1.0 / UNIT, floor_at=floor) if box else None
    top = room_cover.straight_run(whole, post, meshes=meshes, box=(box[0] + 0.4, box[0] + 0.6, box[2], box[3]), scale=1.0 / UNIT, floor_at=floor) if size else None
    if not (size and top):
        raise SystemExit(f"rooms: {map_name}: the scene's handrail has no straight cell and post to lend")
    file = map_name + "_rail.glb"
    ship_deck_glb.rail(bar, post, lines, os.path.join(dest, file))
    log(f"rooms: {map_name}: rail of {size} round the deck along {lines}")
    return file


def _roof_tone(proto, fr, cabin):
    """FireRed's cabin roof colour (metatile 383), else the first cabin cell's."""
    w = len(fr["tiles"][0])
    cells = sorted(cabin, key=lambda c: (c[1], c[0]))
    roof = [c for c in cells if fr.get("cells") and fr["cells"][c[1] * w + c[0]] & 0x3FF == 0x383] or cells
    tint = cell_tone(proto, fr, roof[:1]) if proto and roof else None
    return tint or (0.55, 0.57, 0.62)


def _on_planks(parts, p):
    """Whether the point lies on or in one of the convex plank pieces."""
    for poly in parts:
        sides = [(b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) for a, b in zip(poly, poly[1:] + poly[:1])]
        if all(s >= -1e-6 for s in sides) or all(s <= 1e-6 for s in sides):
            return True
    return False


def handrail_meshes(glb_path):
    """D-587: the mesh indices of the scene's handrail nodes (a node named `*handrail*` and everything under it)."""
    data = open(glb_path, "rb").read()
    n = struct.unpack("<I", data[12:16])[0]
    j = json.loads(data[20:20 + n])
    nodes = j["nodes"]
    out = []

    def walk(i, under):
        node = nodes[i]
        under = under or "handrail" in node.get("name", "").lower()
        if under and "mesh" in node:
            out.append(node["mesh"])
        for c in node.get("children", []):
            walk(c, under)
    roots = {c for nd in nodes for c in nd.get("children", [])}
    for i in range(len(nodes)):
        if i not in roots:
            walk(i, False)
    return sorted(set(out))


class RoomRun:
    """What one process holds while it makes rooms: the repository's tables, the work folder it exports pictures into and the models read
    for the room it is making (`cache`, emptied as each room begins: a room's files depend on that room alone). Rooms are made by `make_rooms`; the files of a room are its own (the pieces, mirrors, doors, scene and beams are named by the room), and the
    pictures several rooms share (a floor or wall of one Let's Go room) are not copied there: `make_rooms` returns them as `copies`, for one process to
    copy after, so no two processes write one file."""

    def __init__(self, romfs, out, proto, work):
        self.romfs = romfs
        self.proto = proto
        self.rooms_data = load_json(os.path.join(proto, "rooms.json"))
        QUARTER.clear()
        for c_ in self.rooms_data["corrections"]:
            if "quarter" in c_ and c_.get("piece"):
                QUARTER[(c_["map"], c_["piece"].split(":")[0], c_["piece"].split(":")[1])] = c_["quarter"]
        self.plans = load_json(os.path.join(proto, "room-plans.json"))["rooms"]
        # RC-24: the rooms the newest release shipped as built, as they shipped (room-plans-released.json).
        self.pinned = load_json(os.path.join(proto, "room-plans-released.json"))["rooms"]
        self.table = load_json(os.path.join(proto, "room-kinds.json"))
        self.world = {m["source"]: m for m in load_json(game_data.data_file("world.json", proto))["maps"]}
        self.work = work
        self.dest = os.path.join(out, "rooms")
        os.makedirs(self.dest, exist_ok=True)
        self.folders = sorted(d for d in os.listdir(os.path.join(romfs, "bin", "field", "model")))
        self.cache = {}


def left_out(art, released):
    """RC-19 as the game reads it (models.rs, the room's pieces: `p["unbound"].is_number() && !released` -> not drawn): a piece scaled
    whole below the squeeze bound is left out of its room, whose cells show blocks, unless the room is released (it keeps its own)."""
    return "unbound" in art and not released


ONE_THING_MADE = ("made:pc",)      # made by rule as a thing of one cell, no bar: a run of its cells takes whole copies


def counter_bars(name, laid, entry, bare_kinds, dest, released, colour=None, must=False):
    """A counter's straight bar (room_cover.straight_run, `art["run"]`): a straight part of its own mesh, with its picture and colours, for
    each kind with blocking cells to cover (`bare_kinds`; the game lengthens a counter's run with it, never by stretching the whole curved
    piece) and for each counter FireRed draws round a corner (an L or a U, laid by the game as one row of pieces per rectangle, rooms.rs
    `rectangles`) and not as one whole piece: the game closes each corner with that bar, from the end of one rectangle's row to the side of
    the next one's (0.19.0, the Cerulean Mart, owner 12-05: "FireRed clerk fully enclosed by counter"). A cornered counter the game draws
    with no bar to cut (a piece with no depth, a U) has one made by rule at the counter's own height and in its colour (`colour`, FireRed's
    on its cells; `must`: a counter that can only be laid as a bar), so its corner closes: no stop for a player. A counter the game leaves out
    (`left_out`, RC-19) lays no rows and so no corner (its cells show blocks like the rest of it): it needs no bar. `released`: the room
    is released (frozen).
    furn-fill-true-size: the bar is cut for every kind with cells to cover, so a run of fill cells is one bar and never one whole piece stretched or crushed to it."""
    cornered = {p["kind"] for p in laid if p.get("group") and not entry["pieces"].get(p["kind"], {}).get("whole")
                and not left_out(entry["pieces"].get(p["kind"], {}), released)}
    for k in sorted(set(bare_kinds) | cornered):
        art = entry["pieces"].get(k, {})
        if art.get("path") and art.get("run", {}).get("path") != art["path"] and "joined_into" not in art and not art.get("scene") and art.get("source") not in ONE_THING_MADE and (k == "counter" or k in bare_kinds):      # furn-fill-true-size: every kind with cells to cover has its bar, not only the counter
            src = os.path.join(dest, os.path.basename(art["path"]))
            run_file = os.path.basename(art["path"])[:-4] + "_run.glb"
            size = room_cover.straight_run(src, os.path.join(dest, run_file), cap=str(art.get("source", "")).startswith("made:"))
            if size:
                art["run"] = {"path": "letsgo/rooms/" + run_file, "size": size}
            else:
                if os.path.exists(os.path.join(dest, run_file)):
                    os.remove(os.path.join(dest, run_file))
                # (another kind's cells with no bar take whole copies of its piece, furn-fill-true-size; a counter's corner is closed by a bar made by rule)
                if k == "counter" and (k in cornered or must):
                    ys = art.get("y") or [0.0, art.get("size", [0, 0.7])[1]]
                    size, _ = counter_piece(os.path.join(dest, run_file), 1.0, 1.0, colour=colour, h=ys[1] - ys[0])
                    art["run"] = {"path": "letsgo/rooms/" + run_file, "size": size}
                    print(f"rooms: {name}: counter: no straight bar is cut from {os.path.basename(src)}: made by rule, {size}", flush=True)


def _seat(out, colour, hx, hz, pad, back=0.0, arms=False):
    """A walk-on seat in one cell, facing south: a low pad RED steps onto, a back at the cell's far edge (-z) and, for an armchair, two low arms. `hx`, `hz`: half sizes."""
    seat = [((-hx, 0.0, -hz), (hx, pad, hz))]
    frame = []
    if back:
        frame.append(((-hx, 0.0, -hz - 0.02), (hx, back, -hz + 0.1)))
    if arms:
        frame += [((s * hx - 0.06, 0.0, -hz), (s * hx + 0.06, pad + 0.12, hz)) for s in (-1, 1)]
    parts = [("seat", tone(colour, (0.55, 0.72, 0.90, 1.0)), seat)]
    if frame:
        parts.append(("frame", tone(colour, (0.36, 0.52, 0.74, 1.0), 0.8), frame))
    return _made_parts(out, parts)


def armchair_piece(out, w, d, colour=None):
    """walkable-furniture (owner 12-21): FireRed's armchair on a walked cell (the Celadon Hotel's)."""
    return _seat(out, colour, 0.36, 0.36, 0.14, back=0.5, arms=True)


def settee_piece(out, w, d, colour=None):
    """walkable-furniture: a long sofa over its cells where the room has none: the pad and the back the whole length."""
    return _seat(out, colour, max(w - 0.1, 0.3) / 2, max(d - 0.1, 0.3) / 2, 0.14, back=0.5)


def lounger_piece(out, w, d, colour=None):
    """walkable-furniture: a deck chair where the scene has none: a low slatted bed along its longer side, the back raised over the last third (at +x where the
    bed lies along x: the deck's chairs face east, so that end is the north cell, FireRed's head half)."""
    along_x = w > d
    long_, wide = max(max(w, d) - 0.1, 0.5), max(min(w, d) - 0.2, 0.3)
    a0, a1, b = -long_ / 2, long_ / 2, wide / 2
    box = lambda u0, u1, y0, y1, v0, v1: ((u0, y0, v0), (u1, y1, v1)) if along_x else ((v0, y0, u0), (v1, y1, u1))
    pad, top, gap = 0.12, 0.45, 0.02
    start = a1 - long_ / 3
    n = 7
    slat = (start - a0 - gap * (n - 1)) / n
    slats = [box(a0 + i * (slat + gap), a0 + i * (slat + gap) + slat, pad - 0.03, pad, -b, b) for i in range(n)]
    rails = [box(a0, a1, 0.0, pad - 0.03, v0, v1) for v0, v1 in ((-b, -b + 0.06), (b - 0.06, b))]
    step = (a1 - start) / 4
    back = [box(start + i * step, start + i * step + step - gap, pad - 0.03 + (top - pad) * i / 4, pad + (top - pad) * (i + 1) / 4, -b, b) for i in range(4)]
    white, shade = (0.93, 0.94, 0.96, 1.0), (0.74, 0.76, 0.80, 1.0)
    return _made_parts(out, [("slat", tone(colour, white, 1.25), slats), ("rail", tone(colour, shade, 0.8), rails), ("back", tone(colour, white, 1.25), back)])


def cabin_window_piece(out):
    """SSANNE-DECK-1222: FireRed's small dark window on the middle of a cabin block's west face: a white frame and dark glass, 0.8 high at 1.0, facing south."""
    hx, hz = 0.3, 0.05
    frame = [((-hx, 1.0, -hz), (hx, 1.8, -hz + 0.04))]
    glass = [((-hx * 0.8, 1.08, -hz + 0.04), (hx * 0.8, 1.72, -hz + 0.06))]
    return _made_parts(out, [("frame", (0.90, 0.92, 0.93, 1.0), frame), ("glass", (0.20, 0.23, 0.32, 1.0), glass)])


def register_piece(out, w, d, colour=None):
    """walkable-furniture: a till: a stand at counter height, its box and its screen facing the front."""
    stand = [((-0.3, 0.0, -0.3), (0.3, 0.66, 0.3))]
    till = [((-0.24, 0.66, -0.2), (0.24, 0.8, 0.22))]
    screen = [((-0.18, 0.8, -0.18), (0.18, 1.02, -0.08))]
    return _made_parts(out, [("stand", tone(colour, (0.66, 0.50, 0.32, 1.0), 0.85), stand), ("till", tone(colour, (0.55, 0.56, 0.58, 1.0)), till), ("screen", tone(colour, (0.22, 0.30, 0.36, 1.0), 0.6), screen)])


RED_WAIST = 0.5         # how far above his feet a thing between RED and the camera may reach
SEAT_TOP = 0.45         # where RED's feet are on a seat of Let's Go's (the game stands him on the piece's own middle)


def cuts_red(kind, height, plan):
    """walkable-furniture: a walked seat (a chair, a stool, a sofa) whose back would stand between RED and the camera (it faces north: the camera looks from the south) and reaches over his
    waist as he sits on it: such a seat is not used; the low one made by rule is."""
    return kind in ("walked chair", "walked stool", "walked sofa", "armchair", "stool") and height > SEAT_TOP + RED_WAIST and any(p["kind"] == kind and p.get("side") == "north" for p in plan)


def swallows_its_cells(kind, width, depth, plan):
    """A seat walked on (`width` x `depth` cells as the part stands) that is over twice FireRed's largest of the kind and more: the part is a whole group of seats
    (Silph Co. 9F's sofas, 21 x 6 cells, taken for one chair), and it would stand over the floor."""
    if not (kind.startswith("walked ") or kind in ("armchair", "stool")):
        return False
    wants = [max(p["size"]) for p in plan if p["kind"] == kind]
    return bool(wants) and max(width, depth) > 2 * max(wants) + 0.5


def stood_on(item, info, surface):
    """FA-8, people-on-furniture: the height one stands at on a piece of a kind one stands on (`stand` of its entry), from its
    triangles in metres over the floor: the surface over its middle, else (nothing lies there) its top."""
    if not info.get("stand"):
        return
    h = piece_tops.stand(surface)
    item["stand"] = h if h is not None else round(max(p[1] for t in surface for p in t), 3)


# center-grey-slab (BUG-af6fc074): a stool FireRed names by its colour wears that colour. The colour of its cell's tile is mostly the floor's, and the seat stood
# there as a flat grey slab under RED.
STOOL_COLOURS = {"yellow": (0.93, 0.74, 0.20, 1.0), "blue": (0.28, 0.52, 0.86, 1.0)}


def seat_colour(kind, tint):
    """The colour a made seat of `kind` takes: the one its kind names, else its tile's (`tint`)."""
    return next((c for word, c in STOOL_COLOURS.items() if word in kind.split()), tint)


def stool_piece(out, w, d, colour=None):
    """walkable-furniture: a square cushioned stool on four short dark legs, in the colour its kind names (the Pokemon Centers' yellow and blue pairs round the
    glass tables), else its tile's."""
    legs = [((x - 0.05, 0.0, z - 0.05), (x + 0.05, 0.17, z + 0.05)) for x in (-0.21, 0.21) for z in (-0.21, 0.21)]
    pad = [((-0.3, 0.17, -0.3), (0.3, 0.26, 0.3))]
    return _made_parts(out, [("legs", (0.30, 0.22, 0.16, 1.0), legs), ("pad", tone(colour, (0.90, 0.78, 0.35, 1.0)), pad)])


def telephone_piece(out, w, d, colour=None):
    """walkable-furniture: a telephone on a low stand, its handset across the top."""
    stand = [((-0.2, 0.0, -0.2), (0.2, 0.24, 0.2))]
    phone = [((-0.14, 0.24, -0.1), (0.14, 0.32, 0.12))]
    handset = [((-0.18, 0.32, -0.04), (0.18, 0.38, 0.04))]
    return _made_parts(out, [("stand", tone(colour, (0.60, 0.50, 0.36, 1.0), 0.85), stand), ("phone", tone(colour, (0.30, 0.32, 0.36, 1.0), 0.7), phone + handset)])


def phone_stand_piece(out, colour=None):
    """Telephones on display: a stand of one cell with a telephone at a hand's size on it. Floor at y = 0."""
    stand = [((-0.46, 0.0, -0.46), (0.46, 0.34, 0.46))]
    top = [((-0.47, 0.34, -0.47), (0.47, 0.38, 0.47))]
    phone = [((-0.14, 0.38, -0.1), (0.14, 0.46, 0.12))]
    handset = [((-0.18, 0.46, -0.04), (0.18, 0.52, 0.04))]
    return _made_parts(out, [("stand", tone(colour, (0.60, 0.50, 0.36, 1.0), 0.85), stand), ("top", tone(colour, (0.78, 0.68, 0.50, 1.0), 1.1), top),
                             ("phone", tone(colour, (0.30, 0.32, 0.36, 1.0), 0.7), phone + handset)])


# The kinds whose Let's Go cases are blank behind (read from every free-standing piece's two faces: tables, counters, showcases and the rest have both).
BLANK_BACKED = ("bookshelf", "cupboard")


def two_sided(path):
    """lab-shelf-and-picture (BUG-40e0ebd7): Let's Go's bookcase has a front and a blank back, and a case standing free in a room is seen from behind. It is made
    of two cases of half the depth, back to back, so both faces are the front; its box stays."""
    with open(path, "rb") as f:
        raw = f.read()
    n = struct.unpack_from("<I", raw, 12)[0]
    j, blob = json.loads(raw[20:20 + n]), bytearray(raw[28 + n:])

    def vectors(i):
        a = j["accessors"][i]
        view = j["bufferViews"][a["bufferView"]]
        step = view.get("byteStride") or 12
        at = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<3f", blob, at + k * step) for k in range(a["count"])]

    def add(rows):
        data = b"".join(struct.pack("<3f", *r) for r in rows)
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        j["accessors"].append({"bufferView": len(j["bufferViews"]) - 1, "componentType": 5126, "count": len(rows), "type": "VEC3",
                               "min": [min(r[i] for r in rows) for i in range(3)], "max": [max(r[i] for r in rows) for i in range(3)]})
        return len(j["accessors"]) - 1

    prims = [(mesh, prim, vectors(prim["attributes"]["POSITION"])) for mesh in j["meshes"] for prim in mesh["primitives"]]
    lo = [min(p[i] for _, _, pos in prims for p in pos) for i in range(3)]
    hi = [max(p[i] for _, _, pos in prims for p in pos) for i in range(3)]
    for mesh, prim, pos in prims:
        front = [(x, y, (z + hi[2]) / 2) for x, y, z in pos]
        back = copy.deepcopy(prim)
        prim["attributes"]["POSITION"] = add(front)
        back["attributes"]["POSITION"] = add([(lo[0] + hi[0] - x, y, lo[2] + hi[2] - z) for x, y, z in front])
        if "NORMAL" in prim["attributes"]:
            flat = [(x, y, 2 * z) for x, y, z in vectors(prim["attributes"]["NORMAL"])]
            flat = [tuple(v / (math.sqrt(sum(c * c for c in r)) or 1.0) for v in r) for r in flat]
            prim["attributes"]["NORMAL"] = add(flat)
            back["attributes"]["NORMAL"] = add([(-x, y, -z) for x, y, z in flat])
        mesh["primitives"].append(back)
    j["buffers"][0]["byteLength"] = len(blob)
    head = json.dumps(j, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    glb_stage.put(path, struct.pack("<3I", 0x46546C67, 2, 28 + len(head) + len(blob)) + struct.pack("<2I", len(head), 0x4E4F534A) + head + struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob))


def seen_from_behind(laid, kind, blocked):
    """Whether a run of `kind` stands with a cell behind it (north) walked on: FireRed's player sees its back there."""
    return any(p["kind"] == kind and any((x, min(c[1] for c in p["cells"]) - 1) not in blocked for x in {c[0] for c in p["cells"]}) for p in laid)


def screen_in_frame(path, colour=(0.08, 0.08, 0.14, 1.0)):
    """nurse-dark-frame (BUG-a6e672b4): the Center's monitor is Let's Go's frame alone, so the wall was seen through it. Where nothing of the piece lies across
    its middle, a screen in FireRed's dark blue is set at the frame's back. Returns whether it was."""
    with open(path, "rb") as f:
        raw = f.read()
    n = struct.unpack_from("<I", raw, 12)[0]
    j, blob = json.loads(raw[20:20 + n]), bytearray(raw[28 + n:])

    def values(i):
        a = j["accessors"][i]
        view = j["bufferViews"][a["bufferView"]]
        kind = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}[a["componentType"]]
        wide = {"SCALAR": 1, "VEC3": 3}[a["type"]]
        step = view.get("byteStride") or wide * struct.calcsize(kind)
        at = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<%d%s" % (wide, kind), blob, at + k * step) for k in range(a["count"])]

    tris = []
    for mesh in j["meshes"]:
        for prim in mesh["primitives"]:
            pos = values(prim["attributes"]["POSITION"])
            idx = [v[0] for v in values(prim["indices"])]
            tris += [[pos[i] for i in idx[t:t + 3]] for t in range(0, len(idx), 3)]
    lo = [min(p[i] for t in tris for p in t) for i in range(3)]
    hi = [max(p[i] for t in tris for p in t) for i in range(3)]
    mx, my = (lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2
    for a, b, c in tris:
        side = [(q[0] - p[0]) * (my - p[1]) - (q[1] - p[1]) * (mx - p[0]) for p, q in ((a, b), (b, c), (c, a))]
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) > 1e-6 and (all(v >= 0 for v in side) or all(v <= 0 for v in side)):
            return False
    inset, z = 0.08, lo[2] + 0.005
    corners = [(lo[0] + inset, lo[1] + inset, z), (hi[0] - inset, lo[1] + inset, z), (hi[0] - inset, hi[1] - inset, z), (lo[0] + inset, hi[1] - inset, z)]
    data = [(struct.pack("<12f", *[v for p in corners for v in p]), 5126, 4, "VEC3"), (struct.pack("<12f", *[0.0, 0.0, 1.0] * 4), 5126, 4, "VEC3"),
            (struct.pack("<6H", 0, 1, 2, 0, 2, 3), 5123, 6, "SCALAR")]
    made = []
    for bytes_, comp, count, kind in data:
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(bytes_)})
        blob += bytes_ + b"\0" * (-len(bytes_) % 4)
        acc = {"bufferView": len(j["bufferViews"]) - 1, "componentType": comp, "count": count, "type": kind}
        if not made:
            acc.update(min=[min(p[i] for p in corners) for i in range(3)], max=[max(p[i] for p in corners) for i in range(3)])
        j["accessors"].append(acc)
        made.append(len(j["accessors"]) - 1)
    j["materials"].append({"name": "screen", "pbrMetallicRoughness": {"baseColorFactor": list(colour), "metallicFactor": 0.0, "roughnessFactor": 1.0}})
    j["meshes"][0]["primitives"].append({"attributes": {"POSITION": made[0], "NORMAL": made[1]}, "indices": made[2], "material": len(j["materials"]) - 1})
    j["buffers"][0]["byteLength"] = len(blob)
    head = json.dumps(j, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    glb_stage.put(path, struct.pack("<3I", 0x46546C67, 2, 28 + len(head) + len(blob)) + struct.pack("<2I", len(head), 0x4E4F534A) + head + struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob))
    return True


def phones_on_stands(name, laid, entry, bare, dest, log, colour=None):
    """A telephone is a hand's size. One that leaves cells of FireRed's telephones bare gets no bar (the game stretched it to each run: telephones as wide as
    a counter): each cell takes a stand with a telephone on it. Returns whether the art changed."""
    art = entry["pieces"].get("telephone", {})
    size = art.get("size")
    cuts = [f.get("size") for f in art.get("fitted", [])] or [size]      # (the runs' own cuts: the piece's size may be the model's whole row of phones)
    if not size or any(max(c[0], c[2]) >= 0.5 for c in cuts) or art.get("scene") or "joined_into" in art:
        return False
    if not any(v[0] == "telephone" for v in bare.values()):
        return False
    size, ys = phone_stand_piece(os.path.join(dest, os.path.basename(art["path"])), colour=colour)
    log(f"rooms: {name}: telephone: a hand's size on cells it leaves bare: a stand of its own for each cell, {size}")
    art.update(size=size, y=ys, rest=0.38, repeat=True, counted=[1.0, 1.0], worst=1.0)
    for k in ("run", "tops", "base_back", "unbound", "fitted", "anim", "whole", "squeeze"):
        art.pop(k, None)
    return True


def low_bed_piece(out, w, d, colour=None):
    """walkable-furniture: a bed over its cells where no model has one: a low frame, its cover and a pillow at the far edge."""
    hx, hz = max(w - 0.1, 0.3) / 2, max(d - 0.1, 0.3) / 2
    frame = [((-hx, 0.0, -hz), (hx, 0.12, hz))]
    cover = [((-hx * 0.95, 0.12, -hz * 0.95), (hx * 0.95, 0.2, hz * 0.95))]
    pillow = [((-hx * 0.7, 0.2, -hz * 0.9), (hx * 0.7, 0.3, -hz * 0.55))]
    return _made_parts(out, [("frame", tone(colour, (0.50, 0.36, 0.24, 1.0), 0.7), frame), ("cover", tone(colour, (0.80, 0.40, 0.40, 1.0)), cover), ("pillow", (0.92, 0.92, 0.90, 1.0), pillow)])


WALKED = "walked "      # rooms.rs WALKED: furniture on a cell one walks on
MADE_KINDS = ("beam", "door", "doorway", "porthole", "firstaid", "stool", "office_desk", "pool", "conveyor", "fish_tank", "rail", "network", "papers")      # kinds no Let's Go part is asked for (room-kinds.json `made`)


def shipped_with(pin, kind):
    """Whether a released room shipped a piece for `kind`. A kind its shipped plan names with no piece (left out then) has nothing to keep as it shipped: today's
    rules choose it, as a kind the room never had (else the pinned-file check stops the room the first time it is made again)."""
    return kind in pin.get("pieces", {})


def pinned_bases(pin, kind):
    """RC-13a: {(model, part)} the pinned pieces of a released room's OTHER kinds stand on."""
    out = set()
    for other, piece in pin.get("pieces", {}).items():
        key, _, names = piece["source"].partition(":")
        if other != kind and "+" in names:
            out.add((key, names.split("+")[1]))
    return frozenset(out)


def off_the_bases(picks, taken):
    """RC-13a: the own-room picks ({run: pick}) that are no part another piece already stands on (the Pewter Museum's desk under its computer)."""
    return {run: p for run, p in picks.items() if (p["item"][1].key, p["item"][1].name(p["item"][2])) not in taken}


def unaccounted(plan, entry):
    """walkable-furniture: the account of a room's furniture: every piece FireRed's plan lays, walked or blocked, that the room's entry has no art for: [(kind, cells)]."""
    shown = set(entry.get("shell_shows", []))      # a wall thing the room's own side shows has no piece of its own, and is not missing
    return [(p["kind"], p["cells"]) for p in plan if p["kind"] not in entry.get("pieces", {}) and p["kind"] not in shown]


def runs_of(want, wants):
    """The sizes a kind's runs are made at, its largest first: `want` (width, depth) and each of `wants`, each once, none with no size."""
    return [r for r in dict.fromkeys([tuple(want[:2])] + [tuple(w) for w in wants]) if min(r) > 0]


def stands_across(e, quarter, want):
    """A part turned `quarter` turns stands across `want`: drawn under half its length there, and not under half turned once more."""
    return min(squeeze(e, quarter, want)[:2]) < 0.5 <= min(squeeze(e, quarter + 1, want)[:2])


def recounts(room, released):
    """Whether a room's counters are cut by the counter rule: every room not released, and a released one seen wrong (rooms.json `recount`: a room seen
    wrong does not keep what it shipped)."""
    return not released or bool(room.get("recount"))


def counter_bodies(plan, src, dest, stem):
    """counters-as-plain-coloured-boxes: a body of the counter `src` for each run of the room's counters (room_cover.counter_body: its own ends, its middle
    repeated, an L one run each way, two cells deep one body), in the manifest's `fitted` as the game reads it. [] where the part is no bar to cut."""
    runs = sorted({(round(p["size"][0], 3), round(p["size"][1], 3)) for p in plan if p["kind"] == "counter"}, key=lambda r: (-r[0] * r[1], r))
    made = []
    for r in runs:
        file = f"{stem}_body_{round(r[0] * 100)}x{round(r[1] * 100)}.glb"
        size = room_cover.counter_body(src, os.path.join(dest, file), r)
        if size is None:
            return []
        made.append({"want": [r[0], r[1]], "path": "letsgo/rooms/" + file, "size": size})
    return made


def bars_for_crushed_counters(name, laid, entry, wants_of, dest, released, log, colour=None):
    """A counter that is not one piece over its group and would be drawn under half its length in a run (a U or a frame squeezed into each arm: the torn
    counters) is laid as its own straight bar at true size, run by run (counter_bars cuts the bar; the game repeats it, as every counter)."""
    art = entry["pieces"].get("counter", {})
    if not art.get("path") or art.get("whole") or art.get("scene") or "joined_into" in art or art.get("worst", 1.0) >= 0.5:
        return
    counter_bars(name, laid, entry, {"counter"}, dest, released, colour=colour, must=True)
    run = art["run"]
    w, _, d = run["size"]
    bar = [(0.0, w * UNIT), (0.0, 0.0), (0.0, d * UNIT)]
    wants = [p["size"] for p in laid if p["kind"] == "counter"] or [art["want"]]
    worst = round(min(min(repeat_squeeze(bar, 0, r)[:2]) for r in wants), 3)
    log(f"rooms: {name}: counter: drawn at {art['worst']} of its length in a run, so laid as its own straight bar, {w} x {d}, at {worst}")
    os.remove(os.path.join(dest, os.path.basename(art["path"])))
    art.update(path=run["path"], size=list(run["size"]), repeat=True, counted=[1.0, 1.0], worst=worst)
    for k in ("tops", "base_back", "unbound", "fitted", "anim"):
        art.pop(k, None)


# A counter made by rule for a part that does not join is cut half a cell long: a run is FireRed's cells less 0.08 and takes whole pieces only (rooms.rs
# run_layout), so half cells leave no end of a counter open.
MADE_BAR_LONG = 0.46


def stair_panel_piece(out, w, d, colour=None):
    """museum-beige-block (BUG-3ae8fec8): the panel closing a stairwell's end, where the stairs' piece has no railing to take it from: two posts and a top rail."""
    z = max(d - 0.1, 0.4) / 2
    posts = [((-0.07, 0.0, s * z - 0.07), (0.07, 1.0, s * z + 0.07)) for s in (-1, 1)]
    return _made_parts(out, [("rail", tone(colour, (0.45, 0.30, 0.20, 1.0)), posts + [((-0.05, 0.82, -z), (0.05, 0.94, z))])])


def stair_panels(name, entry, dest, log):
    """museum-beige-block (BUG-3ae8fec8): FireRed closes a stairwell's end with a panel on cells of its own: it is the end panel of that stairwell's own railing,
    its picture and height (room_cover.rail_end). Returns whether the panel's art changed."""
    art = entry["pieces"].get("stair panel", {})
    stairs = next((entry["pieces"][k]["path"] for k in ("stairs down", "stairs up") if entry["pieces"].get(k, {}).get("path")), None)
    if not art.get("path") or stairs is None:
        return False
    at = lambda path: os.path.join(dest, os.path.basename(path))
    size = room_cover.rail_end(at(stairs), at(art["path"]), art["want"])
    if size is None:
        return False
    art.update(size=size, y=[0.0, size[1]], source="cut:" + os.path.basename(stairs), counted=[1.0, 1.0], worst=1.0)
    for k in ("repeat", "tops", "unbound", "fitted", "anim"):
        art.pop(k, None)
    log(f"rooms: {name}: stair panel: the end of {os.path.basename(stairs)}'s railing, {size}")
    return True


def counter_off_its_cells(name, laid, entry, bare, dest, log):
    """A whole counter that leaves half its own cells or more bare is not that counter's shape (the Pewter Museum's U over FireRed's column, step and column):
    its bars would be drawn across it, so the counter is laid as its bar, row by row. Returns whether the counter's art changed."""
    art = entry["pieces"].get("counter", {})
    run = art.get("run")
    cells = {tuple(c) for p in laid if p["kind"] == "counter" for c in p["cells"]}
    open_cells = [c for c, v in bare.items() if v[0] == "counter" and c in cells]
    if not art.get("whole") or not run or art["path"] == run["path"] or 2 * len(open_cells) < len(cells):
        return False
    log(f"rooms: {name}: counter: the whole piece leaves {len(open_cells)} of its {len(cells)} cells bare: laid as its bar, {run['size']}")
    os.remove(os.path.join(dest, os.path.basename(art["path"])))
    art.update(path=run["path"], size=list(run["size"]), repeat=True, counted=[1.0, 1.0], worst=1.0)
    for k in ("tops", "base_back", "unbound", "fitted", "anim", "whole", "grouping", "squeeze"):
        art.pop(k, None)
    return True


def counter_in_one_bar(name, entry, dest, log, colour=None):
    """The counter rule (owner 12-22): a counter whose Let's Go part does not join into one bar (room_cover.bar_joins) is made by rule. A counter laid as copies of
    its part takes the bar cut from the part's middle where that joins, else one made by rule; a whole piece over its group stays, and only its bar (corners,
    the cells beside it) is made. Returns whether the counter's art changed."""
    art = entry["pieces"].get("counter", {})
    run = art.get("run")
    at = lambda path: os.path.join(dest, os.path.basename(path))
    if art.get("scene") or "joined_into" in art:
        return False
    if not run:
        # A counter no bar was cut for (nothing to cover, no corner): drawn as its part, which must be one bar all the same.
        if not art.get("path") or art.get("whole") or art.get("fitted") or room_cover.bar_joins(at(art["path"])):
            return False
        ys = art.get("y") or [0.0, 0.7]
        file = art["path"][:-4] + "_run.glb"
        size, _ = counter_piece(at(file), 1.0, 1.0, colour=colour, h=ys[1] - ys[0], long=MADE_BAR_LONG)
        log(f"rooms: {name}: counter: {os.path.basename(art['path'])} does not join into one bar and none was cut from it: a bar made by rule, {size}")
        os.remove(at(art["path"]))
        art.update(path=file, size=list(size), run={"path": file, "size": size}, repeat=True, counted=[1.0, 1.0], worst=1.0)
        for k in ("tops", "base_back", "unbound", "anim", "grouping", "squeeze"):
            art.pop(k, None)
        return True
    old, same = art["path"], art["path"] == run["path"]
    copied = bool(art.get("repeat")) and not same
    run_ok = room_cover.bar_joins(at(run["path"]))
    part_ok = room_cover.bar_joins(at(old)) if copied else run_ok or not same      # a whole piece is no bar
    if run_ok and part_ok:
        return False
    if not run_ok:
        ys = art.get("y") or [0.0, 0.7]
        size, _ = counter_piece(at(run["path"]), 1.0, 1.0, colour=colour, h=ys[1] - ys[0], long=MADE_BAR_LONG)
        art["run"] = run = {"path": run["path"], "size": size}
    log(f"rooms: {name}: counter: {os.path.basename(old)} does not join into one bar: " + ("the bar cut from its middle is laid" if run_ok else "a bar made by rule") + f", {run['size']}")
    if same or not part_ok:
        if not same:
            os.remove(at(old))
        art.update(path=run["path"], size=list(run["size"]), repeat=True, counted=[1.0, 1.0], worst=1.0)
        for k in ("tops", "base_back", "unbound", "fitted", "anim", "whole", "grouping", "squeeze"):
            art.pop(k, None)
    return True


def kit_piece(entry):
    """A field-kit entry of the kind table: "buildmodel/model" (the whole model) or "buildmodel/model:part" (that part of it, which names the thing
    itself, D-1285). Returns (model key, part or None)."""
    key, _, part = entry.partition(":")
    return key, part or None


def scoped(info, room_name):
    """D-1288: a kind's table entry as it reads in one room. An entry's `in` maps a part of a room's name ("PokemonCenter") to the fields that replace the
    entry's own in the rooms whose name holds it (a kit part, `piece`: the one source piece the kind is, `none`: nothing is drawn), so a Pokemon Center's
    monitor is not the Harbour's. No `in`, or no room it names: the entry as it is, and a room that does not match is made as before."""
    over = info.get("in")
    if not over:
        return info
    for part, fields in over.items():
        if part in room_name:
            return {**{k: v for k, v in info.items() if k != "in"}, **fields}
    return {k: v for k, v in info.items() if k != "in"}


def kit_replaces(info, source):
    """D-1285: whether a piece of `source` ("model:part") stands where the field kit has the kind's own piece: the kind's kit names a part (the Center's
    healing machine) and the source is not that model. A kind with no kit, or a kit of whole models (the rock), replaces nothing."""
    named = [kit_piece(e)[0] for e in info.get("kit", []) if kit_piece(e)[1]]
    return bool(named) and source.partition(":")[0] not in named


# D-1285: the words of a material's name that make it a building's structure (the steps and railing of a platform, a wall, a floor).
STRUCTURE_MATERIAL_WORDS = {"step", "stair", "stairs", "fence", "rail", "railing", "floor", "wall", "ceiling", "roof"}


STRUCTURE_SHARE = 0.75   # a part is structure when at least this share of its triangles wear structure materials (a small sign on a railing does not make it a device)


def structure_materials(names):
    """Whether `names` (the material name of each triangle of a part) are mostly a structure's: at least STRUCTURE_SHARE of them have a stair, fence,
    wall or floor word."""
    names = list(names)
    hit = sum(1 for n in names if set(re.findall("[a-z]+", n.lower())) & STRUCTURE_MATERIAL_WORDS)
    return bool(names) and hit >= STRUCTURE_SHARE * len(names)


def is_structure_part(mdl, bone):
    """D-1285: whether the part (or object cut from one) is mostly made of structure materials (`structure_materials`)."""
    mats = mdl.m["materials"]
    return structure_materials(mats[t[0]]["name"] for t in mdl.triangles([bone]))


def search_places(room, own_folder, folders, kit, models_of, named=()):
    """RC-3's places for a piece of a room, in the order they are searched: [(place, model keys)].
    - own room: the room's own model;
    - field kit: the kit's own piece of the kind (a Strength boulder), before any other building's;
    - same kind of building: every model of the other folders of the room's kind of building (building_of);
    - anywhere: every model of the other folders;
    - own building (RC-3b, BUG-cf3f1557, BUG-66a5e4aa): the other models of the room's own Let's Go folder (the other floors of Silph Co.); borrowed-furn (12-21): before
      "anywhere", so another kind of building's piece is taken only when the room's own building has none that fits (never the other way round).
      The places before it leave the room's whole folder out, so those floors were searched nowhere: Silph Co.'s floors left their
      telephone out while 9F's phone on its table fits their cells, and the Rocket Warehouse (dressed by Silph Co. 1F) had no shutter while
      the other floors' fit its one cell. make_rooms searches this place only where the room would draw no piece of the kind (none found,
      or a piece RC-19 leaves out), and takes only one that fits there: nothing the rules draw today changes."""
    places = [("own room", [room["letsgo"]]),
            ("field kit", list(kit)),
            ("same kind of building", [k for f in folders if building_of(f) == room["building"] and f != own_folder for k in models_of(f)]),
            ("own building", [k for k in models_of(own_folder) if k != room["letsgo"]]),
            ("anywhere", [k for f in folders if building_of(f) != room["building"] and f != own_folder for k in models_of(f)])]
    if named:      # ROOM-PIECES K7: the one piece a kind is named for, after the room's own and the kit's
        places.insert(2, ("named piece", list(named)))
    return places


def fitted_run_fits(e, quarter, run):
    """BUG-cf3f1557: whether a part on a base (extent `e`, made facing south after `quarter` quarter turns) fitted to `run` (width, depth in
    cells, room_cover.fitted_piece) fits it by RC-11j's bound: the base cut to the run's length (along x for a run along the wall, turned
    a quarter to lie along z for a run into the room), its other side kept, squeezed by no more than a half and covering half the run."""
    w, d = (e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT
    if (quarter or 0) % 2:
        w, d = d, w
    size = (min(w, run[0]), d) if run[0] >= run[1] else (d, min(w, run[1]))
    sx, sz = min(1.0, run[0] / max(size[0], 0.01)), min(1.0, run[1] / max(size[1], 0.01))
    return min(sx, sz) >= 0.5 and size[0] * sx * size[1] * sz >= 0.5 * run[0] * run[1]


def dominant_material(mdl, bone):
    """The name of the material most of a part's triangles wear."""
    count = {}
    for mi, f, cols, nr in mdl.triangles([bone]):
        count[mi] = count.get(mi, 0) + 1
    return mdl.m["materials"][max(count, key=count.get)].get("name", "") if count else ""


def material_words(mdl, bone, name_words):
    """O4a: a part's words: its name's, and the first word of its main material and of that material's picture."""
    count = {}
    for mi, f, cols, nr in mdl.triangles([bone]):
        count[mi] = count.get(mi, 0) + 1
    if not count:
        return set(name_words)
    mat = mdl.m["materials"][max(count, key=count.get)]
    out = own_room.words(name_words, mat.get("name", ""))
    for _, at in mat.get("maps", [])[:]:
        out |= own_room.words((), mdl.m["textures"][at])
    return out


def surface_area(tris):
    """The area of these triangles, in model units squared."""
    total = 0.0
    for mi, f, cols, nr in tris:
        a, b, c = (cols[0][v] for v in f)
        u, w = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        total += math.sqrt((u[1] * w[2] - u[2] * w[1]) ** 2 + (u[2] * w[0] - u[0] * w[2]) ** 2 + (u[0] * w[1] - u[1] * w[0]) ** 2) / 2
    return total


def thing_parts(mdl):
    """The parts that are things: those with faces of their own and no part with faces over them (a model keeps its things under empty group parts)."""
    bones = mdl.m["bones"]
    if not mdl.meshes:
        return [i for i in range(len(bones))]
    out = []
    for i in sorted(mdl.meshes):
        p = bones[i].get("parent", -1)
        while p >= 0 and p not in mdl.meshes:
            p = bones[p].get("parent", -1)
        if p < 0:
            out.append(i)
    return out


def own_things(mdl, wanted, sizes):
    """O4a: the standing things of the room's own model that carry one of the `wanted` words: the parts `candidates` yields, those no word names by their
    material, and their lump groups at the runs' `sizes`. [(part, extent, words)]."""
    found = [bone for _, bone, _ in mdl.candidates(sorted(wanted), False, ())]
    for i, b in enumerate(mdl.m["bones"]):
        if (HASH.match(b.get("name", "")) or i in mdl.meshes) and i not in found and material_words(mdl, i, ()) & wanted and mdl.extent([i]):
            found.append(i)
    out = []
    for bone in found:
        e = mdl.extent([bone])
        if not e or e[1][0] > 150:
            continue          # on the wall, not standing
        words = material_words(mdl, bone, tokens(mdl.name(bone)))
        if "floorlight" in words and e[1][1] - e[1][0] <= 0.1 * UNIT:
            continue          # a light's glow on the floor is no thing (a table that bakes the light's picture stands, and is one)
        out.append((bone, e, words))
        for size in sizes if bone not in mdl.objects else ():
            out += [(g, mdl.extent([g]), words) for g in mdl.lump_groups(bone, size)]
    return out


def floor_cells_of(walkable, pieces):
    """The cells a room's box holds: the largest joined set of FireRed's open cells and its standing furniture's. An open cell with no open cell beside
    it is wall ((1, 0) in every Center, review-1700 W2): no piece joins it to the floor."""
    open_ = {(x, z) for x, z in walkable if any(n in walkable for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))}
    return own_room.joined(open_ | set(pieces))


SIDE_TURN = {"south": 0, "east": 1, "west": 3, "north": 2}      # quarter turns that bring a front on that side to the south (front_of)


def own_picks(mdl, plan, kinds, fr_box, name):
    """O3, O4: {kind: {run (width, depth, x, y): the thing of the room's own model that stands on it}} for the runs of a room that fits its model;
    {} for a room that does not."""
    if not mdl.m.get("bones"):
        return {}          # no part, nothing of its own
    box = getattr(mdl, "inner", None) or room_box(mdl)
    if box[0][0] <= -1e8:
        return {}
    lay, _ = own_room.outlines(box, fr_box, UNIT)
    runs = []
    for p in plan:
        info = scoped(kinds.get(p["kind"], {}), name)
        if info.get("class") == "piece" and (p["kind"] != "counter" or own_counter(name)) and not info.get("piece") and not info.get("kit") and info.get("letsgo") and (not p.get("group") or p["kind"] == "counter"):
            runs.append({"kind": p["kind"], "words": set(info["letsgo"]), "class": "piece", "cells": [tuple(c) for c in p["cells"]], "size": tuple(p["size"][:2]), "parts": info.get("own_parts"), "side": p.get("side", "south")})
            if p["kind"] == "counter":      # the gate's own, the one long part round its desks, and no other counter of the model
                runs[-1].update(words={"gatecounter"}, parts=["counter01"])
    if not runs:
        return {}
    wanted = set().union(*(r["words"] for r in runs))
    things, carried = [], {}
    found = own_things(mdl, wanted, sorted({r["size"] for r in runs}))
    extents = {k: mdl.extent([k]) for k in thing_parts(mdl) if mdl.extent([k])}
    if name.endswith("_Mart"):
        # The till, the signs and the binders on Let's Go's counter are the counter rule's to lay (counter_things): no run's thing carries them off.
        # (A glass sheet as large as the whole counter was a shelf run's thing and took them all with it, so the rule found nothing to lay.)
        load = {i for part in counter_load(mdl, set(extents), extents)[1:] for i in part}
        extents = {k: e for k, e in extents.items() if k not in load}
    area = lambda e: (e[0][1] - e[0][0]) * (e[2][1] - e[2][0])
    outline = lambda e: lay(e[0], e[2])
    held = {b for b, _, _ in found}
    standing = {k: (outline(e), (e[1][1] - FLOOR_Y) / UNIT) for k, e in extents.items()
                if k not in held and not material_words(mdl, k, tokens(mdl.name(k))) & (thing_words() | {"wall", "floor", "floorlight"})}
    for r in runs:
        if r["parts"]:      # a row names them: the largest is the thing, the rest go with it
            names = {k: [mdl.name(k)] + [mdl.m["materials"][mi].get("name", "") for mi, *_ in mdl.triangles([k])] for k in extents}
            mine = sorted(own_room.parts_named(names, r["parts"]), key=lambda k: -area(extents[k]))
            if mine and mine[0] not in carried:
                # a like unit standing apart is a thing of its own (the galley's two cookers); the rest go with the largest
                units = [mine[0]] + [k for k in mine[1:] if own_room.like_apart(extents[mine[0]], extents[k], UNIT)]
                for k in units:
                    found.append((k, extents[k], set(r["words"])))
                    carried[k] = [] if k != mine[0] else [j for j in mine[1:] if j not in units]
                for k in mine:
                    standing.pop(k, None)
        elif not any(r["words"] & words and own_room.at_place(outline(e), r["cells"]) for _, e, words in found):
            part = own_room.stands_in(r["cells"], standing)
            if part is not None:
                found.append((part, extents[part], set(r["words"])))
                standing.pop(part)
    # O4b: what stands on or in a thing rides with it, and is no thing of its own (the machine's glass).
    for bone, e, words in sorted(found, key=lambda t: -area(t[1])):
        if bone not in carried and not any(bone in r for r in carried.values()):
            within = set(mdl.under(bone))      # its own parts are in it already
            carried[bone] = own_room.riders(e, {k: o for k, o in extents.items() if k not in within}, UNIT)
    ridden = {k for r in carried.values() for k in r}
    # rooms-read-b: a thing in the air (a jar on a wall shelf, a vase on a desk) is no floor furniture, and makes the shelf or desk that carries it none either.
    in_air = {w for r in runs if own_room.off_floor(r["kind"], float("inf")) for w in r["words"]}
    found = [(b, e, words - in_air if (e[1][0] - FLOOR_Y) / UNIT > own_room.OFF_FLOOR else words) for b, e, words in found]
    for bone, e, words in found:
        mine = [k for k in mdl.under(bone) if k in extents]
        if bone in ridden or mine and all(k in ridden for k in mine) or bone in mdl.objects and carried.get(mdl.objects[bone][0]):
            continue      # (no lumps of a thing that carries others: cut into its lumps they were lost)
        things.append({"bone": bone, "e": e, "words": own_room.words_carried(bone, found, carried, mdl.under), "class": "piece", "box": outline(e)})

    def parts_of(t):
        """The parts thing `t` is made of on a run: its own, what rides on it, and what holds it (a thing's case, top or stem may be another
        part's). The check of a window and the cut both make this set: made() leaves faces out by the whole set it is given."""
        bones = [t["bone"]] + carried.get(t["bone"], [])
        case = mdl.held_by(t["bone"])
        if case is not None and case not in bones:
            bones.append(case)
        return bones

    def stands(t, r):
        """(turn, window, cost) of thing `t` on run `r`, or None where it cannot stand there (O5)."""
        # review-1700 M2: a thing standing at its run's place faces as the run does, so it is measured (and written) turned from that side to the south,
        # the frame the run's size is in; any other thing is turned by where it stands in its own model.
        q = SIDE_TURN[r["side"]] if own_room.at_place(t["box"], r["cells"]) else made(mdl, [t["bone"]], False, False)[2]
        e = t["e"]
        size = ((e[0][1] - e[0][0]) / UNIT, (e[2][1] - e[2][0]) / UNIT)
        if r["words"] != {"gatecounter"}:
            q = own_room.turn_to_run(q, SIDE_TURN[r["side"]], size, r["size"])
        cells = (r["size"][1], r["size"][0]) if q % 2 else r["size"]
        lumps = [(x0 / UNIT, x1 / UNIT, z0 / UNIT, z1 / UNIT, surface_area(tris) / UNIT ** 2) for bone in [t["bone"]] + carried.get(t["bone"], []) for (x0, x1, z0, z1), tris in mdl.lumps(bone)]
        if r["words"] == {"gatecounter"}:      # one part holds the room's counters: each run takes the lumps that stand on it
            bar = own_room.bar_on(r["cells"], lumps, lambda xs, zs: lay(tuple(v * UNIT for v in xs), tuple(v * UNIT for v in zs)),
                                  [o["cells"] for o in runs if o["words"] == {"gatecounter"} and o["cells"] != r["cells"]])
            if not bar:
                return None
            (a, b), (c, d) = bar      # (turned where the run's box is given across the bar)
            return int((r["size"][0] < r["size"][1]) != (b - a < d - c)), tuple((u * UNIT, v * UNIT) for u, v in bar), 0.1
        how, what = own_room.fit_to_cells(size, cells, lumps)
        if how == "made":
            return None
        window = tuple((a * UNIT, b * UNIT) for a, b in what) if how == "window" else None
        # (the window is laid by the part's raw faces; the piece as made leaves some out, and a window that holds none of the rest is no cut)
        if window:      # made as the cut makes it: the run's kind sets what is tidied and trimmed (make_rooms sets both anew for each kind)
            was = TIDY[0], TRIM[0]
            TIDY[0], TRIM[0] = True, r["kind"] == "counter"
            cut = clip_to_window(made(mdl, parts_of(t), False)[0], window)[0]
            TIDY[0], TRIM[0] = was
            if not cut:
                return None
        # (what is drawn of a windowed thing is its cells; the cut is a small loss beside a thing that stands whole)
        return q, window, (0.25 if window else size_cost(e, q, r["size"])) - 0.001 * len(carried.get(t["bone"], []))      # on a tie, the thing that carries the more
    stood = {}

    def cost(t, r):
        key = (t["bone"], tuple(r["cells"]))
        if key not in stood:
            stood[key] = stands(t, r)
        return stood[key][2] if stood[key] else float("inf")
    picks = {}
    got = own_room.twins(runs, things, cost)
    for i, j in got.items():
        r, t = runs[i], things[j]
        how = stood.get((t["bone"], tuple(r["cells"])))
        if not how:
            continue
        q, window, _ = how
        bones = parts_of(t)
        at = min(r["cells"], key=lambda c: (c[1], c[0]))
        picks.setdefault(r["kind"], {})[(r["size"][0], r["size"][1], at[0], at[1])] = dict(
            item=(0, mdl, t["bone"], t["e"], None, None, 1.0), e=t["e"], q=q, place="own room, the run's own thing", order=0, bones=bones, window=window)
    return picks


def fit_box(model, texdir):
    """O3: the box a room's own model is fitted by: its floor box drawn in to where its wall faces stand. Kept on the model (`inner`)."""
    box = room_box(model)
    model.inner = box if box[0][0] <= -1e8 else room_shell.inner_box(box, wall_faces(model, texdir))
    return model.inner


def is_sheet(cells):
    """N1: a wall picture whose one repeat is four cells or more along the side is no tile: it is laid once along each side."""
    return cells >= 4.0


def own_counter(name):
    """The gates' counters are their own models' (counter01_com_gate), taken as the other things are; elsewhere the furniture rule lays a counter."""
    return name.startswith("Route") and "Entrance" in name


def own_room_named(name):
    """The rooms that take their own things and shell: every room (D-1373); one that does not fit is laid by its corners (N3)."""
    return True


def laid_tris(tris, move):
    """Triangles with each position taken through `move((x, y, z)) -> (x, y, z)`; normals and pictures kept."""
    memo, out = {}, []
    for mi, f, cols, nr in tris:
        if id(cols) not in memo:
            pos = [move(p) + tuple(p[3:]) for p in cols[0]]
            memo[id(cols)] = cols.moved(pos) if hasattr(cols, "moved") else {**cols, 0: pos}
        out.append((mi, f, memo[id(cols)], nr))
    return out


def shell_and_extras(mdl, texdir, name, plan, kinds, fr_box, walkable, warps, taken, cell_kinds, dest, stem, people=(), surfaces=None, seats=None, dropped=None):
    """O6, O7: ({"floor": {path, box}, "sides": {side: {path}}}, [{path, at, turn, scale}]) of a room that fits its model, written beside its pieces;
    (None, []) for a room that does not. Boxes and places are in FireRed's cells, edge to edge (cell x spans x..x+1). `taken`: parts the pieces are cut
    from. `walkable`: FireRed's open cells; `cell_kinds`: the kinds of its cells."""
    if not mdl.m.get("bones"):
        return None, []
    box = getattr(mdl, "inner", None) or room_box(mdl)
    if box[0][0] <= -1e8:
        return None, []
    outline, fits = own_room.outlines(box, fr_box, UNIT)      # (N3: no fit, no shell: the extras alone, each by its corner)
    lay = own_room.fit(box, fr_box, UNIT)[1] if fits else own_room.along_walls(box, fr_box, UNIT)      # (cause 3: the walls, not the floor)
    (mx0, mx1), (mz0, mz1) = box
    (fx0, fx1), (fz0, fz1) = fr_box
    middle = ((fx0 + fx1) / 2 * UNIT, FLOOR_Y, (fz0 + fz1) / 2 * UNIT)
    shell, extras = {"sides": {}}, []

    def written(tris, suffix, centre=middle):
        file = f"{stem}_{suffix}.glb"
        write_piece(mdl, texdir, tris, os.path.join(dest, file), centre)
        return "letsgo/rooms/" + file

    def to_cells(p):
        x, z = lay(p[0], p[2])
        return (x * UNIT, p[1], z * UNIT)
    bones = mdl.m["bones"]
    tops = thing_parts(mdl)
    extents = {i: mdl.extent([i]) for i in range(len(bones)) if mdl.extent([i])}
    floors = [i for i, _ in floor_parts_of(mdl)]
    flat = [i for i, e in ((k, extents.get(k)) for k in tops) if e and i not in floors and i not in taken and e[1][1] - e[1][0] <= 0.1 * UNIT and abs(e[1][0] - FLOOR_Y) <= FLOOR_REACH
            and mx0 - FLOOR_REACH <= (e[0][0] + e[0][1]) / 2 <= mx1 + FLOOR_REACH and mz0 - FLOOR_REACH <= (e[2][0] + e[2][1]) / 2 <= mz1 + FLOOR_REACH]
    for i in list(flat):      # a carpet over a way of FireRed's is left out: the game lays its own mat there
        (x0, x1), (z0, z1) = outline(extents[i][0], extents[i][2])
        if "carpet" in tokens(mdl.name(i)) and any(x0 < x + 1 and x1 > x and z0 < z + 1 and z1 > z for x, z in warps):
            flat.remove(i)
    if not fits and len(floors) > 1 and room_shell.shell_floor_allowed(name, cell_kinds):
        # N1: a floor of several fields: each but the largest (the picture FireRed's cells already wear) at true size from the door's axis.
        spread = lambda i: (extents[i][0][1] - extents[i][0][0]) * (extents[i][2][1] - extents[i][2][0])
        for i in sorted((i for i in floors if i in extents), key=spread)[:-1]:
            (ax0, ax1), (az0, az1) = own_room.from_door((extents[i][0], extents[i][2]), box, fr_box, warps, UNIT)
            if ax0 < fx0 - 0.25 or ax1 > fx1 + 0.25 or az0 < fz0 - 0.25 or az1 > fz1 + 0.25:
                continue          # it does not lie on FireRed's floor
            centre = ((extents[i][0][0] + extents[i][0][1]) / 2, FLOOR_Y, (extents[i][2][0] + extents[i][2][1]) / 2)
            extras.append({"path": written(mdl.triangles([i]), f"field_{len(extras)}", centre), "at": [round((ax0 + ax1) / 2, 3), round((az0 + az1) / 2, 3)],
                           "turn": 0, "scale": 1.0, "source": mdl.key + ":" + mdl.name(i)})
    if fits and floors and room_shell.shell_floor_allowed(name, cell_kinds):
        under = sorted(set(floors + flat))
        laid = laid_tris(mdl.triangles(under), to_cells)
        flat_tris = [tuple((cols[0][i][0] / UNIT, cols[0][i][2] / UNIT) for i in f[:3]) for _, f, cols, _ in laid]
        inside = [(x, z) for x, z in walkable if fx0 <= x < fx1 and fz0 <= z < fz1]
        bare = room_shell.bare_cells(flat_tris, inside)
        if len(bare) < len(inside):
            shell["floor"] = {"path": written(laid, "shell_floor"), "box": [[fx0, fz0], [fx1, fz1]]}
            if bare:
                shell["floor"]["bare"] = [list(c) for c in bare]
    if not shell.get("floor") and mdl.key.startswith(room_shell.COURT_MODELS) and room_shell.shell_floor_allowed(name, cell_kinds):
        # the court is the model's own (every level face at the floor's height, on whatever part), at true size from the door's axis
        walked = {(mi, tuple(f)) for mi, f, _, _ in level_faces(mdl, FLOOR_Y) if not see_through(mdl.m["materials"][mi], mdl, texdir)}
        (x0, _), (z0, _) = own_room.from_door(((0.0, 0.0), (0.0, 0.0)), box, fr_box, warps, UNIT)
        gate = [extents[i] for i, b in enumerate(bones) if i in extents and "gate" in mdl.name(i)]
        if gate and warps and fz1 - fz0 > (mz1 - mz0) / UNIT + 4:
            # FireRed's room runs on far past the court (Lance's, with its long hall in): the court goes under the way on, not under the middle of the ways
            way_x, way_z = min(warps, key=lambda w: w[1])
            x0 = way_x + 0.5 - (mx0 + mx1) / 2 / UNIT
            z0 = way_z - room_shell.COURT_WAY_IN - min(e[2][0] for e in gate) / UNIT
        laid = laid_tris([t for t in mdl.triangles([i for i, b in enumerate(bones) if b["parent"] < 0]) if (t[0], tuple(t[1])) in walked],
                         lambda p: ((x0 + p[0] / UNIT) * UNIT, p[1], (z0 + p[2] / UNIT) * UNIT))
        flat_tris = [tuple((cols[0][i][0] / UNIT, cols[0][i][2] / UNIT) for i in f[:3]) for _, f, cols, _ in laid]
        inside = [(x, z) for x, z in walkable if fx0 <= x < fx1 and fz0 <= z < fz1]
        bare = room_shell.bare_cells(flat_tris, inside)
        if len(bare) < len(inside):
            shell["floor"] = {"path": written(laid, "shell_floor"), "box": [[fx0, fz0], [fx1, fz1]]}
            if bare:
                shell["floor"]["bare"] = [list(c) for c in bare]
    spans = {}
    taken_under = set()      # review-1700 M5: what a taken part holds is drawn with its piece, never again in a side or beside it
    for i in taken:
        taken_under |= set(mdl.under(i))
    faces = wall_faces(mdl, texdir)
    _, top = room_shell.storey([f for f in faces if f.side and not f.thing], FLOOR_Y, UNIT)
    walls = {f.part for f in room_shell.along_the_side([f for f in faces if f.side and not f.thing], side_lengths(mdl))} if faces else set()
    on_wall, used = 0.5 * UNIT, set(floors + flat)
    edges = {"N": (2, mz0, fz0), "W": (0, mx0, fx0), "E": (0, mx1, fx1)}
    for side, (axis, edge, cell_edge) in edges.items():
        if not lay or not faces or top - FLOOR_Y <= 0 or not room_shell.straight_side(fr_box, side, lambda x, z: (x, z) in walkable):
            continue
        tris, mine, hung_here, of_part = [], set(), [], {}
        # the side stands at its own wall faces' plane, which may lie inside the floor part's edge
        edge = room_shell.plane([f for f in faces if f.part in walls], side, axis, edge)
        for i in sorted(set(tops) | walls):
            e = extents.get(i)
            if not e or i in taken_under or i in used and i not in walls:
                continue
            flat_on = room_shell.FLAT * UNIT
            fixed = e[axis][0] >= edge - flat_on and e[axis][1] <= edge + flat_on and e[1][0] < top
            if not (fixed or i in walls):
                continue
            kids = [c for c, b in enumerate(bones) if b.get("parent", -1) == i]
            for t in (mdl.triangles([i], drop=kids) if kids and i in walls else mdl.triangles([i])):
                p = [t[2][0][v] for v in t[1]]
                if abs(sum(q[axis] for q in p) / 3 - edge) <= on_wall and min(q[1] for q in p) < top:
                    tris.append(t)
                    of_part.setdefault(i, []).append(t)
                    mine.add(i)
                    words = material_words(mdl, i, tokens(mdl.name(i)))
                    if i not in walls and (room_shell.hangs(words) or words & set().union(*room_shell.STANDS_FOR.values())):
                        along = [q[2 - axis] for q in p]
                        hung_here.append((min(along), max(along), words))
        for i in tops:
            if i in taken_under or i in mine or i in walls:
                continue
            found = room_shell.flat_on_wall(mdl.triangles([i]), axis, edge + (0.5 * UNIT if side != "E" else -0.5 * UNIT), FLOOR_Y, top, UNIT)
            tris += found
            if found:
                of_part.setdefault(i, []).extend(found)
            for t in found:
                along = [t[2][0][v][2 - axis] for v in t[1]]
                hung_here.append((min(along), max(along), material_words(mdl, i, tokens(mdl.name(i)))))
        if not tris:
            continue
        rise = 2.8 * UNIT / (top - FLOOR_Y)      # the storey onto the game's wall height (rooms.rs WALL_HIGH)

        def move(p, axis=axis, edge=edge, cell_edge=cell_edge):
            x, z = lay(p[0], p[2])
            out = [x * UNIT, FLOOR_Y + (p[1] - FLOOR_Y) * rise, z * UNIT]
            out[axis] = cell_edge * UNIT + (p[axis] - edge)
            return tuple(out)

        def placed(i, got, axis=axis, move=move):
            """The part's triangles on FireRed's wall. Where the room does not fit, the walls and long bands run its length; what is shorter than half
            of it keeps its own size and takes its share along the wall."""
            along = 2 - axis
            model = ((mx0, mx1), None, (mz0, mz1))[along]
            e = extents.get(i)
            if fits or i in walls or not e or e[along][1] - e[along][0] > (model[1] - model[0]) / 2:
                return laid_tris(got, move)
            mid = (e[along][0] + e[along][1]) / 2
            shift = lay(mid, mid)[0 if along == 0 else 1] * UNIT - mid

            def carry(p):
                out = list(move(p))
                out[along] = p[along] + shift
                return tuple(out)
            return laid_tris(got, carry)
        def clear(got, side=side, cell_edge=cell_edge):
            """rooms-people: a thing of a side that reaches into the cell where FireRed's person stands goes back to that cell's edge (narrower), never the
            person: the Centers' shelf behind the receptionist, a bed under a man, a house's shelf through a woman."""
            axis, deep = (2, 1) if side == "N" else (0, 0)
            pts = [t[2][0][v] for t in got for v in t[1]]
            lo, hi = [min(q[k] for q in pts) / UNIT for k in range(3)], [max(q[k] for q in pts) / UNIT for k in range(3)]
            floor = FLOOR_Y / UNIT
            for who in people:
                off = cell_edge - 1 - who[deep] if side == "E" else who[deep] - cell_edge
                along = who[1 - deep]
                limit = who[deep] + (0.8 if side == "E" else 0.2)
                if not (0 <= off <= 1 and lo[2 - axis] < along + 0.8 and hi[2 - axis] > along + 0.2 and lo[1] < floor + 1.5 and hi[1] > floor + 0.2):
                    continue
                if (lo[axis] >= limit) if side == "E" else (hi[axis] <= limit):
                    continue
                keep = max if side == "E" else min

                def back(q, axis=axis, keep=keep, limit=limit):
                    out = list(q)
                    out[axis] = keep(q[axis], limit * UNIT)
                    return tuple(out)
                got = laid_tris(got, back)
                lo[axis], hi[axis] = (max(lo[axis], limit), hi[axis]) if side == "E" else (lo[axis], min(hi[axis], limit))
            return got
        tris = [t for i, got in of_part.items() for t in (clear(placed(i, got)) if got else [])]
        if side == "N":
            length, ways = fx1 - fx0, [(x - fx0, x + 1 - fx0) for x, z in warps if z == fz0]
        else:
            length, ways = fz1 - fz0, [(z - fz0, z + 1 - fz0) for x, z in warps if x == (fx0 if side == "W" else fx1 - 1)]
        if ways:
            whole, tris = tris, []
            for a, b in room_shell.beside_ways(length, ways):
                run = (((fx0 if side == "N" else fz0) + a) * UNIT, ((fx0 if side == "N" else fz0) + b) * UNIT)
                window = (run, (-1e9, 1e9)) if side == "N" else ((-1e9, 1e9), run)
                tris += clip_to_window(whole, window)[0]
        if tris:
            shell["sides"][side] = {"path": written(tris, f"shell_{side.lower()}")}
            used |= mine
            spans[side] = room_shell.joined_spans(hung_here, 0.05 * UNIT)      # only what a written side shows
    # O7: what FireRed has no cell for.
    walkable = own_room.reached(set(walkable), warps) | set(people)      # review-1700 M4: a person stands there: nothing is set on their cell
    pieces = {tuple(c) for p in plan if scoped(kinds.get(p["kind"], {}), name).get("class") != "wall" for c in p["cells"]}      # (a hung thing holds no floor)
    held = {"N": [], "W": [], "E": []}
    for p in plan:
        if scoped(kinds.get(p["kind"], {}), name).get("class") == "wall":
            for x, z in p["cells"]:
                if z <= fz0:
                    held["N"].append((x - fx0, x + 1 - fx0))
                elif x <= fx0:
                    held["W"].append((z - fz0, z + 1 - fz0))
                elif x >= fx1 - 1:
                    held["E"].append((z - fz0, z + 1 - fz0))
    if name.endswith("_Mart"):
        counter = {tuple(c) for p in plan if p["kind"] == "counter" for c in p["cells"]}
        used |= counter_things(mdl, tops, extents, taken_under, counter, walkable, pieces, fr_box, written, extras)
    stood, loose = set(), []      # D-1403: the cells the extras stand on; the parts that do not stand where Let's Go has them
    for i in tops:
        e = extents.get(i)
        if not e or i in used or i in taken_under or i in walls or e[1][0] >= FLOOR_Y + 2.8 * UNIT or e[1][1] <= FLOOR_Y:
            continue
        (x0, x1), (z0, z1) = outline(e[0], e[2])
        if x1 <= fx0 or x0 >= fx1 or z1 <= fz0 - 0.5 or z0 >= fz1:
            continue          # outside the room
        side = next((k for k, (axis, edge, _) in edges.items() if abs((e[axis][0] + e[axis][1]) / 2 - edge) <= on_wall and e[axis][1] - e[axis][0] <= 0.25 * UNIT), None)
        at = [(x0 + x1) / 2, (z0 + z1) / 2]
        if surfaces and not side and e[1][0] >= FLOOR_Y + 0.3 * UNIT and e[1][1] - e[1][0] <= 1.0 * UNIT:
            # what stands on a counter made by rule is drawn on that counter's top
            riding = own_room.on_surfaces(mdl.lumps(i), outline, surfaces)
            if riding:
                for (ax, az), high, tris in riding:
                    corners = [t[2][0][v] for t in tris for v in t[1]]
                    centre = ((min(q[0] for q in corners) + max(q[0] for q in corners)) / 2, e[1][0] - high * UNIT, (min(q[2] for q in corners) + max(q[2] for q in corners)) / 2)
                    extras.append({"path": written(tris, f"extra_{len(extras)}", centre), "at": [ax, az], "turn": 0, "scale": 1.0, "source": mdl.key + ":" + mdl.name(i)})
                continue
        if side and e[1][0] >= FLOOR_Y + 0.5 * UNIT:      # hung: slid onto wall no FireRed wall thing holds
            k, origin, length, width = (0, fx0, fx1 - fx0, x1 - x0) if side == "N" else (1, fz0, fz1 - fz0, z1 - z0)
            to = own_room.slide_onto(length, width, at[k] - origin, held[side])
            if to is None:
                continue
            at[k] = origin + to
            held[side].append((to - width / 2, to + width / 2))
        elif not own_room.stands_on_blocked(((x0, x1), (z0, z1)), lambda x, z: (x, z) not in walkable, pieces):
            loose.append((i, side))      # over a walked cell or a piece's: D-1403
            continue
        else:
            stood |= {(x, z) for x in range(int(x0 + 1e-6), int(x1 - 1e-6) + 1) for z in range(int(z0 + 1e-6), int(z1 - 1e-6) + 1)}
        centre = ((e[0][0] + e[0][1]) / 2, FLOOR_Y, (e[2][0] + e[2][1]) / 2)
        extras.append({"path": written(mdl.triangles([i]), f"extra_{len(extras)}", centre), "at": [round(at[0], 3), round(at[1], 3)], "turn": 0, "scale": 1.0,
                       "source": mdl.key + ":" + mdl.name(i)})
    heights = {}
    for kind in walked_things(mdl, loose, outline, fr_box, walkable, pieces | stood, seats or {}, written, extras, dropped, heights):
        shell.setdefault("taken", []).append(kind)
    if heights:
        shell["heights"] = heights
    # (where the posters hang, in FireRed's cells: FireRed's own wall thing there is not borrowed too)
    at_cell = lambda side, v: lay(v, v)[0 if side == "N" else 1]
    shell["hung"] = {side: [(round(at_cell(side, a), 2), round(at_cell(side, b), 2), words) for a, b, words in got] for side, got in spans.items()}
    if shell["sides"] and not shell.get("floor"):
        shell["box"] = [[fx0, fz0], [fx1, fz1]]      # review-1700 W1: sides with no floor still say where they stand, or the game draws none
    return (shell if shell.get("floor") or shell["sides"] or shell.get("taken") else None), extras


def seat_words(kind):
    """D-1403 (a): the words a thing of Let's Go's carries to stand for FireRed's seat, table or plant of `kind`; empty for every other kind."""
    for word, words in (("sofa", {"sofa"}), ("stool", {"chair", "stool"}), ("chair", {"chair", "stool"}), ("table", {"table"}), ("plant", {"plant", "flower"})):
        if word in kind:
            return words
    return set()


def pin_yields(source, room_model, kind, own_has, hand):
    """Rule 4 (design/ROOMS-WHOLE-1222): why a released room's pin of `kind` is let go, or None. A hand row is a ruling and stays. A house's staircase
    pinned on an escalator's cell is the wrong thing (FireRed draws an escalator there): the maker makes it. The room's own thing wins over a pin that
    names another building's."""
    key, _, part = source.partition(":")
    if hand:
        return None
    if kind.startswith("escalator") and part.startswith("stairs"):
        return "a staircase is no escalator"
    if kind == "town map" and "map" not in tokens(part.split("#")[0]):
        return "a picture is no town map (D-1411)"
    if own_has and key != room_model:
        return "the room has its own, and the pin is another building's"
    return None


CENTER_LAMP_MODEL = "t002pc01/t002pc01_00"      # the Viridian Center: its ball lamps stand at its counter's ends


def counter_ends(fill, extras):
    """A Pokemon Center's counter curves away from the cells at its two ends, where Let's Go stands a ball lamp: no copy of the counter's bar is laid
    there (it stood as a flat flap). (the fill without the counter's cells, those cells that no thing stands on yet)."""
    ends = [tuple(f["at"]) for f in fill if f["kind"] == "counter"]
    stood = {(int(e["at"][0]), int(e["at"][1])) for e in extras}
    return [f for f in fill if f["kind"] != "counter"], [c for c in ends if c not in stood]


def center_lamps(mdl, cells, romfs, work, dest, stem, first):
    """[extra] of the Viridian Center's ball lamp (one lamp of its `lamp01_com_pc` part) on each of `cells`, written for this room."""
    parts = [i for i in thing_parts(mdl) if any("lamp01_com_pc" in mdl.m["materials"][t[0]].get("name", "") for t in mdl.triangles([i]))]
    lumps = []
    for i in parts:
        mine = []
        for _, tris in mdl.lumps(i):
            pts = [t[2][0][v] for t in tris for v in t[1]]
            mine.append(((min(q[0] for q in pts), max(q[0] for q in pts), min(q[2] for q in pts), max(q[2] for q in pts)), (min(q[1] for q in pts), max(q[1] for q in pts)), list(tris)))
        lumps += own_room.hanging_together(mine, UNIT)
    things = own_room.things_apart(lumps, UNIT)
    if not things:
        return []
    one = max(things, key=lambda t: len(t["tris"]))
    x0, x1, z0, z1 = one["box"]
    file = f"{stem}_lamp.glb"
    write_piece(mdl, textures_for(romfs, mdl.folder, work), one["tris"], os.path.join(dest, file), ((x0 + x1) / 2, FLOOR_Y, (z0 + z1) / 2))
    return [{"path": "letsgo/rooms/" + file, "at": [x + 0.5, z + 0.5], "turn": 0, "scale": 1.0, "source": mdl.key + ":lamp01_com_pc"} for x, z in cells]


def whole_count(mdl, bone, tris):
    """[triangles of the whole thing of `bone` (Model.whole_of) that `tris` hold, triangles of the whole thing]: rooms.json carries it for the made-folder check."""
    key = lambda t: (id(t[2]), tuple(t[1]))
    whole = {key(t) for t in mdl.triangles([mdl.whole_of(bone)])}
    return [len(whole & {key(t) for t in tris}), len(whole)]


def seats_offered(plan, pieces, own_key, frozen, building):
    """D-1403 (a): {kind: [run cells]} of FireRed's seats, tables and plants the room's own model may give. A released room keeps what shipped, except
    what did not ship (a seat on a walked cell) and, in a Pokemon Center, its seats and table: one rule for every Center, Let's Go's own where its
    Center has them."""
    return {k: [p["cells"] for p in plan if p["kind"] == k] for k, v in pieces.items()
            if seat_words(k) and (not frozen or k.startswith(WALKED) or building == "center") and not str(v.get("source", "")).startswith(own_key + ":")}


def counter_load(mdl, tops, extents, taken=()):
    """What a Mart's counter rule lays, of the parts `tops` not in `taken`: (hosts: Let's Go's counter and glass cases; riders: the things on the
    counter's height within their bounds; stands: what stands on the floor inside them; on_them: what stands on those)."""
    hosts = [i for i, e in extents.items() if i in tops and tokens(mdl.name(i)) & {"counter", "showcase"} and e[1][0] <= FLOOR_Y + 0.1 * UNIT and e[1][1] <= FLOOR_Y + 0.75 * UNIT]
    if not hosts:
        return [], [], [], []
    lx0, lx1 = min(extents[i][0][0] for i in hosts), max(extents[i][0][1] for i in hosts)
    lz0, lz1 = min(extents[i][2][0] for i in hosts), max(extents[i][2][1] for i in hosts)
    middle = lambda e: ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
    within = lambda p, x0, x1, z0, z1: x0 <= p[0] <= x1 and z0 <= p[1] <= z1
    free = [i for i, e in extents.items() if i in tops and i not in taken and i not in hosts and within(middle(e), lx0, lx1, lz0, lz1)]
    riders = [i for i in free if FLOOR_Y + 0.55 * UNIT <= extents[i][1][0] <= FLOOR_Y + 0.8 * UNIT]
    stands = [i for i in free if extents[i][1][0] <= FLOOR_Y + 0.1 * UNIT and extents[i][1][1] - extents[i][1][0] > 0.3 * UNIT]
    on_them = [i for i in free if i not in riders and i not in stands and extents[i][1][0] > FLOOR_Y + 0.55 * UNIT
               and any(within(middle(extents[i]), *extents[s][0], *extents[s][2]) for s in stands)]
    return hosts, riders, stands, on_them


def counter_things(mdl, tops, extents, taken, counter, walkable, pieces, fr_box, written, extras):
    """The Mart's till, the counter's standing signs and the clerk's back desk (owner's photo, 12-22): laid by LET'S GO'S COUNTER, not by the room's box.
    A thing on the counter keeps its place along it and goes to the nearest of FireRed's counter cells; what stands inside the counter's L goes, with
    what stands on it, to blocked free cells behind FireRed's counter. Returns the parts laid."""
    hosts, riders, stands, on_them = counter_load(mdl, tops, extents, taken)
    if not hosts or not counter:
        return set()
    lx0, lx1 = min(extents[i][0][0] for i in hosts), max(extents[i][0][1] for i in hosts)
    lz0, lz1 = min(extents[i][2][0] for i in hosts), max(extents[i][2][1] for i in hosts)
    cx0, cx1 = min(x for x, _ in counter), max(x for x, _ in counter) + 1
    cz0, cz1 = min(z for _, z in counter), max(z for _, z in counter) + 1
    lay = lambda x, z: (cx0 + (x - lx0) / (lx1 - lx0) * (cx1 - cx0), cz0 + (z - lz0) / (lz1 - lz0) * (cz1 - cz0))
    middle = lambda e: ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
    within = lambda p, e: e[0][0] <= p[0] <= e[0][1] and e[2][0] <= p[1] <= e[2][1]

    def groups(parts, near):
        lumps = []
        for i in parts:
            for _, tris in (mdl.lumps(i) if hasattr(mdl, "lumps") else [(None, mdl.triangles([i]))]):
                pts = [t[2][0][v] for t in tris for v in t[1]]
                if pts:
                    box = (min(q[0] for q in pts), max(q[0] for q in pts), min(q[2] for q in pts), max(q[2] for q in pts))
                    lumps.append((box, (0, UNIT), [(i, t) for t in tris]))      # (one height for all: a till's flat keys are no rug of their own)
        return own_room.things_apart(lumps, near)

    def put(t, at, scale=1.0):
        x0, x1, z0, z1 = t["box"]
        tris = [tri for _, tri in t["tris"]]
        extras.append({"path": written(tris, f"extra_{len(extras)}", ((x0 + x1) / 2, FLOOR_Y, (z0 + z1) / 2)), "at": [round(at[0], 3), round(at[1], 3)],
                       "turn": 0, "scale": round(scale, 3), "source": mdl.key + ":" + "+".join(mdl.name(i) for i in sorted({i for i, _ in t["tris"]}))})

    on_top = set()
    for t in groups(riders, 0):      # (by lump, and only what touches: the two cash trays are one part over both arms)
        x0, x1, z0, z1 = t["box"]
        if not any(within(((x0 + x1) / 2, (z0 + z1) / 2), extents[h]) for h in hosts):
            continue
        on_top |= {i for i, _ in t["tris"]}
        px, pz = lay((x0 + x1) / 2, (z0 + z1) / 2)
        x, z = min(counter, key=lambda c: (c[0] + 0.5 - px) ** 2 + (c[1] + 0.5 - pz) ** 2)
        inside = lambda v, low, half: low + 0.5 if half >= 0.5 else min(max(v, low + half), low + 1 - half)
        put(t, (inside(px, x, (x1 - x0) / UNIT / 2), inside(pz, z, (z1 - z0) / UNIT / 2)))
    on_them = [i for i in on_them if i not in on_top]
    (fx0, fx1), (fz0, fz1) = fr_box
    open_ = {(x, z) for x in range(cx0, cx1) for z in range(int(fz0), cz1 - 1) if (x, z) not in walkable and (x, z) not in pieces and (x, z) not in counter}
    for t in groups(stands + on_them, UNIT):
        x0, x1, z0, z1 = t["box"]
        px, pz = lay((x0 + x1) / 2, (z0 + z1) / 2)
        wide, deep = (x1 - x0) / UNIT, (z1 - z0) / UNIT
        for n in range(max(1, round(wide)), 0, -1):
            runs = [(x, z) for x, z in open_ if all((x + k, z) in open_ for k in range(n))]
            if runs:
                x, z = min(runs, key=lambda c: ((c[0] + n / 2 - px) ** 2 + (c[1] + 0.5 - pz) ** 2, c[1], c[0]))
                scale = min(1.0, n / wide)
                put(t, (x + n / 2, z + min(deep * scale, 1.0) / 2), scale)      # against the back of its cell
                open_ -= {(x + k, z) for k in range(n)}
                break
    return on_top | set(stands + on_them)


def walked_things(mdl, loose, outline, fr_box, walkable, held, seats, written, extras, dropped, heights=None):
    """D-1403: Let's Go's things that do not stand where it has them (`loose`: [(part, side)]): (a) where FireRed has a seat, table or plant on or beside,
    Let's Go's own is taken for it (`seats` {kind: [run cells]}); (b) another slides to the nearest blocked, empty cells within one; (c) a flat or hung one
    lies where it is; (d) what fits none of these is not drawn and is named in `dropped`. Adds to `extras`; returns the kinds (a) drew, and fills
    `heights` {kind: how high one sits on the thing taken}."""
    (fx0, fx1), (fz0, fz1) = fr_box
    lumps = []
    for i, side in loose:
        parts = mdl.lumps(i) if hasattr(mdl, "lumps") else [(None, mdl.triangles([i]))]
        mine = []
        for _, tris in parts:
            pts = [t[2][0][v] for t in tris for v in t[1]]
            if pts:
                box = (min(q[0] for q in pts), max(q[0] for q in pts), min(q[2] for q in pts), max(q[2] for q in pts))
                mine.append((box, (min(q[1] for q in pts), max(q[1] for q in pts)), [(i, side, t) for t in tris]))
        lumps += own_room.belonging(mine, UNIT)
    def thing(t, apart=False):
        x0, x1, z0, z1 = t["box"]
        parts = sorted({i for i, _, _ in t["tris"]})
        (a, b), (c, d) = outline((x0, x1), (z0, z1))
        return dict(t, box=((a, b), (c, d)), model=t["box"], parts=parts, apart=apart, words=set().union(*(material_words(mdl, i, tokens(mdl.name(i))) for i in parts)))
    things = [thing(t) for t in own_room.things_apart(lumps, UNIT)]

    def put(t, at, scale=1.0):
        x0, x1, z0, z1 = t["model"]
        tris = [tri for _, _, tri in t["tris"]]
        extras.append({"path": written(tris, f"extra_{len(extras)}", ((x0 + x1) / 2, FLOOR_Y, (z0 + z1) / 2)), "at": [round(at[0], 3), round(at[1], 3)],
                       "turn": 0, "scale": round(scale, 3), "source": mdl.key + ":" + "+".join(mdl.name(i) for i in t["parts"])})
    used, drawn, placed = set(), [], []
    def shrunk(t, cells):      # the share its width or length keeps in the run
        (a, b), (c, d) = t["box"]
        wide, long = (max(v) - min(v) + 1 for v in zip(*cells))
        return min(1.0, wide / max(b - a, 1e-6), long / max(d - c, 1e-6))
    for kind, runs in sorted(seats.items()):
        wide = max(max(v) - min(v) + 1 for cells in runs for v in zip(*cells))
        small = min(runs, key=len)
        # none of FireRed's: what stands in the air, a heap of the room's things, and a lump that would have to shrink below half (the Centers' walls, drawn as specks)
        fits = lambda t: (not own_room.off_floor(kind, (t["y"][0] - FLOOR_Y) / UNIT)
                          and max(t["box"][0][1] - t["box"][0][0], t["box"][1][1] - t["box"][1][0]) <= 2 * wide + 0.5
                          and shrunk(t, small) >= 0.5)
        got = own_room.takes(runs, [t if n not in used and fits(t) else dict(t, words=set()) for n, t in enumerate(things)], seat_words(kind))
        if got is None:
            continue
        for cells, n in zip(runs, got):
            # (never over a walked cell: shrunk into its run)
            (a, b), (c, d) = things[n]["box"]
            wide, long = (max(v) - min(v) + 1 for v in zip(*cells))
            scale = min(1.0, wide / max(b - a, 1e-6), long / max(d - c, 1e-6))
            whole, also = own_room.with_flats(things, n, UNIT, used)
            used.update(also)
            put(whole, (sum(c for c, _ in cells) / len(cells) + 0.5, sum(r for _, r in cells) / len(cells) + 0.5), scale)
            if heights is not None and kind not in heights:
                high = piece_tops.stand([tuple((p[0] / UNIT, (p[1] - FLOOR_Y) / UNIT, p[2] / UNIT) for p in (t[2][0][v] for v in t[1])) for _, _, t in things[n]["tris"]])
                if high is not None:
                    heights[kind] = round(high * scale, 3)
        used |= set(got)
        drawn.append(kind)
    bodies = []
    blocked = lambda x, z: (x, z) not in walkable and fx0 <= x < fx1 and fz0 <= z < fz1
    for n, t in enumerate(things):
        if n in used:
            continue
        (x0, x1), (z0, z1) = t["box"]
        at = ((x0 + x1) / 2, (z0 + z1) / 2)
        high = t["y"][1] - t["y"][0]
        thin = min(x1 - x0, z1 - z0) <= 0.25 and any(side for _, side, _ in t["tris"])
        # (c) hung: thin, upright, off the floor, with no floor behind it: its box reaching over the cell before the wall does not make it stand there
        deep = 0 if x1 - x0 <= z1 - z0 else 1
        behind = [tuple(math.floor(at[k] + (side * 0.5 if k == deep else 0)) for k in (0, 1)) for side in (-1, 1)]
        hung = (min(x1 - x0, z1 - z0) <= 0.25 and high >= 0.3 * UNIT and t["y"][0] >= FLOOR_Y + 0.4 * UNIT and any(c not in walkable for c in behind))
        # rooms-sheets: ONE rule for a flat top in the air. It rides with the body under it (by outline and height, also over blocked cells) and is not drawn
        # where that body is not. With no body under it, one over walked floor (a counter's top, its glass) goes with what is by it, or is not drawn.
        flat = high <= own_room.FLAT_HIGH * UNIT
        if flat and FLOOR_Y + own_room.FLAT_HIGH * UNIT < t["y"][0] < FLOOR_Y + 1.8 * UNIT:
            under = own_room.under_a_sheet(t["model"], t["y"][0], bodies)
            if under is not None:
                if under[0] is None:
                    if dropped is not None:
                        dropped.append(mdl.key + ":" + "+".join(mdl.name(i) for i in t["parts"]))
                else:
                    put(t, (at[0] + under[0][0], at[1] + under[0][1]))
                continue
        floating = (flat and not thin and t["y"][0] > FLOOR_Y + own_room.FLAT_HIGH * UNIT
                    and any(x0 < cx + 0.5 < x1 and z0 < cz + 0.5 < z1 and not blocked(cx, cz) for cx in range(int(x0), int(x1) + 1) for cz in range(int(z0), int(z1) + 1)
                            if fx0 <= cx < fx1 and fz0 <= cz < fz1))
        if (flat or thin or hung) and not floating:
            put(t, at)
            continue
        # (R15: a thing that stands on the floor goes to the nearest blocked cell of its desk or wall, however many cells that is; one in the air does not)
        shift = None if floating else own_room.slide_to_blocked(t["box"], blocked, held)
        if shift is None and t["y"][0] <= FLOOR_Y + own_room.FLAT_HIGH * UNIT:
            # (no empty one: on its own desk's or wall's cell, beside what stands there)
            shift = own_room.slide_to_blocked(t["box"], blocked, held, reach=4) or own_room.slide_to_blocked(t["box"], blocked, set(), reach=4)
        if shift is None and not t["apart"] and len(t["parts"]) > 1:
            # (a heap of several parts that no cell takes: each part's own things are placed by themselves, never all left out together)
            of_it = {id(x) for x in t["tris"]}
            own = [thing(u, apart=True) for i in t["parts"] for u in own_room.things_apart([l for l in lumps if l[2][0][0] == i and id(l[2][0]) in of_it], UNIT)]
            things += sorted(own, key=lambda u: u["y"][0])      # what stands first, so that what is on or by it goes with it
            continue
        if shift is None and t["y"][0] > FLOOR_Y + own_room.FLAT_HIGH * UNIT:
            # (in the air: it goes where the thing under or beside it went, where that leaves it on blocked cells)
            (mx0, mx1, mz0, mz1) = t["model"]
            near = UNIT / 4
            shift = next((d for (a, b, c, e), d in placed if a < mx1 + near and mx0 < b + near and c < mz1 + near and mz0 < e + near
                          and own_room.stands_on_blocked(((x0 + d[0], x1 + d[0]), (z0 + d[1], z1 + d[1])), blocked, set())), None)
        bodies.append((t["model"], t["y"][0], shift))
        if shift is None:
            if dropped is not None:
                dropped.append(mdl.key + ":" + "+".join(mdl.name(i) for i in t["parts"]))
            continue
        put(t, (at[0] + shift[0], at[1] + shift[1]))
        placed.append((t["model"], shift))
        held = held | {(x, z) for x in range(int(x0 + shift[0] + 1e-6), int(x1 + shift[0] - 1e-6) + 1) for z in range(int(z0 + shift[1] + 1e-6), int(z1 + shift[1] - 1e-6) + 1)}
    return drawn


def shut_door(mdl, texdir, dest, stem):
    """rooms-shut-doors: one door of the room's own shutter (Silph Co.'s CARD KEY doors: a sheet between two posts), for the game to stand where a script
    shuts a doorway: {"path", "along": the file's long floor axis, "width" along it, in cells}; None for a model with no shutter."""
    lumps = []
    for i, bone in enumerate(mdl.m["bones"]):
        if bone["name"].startswith("shutter_"):
            lumps += [lt for _, lt in (mdl.lumps(i) if hasattr(mdl, "lumps") else [(None, mdl.triangles([i]))])]
    boxes = []
    for tris in lumps:
        pts = [t[2][0][v] for t in tris for v in t[1]]
        boxes.append(([min(q[k] for q in pts) for k in range(3)], [max(q[k] for q in pts) for k in range(3)]))
    sheets = [(lo, hi, k) for k, (lo, hi) in enumerate(boxes) if min(hi[0] - lo[0], hi[2] - lo[2]) <= 0.02 * UNIT and max(hi[0] - lo[0], hi[2] - lo[2]) >= 0.4 * UNIT]
    if not sheets:
        return None
    lo, hi, _ = min(sheets, key=lambda s: (s[0][2], s[0][0]))
    near = 0.3 * UNIT
    door = [k for k, (a, b) in enumerate(boxes) if all(a[j] <= hi[j] + near and lo[j] <= b[j] + near for j in (0, 2))]
    a = [min(boxes[k][0][j] for k in door) for j in range(3)]
    b = [max(boxes[k][1][j] for k in door) for j in range(3)]
    file = f"{stem}_shut.glb"
    write_piece(mdl, texdir, [t for k in door for t in lumps[k]], os.path.join(dest, file), ((a[0] + b[0]) / 2, FLOOR_Y, (a[2] + b[2]) / 2))
    along = "x" if b[0] - a[0] >= b[2] - a[2] else "z"
    return {"path": "letsgo/rooms/" + file, "along": along, "width": round(max(b[0] - a[0], b[2] - a[2]) / UNIT, 3)}


def make_rooms(run, rooms, log=print, announce=None):
    """The rooms of `rooms` (rows of rooms.json), made one after another by this process. Returns what they add to the manifest and its
    report: dict(rooms={name: entry}, scaled, walls, left, unbound, copies=[(source, destination) of the pictures to copy])."""
    romfs, proto, rooms_data, plans, pinned, table, world = run.romfs, run.proto, run.rooms_data, run.plans, run.pinned, run.table, run.world
    work, dest, folders, cache = run.work, run.dest, run.folders, run.cache

    def frozen(room_name):
        """The ONE place that decides a room is frozen: it is in the pinned file. Every rule that must not change a shipped
        room asks this."""
        return room_name in pinned

    def model(key):
        if key not in cache:
            cache[key] = Model(romfs, key)
        return cache[key]

    model.may_hold = lambda key, words: may_hold(romfs, key, words, ())

    def models_of(folder):
        base = os.path.join(romfs, "bin", "field", "model", folder)
        return [folder + "/" + f[:-len(".gfbmdl")] for f in sorted(os.listdir(base)) if f.endswith(".gfbmdl")]

    manifest = {"rooms": {}}
    cache_quay = {}
    scaled = []
    alts_of = {}   # furn-never-left-out: (room, kind) -> {run: the piece that fits that run}
    unbound = {}   # (room, kind) -> the whole-piece scale of a piece that fits nowhere within the bound (RC-19)
    thawed = set()  # (room, kind) of a released room's pin let go because its part was squeezed under the bound (D-505)
    whole = {}
    walls = []
    left = []
    copies = []
    for room in rooms:
        name = room["map"]
        if ONLY and name not in ONLY:
            continue
        # A room is made from models read for it alone. A model kept from an earlier room carried what that room worked out (the
        # objects it split or joined, numbered by how many there were; the parts it narrowed; its candidates), so a room's pieces
        # depended on which rooms its process made before: the Safari Zone Office took one table made alone and another after
        # other rooms (rooms-pool-memory-each). Its memory is let go with it.
        while WAY_NOTES:
            log(WAY_NOTES.pop(0))
        cache.clear()
        clock = RoomClock()
        clock.step("the model, its floor and walls")
        ROOM[0] = name
        if announce:
            announce(name)
        if room.get("scene"):
            fr = world.get(name)
            if fr is None:
                log(f"rooms: {name}: not in the game's world import; not built")
                continue
            manifest["rooms"][name] = scene_room(romfs, room, fr, dest, work, log, plan=plans.get(name), table=table, corrections=rooms_data["corrections"], kinds=table["kinds"], proto=proto)
            continue
        if room.get("status"):
            log(f"rooms: {name}: not built (status): {room['status']}")
            continue
        fr = world.get(name)
        if fr is None:
            log(f"rooms: {name}: not in the game's world import; not built")
            continue
        kinds, missing = room_kinds(fr, table, rooms_data["corrections"])
        if name not in plans:
            raise ValueError(f"rooms: {name}: no plan in room-plans.json (rooms.rs plans_json lays every room of rooms.json)")
        stairs_kinds_from_plan(kinds, room_kinds.groups, room_kinds.with_tops, plans[name])
        kinds_from_plan(kinds, room_kinds.groups, room_kinds.with_tops, plans[name])
        # RC-11n: each kind's cells as the game lays them (rooms.rs plans_json): width and depth in the frame of the
        # side the piece faces, the largest piece of the kind; and a cut group's whole box.
        laid = plans[name]
        # RC-19: every piece of a kind is squeezed within the bound, not only the largest: the size of each, in its own side's frame.
        wants_of = {}
        for p in laid:
            if not p.get("group"):
                wants_of.setdefault(p["kind"], []).append((p["size"][0], p["size"][1]))
        for kind in list(kinds):
            mine = [p for p in laid if p["kind"] == kind]
            if mine:
                big = max(mine, key=lambda p: p["size"][0] * p["size"][1])
                kinds[kind] = (big["size"][0], big["size"][1], kinds[kind][2])
        boxes = {p["kind"]: (p["group"], p["side"]) for p in laid if p.get("group")}
        # The side each kind's largest piece faces, as the plan lays it (written to the manifest for the test).
        # The same piece as the size above (the first of equal areas): its side, size and the squeeze counted on it are
        # one frame (Route 22's plants lie two ways at one area; the last of them had its own side with the first's size).
        sides, want_of = {}, {}
        for p in laid:
            if p["kind"] not in sides or p["size"][0] * p["size"][1] > want_of[p["kind"]][0] * want_of[p["kind"]][1]:
                sides[p["kind"]] = p["side"]
                want_of[p["kind"]] = (p["size"][0], p["size"][1])
        if missing:
            log(f"rooms: {name}: not built, fixtures with no named kind: {missing}")
            continue
        own = model(room["letsgo"])
        texdir = textures_for(romfs, own.folder, work)
        SKIN[0] = room_skins(own, texdir) if own.m.get("bones") else None      # rule 1: what this room's made pieces wear
        if own.m.get("bones"):
            fit_box(own, texdir)
        entry = {"letsgo": room["letsgo"], "pieces": {}}
        # RC-2: the room's own floor (its floor part's picture) and wall (by shape, wall_texture).
        walked = own_room.floor_part(own, floor_parts_of(own))      # O1: the floor one walks; none at that level: the level faces' picture
        bone = walked
        # (a ground only counts where it lies at or above the floor part's top: a lawn seen below the floor is not stood on)
        ftop = own.extent([bone])[1][1] if bone is not None else FLOOR_Y
        t, cells = ground_texture(own, texdir, ftop - 1.0)
        if not t:
            t, cells = base_texture(own, texdir, bone, level=True) if bone is not None else floor_texture(own, texdir, FLOOR_Y if own.key.startswith(room_shell.COURT_MODELS) else None)
        if t:
            cells = repeat_by_size(os.path.join(texdir, t + ".png"), cells)
            file = f"{own.folder}_{t}.png"
            copies.append((os.path.join(texdir, t + ".png"), os.path.join(dest, file)))
            how = own.name(bone) if bone is not None else "level faces at the floor's height"
            entry["floor"] = {"texture": "letsgo/rooms/" + file, "cells": cells, "source": f"{room['letsgo']}:{how}"}
            if tint_of(own, t):
                entry["floor"]["tint"] = tint_of(own, t)
        else:
            log(f"rooms: {name}: no floor picture (no floor part, no level faces)")
        t, cells, share = wall_texture(own, texdir)
        named = own.surface("wall")
        before = base_texture(own, texdir, named)[0] if named is not None else None
        if t:
            area, span, _, _ = wall_measure(own, texdir)
            lighter = wall_by_colour(area, t, texdir, fr_wall_tone(proto, world.get(name), plans.get(name, [])), named=before)
            if lighter != t and wall_rows(own, texdir, lighter):      # (a picture with no measured rows cannot be laid)
                log(f"rooms: {name}: wall picture {lighter}, not {t}: far darker than FireRed's own wall (walls-as-plain-dark-blocks)")
                t, cells = lighter, cells_per_repeat(span, lighter) if lighter in span else base_texture(own, texdir, named)[1]
                share = round(area.get(lighter, 0.0) / sum(area.values()), 2)
        if t:
            file = f"{own.folder}_{t}.png"
            copies.append((os.path.join(texdir, t + ".png"), os.path.join(dest, file), "wall"))      # vermilion-gym-machines: copied by plain_wall
            entry["wall"] = {"texture": "letsgo/rooms/" + file, "cells": cells, "source": f"{room['letsgo']}: upright faces at its bounds, {share:.0%} {t}"}
            if wall_tinted(rooms_data, name, tint_of(own, t)):
                entry["wall"]["tint"] = wall_tinted(rooms_data, name, tint_of(own, t))
            entry["wall"]["rows"] = wall_rows_of(name, own, texdir, t)
            for side, (picture, along, up) in side_walls(own, texdir, t).items():
                other = f"{own.folder}_{picture}.png"
                copies.append((os.path.join(texdir, picture + ".png"), os.path.join(dest, other), "wall"))
                entry["wall"].setdefault("sides", {})[side] = {"texture": "letsgo/rooms/" + other, "cells": along, "rows": up}
            if is_sheet(cells):
                entry["wall"]["once"] = True
            # O2: the wall's bands (a wainscot, a cornice), in every room.
            bands = wall_trim(own, texdir)
            if bands:
                entry["wall"]["trim"] = []
                for trim in bands:
                    file = f"{own.folder}_{trim['texture']}.png"
                    from PIL import Image
                    with Image.open(os.path.join(texdir, trim["texture"] + ".png")) as im:
                        shown = shown_rows(trim_faces(own, texdir, trim["texture"]), im.height)
                    mended = f"{own.folder}_{trim['texture']}_shown_{room['letsgo'].replace('/', '_')}.png"
                    if paint_unshown(os.path.join(texdir, trim["texture"] + ".png"), os.path.join(dest, mended), shown):      # lorelei-glass-walls: a sheet's other parts
                        log(f"rooms: {name}: wall trim {file}: {shown.count(False)} of {len(shown)} rows no wall of the room shows are painted out")
                        file = mended
                    else:
                        copies.append((os.path.join(texdir, trim["texture"] + ".png"), os.path.join(dest, file)))
                    entry["wall"]["trim"].append({**trim, "texture": "letsgo/rooms/" + file})
                    log(f"rooms: {name}: wall trim {file} {trim['share']:.0%}, band {trim['band']}")
            if not frozen(name):
                foot = skirting_band(fr_skirting(proto, world.get(name), plans.get(name, [])), texdir, dest, copies)
                skirted = with_skirting(entry["wall"].get("trim"), foot)
                if skirted:
                    entry["wall"]["trim"] = skirted
            walls.append((name, t, before))
        else:
            log(f"rooms: {name}: the model has no upright faces at its bounds: no wall picture (stop and ask)")
        lift = room.get("rule") == "lift" and not frozen(name) and name in world
        if lift:
            lift_surfaces(entry, proto, world[name], plans.get(name, []), texdir, dest, copies)
        # room-wall-corner-posts (D-1008): the room's own pillars, where its model stands them (never in a room released as built, RC-24).
        pillars = [] if frozen(name) else pillar_records(own)
        if pillars:
            entry["pillars"] = pillars
            log(f"rooms: {name}: {len(pillars)} pillar part(s) of the model: {[p['at'] for p in pillars]}")
        # stills10-cerulean-gym-no-pool: the room's own water, for the cells FireRed has as water (RC-27, Misty's pool): the game lays it on the
        # pool's surface in place of the field's water colour.
        t, cells = water_texture(own, texdir)
        if t:
            cells = repeat_by_size(os.path.join(texdir, t + ".png"), cells)
            file = f"{own.folder}_{t}.png"
            copies.append((os.path.join(texdir, t + ".png"), os.path.join(dest, file)))
            entry["water"] = water_entry(own, "letsgo/rooms/" + file, cells, f"{room['letsgo']}:{own.name(own.surface('water'))}")
        # FireRed's spin and stop tiles are the room's own panels (a material named by the kind table), when it has them.
        for pkind in ("spin arrow", "stop pad"):
            word = table["kinds"][pkind].get("panel")
            for mat in own.m["materials"]:
                if word and mat["name"].startswith(word):
                    sh, _ = gf2glb.choose(mat["shader"] or "", mat, own.m, 1.0, 0.0)
                    tx = gf2glb.tex_name(own.m, mat, sh) if sh else None
                    if tx and os.path.exists(os.path.join(texdir, tx + ".png")):
                        file = f"{own.folder}_{tx}.png"
                        copies.append((os.path.join(texdir, tx + ".png"), os.path.join(dest, file)))
                        entry.setdefault("panels", {})[pkind] = "letsgo/rooms/" + file
                        break
        stem = re.sub(r"[^a-z0-9]+", "_", name.lower())
        # museum-cases: the words of the room's other kinds (not the showcase's own): a part they name is a piece of its own, never what a case holds.
        own.claimed_words = frozenset(w for k in kinds if "showcase" not in table["kinds"][k].get("letsgo", ()) for w in table["kinds"][k].get("letsgo", ()))
        chosen = {}
        cuts = {}   # D-1104: kind -> the record of its own flight cut to the plan's cells (cut_to_cells), written with its piece
        fitted = {}   # BUG-cf3f1557: kind -> the runs (width, depth) its own building's part on a base is fitted to (fitted_piece), one file each
        kept = {}   # #1104: kind -> the record of a listed stairs kind the rule found no flight for, whose line's own pick is kept (`line_kept`)
        made_here = {}
        made_by_how = {}      # furn-made-by-rule: kind -> the maker its name gives, for a kind found nowhere
        along = set()     # furn-never-left-out (B step 2): (room, kind, part) laid as whole pieces along its longer runs, though its kind does not `repeat`
        flights = set()   # furn-made-by-rule: the stairs kinds made as a flight (borrowed-furn-b's stairs_up_piece)
        left_why = None
        # O3, O4: in a room that fits its model, each run of a kind takes its own thing from that model.
        # (the walked cells and the standing furniture's; a thing hung in the wall row is no part of the floor)
        walked = set(room_kinds.walkable) | {tuple(c) for p in plans[name] for c in p["cells"] if table["kinds"].get(p["kind"], {}).get("class") in ("piece", "cushion")}
        floor_cells = floor_cells_of(room_kinds.walkable, walked - set(room_kinds.walkable))
        fr_box = ((min(x for x, _ in floor_cells), max(x for x, _ in floor_cells) + 1), (min(z for _, z in floor_cells), max(z for _, z in floor_cells) + 1)) if walked else None
        twins_of = own_picks(own, plans[name], table["kinds"], fr_box, name) if fr_box and own_room_named(name) else {}
        for kind, want in sorted(kinds.items()):
            clock.step("find " + kind)
            TAKEN_BASES[0] = frozenset() if frozen(name) else taken_bases(chosen)      # (a released room keeps what it shipped)
            TIDY[0] = table["kinds"][kind]["class"] == "piece" and not (kind.endswith(" up") or kind.endswith(" down") or kind == "stairs")
            TRIM[0] = kind == "counter"
            info = scoped(table["kinds"][kind], name)
            if info["class"] == "structure" and kind not in ("stairs", "stairs up", "stairs down", "escalator up", "escalator down"):
                continue
            if info.get("made") in MADE_KINDS:
                made_here[kind] = want
                continue
            if info.get("none"):
                # D-1288: Let's Go has no such thing (the Centers' first-aid box): nothing is drawn on its cell, the counter under it stays.
                log(f"rooms: {name}: {kind}: Let's Go has no piece of its own for it (D-1288): nothing is drawn")
                continue
            if made_how(rooms_data, name, kind):
                # kp-room-furniture (12-21, owner 16:15: nothing of FireRed's furniture is left out): a room whose own model has no such thing is not given a
                # stand-in from another room (the Trainer Tower lobby's statue was the Champion room's): the piece is made here by rule, on FireRed's cells.
                made_here[kind] = want
                continue
            if frozen(name) and not shipped_with(pinned.get(name, {}), kind):
                thawed.add((name, kind))      # walkable-furniture: a kind the released room did not have when it shipped is chosen by the rules; what it shipped with stays pinned
            if twins_of.get(kind) and frozen(name):
                twins_of[kind] = off_the_bases(twins_of[kind], pinned_bases(pinned[name], kind) | taken_bases(chosen))
            stairs = info["class"] == "structure"
            words = list(STAIR_WORDS) if stairs else info["letsgo"]
            # loose-room-pieces (1.3.1): an open-backed piece stands only with its back to a wall: where the room stands a piece of this kind with none behind it, the pick
            # is a machine closed at the back (the nearest in size of the first place that has one); only when none anywhere fits is an open one taken, as before.
            closed_wanted = kind in OPEN_BACK_KINDS and info["class"] == "piece" and not stairs and not frozen(name) and free_standing_kind(plans[name], kind)
            hand = [c for c in rooms_data["corrections"] if row_in(c, name) and c.get("piece") and fr_kind_at(fr, table, c["at"], rooms_data["corrections"], name) == kind]
            found = None
            pin = pinned.get(name, {}).get("pieces", {}).get(kind)
            if info.get("piece"):
                # D-1288: the kind IS one named source piece here (the Centers' records machine and wireless monitor: the PC on its desk the 1F PC is).
                if pin and pin["source"] != info["piece"]:
                    thawed.add((name, kind))      # statue-figures-rest: a released room's shipped part gives way to the kind's named figure
                pin = {"source": info["piece"]}
                hand = [c for c in hand if c["piece"] == info["piece"]]
            if pin and kit_replaces(info, pin["source"]):
                # D-1285: a released room's piece borrowed from another building where the field kit has the kind's own is let go (the Centers'
                # healing machine, a slice of another building's rack): chosen again by the rule, which takes the kit's.
                log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is another building's where the field kit has the kind's own (D-1285): chosen again by today's rules")
                pin = None
                thawed.add((name, kind))
            hand = [c for c in hand if not kit_replaces(info, c["piece"])]
            why = pin and pin_yields(pin["source"], room["letsgo"], kind, bool(twins_of.get(kind)), bool(hand))
            if why:
                log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is let go, {why} (rule 4)")
                pin = None
                thawed.add((name, kind))
            if pin and any(c.get("over_pin") for c in hand):
                # D-1285: a hand row that says `over_pin` takes a released room's piece by hand over the pin (Oak's Lab's own machine).
                log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is let go for the hand row's piece (over_pin, D-1285)")
                if "whole" in pin and any(c["piece"] == pin["source"] for c in hand):
                    # the row takes the pinned part itself (to make it again, not to lay it otherwise): it stays one piece over its group, else the whole
                    # counter is laid as a row in each rectangle and squeezed into each (the Pewter Museum's counter came out torn)
                    whole[(name, kind)] = tuple(pin["whole"])
                pin = None
                thawed.add((name, kind))
            if frozen(name) and not pin:
                TAKEN_BASES[0] = pinned_bases(pinned.get(name, {}), kind) | taken_bases(chosen)      # chosen again: no part another piece stands on
            if frozen(name) and not pin and (name, kind) not in thawed:
                raise SystemExit(f"rooms: {name} is a released room and the pinned file has no piece for its kind {kind}")
            if pin:
                # RC-24: a released room is made of exactly the parts it shipped with, not of what the rules choose now.
                key, _, names_ = pin["source"].partition(":")
                part_names = names_.split("+")
                try:
                    mdl = model(key)
                except MemoryError:
                    raise
                except Exception:
                    mdl = None
                bone = under = None
                if mdl is not None:
                    pool = [o for _, o, _ in mdl.candidates(words, stairs, table["kinds"][kind].get("parts", {}).get(room["building"], []), info.get("device", False), True)]
                    if key == room["letsgo"] and info["class"] == "piece":
                        # A pin says how its lump group was made (the rooms 0.10.3 shipped have none: no containment).
                        how = pin.get("grouping")
                        for o in list(pool):
                            part = mdl.objects[o][0] if o in mdl.objects else o
                            pool += mdl.lump_groups(part, pin.get("piece_cells", want[:2]), contain=bool(how), close=(how == "closed"), figures=False)
                    elif info.get("piece") and info["class"] == "piece":
                        # statue-figures-rest: the kind IS one named piece of another model here (the League's statue): its figure copies are candidates, as everywhere else.
                        for o in list(pool):
                            part = mdl.objects[o][0] if o in mdl.objects else o
                            if o not in mdl.objects and len(mdl.lumps(part)) >= MANY_LUMPS:
                                pool += list(mdl.figure_copies(part))      # as the search path adds them
                    named = {mdl.name(o): o for o in pool}
                    by_bone = {b["name"]: i for i, b in enumerate(mdl.m["bones"])}
                    bone = named.get(part_names[0], by_bone.get(part_names[0]))
                    # 0.12.0: one twin of a part ('part#left'), as the correction row cut it or the twins rule took it.
                    twin = re.fullmatch(r"(.+)#(left|right)", part_names[0])
                    if bone is None and twin and twin.group(1) in by_bone:
                        bone = mdl.half_object(by_bone[twin.group(1)], twin.group(2), tuple(hand[0].get("leave_materials", ())) if hand else ())
                    if len(part_names) > 1:
                        under = by_bone.get(part_names[1])
                if bone is None or (len(part_names) > 1 and under is None):
                    raise SystemExit(f"rooms: {name} is a released room: its {kind} must be the part {pin['source']} as it shipped, and your Let's Go files do not hold that part")
                if under is None and (not pin.get("grouping") or re.search(r"#lumps\d+$", part_names[0])):
                    whole_bone = mdl.whole_of(bone)      # rule 2: a released piece is the whole of its thing too (a part of one is never offered)
                    if whole_bone != bone:
                        bone = whole_bone
                        thawed.add((name, kind))      # it is another size than it shipped: it gained its own case, frame or stem
                if under is not None and info.get("device"):
                    mdl.narrow_pairs.add((bone, under))
                if "whole" in pin:
                    whole[(name, kind)] = tuple(pin["whole"])
                found = (mdl, bone, mdl.extent([bone] + ([under] if under is not None else [])), under, pin.get("joins"), 1.0, "pinned: as the release shipped it")
                # D-505 (the owner, 2026-12-04: "just fix them all"), RC-24 amended: a pin is kept only while the part it names is not
                # squeezed below the bound (RC-19) on the cells the plan lays for it. A squeezed pin is let go and the piece is chosen
                # again by today's rules (the next candidate that fits within the bound), so no released room keeps a squeezed piece.
                # (A way up is the one exception: it keeps its full height and its squeeze is listed, RC-19 ii; and a pin that holds a
                # whole-group size says so with "whole".)
                if stairs and kind != "escalator up" and kind != "escalator down" and not kind.endswith("down"):
                    if not way_up_whole(mdl, bone, kind, squeeze(*made(mdl, [bone], stairs, False)[1:3], want), sides.get(kind, "south"), max(room_kinds.groups.get(kind, [set()]), key=len)):
                        log(f"rooms: {name}: {kind}: the pinned part {pin['source']} does not reach the height a way up leads to or leaves its cells open (0.17.2): chosen again by today's rules")
                        found = None
                        pin = None
                        thawed.add((name, kind))
                if pin and info["class"] == "piece" and not stairs and "whole" not in pin:
                    _, e_pin, q_pin, _ = made(mdl, [bone] + ([under] if under is not None else []), stairs, False)
                    if e_pin is not None:
                        worst_pin = pin_worst(e_pin, q_pin, wants_of.get(kind) or [want], room_kinds.groups, kind, pin.get("joins"))
                        if worst_pin < 0.5:
                            log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is squeezed to {worst_pin:.2f}, under the bound (D-505): chosen again by today's rules")
                            found = None
                            pin = None
                            thawed.add((name, kind))
            if pin and found is not None and "counter" in words and info["class"] == "piece" and is_no_counter(found[0], found[1]):
                log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is no counter, its top covers under {COUNTER_TOP_MIN:.0%} of its plan (K7): chosen again by today's rules")
                found = None
                pin = None
                thawed.add((name, kind))
            if pin and info.get("device") and found is not None and is_structure_part(found[0], found[1]):
                log(f"rooms: {name}: {kind}: the pinned part {pin['source']} is mostly stair, fence, wall or floor materials, no device (D-1285): chosen again by today's rules")
                found = None
                pin = None
                thawed.add((name, kind))
            floor_rule = None   # #1104: the rule's record when it finds no flight for the cells; the line's own pick (below) then decides
            if found is None and not hand and kind in STAIRS_CUT.get(name, ()):
                # D-1023, D-1104: on its own cells, never scaled: the room's own flight of the kind's way (whole where it fits, else cut to
                # them), else another room's flight that fits them whole (RC-3's places after the room's own). Where none fits, the piece is
                # never worse than the line's (#1104, the bound of #1093): the line's own pick below is kept if the game draws it at half or
                # more on its cells (RC-19), else no piece (the floor), listed with the room's stairs parts.
                others = list(zip(("field kit", "same kind of building", "anywhere"),
                                  [list(info.get("kit", [])),
                                   [k for f in folders if building_of(f) == room["building"] and f != own.folder for k in models_of(f)],
                                   [k for f in folders if building_of(f) != room["building"] and f != own.folder for k in models_of(f)]]))
                found, cut = stairs_on_cells(own, name, kind, laid, words, others, model, sides.get(kind, "south"), max(room_kinds.groups.get(kind, [set()]), key=len))
                if found is None:
                    floor_rule = cut
                elif cut:
                    cuts[kind] = cut
            if twins_of.get(kind):
                # O4 (and O8: before a released room's pin, which it gives way to): the run's own thing from the room's own model.
                picks = twins_of[kind]
                alts_of[(name, kind)] = picks
                first = picks[max(picks, key=lambda r: r[0] * r[1])]
                found = first["item"][1:] + (first["place"],)
                floor_rule = None
                if frozen(name):
                    thawed.add((name, kind))
            if found is not None:
                pass
            elif hand:
                key, bone_name = hand[0]["piece"].split(":")
                mdl = model(key)
                # FA-13 may name a real lump group from a clustered part (the Pewter
                # Museum counter is a row of separate counter pieces in counter_obj).
                # Resolve it with the same deterministic grouping used by normal
                # candidate search, so a hand-picked piece can be pinned on release.
                bone = hand_part(mdl, bone_name, hand[0].get("piece_cells", want[:2]), not frozen(name))
                if hand[0].get("half"):
                    # 0.12.0: the part holds two mirror twins (the Sea Cottage's two machines): one twin is the piece, without the
                    # materials named to leave out (the lamp, drawn by the game as its own lit part).
                    bone = mdl.half_object(bone, hand[0]["half"], tuple(hand[0].get("leave_materials", ())))
                e = mdl.extent([bone])
                under = support(mdl, bone, e) if hand[0].get("include_support", True) else None
                if under is not None and info.get("device"):
                    # as a pinned room replays it (RC-24): the pin must hold the size the shipped import makes
                    mdl.narrow_pairs.add((bone, under))
                ext =mdl.extent([bone] + ([under] if under is not None else []))
                tris_h, ext_h, qh, _ = made(mdl, [bone] + ([under] if under is not None else []), stairs, True)
                if stairs and placed_way(tris_h, ext_h, qh) != ("down" if kind.endswith("down") else "up"):
                    # D-956: FireRed's own cells decide the kind (up or down); a hand-picked flight AS PLACED (after the row's own quarter turn) must go that way, else the import stops by name.
                    raise ValueError(f"rooms: {name}: {kind}: the hand row's {mdl.name(bone)}, turned {qh} quarter(s), is a way {placed_way(tris_h, ext_h, qh)} as placed (stepped on from edge {qh}), not the way FireRed's cells make this {kind}")
                sqh = squeeze(ext_h, qh, want)
                sc = min(sqh[0], sqh[1])
                if info["class"] == "piece" and sc < 0.5:
                    scaled.append((name, kind, round(sqh[0], 2), round(sqh[1], 2)))  # named by hand: counted like any other
                found = (mdl, bone, e, under, None, sc, "by hand: " + hand[0]["why"])
            else:
                # RC-3: the room's own model, the same kind of building, then every room; RC-3b: then the room's own building.
                named_places = search_places(room, own.folder, folders, info.get("kit", []), models_of, info.get("named", []))
                places = [keys for p_, keys in named_places if p_ != "own building"]   # the group block below walks the places before it, as ever
                # RC-11c: in that order, the first place with a candidate that fits its cells within a quarter wins
                # (the nearest in size there); RC-11i: when none fits anywhere, RC-3's order decides again (the first
                # place with any candidate, the nearest in size there), scaled down as far as it must be and counted.
                nearest, nearest_drawn = None, False

                def whole_of(item):
                    """The piece of `item` scaled as a whole to its cells: (sx, sz, the smallest squeeze over the kind's runs)."""
                    _, e_, q_, _ = made(item[1], [item[2]] + ([item[4]] if item[4] is not None else []), stairs, False)
                    sx_, sz_, _ = squeeze(e_, q_, want)
                    return sx_, sz_, min([min(sx_, sz_)] + [min(squeeze(e_, q_, w)[:2]) for w in wants_of.get(kind, [])])

                def draws(item):
                    """Whether the room draws the item's piece or leaves it out (below LEFT_OUT_BELOW it is left out, but for a way up scaled
                    whole to at least STAIRS_BOUND, which is fitted along its run and drawn): the decision the fallback below makes."""
                    return item[6] >= LEFT_OUT_BELOW or bool(stairs and whole_of(item)[2] >= STAIRS_BOUND)
                names = table["kinds"][kind].get("parts", {}).get(room["building"], [])
                # RC-11k: a group of one kind that is not a rectangle is first offered ONE piece over its bounding box,
                # accepted when its own footprint leaves every walkable cell in and around the box at most a tenth
                # covered.
                group = max(room_kinds.groups.get(kind, [set()]), key=len)
                # The box takes in the tops FireRed draws in the wall row above the group (rooms.rs does the same).
                boxed = set(group) | {(c[0], c[1] - 1) for c in group if (c[0], c[1] - 1) in room_kinds.with_tops.get(kind, set())}
                gx = [c[0] for c in boxed] or [0]
                gz = [c[1] for c in boxed] or [0]
                gw, gd = max(gx) - min(gx) + 1, max(gz) - min(gz) + 1
                gbox, gside = boxes.get(kind, ((gw, gd), "south"))
                own_w = max(c[0] for c in group) - min(c[0] for c in group) + 1 if group else 0
                own_d = max(c[1] for c in group) - min(c[1] for c in group) + 1 if group else 0
                if offered_one_piece(info["class"], kind, stairs, group):
                    near = [(x, z) for x in range(min(gx) - 1, max(gx) + 2) for z in range(min(gz) - 1, max(gz) + 2) if (x, z) in room_kinds.walkable]
                    for place, keys in zip(("own room", "field kit", "named piece", "same kind of building", "anywhere"), places):
                        for key in keys:
                            key = kit_piece(key)[0] if place in ("field kit", "named piece") else key
                            if not may_hold(romfs, key, words, names):
                                continue      # read before and no part of it can be a candidate: not read again for this room
                            try:
                                mdl = model(key)
                            except MemoryError:
                                raise
                            except Exception as ex:
                                if place == "field kit":
                                    raise KeyError(f"{name}: the kind table's field-kit piece {key} of {kind} cannot be read: {ex}") from ex
                                continue
                            for rank, bone, e in mdl.candidates(words, stairs, names):
                                if e[1][0] > 150:
                                    continue
                                _, e_m, q, _ = made(mdl, [bone], False, False)
                                sq = squeeze(e_m, q, gbox)
                                if not sq[2]:
                                    continue
                                tris = turned(mdl.triangles([bone]), q, ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2))
                                pts = [t[2][0][v] for t in tris for v in t[1]]
                                raster_cover.centre = ((min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2)
                                # The box's own frame is the plan's side; the game lays the piece facing that side.
                                bx, bz = (sq[0], sq[1]) if gside in ("south", "north") else (sq[1], sq[0])
                                cov = raster_cover(tris, (min(gx) + max(gx)) / 2, (min(gz) + max(gz)) / 2, bx, bz, near + sorted(group))
                                worst = max((cov[c] for c in near), default=0.0)
                                # ...and it is a piece of those cells: it covers at least half of the group's own cells.
                                held = sum(cov[c] for c in group) / len(group)
                                if worst <= 0.1 and held >= 0.5:
                                    found = (mdl, bone, e, None, None, min(sq[:2]), place + f", one piece over the {gw} x {gd} group (width {sq[0]:.2f}, depth {sq[1]:.2f}), open cells covered at most {worst:.2f}")
                                    whole[(name, kind)] = sq[:2]
                                    break
                            if found:
                                break
                        if found:
                            break
                fallback = None   # 0.17.2: a way up that is no whole way up, kept only when no place has one
                own_base = None   # BUG-cf3f1557: the own building's nearest part on a base of the kind, for fitted_runs
                tried = []        # furn-never-left-out: every piece offered for the kind in any place, for the pick of each run

                def left_out_next():
                    """RC-3b: whether the room would draw no piece of this kind now: no place has one at all (a wall piece too: the Rocket
                    Warehouse's one-cell shutter, which every other building's shutter is too wide for, RC-11b), or, for a piece, none fits
                    and RC-19 would leave the nearest out (scaled below the bound). Never a way up, nor a hand row's piece."""
                    return (not stairs and fallback is None
                            and (nearest is None or (info["class"] == "piece" and nearest[0][6] < LEFT_OUT_BELOW)))
                runs = list(dict.fromkeys([tuple(want[:2])] + [tuple(w) for w in wants_of.get(kind, [])]))
                for place, keys in named_places:
                    if found:
                        break
                    if place == "own building" and not left_out_next():
                        continue
                    best = None
                    for key in keys:
                        key, kit_part = kit_piece(key) if place == "field kit" else (key, None)   # D-1285: the kit's part that is the thing itself
                        pick = None
                        if place == "named piece":
                            key, pick = kit_piece(key)      # K7: the named part is the only candidate; it counts as any other piece (it must fit)
                        if not may_hold(romfs, key, words, list(names) + ([kit_part] if kit_part else []) + ([pick] if pick else [])):
                            continue      # read before and no part of it can be a candidate: not read again for this room
                        try:
                            mdl = model(key)
                        except MemoryError:
                            raise
                        except Exception as ex:  # a model this reader cannot open is skipped, said once
                            if place == "field kit":
                                raise KeyError(f"{name}: the kind table's field-kit piece {key} of {kind} cannot be read: {ex}") from ex
                            log(f"rooms: {key} skipped ({ex})")
                            continue
                        cands = mdl.candidates(words, stairs, list(names) + ([kit_part] if kit_part else []) + ([pick] if pick else []), info.get("device", False))
                        if kit_part:
                            cands = [c for c in cands if mdl.name(c[1]) == kit_part]
                        if pick:
                            cands = [c for c in cands if mdl.name(c[1]) == pick]
                        # The Pewter rock ruling: in the room's own model, a part that is a heap of many lumps gives
                        # its cells one lump or a small group of lumps (any heap, any kind, nothing named).
                        # RC-19: and at the size of each of the kind's runs, not only the largest: a run of one cell takes a group
                        # its own size (one straight cell of a counter, one bush of a hedge), which a kind that repeats lays side by
                        # side along its longer runs, and which covers half of a two-cell run unsqueezed. The largest is tried first.
                        if place == "own room" and info["class"] == "piece":
                            # (a room the newest release shipped keeps its pieces as shipped, RC-24: its largest size only)
                            fixed = frozen(name) and (name, kind) not in thawed
                            sizes = [tuple(want[:2])] + ([] if fixed else sorted({tuple(w) for w in wants_of.get(kind, [])} - {tuple(want[:2])}, key=lambda s: -s[0] * s[1]))
                            for rank0, o, _ in list(cands):
                                part = mdl.objects[o][0] if o in mdl.objects else o
                                for size in sizes:
                                    groups = bodied_groups(mdl, mdl.lump_groups(part, size, contain=not fixed, many=None if fixed else lump_floor(mdl.extent([o]), size)), kind, fixed)
                                    cands += [(rank0, g, mdl.extent([g])) for g in groups]
                                # RC-19, a part of mirror twins: each twin is a candidate of its own (one of the Saffron gates'
                                # two long counters stands for each of FireRed's two counter runs; the whole part, both
                                # counters with the gate's floor between, is no counter). Not in a shipped room (RC-24).
                                if not fixed and o not in mdl.objects:
                                    cands += [(rank0, t, mdl.extent([t])) for t in mdl.twins(o)]
                        if "counter" in words and not kit_part and not pick and (not frozen(name) or (name, kind) in thawed):
                            cands = [c for c in cands if not is_no_counter(mdl, c[1])]      # K7
                        # statues-body: a part of identical whole figures (a donor's `statue_set`) offers each figure as a candidate in every place, not only the
                        # room's own: a named piece or another building's statue is the figure on its pedestal, never the whole row of them.
                        if place != "own room" and info["class"] == "piece":
                            for rank0, o, _ in list(cands):
                                part = mdl.objects[o][0] if o in mdl.objects else o
                                if o not in mdl.objects and len(mdl.lumps(part)) >= MANY_LUMPS:
                                    cands += [(rank0, g, mdl.extent([g])) for g in mdl.figure_copies(part)]
                        box = room_box(mdl) if cands else None      # asked of a model that offers something: on one with no floor part it walks every triangle
                        for rank, bone, e in cands:
                            if info["class"] in ("piece", "cushion") and e[1][0] > 150:
                                continue  # on the wall, not standing
                            if kind in NEVER_CUT and not frozen(name) and bone in mdl.objects and mdl.cut_through_middle(bone):
                                mdl.turned_down.append((mdl.name(bone), "a shelf or kitchen unit is never cut through its middle: a cut ends on one of its upright boards or the whole piece is taken"))
                                continue
                            if not frozen(name) and not kit_part and not pick:
                                if info["class"] == "wall":
                                    sliced = front_slice(mdl, bone, e, box)          # K3
                                    if sliced is None:
                                        continue
                                    bone, e = sliced
                                if "window" in words:                                # K4 (b)
                                    framed = window_with_frame(mdl, bone)
                                    if framed is None:
                                        mdl.turned_down.append((mdl.name(bone), "K4: a window holds a frame, not glass alone"))
                                        continue
                                    if framed != bone:
                                        bone, e = framed, mdl.extent([framed])
                                if pane_of_animation(romfs, mdl, bone):               # K4 (a)
                                    mdl.turned_down.append((mdl.name(bone), "K4: a pane whose picture is only its animation"))
                                    continue
                            if stairs:
                                way = flight_way(e)
                                if way is None:
                                    # a candidate part that is not a flight is not a stairs piece (the candidates are every part of the model); it is named in the log. A flight
                                    # whose whole part has a way is turned by that way (`made`), and `made` logs it where the piece as made reads the other way.
                                    log(f"rooms: {name}: {kind}: {mdl.name(bone)} is neither a way up nor a way down (it descends {-e[1][0]} and rises {e[1][1]}), not used")
                                    continue
                                if (way == "down") != kind.endswith("down"):
                                    continue  # a flight is a way down when it descends more than it rises, a way up when it rises more (D-956)
                            if info.get("device") and info["class"] == "piece" and is_structure_part(mdl, bone):
                                continue  # D-1285: a device is never the steps and railing of a platform (Oak's Lab `machine_base`)
                            under = support(mdl, bone, e) if info["class"] == "piece" else None
                            if under is not None and info.get("device"):
                                mdl.narrow_pairs.add((bone, under))  # RC-13: the support gives way, the device does not
                            # RC-13: a part on a base that is a neighbouring FireRed piece's kind: one candidate
                            # over both pieces' cells.
                            joins, cells = None, want
                            if under is not None:
                                for other in kinds:
                                    if other != kind and set(table["kinds"][other].get("letsgo", [])) & tokens(mdl.name(under)):
                                        both = neighbours(room_kinds.groups, kind, other)
                                        if both and partnered(room_kinds.groups, kind, other):
                                            joins, cells = other, both
                                            break
                            if info.get("plain") is not None and room["building"] not in info["plain"] and COVER_WORDS & {w for j in mdl.under(bone) for w in tokens(mdl.name(j))}:
                                continue  # RC-20: a table is a table, not a bed or a sofa under a cloth
                            ext = mdl.extent([bone] + ([under] if under is not None else []))
                            if info["class"] == "piece" and ext[1][0] >= 20:
                                continue  # RC-13b: a top whose base is the room's own shell is no piece alone
                            if info.get("head") and ext[1][1] > info["head"] * UNIT:
                                continue  # RC-14: a screen is never above the player's head
                            # The orientation the piece is made in: stairs face their entry, the rest by front_of.
                            _, ext_m, q, _ = made(mdl, [bone] + ([under] if under is not None else []), stairs, False)
                            if ext_m is None:
                                continue
                            way_ok = True
                            if kind in BODIED_KINDS and info["class"] == "piece" and not frozen(name) and not kit_part and not pick and not bodied(mdl, bone, under, q, e):
                                mdl.turned_down.append((mdl.name(bone), "a machine or a stove is a whole piece with a body: this one has none under it, so it is made"))
                                continue
                            if closed_wanted and not kit_part and not pick and open_back_of(mdl, bone, under, q, e):
                                way_ok = False      # loose-room-pieces: an open back with no wall behind it: only when no place has a closed one (the fallback)
                            if stairs and not kind.endswith("down") and not kind.startswith("escalator"):
                                way_ok = way_up_whole(mdl, bone, kind, squeeze(ext_m, q, cells), sides.get(kind, "south"), max(room_kinds.groups.get(kind, [set()]), key=len))
                            if info["class"] == "wall" and not kit_part:   # (D-1288: the kit's own wall piece, the Centers' monitor, is shrunk to its cells below)
                                # RC-11b: a thing hung on a wall keeps one scale within a quarter of its own size: a window
                                # much wider than its cells (the Route 22 gate's, 6.3 wide for two cells) is passed over.
                                across = (ext_m[2][1] - ext_m[2][0] if q % 2 else ext_m[0][1] - ext_m[0][0]) / UNIT
                                if across > 0.05 and cells[0] / across < 0.75:
                                    continue
                            # (a room the newest release shipped keeps its pieces as shipped, RC-24: no repeat, no lump containment)
                            if info.get("repeat") and not (frozen(name) and (name, kind) not in thawed) and cells is want and (name, kind) not in whole and not info.get("group"):
                                sqs = [repeat_squeeze(ext_m, q, w, kind in SHELF_PICK and not frozen(name)) for w in (wants_of.get(kind) or [want])]
                                sq = (min(x[0] for x in sqs), min(x[1] for x in sqs), all(x[2] for x in sqs))
                            elif cells is want and wants_of.get(kind):
                                # RC-19: the largest piece's size (`want`: a cut group's whole box is one) and every other piece's, each within the bound
                                # (a kind with one plain piece and a group piece was checked on the one plain size only: worst below the bound, not unbound).
                                sq = squeeze_every(ext_m, q, want, wants_of[kind])
                                if not sq[2] and info["class"] == "piece" and not stairs and not info.get("group") and (name, kind) not in whole and not (frozen(name) and (name, kind) not in thawed):
                                    # furn-never-left-out (B step 2): whole pieces along the longer runs, for every standing kind, where one piece for all the runs does not fit
                                    la = lay_along(ext_m, q, want, wants_of[kind])
                                    if la[3]:
                                        sq = la[:3]
                                        along.add((name, kind, bone))
                            elif joins:
                                sq = squeeze_pairs(ext_m, q, room_kinds.groups, kind, joins)
                            else:
                                sq = squeeze(ext_m, q, cells)
                            scale = 1.0 if info["class"] in ("wall", "cover", "cushion") and not kit_part else min(sq[0], sq[1])
                            cost = rank + size_cost(ext, q, cells)
                            item = (cost, mdl, bone, ext, under, joins, scale)
                            if info["class"] == "piece" and not stairs and not joins and under is None:
                                tried.append(dict(item=item, e=ext_m, q=q, place=place, order=len(tried)))
                            # RC-19: the nearest in size of the first place with a candidate; in a room that takes the rule (DRAWN_FIRST or DRAWN_FIRST_SHIPPED), a piece
                            # the room draws (`draws`: not left out by the fallback below, and a way up where the kind is one) before one it leaves out. Every other room keeps the plain nearest as shipped.
                            drawn = is_drawn_first(name, way_ok, draws(item))
                            # (RC-3b: the own building's rooms are a place for a piece that fits only, never the nearest one left out)
                            if place != "own building" and (nearest is None or (nearest[1] == place and takes_over(name, cost, drawn, nearest[0][0], nearest_drawn))):
                                nearest, nearest_drawn = (item, place), drawn
                            if (place == "own building" and under is not None and not joins and not stairs and info["class"] == "piece"
                                    and (own_base is None or cost < own_base[0][0])):
                                own_base = (item, ext_m, q)
                            # RC-11h: it fits when, scaled down by at most a quarter (never up), it does not reach
                            # beyond its cells and covers at least half of them; it need not fill them.
                            flat = info["class"] in ("wall", "cover", "cushion")
                            # A small piece may be scaled up by a quarter at most, never more (RC-11i); RC-11j: or
                            # its depth alone or its width alone squeezed to a half, height kept.
                            if (flat or sq[2] or kit_part) and (best is None or cost < best[0]):   # the kit's own piece is the kind's at any scale (RC-19 leaves it out below the bound)
                                if way_ok:
                                    best = item
                                elif fallback is None or cost < fallback[0]:
                                    fallback = item
                    if best:
                        found = best[1:] + (place,)
                        break
                    if (place == "own building" and own_base is not None and not frozen(name)
                            and all(fitted_run_fits(own_base[1], own_base[2], r) for r in runs)):
                        # borrowed-furn (12-21): the room's own building holds the kind's part on a base and no piece of the room, the field kit or the same kind of building fits:
                        # that part is fitted to each of its runs (RC-3b's rule) BEFORE another kind of building's piece is looked at.
                        fitted[kind] = runs
                        found = own_base[0][1:] + ("own building, fitted to each of its runs (" + ", ".join(f"{r[0]:.2f} x {r[1]:.2f}" for r in runs) + "): its base cut to the run, "
                                                   "turned a quarter along a run into the room, the part kept whole (fitted_piece)",)
                        break
                if not found and fallback is not None:
                    found = fallback[1:] + (("anywhere: no machine closed at the back fits, and the room stands one with no wall behind it; the nearest in size (loose-room-pieces)" if closed_wanted
                                             else "anywhere: no way up of its kind reaches the height a way up leads to and stands whole on its cells; the nearest in size"),)
                runs = list(dict.fromkeys([tuple(want[:2])] + [tuple(w) for w in wants_of.get(kind, [])]))
                if not found and own_base is not None and left_out_next() and not frozen(name) and all(fitted_run_fits(own_base[1], own_base[2], r) for r in runs):
                    # BUG-cf3f1557, BUG-66a5e4aa (the owner's ruling, 12-14): a piece the room would leave out, whose own building holds the
                    # kind's part on a base, is made from that piece fitted to each of its runs (fitted_piece), one file each.
                    fitted[kind] = runs
                    found = own_base[0][1:] + ("own building, fitted to each of its runs (" + ", ".join(f"{r[0]:.2f} x {r[1]:.2f}" for r in runs) + "): its base cut to the run, "
                                               "turned a quarter along a run into the room, the part kept whole (fitted_piece)",)
                if not found and info["class"] == "piece" and not stairs and not frozen(name) and len(runs) > 1 and tried:
                    # furn-never-left-out (B): no one piece fits every run: each run takes the piece that fits it (the room's own group or twin, then the same kind of building, then anywhere)
                    picks = per_run_picks(runs, tried)
                    if picks:
                        alts_of[(name, kind)] = picks
                        first = picks[runs[0]]
                        found = first["item"][1:] + (first["place"] + ", each run takes the piece that fits it (" + ", ".join(f"{r[0]:.2f} x {r[1]:.2f}" for r in runs) + ")",)
                if not found and nearest and info.get("near") and nearest[0][6] < LEFT_OUT_BELOW:
                    # A kind with no Let's Go piece of its own is never squeezed past a half: the room is left.
                    left_why = f"{kind}: no Let's Go part of a near kind fits ({nearest[0][1].key}:{nearest[0][1].name(nearest[0][2])} would be squeezed to {nearest[0][6]:.2f})"
                    break
                if not found and nearest:
                    item, place = nearest
                    if item[6] < LEFT_OUT_BELOW:
                        sx_, sz_, whole_s = whole_of(item)
                        found = item[1:] + (place + f", none fits within the bound: scaled as a whole to {whole_s:.2f}, proportions kept: the game leaves it out, its cells show blocks, the rest of the room is built (RC-19; a released room keeps it)",)
                        scaled.append((name, kind, round(sx_, 2), round(sz_, 2)))
                        if stairs and whole_s >= STAIRS_BOUND:
                            # RC-19 (ii): a way up must reach the height it leads to: a staircase scaled whole would not (Red's
                            # 1F stairs would stand 1.25 high where the wall is 2.8), so it keeps its full height and is fitted
                            # along its run; the squeeze (not below 0.45) is the listed fault and the room stays buildable.
                            found = item[1:] + (place + f", none fits: fitted along its run, full height kept, squeezed to {whole_s:.2f} (a listed fault, bound {STAIRS_BOUND})",)
                        elif stairs and flight_instead_of_floor(kind) and not frozen(name):
                            made_here[kind] = want     # furn-made-by-rule: the Mansion 1F steps (squeezed to a third) are made as a flight, not left out whole
                            flights.add(kind)
                            made_by_how[kind] = "stairs_up"
                            found = None
                            log(f"rooms: {name}: {kind}: no flight fits (scaled whole {whole_s:.2f}): made by rule as a flight")
                        elif made_when_unbound(info, kind, stairs, frozen(name)) and not any(
                                squeeze(t["e"], t["q"], r)[2] for t in tried if t["item"] is item for r in runs):
                            # furn-made-by-rule slice 2 (owner 12-21 16:15: nothing is left to show a block): the piece no run of the kind can take within the bound is not drawn at a
                            # squeeze the game drops (RC-19 `unbound`): the kind is made by rule on FireRed's cells, below.
                            found = None
                            scaled.pop()
                            log(f"rooms: {name}: {kind}: the nearest piece would be scaled whole to {whole_s:.2f} and left out by the game: made by rule instead (furn-made-by-rule)")
                        else:
                            unbound[(name, kind)] = whole_s
                    else:
                        found = item[1:] + (place + ", none fits: covers under half its cells",)
            if not found and kind in flights:
                unbound.pop((name, kind), None)
                continue
            if not found and floor_rule is not None and flight_instead_of_floor(kind) and not frozen(name):
                unbound.pop((name, kind), None)
                made_here[kind] = want
                flights.add(kind)
                made_by_how[kind] = "stairs_up"
                log(f"rooms: {name}: {kind}: no flight fits its cells ({floor_rule['why']}): made by rule as a flight")
                continue
            if not found and floor_rule is not None:
                unbound.pop((name, kind), None)
                floor_rule["why"] += "; the line has no piece for it either"
                if kind == "stairs up":
                    made_here[kind], made_by_how[kind] = want, "stairs_up"      # walkable-furniture (owner 12-21: nothing of FireRed's is left out): a flight made on its cells
                    log(f"rooms: {name}: {kind}: no flight of its own fits ({floor_rule['why']}): made by rule on FireRed's cells")
                    continue
                entry.setdefault("left_out", {})[kind] = floor_rule
                log(f"rooms: {name}: {kind}: no piece, its cells the room's floor: {floor_rule['why']}")
                continue
            if found and cuts_red(kind, (found[2][1][1] - found[2][1][0]) / UNIT, plans[name]):
                log(f"rooms: {name}: {kind}: Let's Go's seat would stand over RED's waist between him and the camera: made by rule (low)")
                made_here[kind] = want
                made_by_how[kind] = maker_for(scoped(table["kinds"][kind], name), kind)
                continue
            if found and swallows_its_cells(kind, (found[2][0][1] - found[2][0][0]) / UNIT, (found[2][2][1] - found[2][2][0]) / UNIT, plans[name]):
                log(f"rooms: {name}: {kind}: the part found is a whole group of seats, far over its cells: made by rule")
                made_here[kind] = want
                made_by_how[kind] = maker_for(scoped(table["kinds"][kind], name), kind)
                continue
            if found and made_instead_of_anywhere(kind, found[-1], info["class"], stairs, frozen(name)):
                made_here[kind] = want
                made_by_how[kind] = maker_for(scoped(table["kinds"][kind], name), kind)
                log(f"rooms: {name}: {kind}: the search found it only in another kind of building: made by rule ({made_by_how[kind]}) on FireRed's cells (borrowed-furn-b)")
                continue
            if not found and made_when_unfound(info, kind, stairs):
                # furn-made-by-rule (owner 12-21 16:15: no FireRed furniture is left undrawn): no part anywhere names this kind, so it is made by rule on FireRed's cells.
                made_here[kind] = want
                made_by_how[kind] = maker_for(scoped(table["kinds"][kind], name), kind)
                log(f"rooms: {name}: {kind}: no part of any room names it: made by rule ({made_by_how[kind]}) on FireRed's cells")
                continue
            if not found:
                nearest = sorted({f"{n} ({why})" for _, mm in [(0, own)] for n, why in mm.turned_down})[:3]
                log(f"rooms: {name}: {kind}: none" + (f": the nearest candidates were turned down: {', '.join(nearest)}" if nearest else "") + f"; no piece, its cells show blocks (ROOM-PIECES K6); FA-9 wants a corrections row")
                continue
            mdl, bone, e, under, joins_kind, scale, place = found
            if info["class"] == "piece" and not stairs and not joins_kind and kind != "counter" and kind not in fitted and max(len(p["cells"]) for p in laid if p["kind"] == kind) > 1:
                # A piece stood across its cells is turned to lie along them: the glass cases faced east over four cells in a row, so a case 3 long was drawn
                # into one cell (0.29 of its length). Turned only where that draws it under half and the quarter turn does not (RC-19's bound).
                _, e_t, q_t, _ = made(mdl, [bone] + ([under] if under is not None else []), stairs, False)
                if e_t and stands_across(e_t, q_t, want):
                    QUARTER[(name, mdl.key, mdl.name(bone))] = (q_t + 1) % 4
                    mdl.made_cache.clear()
                    thawed.add((name, kind))       # (a released room's piece changes its size by this rule, as by D-505)
                    log(f"rooms: {name}: {kind}: {mdl.name(bone)} stands across its cells, turned a quarter to lie along them")
            own_e = mdl.extent([bone])
            # The squeeze the selection counted, in the plan's frame, kept for the manifest (the test reads it).
            _, e_c, q_c, _ = made(mdl, [bone] + ([under] if under is not None else []), stairs, False)
            if floor_rule is not None:
                # #1104: the line's own pick, as the game draws it: squeezed on the kind's own cells (rooms.rs lays a stairs piece on p.rect).
                gx, gz, _ = squeeze(e_c, q_c, floor_rule["cells"]) if e_c else (1.0, 1.0, True)
                line = (f"the line's own pick {mdl.key}:{mdl.name(bone)} ({place}) is drawn at {gx:.2f} x {gz:.2f} on its "
                        f"{floor_rule['cells'][0]} x {floor_rule['cells'][1]} cells")
                if (min(gx, gz) < 0.5 or (name, kind) in unbound) and flight_instead_of_floor(kind) and not frozen(name):
                    unbound.pop((name, kind), None)
                    made_here[kind] = want
                    flights.add(kind)
                    made_by_how[kind] = "stairs_up"
                    log(f"rooms: {name}: {kind}: {line}, below half: made by rule as a flight (furn-made-by-rule)")
                    continue
                if min(gx, gz) < 0.5 or (name, kind) in unbound:
                    unbound.pop((name, kind), None)
                    floor_rule["why"] += f"; {line}, below half (RC-19)"
                    if kind == "stairs up":
                        made_here[kind], made_by_how[kind] = want, "stairs_up"      # walkable-furniture (owner 12-21: nothing of FireRed's is left out): a flight made on its cells
                        log(f"rooms: {name}: {kind}: no flight of its own fits ({floor_rule['why']}): made by rule on FireRed's cells")
                        continue
                    entry.setdefault("left_out", {})[kind] = floor_rule
                    log(f"rooms: {name}: {kind}: no piece, its cells the room's floor: {floor_rule['why']}")
                    continue
                if kind == "stairs up" and not way_up_whole(mdl, bone, kind, squeeze(e_c, q_c, want), sides.get(kind, "south"), max(room_kinds.groups.get(kind, [set()]), key=len)) and not frozen(name):
                    made_here[kind] = want
                    flights.add(kind)
                    made_by_how[kind] = "stairs_up"
                    log(f"rooms: {name}: {kind}: the line's pick is no way up: made by rule as a flight (furn-made-by-rule)")
                    continue
                if kind == "stairs up" and not way_up_whole(mdl, bone, kind, squeeze(e_c, q_c, want), sides.get(kind, "south"), max(room_kinds.groups.get(kind, [set()]), key=len)):
                    # 0.17.2: a way up is kept only as one, by the test the line's own pick passes (`way_ok`: it reaches the height it leads to and its
                    # body stands over half its cells), the test `fitting_flight` puts to another room's flight. The Celadon Hotel's line pick is the
                    # line's fallback, a house's 1.2 m flight: no way up, the fault the way-up test names. No piece, as where it is drawn below half.
                    floor_rule["why"] += (f"; {line}, but it is no way up: it does not reach the height a way up leads to or stand over half its "
                                          f"cells (0.17.2)")
                    if kind == "stairs up":
                        made_here[kind], made_by_how[kind] = want, "stairs_up"      # walkable-furniture (owner 12-21: nothing of FireRed's is left out): a flight made on its cells
                        log(f"rooms: {name}: {kind}: no flight of its own fits ({floor_rule['why']}): made by rule on FireRed's cells")
                        continue
                    entry.setdefault("left_out", {})[kind] = floor_rule
                    log(f"rooms: {name}: {kind}: no piece, its cells the room's floor: {floor_rule['why']}")
                    continue
                kept[kind] = dict(floor_rule, why=floor_rule["why"] + f"; {line}: kept, never worse than the line (#1104)", drawn=[round(gx, 3), round(gz, 3)])
                log(f"rooms: {name}: {kind}: {kept[kind]['why']}")
            # RC-19: a piece joined to another kind (RC-13) is laid over both kinds' cells, and the pick counted it on them: so is `counted`.
            counted = (squeeze_pairs(e_c, q_c, room_kinds.groups, kind, joins_kind) if joins_kind else squeeze(e_c, q_c, want))[:2] if e_c else (1.0, 1.0)
            # RC-16: what stands on the floor touches it: a floor piece (not a wall piece, not stairs) whose lowest point
            # Let's Go raised (a floor cushion on its alcove step, the Pewter rock's lump from the upper heap) is lowered
            # to the floor. A piece with a base is cut with it, so its lowest point is the base's. One whose lowest point lies
            # below its model's floor (the Pokemon Mansion 3F's flower bed, 0.10 down; a sea rock at the water line, 7.2 down)
            # sinks, and is raised to the floor the same way, as a way up is (below).
            lowest = e_c[1][0] if e_c else e[1][0]   # of the piece as cut (tidied), not of the part with its floating bits
            lowered = lowest if info["class"] in ("piece", "cushion", "cover") and not stairs and (FLOAT_TOLERANCE < lowest < ON_WALL or lowest < -FLOAT_TOLERANCE) else 0.0
            if stairs and e_c and not kind.endswith("down") and abs(lowest) > FLOAT_TOLERANCE:
                # 0.17.2: a way up stands on the floor by its lowest step: a staircase cut from a house between two floors has its
                # bottom step below the model's origin (the t009r02 flight: -2.13 to 1.12) and would show only the part above it.
                lowered = lowest
            if not frozen(name) and stands_as_a_sheet(info, stairs, e_c) and made_how_for(kind):
                log(f"rooms: {name}: {kind}: {mdl.key}:{mdl.name(bone)} is a sheet with no depth, no {kind}: made by rule on FireRed's cells")
                made_here[kind], made_by_how[kind] = want, made_how_for(kind)
                continue
            # (a kind that IS one named piece, D-1288: the Centers' two 2F machines are the PC on its desk whatever stands before them)
            if not frozen(name) and not info.get("piece") and draws_a_part_twice(mdl, under, chosen) and made_how_for(kind):
                log(f"rooms: {name}: {kind}: its base is a part the room already draws (RC-13a): made by rule on FireRed's cells")
                made_here[kind], made_by_how[kind] = want, made_how_for(kind)
                continue
            chosen[kind] = dict(hand=hand[0] if hand else None, mdl=mdl, bone=bone, e=e, place=place, under=under, stairs=stairs, info=info, joins=joins_kind, counted=counted,
                                part=(own_e[0][1] - own_e[0][0]) * (own_e[2][1] - own_e[2][0]), floor=lowered, want=want)
        counters = []
        TAKEN_BASES[0] = frozenset()
        for kind, want in sorted(made_here.items()):
            bw, bd = want_of.get(kind, want[:2])
            file = f"{stem}_{re.sub(r'[^a-z0-9]+', '_', kind.lower())}.glb"
            how = piece_how(rooms_data, name, kind, made_by_how, scoped(table["kinds"][kind], name))
            maker = MAKERS[how]
            tint = made_colour(rooms_data, name, kind) or cell_tone(proto, world.get(name), next((p["cells"] for p in plans[name] if p["kind"] == kind), None))
            if how == "stool":
                tint = seat_colour(kind, tint)
            worn = flight_picture(how, entry, copies, dest)
            field = None
            if how == "rug":      # the border's colour is the first cell's (a corner), the field's the middle one's
                laid = next((p["cells"] for p in plans[name] if p["kind"] == kind), None)
                field = cell_tone(proto, world.get(name), [middle_cell(laid)]) if laid else None
            size, ys = maker(os.path.join(dest, file), bw, bd, **({"colour": tint} if how in COLOURED else {}), **({"picture": worn} if worn else {}), **({"centre": field} if field else {}), **({"badge": name} if how == "crest" else {}), **({"shades": machine_shades(lab_machine_picture(own, texdir))} if how == "lab_machine" else {}), **made_extra(rooms_data, name, kind))
            entry["pieces"][kind] = {"path": "letsgo/rooms/" + file, "source": "made:" + how,
                                     "found": ("made by rule (silph-fountains): the Silph lobby's pool, a basin and its water on each run of FireRed's cells" if how == "pool" else
                                               "made by rule (silph-desks-blocks): no room of Silph's has a desk to fill FireRed's table" if how == "office_desk" else
                                               "made by rule (RC-28): Let's Go's Gym has no beam part" if how == "beam" else
                                               f"made by rule (kp-room-furniture): the room's own model has no {how} part, and none is taken from another room" if how in ("machine", "statue") else
                                               "made by rule: Let's Go's ring is not FireRed's tall machine" if how == "network" else
                                               "made by rule (pieces-another-thing): the part taken was another thing than FireRed draws" if how in ("console", "table_computer", "game_box", "rack", "plaque", "plinth") else
                                               "made by rule (D-1288, owner 16:15): Let's Go has no first-aid box, and the Center's cell is not left bare" if how == "firstaid" else
                                               f"made by rule (furn-made-by-rule): no part of any room names a {kind}, so none is taken and none is left out" if how in ("barrel", "crate", "block", "elevator") else
                                               f"made by rule (rooms-wrong-furniture): the Day Care's own model has no {how} part, and none is cut from another house" if how in ("pc", "table") else
                                               f"made by rule (borrowed-furn-b): the room's own model has no {kind} part, so none is taken from another room's" if how in ("fridge", "panel", "pillar", "drum", "vent", "cable", "escalator_up", "escalator_down", "stairs_up") else
                                               f"made by rule (borrowed-furn): the room's own building has no {kind} that fits, and none is taken from another kind of building" if how in ("counter", "monitor", "shelf", "wall_lamp", "lamp_post") else
                                               "made by rule (ROOMS-WHOLE rule 3): the room's own model has no carpet, and FireRed draws a rug" if how == "rug" else
                                               "made by rule (S1): the S.S. ANNE's rooms have no " + how + " part of their own"),
                                     "size": size, "y": ys, "side": sides.get(kind, "south"),
                                     "want": [round(bw, 3), round(bd, 3)], "counted": [1.0, 1.0], "worst": 1.0}
            if made_repeats(how):
                entry["pieces"][kind]["repeat"] = True
            if how == "counter" and not frozen(name):
                runs = [p["size"] for p in plans[name] if p["kind"] == kind]
                if runs:
                    entry["pieces"][kind]["fitted"] = counter_runs(dest, file[:-4], runs, tint)
            if made_by_run(how, kind) and (how != "machine" or not frozen(name)) and any(p["kind"] == kind for p in plans[name]):
                # (a work table is made for each run it stands on, as a counter is: one file laid on every run was a slab or a stub)
                made_runs_of(entry["pieces"][kind], plans[name], kind, maker, dest, file[:-4], **({"colour": tint} if how in COLOURED else {}), **made_extra(rooms_data, name, kind))
            if kind == "counter" and recounts(room, frozen(name)):
                counters = counter_bodies(plans[name], os.path.join(dest, os.path.basename(entry["pieces"][kind]["path"])), dest, file[:-4])
            # (a kind made run by run has no plain file: what is read is the file the entry names)
            stood_on(entry["pieces"][kind], table["kinds"][kind], room_cover.read_glb(os.path.join(dest, os.path.basename(entry["pieces"][kind]["path"]))))
            log(f"rooms: {name}: {kind} <- made:{how} ({bw} x {bd} cells)")
        # RC-13: the kinds drawn as one piece with another.
        joins = {k: ch["joins"] for k, ch in chosen.items() if ch["joins"] and ch["joins"] in chosen}
        # RC-13a: a base is never drawn twice: two parts on one base whose pieces are not one go with the larger part;
        # the other stands as FireRed draws it, on the floor.
        sharing = {}
        for k, ch in chosen.items():
            if ch["under"] is not None and k not in joins:
                sharing.setdefault((ch["mdl"].key, ch["under"]), []).append(k)
        for key, ks in sharing.items():
            keep = max(ks, key=lambda k: (chosen[k]["part"], k))
            for k in ks:
                if k != keep:
                    chosen[k]["floor"] = chosen[k]["mdl"].extent([chosen[k]["bone"]])[1][0]
                    chosen[k]["under"] = None
                    # The squeeze counted for the piece is the one of the piece as cut: without the base it gave away.
                    _, e_a, q_a, _ = made(chosen[k]["mdl"], [chosen[k]["bone"]], chosen[k]["stairs"], False)
                    if e_a:
                        chosen[k]["counted"] = squeeze(e_a, q_a, chosen[k]["want"])[:2]
                    log(f"rooms: {name}: {k} stands on the floor; its base goes with {keep} (RC-13a)")
        for kind, ch in sorted(chosen.items()):
            clock.step("write " + kind)
            mdl, bone, e, place, stairs, info = ch["mdl"], ch["bone"], ch["e"], ch["place"], ch["stairs"], ch["info"]
            if kind in joins.values():
                into = next(k for k, b in joins.items() if b == kind)
                entry["pieces"][kind] = {"joined_into": into, "source": mdl.key + ":" + mdl.name(bone), "found": place}
                log(f"rooms: {name}: {kind} is drawn with {into} as one piece (RC-13)")
                continue
            bones = [bone] + ([ch["under"]] if ch["under"] is not None else [])
            TIDY[0] = info["class"] == "piece" and not stairs
            TRIM[0] = kind == "counter" and not stairs
            tris, e, q, drop = made(mdl, bones, stairs)
            if place == "anywhere" and kind in HANGING_KINDS:
                tris, hung = without_hanging(tris, ch["floor"])      # vermilion-gym-machines: what hangs from the other building's ceiling is not the piece
                if hung:
                    log(f"rooms: {name}: {kind}: left out {len(hung)} unit(s) that hang from its source scene's ceiling, from {min(hung) - ch['floor']:.0f} over its floor (R6)")
            if drop:
                log(f"rooms: {name}: {kind}: left out its home room's wall {[mdl.name(d) for d in drop]} (RC-16)")
            centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
            tris = turned(tris, q, centre)
            if stairs:
                tris = walls_set_back(tris)
            file = f"{stem}_{re.sub(r'[^a-z0-9]+', '_', kind.lower())}.glb"
            ptex = texdir if mdl.folder == own.folder else lent_textures(romfs, own.folder, mdl.folder, work)
            floor = ch["floor"]
            write_piece(mdl, ptex, tris, os.path.join(dest, file), (centre[0], floor, centre[1]))
            if kind in SHELF_KINDS and not stairs and not str(place).startswith("pinned") and any(q["kind"] == kind and not q.get("against_wall") for q in plans[name]):
                # store-counters (5F): a shelf that stands free is walked round: a back where the model has none (room_cover.close_back)
                share = room_cover.close_back(os.path.join(dest, file))
                if share is not None:
                    log(f"rooms: {name}: {kind}: its back plane was {share:.0%} covered; a plain back panel in its own material closes it (a shelf the room walks round)")
            # LOOK-scenery-animations, built rooms: the piece's own sidecar with the tracks of the materials that came from its source model
            # (the source decides, never the name alone); the mirror uses the same one (same materials).
            sidecar_path = material_anim.write_piece_sidecar(os.path.join(dest, file), [(model_anim_file(romfs, mdl), {m["name"] for m in mdl.m["materials"]})], log, f"{name}: {kind}")
            if stairs and not str(place).startswith("pinned"):
                # 0.17.2: a way up that is new (not a released room's pinned part, which keeps its look) reads as stairs from the way one walks
                # up: no baked-black casing, and the casing's end wall at the foot of the flight cut away so the treads show.
                room_cover.lift_vertex_colours(os.path.join(dest, file))
                room_cover.open_low_end(os.path.join(dest, file))
            pts = [(p[0], p[1] - floor, p[2]) for t in tris for v in t[1] for p in (t[2][0][v],)]
            xs, ys, zs = [p[0] for p in pts], [p[1] for p in pts], [p[2] for p in pts]
            item = {"path": "letsgo/rooms/" + file, "source": mdl.key + ":" + "+".join(mdl.name(b) for b in bones), "found": place,
                    "size": [round((max(xs) - min(xs)) / UNIT, 3), round((max(ys) - min(ys)) / UNIT, 3), round((max(zs) - min(zs)) / UNIT, 3)],
                    "y": [round(min(ys) / UNIT, 3), round(max(ys) / UNIT, 3)]}
            if mdl.grouped.get(bones[0]):
                item["grouping"] = mdl.grouped[bones[0]]
            if kind in cuts:
                item["cut"] = cuts[kind]
            if kind in kept:
                item["line_kept"] = kept[kind]
            stood_on(item, info, [tuple((p[0] / UNIT, (p[1] - floor) / UNIT, p[2] / UNIT) for p in (t[2][0][v] for v in t[1])) for t in tris])
            if info["class"] == "piece" and not stairs:
                # BL-3269, BL-3277: the piece's own surface (piece_tops.py), so what lies on it rests where it lies: the level most of its top
                # is at (`rest`: a desk's top, not its lamp) and its top over its box (`tops`: a machine's tray falls away from its back panel).
                surface = [tuple((p[0] / UNIT, (p[1] - floor) / UNIT, p[2] / UNIT) for p in (t[2][0][v] for v in t[1])) for t in tris]
                level = piece_tops.rest(surface)
                if level is not None:
                    item["rest"] = level
                    item["tops"] = piece_tops.tops(surface)
            if sidecar_path:
                item["anim"] = {"path": "letsgo/rooms/" + os.path.basename(sidecar_path), "sha256": hashlib.sha256(open(sidecar_path, "rb").read()).hexdigest()}
            item["side"] = sides.get(kind, "south")
            if (name, kind) in unbound:
                item["unbound"] = round(unbound[(name, kind)], 3)  # RC-19: the game leaves it out (its cells show blocks) unless the room is released
            if info["class"] == "piece" and not stairs:
                # RC-17: the piece stands against its wall by what touches the floor, not by the box round all of it: how
                # far the lowest third's back lies in front of the box's back (a plant's pot, behind its leaves).
                low = [p for p in pts if p[1] <= min(ys) + (max(ys) - min(ys)) / 3]
                gap = (min(p[2] for p in low) - min(zs)) / UNIT if low else 0.0
                if gap > 0.03:
                    item["base_back"] = round(gap, 3)
            # The plan's size for the piece in its side's frame, and the squeeze the selection counted on it.
            if info["class"] in ("piece", "structure"):
                item["want"] = [round(v, 3) for v in want_of.get(kind, (0.0, 0.0))]
                item["counted"] = [round(v, 3) for v in ch["counted"]]
                # (a group laid as one piece over its box is squeezed as the box says, RC-11k)
                if (info.get("repeat") or (name, kind, ch["bone"]) in along) and not (frozen(name) and (name, kind) not in thawed) and (name, kind) not in whole:
                    item["repeat"] = True
                item["worst"] = round(min(min(repeat_squeeze(e, q, w)[:2]) for w in (wants_of.get(kind) or [want_of.get(kind, (1, 1))])) if item.get("repeat") else min(whole[(name, kind)]) if (name, kind) in whole else min([min(ch["counted"])] + ([] if kind in joins else [min(squeeze(e, q, w)[:2]) for w in wants_of.get(kind, [])])), 3)
            if (name, kind) in whole:
                # RC-11k: one piece over the group's bounding box; the game lays it there with this squeeze.
                item["whole"] = True
                item["squeeze"] = [round(whole[(name, kind)][0], 3), round(whole[(name, kind)][1], 3)]
            if kind in joins:
                # RC-13: one piece over both kinds' cells; the game mirrors it when the part that reacts must lie on
                # the other side. "react": where that part lies across the piece, -1 left, +1 right (facing it).
                own_tris = turned(mdl.triangles([bone]), q, centre)
                ox = [t[2][0][v][0] for t in own_tris for v in t[1]]
                item["joins"] = joins[kind]
                item["react"] = 1 if (min(ox) + max(ox)) / 2 > centre[0] else -1
                mfile = file[:-4] + "_mirror.glb"
                write_piece(mdl, ptex, mirrored(tris, centre[0]), os.path.join(dest, mfile), (centre[0], 0.0, centre[1]))
                item["mirror"] = "letsgo/rooms/" + mfile
            extras = ch["hand"] or {}
            if extras.get("half") and (extras.get("door_part") or extras.get("lamp_material")):
                # 0.12.0: the twin's moving door and its lamp, cut at the same x as the twin, on the piece's own origin (the same centre,
                # the same floor, the same quarter turns) so they lie where they were cut from; their boxes in that frame, in cells.
                by_name = {x["name"]: k for k, x in enumerate(mdl.m["bones"])}
                pod_bone = by_name[extras["piece"].split(":")[1]]
                cut = mdl.twin_cut(pod_bone)

                def framed(tris_):
                    pts_ = [(p[0] - centre[0], p[1] - floor, p[2] - centre[1]) for t in tris_ for v in t[1] for p in (t[2][0][v],)]
                    if not pts_:
                        raise SystemExit(f"rooms: {name}: {kind}: the {extras['half']} twin has none of {extras.get('door_part') or extras.get('lamp_material')}")
                    return {"lo": [round(min(p[i] for p in pts_) / UNIT, 3) for i in range(3)], "hi": [round(max(p[i] for p in pts_) / UNIT, 3) for i in range(3)]}
                if extras.get("door_part"):
                    dtris = turned(mdl.half(by_name[extras["door_part"]], extras["half"], cut), q, centre)
                    dfile = file[:-4] + "_door.glb"
                    write_piece(mdl, ptex, dtris, os.path.join(dest, dfile), (centre[0], floor, centre[1]))
                    item["door"] = {"path": "letsgo/rooms/" + dfile, "source": mdl.key + ":" + extras["door_part"] + "#" + extras["half"], **framed(dtris)}
                    log(f"rooms: {name}: {kind}: its own door {extras['door_part']}#{extras['half']} is a piece of its own, box {item['door']['lo']}..{item['door']['hi']}")
                if extras.get("lamp_material"):
                    ltris = turned(mdl.half(pod_bone, extras["half"], cut, only=(extras["lamp_material"],)), q, centre)
                    # BUG-b28c2333: the lamp is drawn as its own mesh (Let's Go's dome), which the game lights: a ball or a box fitted to it read as a
                    # flat green disc in the air.
                    lfile = file[:-4] + "_lamp.glb"
                    write_piece(mdl, ptex, ltris, os.path.join(dest, lfile), (centre[0], floor, centre[1]))
                    item["lamp"] = {"path": "letsgo/rooms/" + lfile, "material": extras["lamp_material"], **framed(ltris)}
            if kind == "counter" and recounts(room, frozen(name)) and not item.get("whole") and not item.get("joins") and not item.get("scene"):
                counters = counter_bodies(plans[name], os.path.join(dest, file), dest, file[:-4])
            if (name, kind) in alts_of:
                # furn-never-left-out (B): a file for each run, the piece that fits that run (the manifest's `fitted`, as the game reads it)
                made_runs = []
                for r, t in alts_of[(name, kind)].items():
                    _, mdl2, bone2, _e2, _u2, _j2, _s2 = t["item"]
                    tris2, e2, q2, _d2 = made(mdl2, t.get("bones", [bone2]), False)
                    of_whole = whole_count(mdl2, bone2, tris2)
                    q2 = t.get("q", q2)
                    if t.get("window"):
                        tris2 = clip_to_window(tris2, t["window"])[0]      # O5b: at its own size, cut to the run's cells and capped
                        pts = [t2[2][0][v] for t2 in tris2 for v in t2[1]]
                        e2 = tuple((min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3))
                        t["e"] = e2
                    c2 = ((e2[0][0] + e2[0][1]) / 2, (e2[2][0] + e2[2][1]) / 2)
                    tris2 = turned(tris2, q2, c2)
                    floor2 = mdl2.extent([bone2])[1][0]
                    vfile = f"{file[:-4]}_run_{round(r[0] * 100)}x{round(r[1] * 100)}{'_at_%d_%d' % r[2:] if len(r) > 2 else ''}.glb"
                    ptex2 = texdir if mdl2.folder == own.folder else lent_textures(romfs, own.folder, mdl2.folder, work)
                    write_piece(mdl2, ptex2, tris2, os.path.join(dest, vfile), (c2[0], floor2, c2[1]))
                    pts2 = [(p[0], p[1] - floor2, p[2]) for t2 in tris2 for v in t2[1] for p in (t2[2][0][v],)]
                    made_runs.append({"want": [round(r[0], 3), round(r[1], 3)], "path": "letsgo/rooms/" + vfile, "whole_tris": of_whole,
                                      "size": [round((max(p[i] for p in pts2) - min(p[i] for p in pts2)) / UNIT, 3) for i in (0, 1, 2)],
                                      "source": mdl2.key + ":" + mdl2.name(bone2), **({"at": list(r[2:])} if len(r) > 2 else {})})
                    log(f"rooms: {name}: {kind} run {r[0]:.2f} x {r[1]:.2f} <- {mdl2.key}:{mdl2.name(bone2)} ({t['place']})")
                if kind == "plant":
                    for v in made_runs:
                        got = room_cover.pots_in_a_row(os.path.join(dest, os.path.basename(v["path"])), v["want"])
                        if got:
                            v["size"] = got
                item["fitted"] = made_runs
                item["worst"] = round(min(min(squeeze(t["e"], t["q"], r)[:2]) for r, t in alts_of[(name, kind)].items()), 3)
            if kind == "rubble" and not item.get("joins"):
                # mansion-rubble (BUG-05ef721b): the one tall rock, repeated, stood as rows of slabs; each run (grouped ones too: the game lays each piece) is a heap instead.
                room_cover.heap_runs(item, os.path.join(dest, file), dest, file[:-4], [p["size"] for p in laid if p["kind"] == kind])
                log(f"rooms: {name}: {kind} made as a heap on each run: " + ", ".join(f"{v['want']} -> {v['size']}" for v in item["fitted"]))
            elif kind in fitted:
                # BUG-cf3f1557: one file a run, made from the piece as written; the largest run's is the kind's own (path, size), the source file goes.
                src_file = os.path.join(dest, file)
                runs_made = []
                for r in fitted[kind]:
                    vfile = f"{file[:-4]}_fit_{round(r[0] * 100)}x{round(r[1] * 100)}.glb"
                    size = room_cover.fitted_piece(src_file, os.path.join(dest, vfile), r, info["letsgo"])
                    if size is None:
                        raise SystemExit(f"rooms: {name}: {kind}: {item['source']} has no part on a base to fit to its runs")
                    runs_made.append({"want": [round(r[0], 3), round(r[1], 3)], "path": "letsgo/rooms/" + vfile, "size": size})
                os.remove(src_file)
                item["path"], item["size"] = runs_made[0]["path"], runs_made[0]["size"]
                item["fitted"] = runs_made
                for k in ("tops", "base_back"):
                    item.pop(k, None)
                worst = [min(min(1.0, v["want"][0] / v["size"][0]), min(1.0, v["want"][1] / v["size"][2])) for v in runs_made]
                item["counted"] = [round(min(1.0, runs_made[0]["want"][0] / runs_made[0]["size"][0]), 3), round(min(1.0, runs_made[0]["want"][1] / runs_made[0]["size"][2]), 3)]
                item["worst"] = round(min(worst), 3)
                log(f"rooms: {name}: {kind} fitted to its runs: " + ", ".join(f"{v['want']} -> {v['size']}" for v in runs_made))
            elif (name, kind) in unbound and info["class"] == "piece" and not frozen(name) and not item.get("joins") and not item.get("whole") and not item.get("scene"):
                # Family R: one choice for each RUN (run_fit): the run the piece fits keeps it, every other run takes the kind's own maker made to its size; nothing of
                # the kind is left for the game to drop, so it is no listed fault. A counter has its own bars.
                how = made_how_for(kind) or "block"
                tint = cell_tone(proto, world.get(name), next((p["cells"] for p in plans[name] if p["kind"] == kind), None))
                maker = functools.partial(MAKERS[how], **({"colour": tint} if how in COLOURED else {}))
                made_runs = run_fit.over_runs(item, runs_of(ch["want"], wants_of.get(kind, [])), maker, dest, file[:-4])
                unbound.pop((name, kind))
                if made_runs:
                    log(f"rooms: {name}: {kind}: no piece fits its runs " + ", ".join(f"{r[0]:.2f} x {r[1]:.2f}" for r in made_runs) + f": made:{how} on each")
            if item.get("whole") and kind not in fitted and info["class"] == "piece" and kind != "counter" and not frozen(name) and wants_of.get(kind):      # a counter's single cells are its bar's
                # furn-fill-true-size (C iii): the one piece over the group is not the art of the kind's single cells elsewhere: each takes a variant of its own size
                made_singles = room_cover.single_runs_of_whole(item, os.path.join(dest, file), dest, file[:-4], wants_of[kind])
                if made_singles:
                    log(f"rooms: {name}: {kind} one piece over its group, and its single runs each its own size: " + ", ".join(f"{v['want']} -> {v['size']}" for v in made_singles))
            if str(item.get("found", "")).startswith("pinned") and twins_of.get(kind):
                item["own_has"] = True
            entry["pieces"][kind] = item
            pin_size = pinned.get(name, {}).get("pieces", {}).get(kind, {}).get("size")
            if pin_size and (name, kind) not in thawed and any(abs(a - b) > 0.0015 for a, b in zip(pin_size, item["size"])):
                raise SystemExit(f"rooms: {name} is a released room: its {kind} was {pin_size} as shipped and the importer made {item['size']}: a rule changed it")
            log(f"rooms: {name}: {kind} <- {item['source']} ({place}), {item['size']}")
        if left_why:
            log(f"rooms: {name}: left, not made: {left_why}")
            left.append((name, left_why))
            continue
        # 0.17.2: a cell that blocks the player is never drawn as open floor. Where a piece's own geometry leaves a blocking cell of
        # its cells open (a counter shorter than its group, a sparse desk), the game stands the room's own piece of that kind over that cell (a counter's run lengthened with its own mesh); a way up that still leaves one is a fault, said here.
        # (A piece the game leaves out, RC-19 `unbound`, covers none of its cells: they are covered with blocks, as its own log says.)
        counter_tone = made_colour(rooms_data, name, "counter") or cell_tone(proto, world.get(name), [c for p in laid if p["kind"] == "counter" for c in p["cells"]] or None)
        bars_for_crushed_counters(name, laid, entry, wants_of, dest, frozen(name), log, colour=counter_tone)
        bare = room_cover.bare_cells(fr, laid, entry, table["kinds"], dest, frozen(name))
        bare = {c: v for c, v in bare.items() if v[0] not in room_cover.NOT_FILLED}
        # A counter with cells to cover, or drawn round a corner, gets its straight bar (counter_bars).
        counter_bars(name, laid, entry, {k for c, (k, share) in bare.items()}, dest, frozen(name), colour=counter_tone)
        screen = entry["pieces"].get("monitor", {})
        if "com_pc_display" in screen.get("source", "") and screen_in_frame(os.path.join(dest, os.path.basename(screen["path"]))):
            log(f"rooms: {name}: monitor: the kit's frame is empty: a dark screen set in it")
        for kind in BLANK_BACKED:
            case = entry["pieces"].get(kind, {})
            if case.get("source", "").startswith("t") and seen_from_behind(laid, kind, room_cover.blocked_cells(fr)):
                two_sided(os.path.join(dest, os.path.basename(case["path"])))
                log(f"rooms: {name}: {kind}: it stands free, seen from behind: a front on each face")
        off = counter_off_its_cells(name, laid, entry, bare, dest, log)
        off = phones_on_stands(name, laid, entry, bare, dest, log) or off
        off = stair_panels(name, entry, dest, log) or off
        if counter_in_one_bar(name, entry, dest, log, colour=counter_tone) or off:      # what the new art covers is measured again
            bare = room_cover.bare_cells(fr, laid, entry, table["kinds"], dest, frozen(name))
            bare = {c: v for c, v in bare.items() if v[0] not in room_cover.NOT_FILLED}
        if counters and "counter" in entry["pieces"]:
            # (after the counter's own rules: their bar stays for the corners, every run of the counter lays its body)
            entry["pieces"]["counter"]["fitted"] = counters
            bare = room_cover.bare_cells(fr, laid, entry, table["kinds"], dest, frozen(name))
            bare = {c: v for c, v in bare.items() if v[0] not in room_cover.NOT_FILLED}
            log(f"rooms: {name}: counter: its own ends and middle on each run: " + ", ".join(f"{v['want']} -> {v['size']}" for v in counters))
        bare = {c: v for c, v in bare.items() if c not in left_to_own(rooms_data, name, plans[name])}
        entry["fill"] = [{"at": [c[0], c[1]], "kind": k, "h": round(min(entry["pieces"].get(k, {}).get("size", [0, 0.9])[1], 0.9), 3)} for c, (k, share) in sorted(bare.items())]
        if bare:
            log(f"rooms: {name}: {len(bare)} blocking cells the pieces leave open are covered by the room's own piece of their kind: {sorted(bare)}")
        for kind, item in entry["pieces"].items():      # rooms-wall-top: nothing hung on the wall stands over its top
            if table["kinds"].get(kind, {}).get("class") != "wall":
                continue
            for one in [item] + item.get("fitted", []):
                got = one.get("path") and os.path.isfile(os.path.join(dest, os.path.basename(one["path"]))) and room_cover.under_the_wall(os.path.join(dest, os.path.basename(one["path"])))
                if got:
                    one["size"] = got[0]
                    if one is item:
                        item["y"] = got[1]
                    log(f"rooms: {name}: {kind}: reached over the wall's top, pressed down to end under it")
        for kind, cells in unaccounted(plans[name], entry):
            log(f"rooms: {name}: ACCOUNT: FireRed's {kind} at {cells} has no piece")
        if own_room_named(name) and fr_box and not room.get("quay"):
            # O6, O7: the room's own floor and sides, and what FireRed has no cell for.
            taken = set()
            for ch in chosen.values():
                if ch["mdl"].key == own.key:
                    taken |= {b for b in (ch["bone"], ch["under"]) if b is not None}
            for (room_name, _), picks in alts_of.items():
                if room_name == name:
                    for t in picks.values():
                        if t["item"][1].key == own.key:
                            taken |= set(t.get("bones", [t["item"][2]]))
            taken = {own.objects[b][0] if b in own.objects else b for b in taken}
            cell_kinds = {fr_kind_at(fr, table, [x, z], rooms_data["corrections"], name) for x, z in walked}
            surfaces = {tuple(c): entry["pieces"]["counter"]["size"][1] for p in plans[name] if p["kind"] == "counter" for c in p["cells"]
                        } if str(entry["pieces"].get("counter", {}).get("source", "")).startswith("made:") else {}
            # D-1403 (a): the seats, tables and plants FireRed has that the room's own model did not already give
            seats = seats_offered(plans[name], entry["pieces"], own.key, frozen(name), room.get("building"))
            dropped = []
            shell, extras = (None, []) if room.get("rule") == "lift" else shell_and_extras(own, texdir, name, plans[name], table["kinds"], fr_box, set(room_kinds.walkable), {tuple(w["at"]) for w in fr.get("warps", [])},
                                             taken, cell_kinds, dest, stem,
                                             people={tuple(n["at"]) for n in fr.get("npcs", [])}, surfaces=surfaces, seats=seats, dropped=dropped)
            if dropped:
                log(f"rooms: {name}: not drawn, nowhere to stand but on a walked cell (D-1403): {dropped}")
            heights = (shell or {}).pop("heights", {})
            for kind in (shell or {}).pop("taken", []):
                log(f"rooms: {name}: {kind}: the room's own, on FireRed's cells (D-1403)")
                del entry["pieces"][kind]
                if kind in heights and table["kinds"][kind].get("stand"):
                    entry["pieces"][kind] = {"joined_into": "extras", "source": room["letsgo"] + ":extras", "stand": heights[kind]}      # one still sits at the seat's height
            if shell and not (shell.get("floor") or shell.get("sides")):
                shell = None
            if shell:
                hung = shell.pop("hung")
                for kind in [k for k in entry["pieces"] if scoped(table["kinds"].get(k, {}), name).get("class") == "wall"]:
                    cells = [tuple(c) for p in plans[name] if p["kind"] == kind for c in p["cells"]]
                    if cells and room_shell.shown_on(kind, cells, hung, fr_box):
                        log(f"rooms: {name}: {kind}: the room's own, on its side: none borrowed")
                        del entry["pieces"][kind]
                        entry.setdefault("shell_shows", []).append(kind)
                entry["shell"] = shell
                log(f"rooms: {name}: its own {'floor, ' if 'floor' in shell else ''}sides {sorted(shell['sides'])}")
            if room.get("building") == "center" and entry.get("fill"):
                entry["fill"], bare_ends = counter_ends(entry["fill"], extras)
                if bare_ends:      # this Center's own model has no ball lamp: the Viridian Center's, Let's Go's too, stands there
                    extras = extras + center_lamps(model(CENTER_LAMP_MODEL), bare_ends, romfs, work, dest, stem, len(extras))
                    log(f"rooms: {name}: the counter's ends take Let's Go's ball lamp: {bare_ends}")
            extras = extras + added_things(rooms_data.get("added", []), name, dest, stem, len(extras))
            # (after every extra has its file's number: a number given again would write over a kept one)
            if not room.get("roof"):
                file_of = lambda path: os.path.join(dest, os.path.basename(path))
                extras, far = beyond_the_walls(extras, (len(fr["tiles"][0]), len(fr["tiles"])), lambda path: glb_box(file_of(path)))
                if far:
                    for e in far:
                        os.remove(file_of(e["path"]))
                    log(f"rooms: {name}: {len(far)} thing(s) wholly outside the walls, not made: {sorted({e['source'] for e in far})}")
            sat = {tuple(c) for p in plans[name] if p["kind"].startswith("walked ") for c in p["cells"]}
            stood, bodies, drawn = [], [], []
            for e in extras:
                if e["source"].startswith("made:"):
                    continue
                path = os.path.join(dest, os.path.basename(e["path"]))
                (ax, az), s = e["at"], e.get("scale", 1.0)
                laid = [(m, [(ax + p[0] * s, p[1] * s, az + p[2] * s) for p in t]) for _, m, t in world_fit.glb_triangles(path, materials=True)]
                xs, ys, zs = ([p[i] for _, t in laid for p in t] for i in (0, 1, 2))
                outline, foot = (min(xs), max(xs), min(zs), max(zs)), min(ys)
                if own_room.in_the_way(laid, set(room_kinds.walkable), sat):
                    stood.append(e)
                    bodies.append((outline, foot, None))
                    os.remove(path)
                else:
                    drawn.append((e, path, laid))
                    if max(ys) - foot > own_room.FLAT_HIGH:
                        bodies.append((outline, foot, (0, 0)))
            for e, path, laid in drawn:      # its top does not stay in the air without it
                if own_room.lay_on(laid, bodies):
                    stood.append(e)
                    os.remove(path)
            if stood:
                extras = [e for e in extras if e not in stood]
                log(f"rooms: {name}: not drawn, standing on floor RED walks on (D-1403): {sorted({e['source'] for e in stood})}")
            if extras:
                entry["extras"] = extras
                log(f"rooms: {name}: {len(extras)} thing(s) FireRed has no cell for: {[e['source'] for e in extras]}")
        if room.get("quay"):
            # D-1389: a harbour is a quay hall (quay_room): the quay's floor, red wall, rails, sea, rocks, gangway and ferry, over the gate's hall
            import quay_room
            if "quay" not in cache_quay:
                cache_quay["quay"] = quay_room.sources(sys.modules[__name__], romfs, work, pier=room["quay"])
            quay_room.dress(entry, fr, plans[name], cache_quay["quay"], dest, name, log=log)
        if own_room_named(name) and name.startswith("SilphCo_"):
            door = shut_door(own, texdir, dest, stem)
            if door:
                entry["shut_door"] = door
                log(f"rooms: {name}: the room's own shutter for the doorways a script shuts")
        ways = doorway_ways(fr, table, rooms_data["corrections"], name, dest, stem) if fr and not room.get("quay") else []      # (a quay hall draws its own way out)
        if ways:
            entry["extras"] = entry.get("extras", []) + ways
            log(f"rooms: {name}: {len(ways)} doorway(s) with their dark opening")
        manifest["rooms"][name] = entry
        for line in clock.lines(name):
            log(line)

    while WAY_NOTES:
        log(WAY_NOTES.pop(0))
    SKIN[0] = None
    return dict(rooms=manifest["rooms"], scaled=scaled, walls=walls, left=left, unbound=unbound, copies=copies)


_RUN = None


def _start_worker(romfs, out, proto, work):
    """A worker process's own RoomRun, over a work folder of its own (it exports the pictures it needs there: no two processes share one)."""
    global _RUN
    _RUN = RoomRun(romfs, out, proto, os.path.join(work, "rooms-%d" % os.getpid()))


def make_one_room(run, room, lines):
    """One room, made by `make_rooms`. A room's own stop is caught and comes back as made["stop"], the line "STOP <room>: <message>", with nothing made for that
    room (its files are written into the rooms' folder only after all rooms are made, so no half of it is there), so one run lists every room that stops and
    makes the others. No memory and a full disk are the run's, not the room's: they are raised."""
    started = time.time()
    try:
        made = make_rooms(run, [room], lines.append)
        # Said with the room's other lines, in the rooms' order (time_line): its seconds, the most its process has held, the pieces it made.
        import par
        made["seconds"], made["peak"] = time.time() - started, par.peak_memory()
        return made
    except (SystemExit, Exception) as stop:
        import errno
        if not COLLECT or isinstance(stop, MemoryError) or (isinstance(stop, OSError) and stop.errno in (errno.ENOSPC, errno.EDQUOT)):
            raise
        WAY_NOTES.clear()
        return dict(rooms={}, scaled=[], walls=[], left=[], unbound={}, copies=[], stop=f"STOP {room['map']}: {stop}", why=f"{type(stop).__name__}: {stop}")


LONG_ROOM = 120      # seconds: a room that took longer says what each of its steps took


class RoomClock:
    """The step clock of one room: `step(name)` says that from now on it is that step; `lines(room)` is one line for each step, only for a room over
    LONG_ROOM. The lines begin "rooms slowest: " so that they reach the setup log as they come, with the slowest rooms' table."""

    def __init__(self, now=time.monotonic):
        self.now, self.marks = now, []

    def step(self, name):
        self.marks.append((name, self.now()))

    def lines(self, room):
        end = self.now()
        if not self.marks or end - self.marks[0][1] <= LONG_ROOM:
            return []
        ends = [t for _, t in self.marks[1:]] + [end]
        return [f"rooms slowest: step {room}: {name}: {e - t:.1f} s" for (name, t), e in zip(self.marks, ends)]


def time_line(name, seconds, peak, pieces):
    """The line a room says when it is made (one per room): the room, its seconds, the most its process has held (commit, bytes) and the pieces it made."""
    return f"rooms time: {name} {seconds:.1f} s, peak {peak} bytes, {pieces} piece(s)"


def slowest_table(rows, n=10):
    """The table of the slowest rooms, one line each, slowest first: rows are (room, seconds, peak bytes, pieces)."""
    ordered = sorted(rows, key=lambda r: (-r[1], r[0]))[:n]
    return [f"rooms slowest: {k + 1:2d}. {m} {s:.1f} s, peak {p / (1 << 30):.2f} GB, {c} piece(s)" for k, (m, s, p, c) in enumerate(ordered)]


def timing_of(made, name):
    """(room, seconds, peak, pieces) of one room's result, or None when it was not timed (a stop, or the one-core run that makes all rooms in one call)."""
    if "seconds" not in made or made.get("stop"):
        return None
    return (name, made["seconds"], made["peak"], sum(len(e.get("pieces", {})) for e in made["rooms"].values()))


def _make_one(room):
    """One room, made in a worker process; its log lines come back with it, for the caller to print in the rooms' order."""
    import par
    lines = []
    try:
        import profile_parts      # FR3D_PROFILE_PARTS=<dir>: this room's own cProfile file; unset, the room is made as ever
        made = profile_parts.run_named(room["map"], lambda: make_one_room(_RUN, room, lines))
    except MemoryError:
        return dict(short=True, name=room["map"], log=lines)      # import-memory-stop: made again alone after the others (again_alone)
    made["log"] = lines
    made["name"] = room["map"]
    return made


def again_alone(rows, results, make, log):
    """import-memory-stop: each room that ran out of memory beside the others is made again with nothing beside it (`make(row)`, a process of its own), in the
    rows' order; a second time, alone, ends the run with the line Setup shows."""
    import par
    for i, made in enumerate(results):
        if not made.get("short"):
            continue
        log(f"rooms: {rows[i]['map']} ran out of memory beside the others: made again alone")
        results[i] = make(rows[i])
        if results[i].get("short"):
            raise par.out_of_memory("rooms: " + rows[i]["map"])
    return results


def files_of(entry):
    """Every file under the rooms' folder a manifest entry names ("letsgo/rooms/<file>"), as paths inside that folder."""
    found = set()
    if isinstance(entry, dict):
        for v in entry.values():
            found |= files_of(v)
    elif isinstance(entry, list):
        for v in entry:
            found |= files_of(v)
    elif isinstance(entry, str) and entry.startswith("letsgo/rooms/"):
        found.add(entry[len("letsgo/rooms/"):])
    return found


def room_names(world):
    """{map id: the room name its map is made from} (world.json's `source`): a row may name a room by the map's id (ssanne_deck is SSAnne_Deck)."""
    return {m["id"]: m["source"] for m in world["maps"]}


def longest_rooms_first(maps_):
    """par.run_ordered's `longest_first` for the rooms (maps_: world.json's maps): the cells of FireRed's plan times the things that stand in
    it (its cells that are not open floor), so a gym or a store floor does not start last and end the stage alone. No file depends on the order."""
    size = {m["source"]: len(m["tiles"]) * len(m["tiles"][0]) * (1 + sum(c != "." for row in m["tiles"] for c in row)) for m in maps_}
    return lambda row: size.get(row["map"], 0)


def rooms_to_update(named, known, old, room_of=None):
    """D-1108: the rooms Setup's update names (FR3D_LETSGO_ROOMS) are made over the rooms the game has, every other room kept as it is.
    Returns the set of rooms to make, or None for a whole run: no room named, a room this importer does not know (a row written before
    rows named rooms by rooms.json's names), or a manifest with nothing to keep. A name that is no room but a map's id stands for that map's room (`room_of`,
    room_names): a row that wrote ids must not make all the rooms for a player who comes from an older version."""
    known = set(known)
    named = {n if n in known else (room_of or {}).get(n, n) for n in named}
    if not named or named - known or not isinstance(old, dict) or not isinstance(old.get("rooms"), dict):
        return None
    return named


def rooms_remade(named, known, old, room_of, upper):
    """`rooms_to_update`, held to the rooms this run can make: with `upper` a named room of any other kind is neither cleared nor made
    (its files and entry stay as they are; a made zone stands in its place). Cleared and not made, its entry would name files that are gone."""
    remade = rooms_to_update(named, known, old, room_of)
    if remade is None or not upper:
        return remade
    return {r["map"] for r in rows_asked([{"map": n} for n in remade], set(), True)}


def files_to_clear(old_rooms, remade):
    """The files only the remade rooms' old entries name: a piece a room no longer makes must not stay behind (a whole run starts empty).
    A file a kept room also names (a picture two rooms of one model share) stays."""
    kept = set()
    for name, entry in old_rooms.items():
        if name not in remade:
            kept |= files_of(entry)
    gone = set()
    for name, entry in old_rooms.items():
        if name in remade:
            gone |= files_of(entry)
    return sorted(gone - kept)


def merged_update(old, made_rooms, left, unbound, order, remade):
    """The manifest of an update (D-1108) as a whole run writes it: each room in rooms.json's order, a remade room's new entry (or none,
    if it is no longer built) and every other room's old one; the rooms left and the pieces below the bound likewise, in a whole run's order.
    `left` is this run's [(room, why)], `unbound` its {(room, kind): scale}."""
    rooms = {}
    for name in order:
        if name in remade:
            if name in made_rooms:
                rooms[name] = made_rooms[name]
        elif name in old["rooms"]:
            rooms[name] = old["rooms"][name]
    rank = {name: i for i, name in enumerate(order)}
    left_all = [(e["map"], e["why"]) for e in old.get("left", []) if e["map"] not in remade] + list(left)
    left_all.sort(key=lambda e: rank.get(e[0], len(rank)))
    unbound_all = {(e["map"], e["kind"]): e["scale"] for e in old.get("unbound", []) if e["map"] not in remade}
    unbound_all.update(unbound)
    return rooms, left_all, unbound_all


def copy_picture(source, target, how):
    if how == ["wall"]:
        plain_wall(source, target)
    else:
        shutil.copy2(source, target)


def rows_asked(rows, only, upper):
    """rooms.json's rows a run makes: those FR3D_ONLY_ROOMS names, if any; with `upper` (Setup, a made world) the Pokemon Centers' upper
    floors alone, the only rooms the game still builds: a made zone stands in every other room's place."""
    return [r for r in rows if (not only or r["map"] in only) and (not upper or r["map"].endswith("_PokemonCenter_2F"))]


def import_rooms(romfs, out, proto=PROTO, log=print):
    """Every room of rooms.json (the ones FR3D_ONLY_ROOMS names, if it is set), by every core but one: each room is made by one process
    and the results are joined in the rooms' own order, so the files and rooms.json are those of one core (FR3D_IMPORT_WORKERS=1:
    one process, the rooms one after another). How many rooms are made at once is decided as they are made, from the most a worker has
    held (par.MemoryGate: the first room alone, then as many as the PC's commit free holds). Setup shows a line "rooms: <room> (n of N)"
    as each room begins (one core) or is made."""
    import par
    rooms_data = load_json(os.path.join(proto, "rooms.json"))
    material_anim.survey(romfs, log)
    work = os.path.join(HERE, "work")
    dest = os.path.join(out, "rooms")
    os.makedirs(dest, exist_ok=True)
    rows = rows_asked(rooms_data["rooms"], ONLY, os.environ.get("FR3D_LETSGO_UPPER_ROOMS") == "1")
    # D-1108: an update names the rooms its rows change; the others keep what the game has. Anything it cannot read makes every room.
    named = [n for n in os.environ.get("FR3D_LETSGO_ROOMS", "").split(",") if n]
    old = None
    if named:
        try:
            old = load_json(os.path.join(dest, "rooms.json"))
        except (OSError, ValueError):
            old = None
        remade = rooms_remade(named, [r["map"] for r in rooms_data["rooms"]], old, room_names(load_json(game_data.data_file("world.json", proto))),
                              os.environ.get("FR3D_LETSGO_UPPER_ROOMS") == "1")
        if remade is None:
            log(f"rooms: FR3D_LETSGO_ROOMS names {sorted(set(named))}: a room this importer does not make, or no manifest to keep, so every room is made")
            old = None
            for entry in os.listdir(dest):
                path = os.path.join(dest, entry)
                shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)
        else:
            # D-1426: a file a finished room of a stopped run wrote is not cleared: it is that room's new one
            kept_files = set().union(*[got[1] for got in (goes_on.read(dest, name) for name in remade) if got]) if goes_on.on() else set()
            for f in files_to_clear(old["rooms"], remade):
                if f not in kept_files and os.path.isfile(os.path.join(dest, f)):
                    os.remove(os.path.join(dest, f))
            rows = [r for r in rows if r["map"] in remade]
            log(f"rooms: making {len(rows)} of {len(rooms_data['rooms'])} rooms (FR3D_LETSGO_ROOMS: {sorted(remade)}); every other room is kept as the game has it")
    # D-1426: the rooms a stopped run finished are taken as they are.
    taken = {r["map"]: got[0] for r in rows for got in [goes_on.read(dest, r["map"]) if goes_on.on() else None] if got}
    if taken:
        log(f"rooms: {len(taken)} rooms were finished by the run that stopped: kept")
    every, rows = rows, [r for r in rows if r["map"] not in taken]
    count = [0]

    def whole(name, made):
        """The room's pictures copied and its record written, as soon as it is made."""
        if not goes_on.on() or made.get("stop") or made.get("short"):
            return
        for source, target, *how in made["copies"]:
            copy_picture(source, target, how)
        files = files_of(made["rooms"]) | {os.path.relpath(target, dest).replace(os.sep, "/") for _, target, *_ in made["copies"]}
        goes_on.record(dest, name, made, files)

    def said(name):
        count[0] += 1
        print(f"rooms: {name} ({count[0]} of {len(rows)})", flush=True)

    n = par.workers(len(rows))      # the cores; how many rooms are made at once within it is measured as they are made (par.MemoryGate)
    if n <= 1 and COLLECT:
        run = RoomRun(romfs, out, proto, work)
        results = []
        for row in rows:
            said(row["map"])
            lines = []
            made = make_one_room(run, row, lines)
            for line in lines:
                log(line)
            made["name"] = row["map"]
            whole(row["map"], made)
            t = timing_of(made, row["map"])
            if t:
                log(time_line(*t))
            results.append(made)
    elif n <= 1:
        results = [make_rooms(RoomRun(romfs, out, proto, work), rows, log, said)]
    else:
        def finished(i, row, made):
            if made.get("short"):
                return
            for line in made["log"]:
                log(line)
            whole(row["map"], made)
            said(row["map"])
            t = timing_of(made, row["map"])
            if t:
                log(time_line(*t))
        results = par.run_ordered(_make_one, rows, n, finished=finished, initializer=_start_worker, initargs=(romfs, out, proto, work), memory=True, gate='rooms',
                                  longest_first=longest_rooms_first(load_json(game_data.data_file("world.json", proto))["maps"]))

        def make(row):
            with par.pool(1, _start_worker, (romfs, out, proto, work)) as ex:
                made = ex.submit(_make_one, row).result()
            finished(None, row, made)
            return made
        results = again_alone(rows, results, make, log)
    if taken:      # back in rooms.json's order, the rooms kept among those made
        made_now = {made.get("name"): made for made in results}
        if None in made_now:      # one process made the rest as one (a developer's run)
            results = list(taken.values()) + results
        else:
            results = [taken.get(r["map"]) or made_now[r["map"]] for r in every]
        rows = every
    for line in slowest_table([t for t in (timing_of(made, made["name"]) for made in results if "seconds" in made) if t]):
        log(line)
    stops = [made["stop"] for made in results if made.get("stop")]
    ROOM_STOPS[:] = [(made["name"], made["why"]) for made in results if made.get("stop")]
    if stops:
        for line in stops:
            log(line)
        log(f"rooms: {len(stops)} of {len(rows)} rooms stop; the others are made")
    manifest = {"rooms": {}}
    scaled, walls, left, unbound, copies = [], [], [], {}, []
    for made in results:
        manifest["rooms"].update(made["rooms"])
        scaled += made["scaled"]
        walls += made["walls"]
        left += made["left"]
        unbound.update(made["unbound"])
        copies += made["copies"]
    for source, target, *how in copies:
        copy_picture(source, target, how)
    for stale in glob.glob(os.path.join(work, "rooms-*")):
        shutil.rmtree(stale, ignore_errors=True)
    if old is not None:
        manifest["rooms"], left, unbound = merged_update(old, manifest["rooms"], left, unbound, [r["map"] for r in rooms_data["rooms"]], set(r["map"] for r in rows) - {name for name, _ in ROOM_STOPS})      # a stopped room keeps the entry it had
    with open(os.path.join(dest, "rooms.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(manifest, f, indent=1)
    for room, why in end_checks({"rooms": {r["map"]: manifest["rooms"][r["map"]] for r in rows if r["map"] in manifest["rooms"]}}):      # the rooms this run made: a kept one is as the game has it
        log(f"STOP {room}: {why}")
        ROOM_STOPS.append((room, why))
    log(f"rooms: pieces squeezed past a half on an axis (width, depth; height kept): {len(scaled)} {scaled}")
    changed = [(n, before, t) for n, t, before in walls if before and before != t]
    log(f"rooms: wall pictures by shape: {len(walls)} rooms; differing from the part called wall: {len(changed)} {changed}; "
        f"rooms with no part called wall: {[n for n, t, before in walls if not before]}")
    log(f"rooms: rooms left: {len(left)} {left}")
    manifest["left"] = [{"map": n, "why": w} for n, w in left]
    manifest["unbound"] = [{"map": n, "kind": k, "scale": round(s, 3)} for (n, k), s in sorted(unbound.items())]
    log(f"rooms: pieces below the squeeze bound (RC-19; the game leaves each out, its cells show blocks, and builds the rest of its room; a released room keeps it): {len(unbound)} {sorted((n, k, round(s, 2)) for (n, k), s in unbound.items())}")
    built = len(manifest["rooms"])
    log(f"rooms: {built} of {len(rooms_data['rooms'])} rooms made")
    with_anim = {n: [k for k, p in r.get("pieces", {}).items() if p.get("anim")] for n, r in manifest["rooms"].items()}
    with_anim = {n: ks for n, ks in with_anim.items() if ks}
    log(f"rooms: pieces with their own material animation: {sum(len(ks) for ks in with_anim.values())} piece(s) in {len(with_anim)} of {built} rooms")
    material_anim.pack_files(romfs, kit_model_names(romfs), log)
    # To pin the next release's rooms: FR3D_WRITE_RELEASED_PLANS=Room_A,Room_B names them; their plan (room-plans.json) and
    # the parts and sizes of this import are written into room-plans-released.json (then flag them "released" in rooms.json).
    wanted = [n for n in os.environ.get("FR3D_WRITE_RELEASED_PLANS", "").split(",") if n]
    if wanted:
        path = os.path.join(proto, "room-plans-released.json")
        data = load_json(path)
        plans = load_json(os.path.join(proto, "room-plans.json"))["rooms"]
        for n in wanted:
            if n not in manifest["rooms"]:
                raise SystemExit(f"rooms: FR3D_WRITE_RELEASED_PLANS names {n}, which this import did not make")
            pieces = {}
            for kind, v in manifest["rooms"][n]["pieces"].items():
                e = {"source": v["source"]}
                hand = next((c for c in rooms_data["corrections"] if row_in(c, n) and c.get("piece") == v["source"]), None)
                if hand and "piece_cells" in hand:
                    e["piece_cells"] = hand["piece_cells"]
                if hand and hand.get("include_support") is False:
                    e["include_support"] = False
                if "joined_into" in v:
                    e["joined_into"] = v["joined_into"]
                else:
                    e["size"] = v["size"]
                    if "grouping" in v:
                        e["grouping"] = v["grouping"]
                    if "joins" in v:
                        e["joins"] = v["joins"]
                    if v.get("whole"):
                        e["whole"] = v["squeeze"]
                pieces[kind] = e
            data["rooms"][n] = {"plan": plans[n], "pieces": pieces}
        data["rooms"] = dict(sorted(data["rooms"].items()))
        with open(path, "w", encoding="utf-8", newline=chr(10)) as f:
            f.write(json.dumps(data, indent=1) + chr(10))
        log(f"rooms: pinned {wanted} in room-plans-released.json")
    return manifest


def round_window_piece(out, w, d, colour=None):
    """The Fighting Dojo's round window (R15: FireRed's shape, Let's Go has none): a wooden ring, pale glass and two crossed bars, hung on the wall behind its
    cells with its middle 1.6 up. Facing south like the other makers."""
    r, hz, cy = max(min(w, 1.0) - 0.16, 0.3) / 2, max(d, 0.1) / 2, 1.6
    wood = (0.40, 0.25, 0.15, 1.0)
    ring = [("disc", 0.0, cy, -hz + 0.02, r, 0.04, 24)]
    glass = [("disc", 0.0, cy, -hz + 0.045, r * 0.8, 0.01, 24)]
    bars = [((-r * 0.8, cy - 0.02, -hz + 0.05), (r * 0.8, cy + 0.02, -hz + 0.06)), ((-0.02, cy - r * 0.8, -hz + 0.05), (0.02, cy + r * 0.8, -hz + 0.06))]
    return _made_parts(out, [("frame", wood, ring), ("glass", (0.62, 0.80, 0.90, 1.0), glass), ("bars", wood, bars)])


def quay_rail_piece(out, w, d, colour=None):
    """D-1389: stands for a run of a harbour's rail until the room is dressed (quay_room.dress lays the handrail at its place and takes this file's place)."""
    return _made_parts(out, [("rail", tone(colour, (0.22, 0.61, 0.45, 1.0)), [((-w / 2, 0.6, -0.1), (w / 2, 0.72, 0.1))])])


MAKERS.update({"microscope": microscope_piece, "rug": rug_piece, "round_window": round_window_piece, "quay_rail": quay_rail_piece, "stairs_down": stairs_down_piece, "cabinet": cabinet_piece, "lab_machine": lab_machine_piece, "beam": beam_piece, "door": door_piece, "doorway": doorway_piece, "porthole": porthole_piece, "machine": machine_piece, "statue": statue_piece, "firstaid": firstaid_piece, "barrel": barrel_piece, "plaque": plaque_piece, "menu_slips": menu_slips_piece, "slim_bin": slim_bin_piece, "book_table": book_table_piece, "plinth": plinth_piece, "console": console_piece, "table_computer": table_computer_piece, "game_box": game_box_piece, "rack": rack_piece, "network": network_machine_piece, "rail": rail_piece, "conveyor": conveyor_piece, "fish_tank": fish_tank_piece, "stove": stove_piece, "flower_vase": flower_vase_piece, "orb_lamp": orb_lamp_piece, "glass_screen": glass_screen_piece, "crest": crest_piece,
               "crate": crate_piece, "block": block_piece, "elevator": elevator_door_piece, "pc": pc_piece, "papers": papers_piece, "table": table_piece, "counter": counter_piece, "monitor": monitor_piece,
               "fridge": fridge_piece, "panel": panel_piece, "lamp_rail": lamp_rail_piece, "pillar": pillar_piece, "drum": drum_piece, "vent": vent_piece, "cable": cable_piece, "escalator_up": escalator_up_piece, "escalator_down": escalator_down_piece, "stairs_up": stairs_up_piece, "armchair": armchair_piece, "settee": settee_piece, "lounger": lounger_piece, "register": register_piece, "stool": stool_piece, "telephone": telephone_piece, "low_bed": low_bed_piece,
               "plant": plant_piece, "shutter": shutter_piece, "binoculars": binoculars_piece, "rubble": rubble_piece, "gold_grave": gold_grave_piece, "diary": diary_piece, "food": food_piece, "sign": sign_piece, "office_desk": office_desk_piece, "pool": pool_piece, "shelf": shelf_piece, "wall_lamp": wall_lamp_piece, "lamp_post": lamp_post_piece, "stair_panel": stair_panel_piece, "lift_house": lift_house_piece})


def wall_tinted(rooms_data, name, tint):
    """The room's wall tint: the model's own `tint` (or None) times the colour a `wall_tints` row gives the room (the Pokemon Tower's purple)."""
    row = rooms_data.get("wall_tints", {}).get(name)
    if not row:
        return tint
    return [round(a * b, 3) for a, b in zip(tint or (1.0, 1.0, 1.0), row)]


def made_how(rooms_data, name, kind):
    """How the rooms table's `made_by_rule` list has this kind of this room made (`machine`, `statue`), or None: the room's own model has no part of the kind,
    so the piece is made by rule on FireRed's cells, whatever the pinned release or the search would have taken from another room."""
    for r in rooms_data.get("made_by_rule", []):
        if r["map"] == name and r["kind"] == kind:
            return r["how"]
    return None


def made_extra(rooms_data, name, kind):
    """What a `made_by_rule` row tells its maker beside the size: `without`, the cells along a run it leaves empty."""
    return {"without": tuple(r["without"]) for r in rooms_data.get("made_by_rule", []) if r["map"] == name and r["kind"] == kind and r.get("without")}


def left_to_own(rooms_data, name, plan):
    """The cells a `without` row leaves to the room's own thing: the game fills none of them with a copy of the made piece."""
    out = set()
    for p in plan:
        skip = made_extra(rooms_data, name, p["kind"]).get("without", ())
        cells = sorted(tuple(c) for c in p["cells"])
        out |= {cells[i] for i in skip if i < len(cells)}
    return out


def piece_how(rooms_data, name, kind, made_by_how, info):
    """The maker of a made piece: the rooms table's row for this room, else a flat wall thing's own maker (`FLAT_WALL`: the maker its name gives is a box, which
    stood for a gym's crest and a lift's lamp rail), else the one its name gives (`made_by_how`), else the kind table's."""
    return made_how(rooms_data, name, kind) or (info.get("made") if info.get("made") in FLAT_WALL else None) or made_by_how.get(kind) or info["made"]


def row_in(c, name):
    """A corrections row of room `c["map"]` also holds for the rooms it names in `also` (the same donor, tileset and tile ids on that cell: the two Day Cares)."""
    return c["map"] == name or name in c.get("also", ())


def doorway_ways(fr, table, corrections, name, dest, stem):
    """ROOMS-WHOLE row 12 (BUG-ad83c165): the way through a doorway's frame (the gates of Routes 5 to 8 and the others) is a notch in the back wall with
    its mat and nothing in it. FireRed draws the dark opening there: the made doorway, on the notch's back face. Returns the extras."""
    w = len(fr["tiles"][0])
    solid = lambda x, z: x < 0 or x >= w or z < 0 or fr["cells"][z * w + x] >> 10 & 3 != 0
    out = []
    for x, z in sorted(tuple(one["at"]) for one in fr.get("warps", [])):
        if not solid(x, z) and solid(x, z - 1) and solid(x - 1, z) and solid(x + 1, z) and fr_kind_at(fr, table, (x, z), corrections, name) == "doorway":
            file = f"{stem}_doorway_{x}_{z}.glb"
            os.makedirs(dest, exist_ok=True)
            doorway_piece(os.path.join(dest, file), 1.0, 0.2)
            out.append({"path": "letsgo/rooms/" + file, "at": [x + 0.5, z], "turn": 0, "scale": 1.0, "source": "made:doorway"})
    return out


def fr_kind_at(fr, table, at, corrections=(), name=None):
    """The kind of the cell: a corrections row naming its kind first (the same rule `kinds_of` reads), else its metatile's."""
    for c in corrections:
        if c["map"] == name and tuple(c["at"]) == tuple(at) and c.get("kind"):
            return c["kind"]
    w = len(fr["tiles"][0])
    v = fr["cells"][at[1] * w + at[0]]
    if fr["behaviors"][at[1] * w + at[0]] == MB_COUNTER:
        return "counter"   # FireRed's behaviour names a counter (rooms.rs cell_kind)
    mid = v & 0x3FF
    ts = fr["tilesets"][1 if mid >= PRIMARY_COUNT else 0]
    for row in table["rows"]:
        if row["tileset"] == ts and "%03x" % mid in row["ids"]:
            return row["kind"]
    return None


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    import profile_parts      # FR3D_PROFILE_PARTS=<dir>: one cProfile file for this process (`parent`); unset, the import runs as ever
    profile_parts.run_named("parent", lambda: import_rooms(sys.argv[1], sys.argv[2]))
    if ROOM_STOPS:      # stop-named-not-fatal: the same lines and exit code as the field importer's (stopped.py)
        for name, why in ROOM_STOPS:
            print(f"STOPPED MAP {name}: step rooms: {why}", flush=True)
        print(f"{len(ROOM_STOPS)} map(s) stopped, not whole: {', '.join(sorted(n for n, _ in ROOM_STOPS))}", flush=True)
        sys.exit(3)
