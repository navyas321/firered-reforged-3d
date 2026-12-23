"""A room that has its own room in Let's Go is made of that room's own things (design own rooms, O1 to O5). The rules are here; the importer's model
(`Model`: m["bones"], extent, triangles) is given in, so a made-up model can be given too."""


def up_area(model, part):
    """The upward-facing (level) area of a part and what is under it, in model units squared."""
    total = 0.0
    for mi, f, cols, nr in model.triangles([part]):
        a, b, c = (cols[0][v] for v in f)
        u, w = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        size = (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5
        if size > 1e-6 and abs(n[1]) / size >= 0.95:
            total += size / 2
    return total


def floor_parts(model, is_floor, level, reach):
    """O1: the parts named a floor whose top lies within `reach` of the floor's `level`: the floor one walks, not a gallery over the room.
    [(part, extent)]."""
    out = []
    for i, b in enumerate(model.m.get("bones", ())):
        if is_floor(b["name"]):
            e = model.extent([i])
            if e and abs(e[1][1] - level) <= reach:
                out.append((i, e))
    return out


def floor_part(model, parts):
    """O1: of `floor_parts`, the one with the most upward-facing area (a rim's box is larger than the tiles it goes round); None for none."""
    return max(parts, key=lambda p: up_area(model, p[0]))[0] if parts else None


def extent_top(model, parts):
    """The top of the part of `parts` with the most upward-facing area."""
    return max(parts, key=lambda p: up_area(model, p[0]))[1][1][1]


def joined(cells):
    """The largest set of `cells` joined side to side."""
    left, best = set(cells), set()
    while left:
        group, todo = set(), [left.pop()]
        while todo:
            x, y = todo.pop()
            group.add((x, y))
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in left:
                    left.remove(n)
                    todo.append(n)
        best = max(best, group, key=len)
    return best


def floor_box(parts):
    """O1: the room's bounds, ((x0, x1), (z0, z1)) of all the floor parts at that level; None for none."""
    if not parts:
        return None
    return ((min(e[0][0] for _, e in parts), max(e[0][1] for _, e in parts)),
            (min(e[2][0] for _, e in parts), max(e[2][1] for _, e in parts)))


# O3 (with D-1364's change): a room fits its model when both scales lie in SCALE and within ALIKE of each other.
SCALE, ALIKE = (0.75, 1.40), 1.45


def fit(model_box, firered_box, unit):
    """O3: the model's floor box (model units) laid onto FireRed's floor box (cells): ((sx, sz), lay), or None where the room does not fit.
    `lay(x, z)` is a model point's place in FireRed's cells. Both boxes are ((x0, x1), (z0, z1))."""
    (mx0, mx1), (mz0, mz1) = model_box
    (fx0, fx1), (fz0, fz1) = firered_box
    sx, sz = (fx1 - fx0) / ((mx1 - mx0) / unit), (fz1 - fz0) / ((mz1 - mz0) / unit)
    if not (SCALE[0] - 1e-9 <= sx <= SCALE[1] + 1e-9 and SCALE[0] - 1e-9 <= sz <= SCALE[1] + 1e-9) or max(sx, sz) / min(sx, sz) > ALIKE + 1e-9:
        return None
    return (sx, sz), lambda x, z: (fx0 + (x - mx0) / unit * sx, fz0 + (z - mz0) / unit * sz)


# Cause 3: how far a room's own walls are stretched along FireRed's where the floors do not fit.
STRETCH = (0.5, 2.0)


def along_walls(model_box, firered_box, unit):
    """(x, z) of the model -> its place in FireRed's cells with the model's floor box stretched onto FireRed's, for the walls of a room that does not
    fit; None where one way is stretched past STRETCH."""
    (mx0, mx1), (mz0, mz1) = model_box
    (fx0, fx1), (fz0, fz1) = firered_box
    sx, sz = (fx1 - fx0) / ((mx1 - mx0) / unit), (fz1 - fz0) / ((mz1 - mz0) / unit)
    if not all(STRETCH[0] - 1e-9 <= s <= STRETCH[1] + 1e-9 for s in (sx, sz)):
        return None
    return lambda x, z: (fx0 + (x - mx0) / unit * sx, fz0 + (z - mz0) / unit * sz)


def outlines(model_box, firered_box, unit):
    """O3 and N3: (lay((x0, x1), (z0, z1)) -> a thing's outline in FireRed's cells, whether the room fits). A room that does not fit is laid by its
    corners: the thing keeps its own size and its distance to the nearer wall each way, and in the middle third of a side its share along it."""
    fitted = fit(model_box, firered_box, unit)
    if fitted:
        lay = fitted[1]
        return (lambda xs, zs: tuple(zip(lay(xs[0], zs[0]), lay(xs[1], zs[1])))), True

    def along(q, model, cells):
        (m0, m1), (f0, f1) = model, cells
        size, middle = (q[1] - q[0]) / unit, (q[0] + q[1]) / 2
        share = (middle - m0) / (m1 - m0)
        if share < 1 / 3:
            at = f0 + (q[0] - m0) / unit
        elif share > 2 / 3:
            at = f1 - (m1 - q[1]) / unit - size
        else:
            at = f0 + share * (f1 - f0) - size / 2
        return at, at + size
    return (lambda xs, zs: (along(xs, model_box[0], firered_box[0]), along(zs, model_box[1], firered_box[1]))), False


def words(name_words, material):
    """O4a: a thing's words: its name's (K1) and the first word of the material most of its triangles wear (a hash-named counter in `counter02_x`)."""
    first = next((w for w in material.lower().replace("-", "_").split("_") if w), "")
    return set(name_words) | {first.rstrip("0123456789")} - {""}


def at_place(box, cells):
    """O4c: whether a thing's laid outline ((x0, x1), (z0, z1), in cells) meets the run's cells grown by one cell."""
    (x0, x1), (z0, z1) = box
    return any(x0 < c + 2 and x1 > c - 1 and z0 < r + 2 and z1 > r - 1 for c, r in cells)


def parts_named(names, rows):
    """The parts a kind's row names for a thing with no word: {part: [its name, its materials']}, taken where one of them starts with one of `rows`."""
    return [part for part, mine in names.items() if any(n.lower().startswith(r) for n in mine for r in rows)]


def stands_in(cells, parts):
    """O4a by place and size: the part that stands on a run's `cells` where none carries the run's word: {part: (laid outline ((x0, x1), (z0, z1)), height)},
    in cells. A standing thing (a cell high or more), most of its outline on the cells; the one that covers the most of them. None: there is none."""
    best, most = None, 0.0
    for part, (((x0, x1), (z0, z1)), high) in parts.items():
        area = max(x1 - x0, 1e-6) * max(z1 - z0, 1e-6)
        over = sum(max(0.0, min(x1, c + 1) - max(x0, c)) * max(0.0, min(z1, r + 1) - max(z0, r)) for c, r in cells)
        if high >= 1.0 and over >= area / 2 and over * high > most:
            best, most = part, over * high
    return best


def reached(walk, ways):
    """The cells of `walk` the player comes to from a way of the room (`ways`: its warps); all of `walk` where no way meets it. What stands on the
    others (behind a counter) is seen and never walked into."""
    seen = {c for c in ways if c in walk}
    todo = list(seen)
    while todo:
        x, y = todo.pop()
        for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if n in walk and n not in seen:
                seen.add(n)
                todo.append(n)
    return seen or set(walk)


def twins(runs, things, cost):
    """O4c: one thing for each run. A run: {"kind", "words", "class", "cells": [(x, y)]}; a thing: {"words", "class", "box": its laid outline}.
    Every (run, thing) pair with a word of the run's kind and of its class is ranked, at its place first, then `cost(thing, run)`, then the way
    between them; pairs are taken best first over the whole room, a thing to one kind only (it may serve several runs of it).
    Returns {run's number: thing's number}."""
    def away(t, r):
        (x0, x1), (z0, z1) = things[t]["box"]
        cx = sum(c for c, _ in runs[r]["cells"]) / len(runs[r]["cells"]) + 0.5
        cz = sum(z for _, z in runs[r]["cells"]) / len(runs[r]["cells"]) + 0.5
        return (((x0 + x1) / 2 - cx) ** 2 + ((z0 + z1) / 2 - cz) ** 2) ** 0.5
    pairs = sorted((not at_place(t["box"], r["cells"]), cost(t, r), away(j, i), i, j)
                   for i, r in enumerate(runs) for j, t in enumerate(things) if t["class"] == r["class"] and set(r["words"]) & set(t["words"]))
    got, kind_of = {}, {}
    for *_, i, j in pairs:
        if i not in got and kind_of.get(j, runs[i]["kind"]) == runs[i]["kind"]:
            got[i], kind_of[j] = j, runs[i]["kind"]
    return got


# O5: a thing larger than its cells is scaled whole down to WHOLE with its proportions; else cut by a window of its cells; else scaled down to LOW.
WHOLE, LOW = 0.75, 0.5


def fit_to_cells(size, cells, lumps):
    """O5: how a thing of `size` (width, depth) stands on `cells` (width, depth), all in cells: ("whole", scale) scaled whole, proportions kept, when
    that is WHOLE or more; else ("window", ((x0, x1), (z0, z1))) at its own size under a window of the cells laid where it holds the most of the
    thing's area (the importer cuts it there, clip_to_window) when that is half or more; else ("whole", scale) down to LOW; else ("made", None).
    `lumps`: the thing's lumps as (x0, x1, z0, z1, area)."""
    scale = min(1.0, cells[0] / max(size[0], 1e-6), cells[1] / max(size[1], 1e-6))
    if scale >= WHOLE - 1e-9:
        return "whole", scale
    w, d = min(cells[0], size[0]), min(cells[1], size[1])

    def held(x, z):
        total = 0.0
        for x0, x1, z0, z1, area in lumps:
            share_x = max(0.0, min(x1, x + w) - max(x0, x)) / (x1 - x0) if x1 > x0 else float(x <= x0 <= x + w)
            share_z = max(0.0, min(z1, z + d) - max(z0, z)) / (z1 - z0) if z1 > z0 else float(z <= z0 <= z + d)
            total += area * share_x * share_z
        return total
    edges = sorted(lumps, key=lambda p: -p[4])[:16]      # (the window's places: at the edges of the largest; every edge of hundreds of lumps was minutes a room)
    xs = {v for x0, x1, *_ in edges for v in (x0, x1 - w)}
    zs = {v for _, _, z0, z1, _ in edges for v in (z0, z1 - d)}
    best = max(((held(x, z), -x, -z, x, z) for x in xs for z in zs), default=None)
    if best and best[0] >= sum(a for *_, a in lumps) / 2:
        return "window", ((best[3], best[3] + w), (best[4], best[4] + d))
    return ("whole", scale) if scale >= LOW - 1e-9 else ("made", None)


def bar_on(cells, lumps, outline, others=()):
    """The bar of a part that holds a room's counters standing on the run `cells`: the box ((x0, x1), (z0, z1), as the lumps are given) round the lumps whose
    middle, laid by `outline(xs, zs)`, is within a cell of the run and no nearer to one of the `others` runs. None: no lump is."""
    def away(run, x, z):
        dx = max(min(c for c, _ in run) - x, x - max(c for c, _ in run) - 1, 0)
        dz = max(min(r for _, r in run) - z, z - max(r for _, r in run) - 1, 0)
        return (dx * dx + dz * dz) ** 0.5
    mine = []
    for a, b, c, d, _ in lumps:
        (p, q), (r, s) = outline((a, b), (c, d))
        at = away(cells, (p + q) / 2, (r + s) / 2)
        if at <= 1 and all(at <= away(o, (p + q) / 2, (r + s) / 2) for o in others):
            mine.append((a, b, c, d))
    return ((min(m[0] for m in mine), max(m[1] for m in mine)), (min(m[2] for m in mine), max(m[3] for m in mine))) if mine else None


def words_carried(bone, found, carried, under):
    """O4b: the words of the thing `bone` with those of the things that ride on it: a TV's stand is a TV too. `found`: [(part, extent, words)];
    `carried`: {part: its riders}; `under(part)`: the part and the parts under it."""
    riding = set(carried.get(bone, []))
    out = set(next(w for b, _, w in found if b == bone))
    for b, _, w in found:
        if b != bone and riding & set(under(b)):
            out |= w
    return out


def from_door(field, model_box, firered_box, ways, unit):
    """N1: the outline, in FireRed's cells, of a floor's field ((x0, x1), (z0, z1), model units) laid at true size from the door's axis: across from the
    middle of the ways (FireRed's, else the floor's middle) as far as it is from the model's middle, and as far from the near wall as in the model."""
    (x0, x1), (z0, z1) = field
    (mx0, mx1), (_, mz1) = model_box
    (fx0, fx1), (_, fz1) = firered_box
    door = sum(x for x, _ in ways) / len(ways) + 0.5 if ways else (fx0 + fx1) / 2
    across = (mx0 + mx1) / 2
    return (door + (x0 - across) / unit, door + (x1 - across) / unit), (fz1 - (mz1 - z0) / unit, fz1 - (mz1 - z1) / unit)


def pin_or_twin(pin, twin, twin_fits):
    """O8: what a released room's run takes: its own thing where it fits, else what it shipped with, else None (today's search, then the maker)."""
    return twin if twin is not None and twin_fits else pin


# O7: what Let's Go has and FireRed has no cell for.
def slide_onto(length, width, at, held):
    """O7: where a hung thing `width` wide whose middle Let's Go puts at `at` (cells along a wall `length` long) hangs: slid the least way onto a
    stretch no FireRed wall thing holds (`held`: (from, to)); None when there is no such stretch."""
    spots, end = [], 0.0
    for lo, hi in sorted(held) + [(length, length)]:
        if lo - end >= width - 1e-9:
            spots.append(min(max(at - width / 2, end), lo - width))
        end = max(end, hi)
    return min(spots, key=lambda s: abs(s + width / 2 - at)) + width / 2 if spots else None


def under_a_sheet(model, foot, bodies):
    """rooms-sheets: what became of the thing under a flat top of outline `model` (x0, x1, z0, z1) and height `foot`: (its shift,), (None,) where it is not
    drawn, or None where no standing thing is under at least half of the top. `bodies`: (outline, foot, shift or None)."""
    x0, x1, z0, z1 = model
    area = max(x1 - x0, 1e-6) * max(z1 - z0, 1e-6)
    over = [(max(min(x1, b) - max(x0, a), 0) * max(min(z1, d) - max(z0, c), 0), shift) for (a, b, c, d), low, shift in bodies if low < foot]
    best = max(over, key=lambda o: (o[0], o[1] is not None), default=(0, None))
    return (best[1],) if best[0] >= 0.5 * area else None


def stands_on_blocked(box, blocked, held):
    """O7: whether a standing thing of laid outline `box` ((x0, x1), (z0, z1), in cells) may be drawn: every cell under it is blocked
    (`blocked(x, z)`) and holds no piece (`held`: cells)."""
    (x0, x1), (z0, z1) = box
    cells = [(x, z) for x in range(int(x0 + 1e-6), int(x1 - 1e-6) + 1) for z in range(int(z0 + 1e-6), int(z1 - 1e-6) + 1)]
    return all(blocked(*c) and c not in held for c in cells)


# rooms-read-b: a thing whose foot is this far up (cells) stands on a desk or on a wall shelf, not on the floor: it is none of FireRed's floor furniture.
OFF_FLOOR = 0.5
FLOOR_KINDS = ("plant", "cupboard", "bookshelf", "dresser", "display case", "table", "desk", "stool", "seat", "chair", "sofa", "bed")


def off_floor(kind, foot):
    """Whether a thing of Let's Go's whose foot is `foot` cells over the floor cannot stand as FireRed's `kind`: a kitchen jar on a shelf stood as a
    house's cupboard and plants, a vase on the desk as a cabin's potted plant."""
    return foot > OFF_FLOOR and kind.endswith(FLOOR_KINDS)


def turn_to_run(q, side_turn, size, run):
    """The quarter turns for a thing of `size` (width, depth, as its model has it) on a run of `run` (width, depth, in its side's frame): `q`, unless that
    lays the thing's long side across the run's (both clearly long one way: a table a metre wide on three cells); then `side_turn` where that lies along
    it, else a quarter further."""
    long = lambda a: a[0] > a[1]
    oblong = lambda a: max(a) >= 1.25 * max(min(a), 1e-6)
    lies = lambda t: long(size) == long((run[1], run[0]) if t % 2 else run)
    if not (oblong(size) and oblong(run)) or lies(q):
        return q
    return side_turn if lies(side_turn) else (q + 1) % 4


# O4b: a thing rides with what stands on or in it.
RIDE = 0.15      # cells: how near a level face of the thing a rider's foot must be


CROWN = 1.5      # how much wider than its stand a thing crowning it may be (by area)


def riders(e, others, unit):
    """O4b: of `others` ({part: extent}), the parts that ride with the thing of extent `e`: their outline inside the thing's and their foot no lower
    than its own foot and no more than RIDE above its top (a dome on a machine, lamps on a counter), and what stands on the top of one that rides
    (the ball stands on the lab's table top). Whatever the part tree says, and however wide: a top is as wide as its base."""
    slack = RIDE * unit

    def inside(o, b):
        return o[0][0] >= b[0][0] - slack and o[0][1] <= b[0][1] + slack and o[2][0] >= b[2][0] - slack and o[2][1] <= b[2][1] + slack
    area = lambda o: (o[0][1] - o[0][0]) * (o[2][1] - o[2][0])

    def crowns(o, b):
        """Stands on `b`'s top and sticks out a little past it: a statue's creature on its pillar (the Indigo Center's)."""
        x, z = (o[0][0] + o[0][1]) / 2, (o[2][0] + o[2][1]) / 2
        stand = b[1][0] <= slack and b[1][1] - b[1][0] >= unit      # a pillar on the floor, not a hung frame or a low table
        return stand and abs(o[1][0] - b[1][1]) <= slack and b[0][0] <= x <= b[0][1] and b[2][0] <= z <= b[2][1] and area(o) <= CROWN * area(b)
    got = [i for i, o in others.items() if (inside(o, e) or crowns(o, e)) and e[1][0] + slack < o[1][0] <= e[1][1] + slack]
    for r in got:      # (grows as it goes: a thing on a thing on the thing)
        got += [i for i, o in others.items() if i not in got and inside(o, others[r]) and abs(o[1][0] - others[r][1][1]) <= slack]
    return got


def on_surfaces(lumps, lay, surfaces):
    """What rides on a made piece (a Center's two ball lamps on its counter): `lumps` [((x0, x1, z0, z1), triangles)] in model units, `lay` their
    outline in FireRed's cells, `surfaces` {cell: height} of the made pieces' tops. [((x, z), height, triangles)], one a cell, in cells and metres;
    None where any lump stands on no made piece."""
    held = {}
    for (x0, x1, z0, z1), tris in lumps:
        (a, b), (c, d) = lay((x0, x1), (z0, z1))
        cell = (int((a + b) / 2), int((c + d) / 2))
        if cell not in surfaces:
            return None
        box, mine = held.get(cell, ((a, b, c, d), []))
        held[cell] = ((min(box[0], a), max(box[1], b), min(box[2], c), max(box[3], d)), mine + list(tris))
    return [((round((b[0] + b[1]) / 2, 3), round((b[2] + b[3]) / 2, 3)), surfaces[cell], tris) for cell, (b, tris) in sorted(held.items())]


def nearest_model(size, kinds, models):
    """Rule N4: the stand-in for a room of `size` (w, d) whose plan holds `kinds`, among `models` ({name: ((w, d), the kinds the model holds by word)}) of
    its kind of building: of those holding the most of the plan's kinds, the nearest in floor size (first by name among equals). None with no model."""
    if not models:
        return None
    return min(sorted(models), key=lambda n: (-len(set(kinds) & set(models[n][1])), abs(models[n][0][0] - size[0]) + abs(models[n][0][1] - size[1])))


def stand_in(row, size, kinds, models):
    """The model a room's rooms.json `row` is built from as a stand-in: the one it names when it says `why`, else the nearest (`nearest_model`)."""
    return row['letsgo'] if row.get('why') else nearest_model(size, kinds, models)


# D-1403: Let's Go's things on cells FireRed lets one walk on.
FLAT_HIGH, APART = 0.1, 0.1      # cells: a thing no higher lies flat; lumps further apart than this are two things


def things_apart(lumps, unit):
    """`lumps` [((x0, x1, z0, z1), (low, high), triangles)] as things: lumps whose outlines meet, or lie nearer than APART, are one; a flat one (a rug)
    stays itself. [{"box": (x0, x1, z0, z1), "y": (low, high), "tris": [...]}]."""
    gap, flat = APART * unit, FLAT_HIGH * unit
    got = [{"box": tuple(b), "y": tuple(y), "tris": list(t)} for b, y, t in lumps]
    thin = lambda t: t["y"][1] - t["y"][0] <= flat
    i = 0
    while i < len(got):
        a = got[i]
        for j in range(len(got) - 1, i, -1):
            b = got[j]
            if thin(a) != thin(b):
                continue
            p, q = a["box"], b["box"]
            if p[0] <= q[1] + gap and q[0] <= p[1] + gap and p[2] <= q[3] + gap and q[2] <= p[3] + gap:
                a["box"] = (min(p[0], q[0]), max(p[1], q[1]), min(p[2], q[2]), max(p[3], q[3]))
                a["y"] = (min(a["y"][0], b["y"][0]), max(a["y"][1], b["y"][1]))
                a["tris"] += b["tris"]
                del got[j]
                i -= 1      # (grown: looked at again)
                break
        i += 1
    return got


def hanging_together(lumps, unit, pad=3.0):
    """One part's lumps `lumps` [((x0, x1, z0, z1), (low, high), triangles)]: a flat one that touches a standing one (in all three directions, within
    `pad` model units) and lies within its outline is put with it: a lamp's caps are of its posts. Everything else stays as it was (tins, stools)."""
    thin = lambda l: l[1][1] - l[1][0] <= FLAT_HIGH * unit
    up = list(range(len(lumps)))

    def find(i):
        while up[i] != i:
            up[i] = up[up[i]]
            i = up[i]
        return i
    order = sorted(range(len(lumps)), key=lambda i: lumps[i][0][0])
    for n, i in enumerate(order):
        a, ya = lumps[i][0], lumps[i][1]
        for j in order[n + 1:]:
            b, yb = lumps[j][0], lumps[j][1]
            if b[0] > a[1] + pad:
                break
            if a[2] <= b[3] + pad and b[2] <= a[3] + pad and ya[0] <= yb[1] + pad and yb[0] <= ya[1] + pad and thin(lumps[i]) != thin(lumps[j]):
                f, o = (a, b) if thin(lumps[i]) else (b, a)
                if f[0] >= o[0] - pad and f[1] <= o[1] + pad and f[2] >= o[2] - pad and f[3] <= o[3] + pad:
                    up[find(i)] = find(j)
    groups = {}
    for i in range(len(lumps)):
        groups.setdefault(find(i), []).append(lumps[i])
    return [((min(l[0][0] for l in g), max(l[0][1] for l in g), min(l[0][2] for l in g), max(l[0][3] for l in g)),
             (min(l[1][0] for l in g), max(l[1][1] for l in g)), [t for l in g for t in l[2]]) for g in groups.values()]


def with_flats(things, n, unit, used):
    """Rule 2 on the walked route: thing `n` of `things` with the flat things off the floor that lie within its outline (a table's top on another part's
    legs): (the thing, the indexes taken with it). `used`: things already drawn."""
    t, flat, gap = things[n], FLAT_HIGH * unit, APART * unit
    mine, a = [], t["model"]
    for m, o in enumerate(things):
        b = o["model"]
        if m != n and m not in used and o["y"][1] - o["y"][0] <= flat and o["y"][0] > flat and b[0] >= a[0] - gap and b[1] <= a[1] + gap and b[2] >= a[2] - gap and b[3] <= a[3] + gap:
            mine.append(m)
    if not mine:
        return t, []
    return dict(t, tris=t["tris"] + [x for m in mine for x in things[m]["tris"]], parts=sorted(set(t["parts"]).union(*(things[m]["parts"] for m in mine)))), mine


CHAIR_SIDE = 1.2


def belonging(lumps, unit):
    """One part's lumps `lumps` [((x0, x1, z0, z1), (low, high), triangles)], those that belong to one another put together: a lump most of whose outline
    lies within another's is of it (a chair's wheels and back are its seat's). Only a lump of a chair's size (CHAIR_SIDE cells a side) holds others, and
    only ones within HALF of a cell above or below it: things side by side stay apart, and a rug, a wall or a whole machine holds nothing."""
    up = list(range(len(lumps)))

    def find(i):
        while up[i] != i:
            up[i] = up[up[i]]
            i = up[i]
        return i
    area = lambda b: max(b[1] - b[0], 1e-6) * max(b[3] - b[2], 1e-6)
    on_floor = lambda l: l[1][1] <= FLAT_HIGH * unit
    small = lambda b: max(b[1] - b[0], b[3] - b[2]) <= CHAIR_SIDE * unit
    near = lambda p, q: max(p[0], q[0]) - min(p[1], q[1]) <= unit / 2
    for i, (a, _, _) in enumerate(lumps):
        for j, (b, _, _) in enumerate(lumps):
            if i == j or area(a) > area(b) or on_floor(lumps[j]) or not small(b) or not near(lumps[i][1], lumps[j][1]):
                continue
            over = max(0.0, min(a[1], b[1]) - max(a[0], b[0])) * max(0.0, min(a[3], b[3]) - max(a[2], b[2]))
            if over >= area(a) / 2:
                up[find(i)] = find(j)
    groups = {}
    for i in range(len(lumps)):
        groups.setdefault(find(i), []).append(lumps[i])
    return [((min(l[0][0] for l in g), max(l[0][1] for l in g), min(l[0][2] for l in g), max(l[0][3] for l in g)),
             (min(l[1][0] for l in g), max(l[1][1] for l in g)), [t for l in g for t in l[2]]) for g in groups.values()]


def slide_to_blocked(box, blocked, held, reach=1):
    """(b): the least shift (dx, dz), at most `reach` cells each way, that sets a thing of outline `box` ((x0, x1), (z0, z1), cells) wholly on cells that are
    blocked and hold nothing; None where there is none. (0, 0) where it stands so already."""
    steps = [s / 4 for s in range(-4 * reach, 4 * reach + 1)]
    for dx, dz in sorted(((a, b) for a in steps for b in steps), key=lambda d: (d[0] ** 2 + d[1] ** 2, d)):
        (x0, x1), (z0, z1) = box
        if stands_on_blocked(((x0 + dx, x1 + dx), (z0 + dz, z1 + dz)), blocked, held):
            return dx, dz
    return None


def like_apart(a, b, unit):
    """Whether extents `a` and `b` ((x0, x1), (y0, y1), (z0, z1)) are two like things standing apart: of one size, and clear of each other."""
    same = all(abs((a[i][1] - a[i][0]) - (b[i][1] - b[i][0])) <= 0.1 * unit for i in range(3))
    return same and any(a[i][0] > b[i][1] + APART * unit or b[i][0] > a[i][1] + APART * unit for i in (0, 2))


def takes(runs, things, words):
    """(a): for each run of FireRed's cells, Let's Go's thing of one of `words`: the nearest on or beside it (`at_place`) that no run has yet; a run
    with none gets a copy of the nearest another run of the kind took (Let's Go seats two where FireRed seats four). None where no run finds one."""
    mid = lambda cells: (sum(c for c, _ in cells) / len(cells) + 0.5, sum(r for _, r in cells) / len(cells) + 0.5)
    away = lambda t, c: ((t["box"][0][0] + t["box"][0][1]) / 2 - c[0]) ** 2 + ((t["box"][1][0] + t["box"][1][1]) / 2 - c[1]) ** 2
    out = []
    for cells in runs:
        near = [(away(t, mid(cells)), i) for i, t in enumerate(things) if i not in out and t["words"] & words and at_place(t["box"], cells)]
        out.append(min(near)[1] if near else None)
    got = [i for i in out if i is not None]
    if not got:
        return None
    return [i if i is not None else min(got, key=lambda j: (away(things[j], mid(cells)), j)) for i, cells in zip(out, runs)]


def in_the_way(triangles, walkable, sat):
    """D-1403: whether a standing thing of `triangles` [(material, (three points in cells, height in cells up))] stands on floor RED walks on: something of it
    between shin and head over the middle of a walked cell that no seat of the plan is on (`sat`). A thin thing (a rail, a screen) and steps keep their place."""
    import math
    pts = [p for _, t in triangles for p in t]
    if not pts or min(max(p[i] for p in pts) - min(p[i] for p in pts) for i in (0, 2)) <= 0.25 or min(p[1] for p in pts) >= 0.4:
        return False
    if any(w in m.lower() for m, _ in triangles for w in ("stair", "step", "floor")):
        return False
    hits = {}
    for _, (a, b, c) in triangles:
        longest = max(math.dist(a, b), math.dist(b, c), math.dist(a, c))
        n = max(1, min(40, int(longest / 0.12)))
        for i in range(n + 1):
            for j in range(n + 1 - i):
                x, y, z = (a[k] + (b[k] - a[k]) * i / n + (c[k] - a[k]) * j / n for k in range(3))
                if 0.35 < y < 1.4 and 0.25 < x % 1 < 0.75 and 0.25 < z % 1 < 0.75:
                    cell = (math.floor(x), math.floor(z))
                    if cell in walkable and cell not in sat:
                        hits[cell] = hits.get(cell, 0) + 1
    return any(n >= 3 for n in hits.values())


def lay_on(triangles, bodies):
    """Whether `triangles` (as in_the_way's) are a flat top in the air whose body is not drawn: under_a_sheet's rule, for what make_rooms leaves out after
    walked_things. `bodies`: (outline (x0, x1, z0, z1), foot, shift or None where not drawn)."""
    pts = [p for _, t in triangles for p in t]
    if not pts:
        return False
    low, high = min(p[1] for p in pts), max(p[1] for p in pts)
    if high - low > FLAT_HIGH or not FLAT_HIGH < low < 1.8:
        return False
    box = tuple(f(p[i] for p in pts) for i in (0, 2) for f in (min, max))
    return under_a_sheet(box, low, bodies) == (None,)
