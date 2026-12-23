"""Rule D, one plan per deck over water (piers, quays, jetties, plank bridges). Step D1: which cells are deck, and each deck as one run."""
import os
import math

import scenery_kinds
import tile_clip

import wet_rules

# FireRed's deck metatiles by tileset (numbers as in world.json's cells), read by eye from its own tiles: a deck's floor and its rim (the deck's edge tile).
# The side a water cell shows under a deck (general 0x1cd..0x1cf) is water and no deck cell. A tileset's row counts on every map that wears it.
DECK_TILES = {
    'primary/general': frozenset((0x1BD, 0x1BE, 0x1BF, 0x1C5, 0x1C6, 0x1C7)),      # planks
    'secondary/vermilion_city': (frozenset((0x1C1, 0x302, 0x303)) | frozenset(range(0x31B, 0x320)) | frozenset(range(0x2D4, 0x2DF))      # dock, rims, gangway
    | frozenset(range(0x2EB, 0x2EE)) | frozenset(range(0x308, 0x30B))      # the gangway's stone end and the planks up to it
    | frozenset((0x2E1, 0x2FF, 0x306, 0x307, 0x30B, 0x30C, 0x30D, 0x325)) | frozenset(range(0x315, 0x31B))      # the stone quay and jetty
    )
    - frozenset(range(0x2D7, 0x2DC)),      # (a harbour post's water tile and a house front: no deck)
    'secondary/lavender_town': frozenset((0x2F0, 0x2F1, 0x2F2, 0x2F3, 0x2F4, 0x2F5, 0x2FC, 0x2FD, 0x300, 0x301, 0x302, 0x304, 0x305))
    | frozenset(range(0x310, 0x316)) | frozenset((0x343, 0x345, 0x347, 0x34A, 0x34F))      # Route 12's platforms, the gate house's deck, its plank walks
    | frozenset((0x344, 0x346, 0x34B, 0x2FB, 0x303, 0x348, 0x349, 0x2F8, 0x2F9, 0x2FA)),      # the land-side half of the walks, the platforms' middle row
    'secondary/sevii_islands_123': frozenset((692, 693, 694)),
    'secondary/sevii_islands_45': frozenset((760, 761, 762)),
    'secondary/sevii_islands_67': frozenset((739, 740, 741)),
}
# The tilesets whose deck tiles are stone, all but the planks named here: a stone tile also paves land (`cells`).
STONE_BUT = {'secondary/vermilion_city': frozenset(range(0x308, 0x30B))}
# The wood tiles whose boards lie along z (every other wood tile: along x), and Route 12's platform tiles, which have a border board.
PLANK_Z = {'secondary/lavender_town': frozenset((0x2FC, 0x2FD, 0x304, 0x305, 0x347, 0x34A, 0x34F, 0x2FB, 0x303, 0x348, 0x349))}
PANEL = {'secondary/lavender_town': frozenset((0x2F0, 0x2F1, 0x2F2, 0x300, 0x301, 0x302, 0x2F8, 0x2F9, 0x2FA)) | frozenset(range(0x310, 0x316))}
BOARD_WIDE, BOARD_UP = 0.1, 0.005
LOOSE = ('container', 'crate')      # the model's loose things: one whose foot is on a made deck goes whole (design 3f); a sign, fence, awning or post stays
SECOND = 0x280      # FireRed's first metatile of a map's second tileset
# Walked cells with water on two sides that FireRed draws as no deck (read by eye the same way): by behaviour, sand and shallow water, a waterfall and a
# current; by tile, necks of lawn, tall grass and sand, and in Vermilion the awning and the paved square.
BEACH = (0x17, 0x21, 0x13, 0x50)
LAND_TILES = {
    'primary/general': frozenset((0x8, 0x9, 0xD, 0x10, 0x11, 0xD3, 0xD4, 0xD9, 0xDC, 0xE3, 0xE4, 0x132, 0x133, 0x134)),
    'secondary/vermilion_city': frozenset((0x2C9, 0x2CC, 0x2CD, 0x2CE, 0x326, 0x327)),
    'secondary/cinnabar_island': frozenset((0x285, 0x287)),
}


def cells(fm):
    """What is a deck, by FireRed's tiles: the set of (x, z) that are no water and wear a tile of the table. A blocked rim is deck; a water cell never is. A
    stone cell is deck only when, along its row or its column, the table's cells end in water or at the map's edge on both sides: else the tile paves land."""
    ids = set().union(*(DECK_TILES.get(t, frozenset()) for t in fm.get('tilesets') or []))
    stone = set().union(*(DECK_TILES.get(t, frozenset()) - but for t, but in STONE_BUT.items() if t in (fm.get('tilesets') or [])))
    got = fm.get('cells') or []
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    worn = {(i % w, i // w) for i, c in enumerate(got) if c & 0x3FF in ids and fm['tiles'][i // w][i % w] != 'W'}

    def water_past(x, z, dx, dz):
        while (x, z) in worn:
            x, z = x + dx, z + dz
        return not (0 <= x < w and 0 <= z < h) or fm['tiles'][z][x] == 'W'
    return {(x, z) for x, z in worn if got[z * w + x] & 0x3FF not in stone
            or (water_past(x, z, 1, 0) and water_past(x, z, -1, 0)) or (water_past(x, z, 0, 1) and water_past(x, z, 0, -1))}


def unnamed(fm):
    """The metatiles of the walked cells beside a deck cell that are of the map's second tileset and in neither table: what the table may still lack."""
    on = cells(fm)
    named = set().union(*(table.get(t, frozenset()) for table in (DECK_TILES, LAND_TILES) for t in fm.get('tilesets') or []))
    got = fm.get('cells') or []
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    beside = {(x + dx, z + dz) for x, z in on for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))} - on
    return sorted({got[z * w + x] & 0x3FF for x, z in beside
                   if 0 <= x < w and 0 <= z < h and fm['tiles'][z][x] not in 'WX' and got[z * w + x] & 0x3FF >= SECOND and got[z * w + x] & 0x3FF not in named})


def maps(world, harbours=()):
    """The maps with a deck, for the Setup row (design 5): every outdoor map, and every map of `harbours` (open sky, though FireRed calls it indoors), where
    `cells` is not empty."""
    return [mid for mid, fm in world.items() if (mid in harbours or not fm.get('indoor')) and fm.get('cells') and cells(fm)]


def runs(got):
    """Touching deck cells are one deck: [set of cells], by each run's first cell."""
    left, out = set(got), []
    while left:
        run, todo = set(), [min(left)]
        left.discard(todo[0])
        while todo:
            x, z = todo.pop()
            run.add((x, z))
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in left:
                    left.discard(n)
                    todo.append(n)
        out.append(run)
    return out


def sea_cells(fm):
    """(cells sea and bed lie under, those of them the table does not name): every deck cell, and a walked cell with water on two opposite sides that is no
    beach (`wet_rules.pier_sea_cells`: a bridge whose tiles the table does not name yet keeps its sea rather than showing the void)."""
    named = cells(fm)
    land = set().union(*(LAND_TILES.get(t, frozenset()) for t in fm.get('tilesets') or []))
    got = fm.get('cells') or []
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    open_ = [(x, z) for x, z in wet_rules.pier_sea_cells(fm['tiles']) if (x, z) not in named
             and not (behaviours and behaviours[z * w + x] in BEACH) and not (got and got[z * w + x] & 0x3FF in land)]
    tabled = set().union(*(DECK_TILES.get(t, frozenset()) for t in fm.get('tilesets') or []))
    unnamed = [(x, z) for x, z in open_ if not (got and got[z * w + x] & 0x3FF in tabled)]      # (a stone tile paving land is named: the table's)
    return sorted(named | set(open_)), unnamed


def levels(fm, at, held=None):
    """{deck cell: its height} (design 3b): each deck is set, not read. A cell beside land holds the land's height (`at(x, z)`), a cell in `held` (where the
    deck meets a map made earlier) holds that map's; every other is the mean of its deck neighbours, solved to rest: one join gives a flat deck, two a
    straight tilt. A deck with neither is flat at the mean of what is there."""
    on = cells(fm)
    held = held or {}
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for run in runs(on):
        fixed = {}
        for x, z in run:
            land = [at(a, b) for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
                    if 0 <= a < w and 0 <= b < h and fm['tiles'][b][a] not in 'WX' and (a, b) not in on]
            if (x, z) in held:
                fixed[(x, z)] = held[(x, z)]
            elif land:
                fixed[(x, z)] = sum(land) / len(land)
        start = sum(fixed.values()) / len(fixed) if fixed else sum(at(x, z) for x, z in run) / len(run)
        got = {c: fixed.get(c, start) for c in run}
        free = sorted(c for c in run if c not in fixed) if fixed else []
        near = {(x, z): [n for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if n in got] for x, z in free}
        for _ in range(100000):
            moved = 0.0
            for c in free:
                if near[c]:
                    y = sum(got[n] for n in near[c]) / len(near[c])
                    moved = max(moved, abs(y - got[c]))
                    got[c] += 1.8 * (y - got[c])      # over-relaxed: a long walk comes to rest in far fewer rounds
            if moved < 1e-6:
                break
        out.update(got)
    return out


def set_levels(fm, res, grid, held=None):
    """Writes `levels` into the height grid, every sample of each deck cell; returns {(j, i): y} of the samples written."""
    at = lambda x, z: grid[min(int((z + 0.5) * res), len(grid) - 1)][min(int((x + 0.5) * res), len(grid[0]) - 1)]
    got = {}
    for (x, z), y in levels(fm, at, held).items():
        for j in range(z * res, min((z + 1) * res, len(grid))):
            for i in range(x * res, min((x + 1) * res, len(grid[0]))):
                got[(j, i)] = round(y, 3)
    for (j, i), y in got.items():
        grid[j][i] = y
    return got


DECK_PAST_MODEL, DECK_LEVEL = 0.25, 0.05      # rule c: how far outside the outline, and off the walked height, a model's deck may lie


def source(run, tris, walk):
    """Rule c: 'model' when Let's Go's deck triangles `tris` cover every cell of the deck `run` (16 samples a cell), have no corner more than DECK_PAST_MODEL
    outside its cells and lie within DECK_LEVEL of the walked height `walk(x, z)` under them; else 'made': the deck is made whole and nothing is mixed."""
    for t in tris:
        for x, y, z in t:
            if not any(math.hypot(max(abs(x - a) - 0.5, 0.0), max(abs(z - b) - 0.5, 0.0)) <= DECK_PAST_MODEL + 1e-9 for a, b in run):
                return 'made'
    for a, b in run:
        for i in range(4):
            for k in range(4):
                px, pz = a - 0.5 + (i + 0.5) / 4, b - 0.5 + (k + 0.5) / 4
                if not any(y is not None and abs(y - walk(px, pz)) <= DECK_LEVEL for y in (_height_in(t, px, pz) for t in tris)):
                    return 'made'
    return 'model'


def _height_in(t, x, z):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return None
    u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    w = 1 - u - v
    return u * ay + v * by + w * cy if min(u, v, w) >= -1e-9 else None


def zone(run, water):
    """The cells a made deck clears of Let's Go's deck pieces: the deck's own, every cell beside it (corners too) and every water cell."""
    return {(x + i, z + k) for x, z in run for i in (-1, 0, 1) for k in (-1, 0, 1)} | set(water)


def cut(tris, cells_off):
    """`tris` (three (x, y, z) each) without what lies on `cells_off`, cut exactly on the cells' edges."""
    out = []
    for t in tris:
        lo_x, hi_x = min(v[0] for v in t), max(v[0] for v in t)
        lo_z, hi_z = min(v[2] for v in t), max(v[2] for v in t)
        keep = {(x, z) for x in range(math.floor(lo_x + 0.5), math.floor(hi_x + 0.5) + 1) for z in range(math.floor(lo_z + 0.5), math.floor(hi_z + 0.5) + 1)} - set(cells_off)
        polys = tile_clip.clip_to_cells([(v[0], v[2]) for v in t], keep)
        if polys is None:
            out.append(t)
            continue
        for poly in polys:
            pts = [tuple(sum(w[i] * t[i][n] for i in range(3)) for n in range(3)) for w in poly]
            out += [(pts[0], pts[i], pts[i + 1]) for i in range(1, len(pts) - 1)]
    return out


def stays(foot, cells_off):
    """A standing thing (container, lamp, post) goes or stays whole, by the cell its foot (x, z) is on."""
    return tile_clip.area_cell(*foot) not in cells_off


KERB_UP, KERB_WIDE = 0.1, 0.2      # rule e: the plain kerb of a stone edge
SKIRT, POST = 0.25, 0.2      # design 3c: a wood edge's board and its posts


def made(run, height, wet, bottom, stone=None):
    """Rule d: a made deck over the cells `run` at the height `height(x, z)`, one top quad a cell, and on every open edge (water beyond, `wet`): for a
    cell of `stone` (None: all of them) a closed face down to `bottom` and a KERB_WIDE kerb; for a wood cell a skirt board SKIRT deep and no kerb, on
    posts to `bottom` at every corner of the outline and every second cell line, nothing between them. A join with land has none of it.
    {top, side, kerb, posts: quads; kerb_edges: the stone edges}."""
    top, side, kerb, edges, points = [], [], [], [], {}
    for x, z in sorted(run):
        x0, x1, z0, z1 = x - 0.5, x + 0.5, z - 0.5, z + 0.5
        own = lambda px, pz: height(min(max(px, x - 0.49), x + 0.49), min(max(pz, z - 0.49), z + 0.49))      # a corner reads its own cell, not the water beyond
        at = lambda px, pz: (px, own(px, pz), pz)
        top.append([at(x0, z0), at(x1, z0), at(x1, z1), at(x0, z1)])
        walled = stone is None or (x, z) in stone
        for dx, dz, a, b in ((0, -1, (x0, z0), (x1, z0)), (1, 0, (x1, z0), (x1, z1)), (0, 1, (x1, z1), (x0, z1)), (-1, 0, (x0, z1), (x0, z0))):
            if (x + dx, z + dz) in run or not wet(x + dx, z + dz):
                continue
            ya, yb = own(*a), own(*b)
            foot_a, foot_b = (bottom, bottom) if walled else (ya - SKIRT, yb - SKIRT)
            side.append([(a[0], foot_a, a[1]), (b[0], foot_b, b[1]), (b[0], yb, b[1]), (a[0], ya, a[1])])
            if not walled:
                for p, y in ((a, ya), (b, yb)):
                    points.setdefault(p, (y, set()))[1].add((dx, dz))
                continue
            edges.append(((x, z), (dx, dz)))
            ia, ib = (a[0] - dx * KERB_WIDE, a[1] - dz * KERB_WIDE), (b[0] - dx * KERB_WIDE, b[1] - dz * KERB_WIDE)
            kerb.append([(a[0], ya + KERB_UP, a[1]), (b[0], yb + KERB_UP, b[1]), (ib[0], yb + KERB_UP, ib[1]), (ia[0], ya + KERB_UP, ia[1])])
            for p, q, yp, yq in ((a, b, ya, yb), (ib, ia, yb, ya)):
                kerb.append([(p[0], yp, p[1]), (q[0], yq, q[1]), (q[0], yq + KERB_UP, q[1]), (p[0], yp + KERB_UP, p[1])])
    return dict(top=top, side=side, kerb=kerb, kerb_edges=edges, posts=_posts(points, bottom))


def _posts(points, bottom):
    """The posts of the wood edges: `points` {(x, z): (height, the ways the water lies)} on cell corners. A corner of the outline (water two ways, or the
    edge ends there) takes one, and so does every second cell line along a straight edge; each stands wholly inside the deck."""
    out = []
    for (px, pz), (y, ways) in sorted(points.items()):
        across = 0 in (w[0] for w in ways)      # an edge along x passes through
        line = px + 0.5 if across else pz + 0.5
        straight = len(ways) == 1
        (dx, dz), = list(ways)[:1]
        ends = not ((px - 1, pz) in points and (px + 1, pz) in points) if dx == 0 else not ((px, pz - 1) in points and (px, pz + 1) in points)
        if straight and not ends and int(round(line)) % 2:
            continue
        cx, cz = px - POST / 2 * sum(w[0] for w in ways), pz - POST / 2 * sum(w[1] for w in ways)
        x0, x1, z0, z1, top = cx - POST / 2, cx + POST / 2, cz - POST / 2, cz + POST / 2, y - SKIRT
        for a, b in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
            out.append([(a[0], bottom, a[1]), (b[0], bottom, b[1]), (b[0], top, b[1]), (a[0], top, a[1])])
    return out


def wearing(fm, table):
    """The deck cells whose tile is in `table` ({tileset: metatiles})."""
    ids = set().union(*(got for t, got in table.items() if t in (fm.get('tilesets') or [])))
    got = fm.get('cells') or []
    w = len(fm['tiles'][0])
    return {(x, z) for x, z in cells(fm) if got[z * w + x] & 0x3FF in ids}


def panel_boards(run, panels, height, wet):
    """Design 3c: a border board BOARD_WIDE wide round a platform's outline, on its water edges, a hair over the top."""
    out = []
    for x, z in sorted(run & panels):
        x0, x1, z0, z1 = x - 0.5, x + 0.5, z - 0.5, z + 0.5
        y = height(x, z) + BOARD_UP
        for dx, dz, a, b in ((0, -1, (x0, z0), (x1, z0)), (1, 0, (x1, z0), (x1, z1)), (0, 1, (x1, z1), (x0, z1)), (-1, 0, (x0, z1), (x0, z0))):
            if (x + dx, z + dz) not in run and wet(x + dx, z + dz):
                c, d = (b[0] - dx * BOARD_WIDE, b[1] - dz * BOARD_WIDE), (a[0] - dx * BOARD_WIDE, a[1] - dz * BOARD_WIDE)
                out.append([(a[0], y, a[1]), (b[0], y, b[1]), (c[0], y, c[1]), (d[0], y, d[1])])
    return out


def clear_things(path, cells_off):
    """Design 3f: takes each of the model's loose things (LOOSE) whose foot is on `cells_off` off the file, whole. Returns the number taken."""
    import harbour_rules
    import low_over_walked
    import shore
    import wet_rules as wet
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    taken = 0
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            if 'indices' not in p or not any(word in name.split('|')[0] for word in LOOSE):
                continue
            pos = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3))
                   for v in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
            idx = [r[0] for r in harbour_rules._accessor(j, b, start, p['indices'])]
            key = [tuple(round(c, 3) for c in v) for v in pos]      # a thing is the triangles joined by a shared place
            parent = {}

            def find(a):
                while parent.setdefault(a, a) != a:
                    parent[a] = parent[parent[a]]
                    a = parent[a]
                return a
            tris = [idx[k:k + 3] for k in range(0, len(idx) - 2, 3)]
            for t in tris:
                for k in t[1:]:
                    parent[find(key[k])] = find(key[t[0]])
            things = {}
            for t in tris:
                things.setdefault(find(key[t[0]]), []).append(t)
            keep = []
            for thing in things.values():
                low = min(pos[k][1] for t in thing for k in t)
                feet = [pos[k] for t in thing for k in t if pos[k][1] <= low + 0.05]
                foot = ((min(v[0] for v in feet) + max(v[0] for v in feet)) / 2, (min(v[2] for v in feet) + max(v[2] for v in feet)) / 2)
                if stays(foot, cells_off):
                    keep += [k for t in thing for k in t]
                else:
                    taken += 1
            if len(keep) < len(idx):
                p['indices'] = wet._append(j, b, start, [(v,) for v in (keep or idx[:1] * 3)], p['indices'], indices=True)
    if taken:
        shore._put(path, j, b, start)
    return taken


def stone_cells(fm):
    """The deck cells whose tile is stone (STONE_BUT): a closed wall and a kerb; every other deck cell is wood, on posts."""
    stone = set().union(*(DECK_TILES.get(t, frozenset()) - but for t, but in STONE_BUT.items() if t in (fm.get('tilesets') or [])))
    got = fm.get('cells') or []
    w = len(fm['tiles'][0])
    return {(x, z) for x, z in cells(fm) if got[z * w + x] & 0x3FF in stone}


DECK_PIECES = ('roadbrige', 'asphalt', 'block01_area09', 'tile03_01_area09', 'plank')      # rule c: Let's Go's planks, pier floor, kerb trim, block side


def deck_piece(material):
    return any(word in (material or '').split('|')[0] for word in DECK_PIECES)


def land_piece(material):
    """What `harbour_rules.classes` calls land, by the material's name: ground, paving, bridge, walk, rock or a walk surface; no water, no standing thing."""
    import harbour_rules
    short = harbour_rules.picture_part(material or '', False)
    if short.startswith('sevii_'):      # a made island's own ground (stand_in): named by the Let's Go piece it wears
        short = short[len('sevii_'):]
    if scenery_kinds.is_water(short) or scenery_kinds.kind(short, False) in scenery_kinds.STANDING:
        return False
    return scenery_kinds.kind(short, False) in ('ground', 'paving', 'bridge', 'walk', 'rock') or harbour_rules.is_walk_surface(short)


def lay(files, fm, height, sea_y, pictures, rates, dst, log=print, faces=None):
    """Rules c and d, run once a map: each deck takes one source. A deck Let's Go's pieces fit is left alone; every other is made: the pieces on its cells,
    the cells beside it and the water (outside a fitting deck) are cut off `files`, and its top, kerbs and sides are written to `dst`. Returns
    {made, model: the number of decks of each source}."""
    import stand_in
    import wet_rules as wet
    import world_fit
    wanted = runs(cells(fm))
    water = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c == 'W'}
    tris = [t for f in files for _, mat, t in world_fit.glb_triangles(f, materials=True) if deck_piece(mat)]
    fits, made_runs = [], []
    for run in wanted:
        near = [t for t in tris if any(abs(v[0] - x) <= 1.5 and abs(v[2] - z) <= 1.5 for v in t for x, z in run)]
        (fits if source(run, near, height) == 'model' else made_runs).append(run)
    keep = faces
    faces = dict(floor_deck=[], deck_side=[], deck_kerb=[])
    if made_runs:
        kept = set().union(*fits) if fits else set()
        off = set().union(*(zone(run, water) for run in made_runs)) - kept
        for f in files:
            wet.cut_ground(f, {c: sea_y if c in water else float('-inf') for c in off}, which=deck_piece)      # (the bed under the sea stays)
            # design 3f: on a made deck's cells and on the water, Let's Go's ground goes whatever it is made of; the bed under the sea stays
            wet.cut_ground(f, {c: sea_y for c in (set().union(*made_runs) | water) - kept}, which=land_piece)
        for f in files:
            clear_things(f, set().union(*made_runs))
        stone, along_z, panels = stone_cells(fm), wearing(fm, PLANK_Z), wearing(fm, PANEL)
        for run in made_runs:
            got = made(run, height, lambda x, z: (x, z) in water, sea_y - 0.3, stone=stone)
            for cell, quad in zip(sorted(run), got['top']):
                kind = 'floor_deck@stone' if cell in stone else 'floor_deck@z' if cell in along_z else 'floor_deck'
                faces.setdefault(kind if kind in pictures else 'floor_deck', []).append(quad)
            faces['deck_side'] += panel_boards(run, panels, height, lambda x, z: (x, z) in water)
            faces['deck_side'] += got['side'] + got['posts']
            faces['deck_kerb'] += got['kerb']
        if keep is None:
            stand_in.write_faces(dst, faces, pictures, rates)
        else:
            keep.update(faces)
        log('%s: decks: %d made, %d as Let\'s Go has them' % (fm.get('id'), len(made_runs), len(fits)))
    return dict(made=len(made_runs), model=len(fits))


DECK_FILE = '%s_deck.glb'
STONE_WORDS = ('asphalt',)
GREEN = ('grass', 'soil')      # no deck face wears these
TRIMS = ('tile03_01_area09', 'block01_area09')


def turned(png, to):
    from PIL import Image
    import stand_in      # the picture may be the KTX2 the model holds (material_picture writes it as it lies there)
    stand_in.picture_rgba(png).transpose(Image.Transpose.ROTATE_90).save(to, 'PNG')
    return to


def pictures(files, work):
    """({kind: png}, {kind: picture units a tile}) of a made deck, from the materials the map's own models wear: the top in the deck's floor picture (planks,
    else the pier's stone), the kerb and the side in the block's trim where the models have it, else in the floor's. None where the models wear no deck picture."""
    import stand_in
    import world_fit
    found = {}
    for f in files:
        for mat in {m.split('|')[0] for _, m, _ in world_fit.glb_triangles(f, materials=True) if m and deck_piece(m)}:
            if any(word in mat for word in GREEN):      # a `block01_area09_grass01_com` part wears the lawn or leaves: Vermilion's deck sides were green
                continue
            found.setdefault(mat, f)
    order = sorted(found, key=lambda m: (any(t in m for t in TRIMS), any(s in m for s in STONE_WORDS), m))
    if not order:
        return None, None

    def take(mat, kind):
        return stand_in.material_picture(found[mat], mat, os.path.join(work, '%s.%s.png' % (kind, os.path.basename(found[mat]))))

    def flat(mat):      # a face that looks up takes no strip (stand_in.write_faces stops the map on one)
        got = take(mat, 'floor')
        if not got:
            return False
        wide, high = stand_in.picture_size(got)
        return wide < 3 * high
    floor = next((m for m in order if flat(m)), None)
    if floor is None:
        return None, None
    edge = next((m for m in order if any(t in m for t in TRIMS) and take(m, 'edge')), floor)
    # design 3c, 3d: wood cells wear the planks, stone cells the pier's stone; boards along z take the planks' picture turned a quarter
    wood = next((m for m in order if not any(s in m for s in STONE_WORDS) and flat(m)), floor)
    paved = next((m for words in (STONE_WORDS, TRIMS) for m in order if any(s in m for s in words) and flat(m)), floor)
    png = dict(floor_deck=take(wood, 'floor'), deck_side=take(edge, 'edge'), deck_kerb=take(edge, 'edge'))
    png['floor_deck@stone'] = take(paved, 'stone')
    png['floor_deck@z'] = turned(png['floor_deck'], os.path.join(work, 'floor_z.png'))
    return png, {k: 0.25 for k in png}


def bare_necks(fm, files, height):
    """The walked land crossings (the cells sea_cells leaves out because FireRed draws land there) no written file has a ground under at the walked height."""
    import world_fit
    land = set().union(*(LAND_TILES.get(t, frozenset()) for t in fm.get('tilesets') or []))
    got, w = fm.get('cells') or [], len(fm['tiles'][0])
    necks = [(x, z) for x, z in wet_rules.pier_sea_cells(fm['tiles']) if got and got[z * w + x] & 0x3FF in land]
    if not necks:
        return [], None, None
    ground = [(f, mat, t) for f in files for _, mat, t in world_fit.glb_triangles(f, materials=True)
              if mat and (mat.startswith('sevii_floor') or scenery_kinds.is_ground(mat.split('|')[0]))]      # (a made island's own floor)

    def covered(x, z):
        return any(min(v[0] for v in t) - 0.01 <= x <= max(v[0] for v in t) + 0.01 and min(v[2] for v in t) - 0.01 <= z <= max(v[2] for v in t) + 0.01
                   and all(abs(v[1] - height(x, z)) < 0.2 for v in t) for _, _, t in ground)
    bare = [c for c in necks if not covered(*c)]
    if not bare or not ground:
        return bare, None, None
    f, mat, _ = min(ground, key=lambda g: math.hypot(g[2][0][0] - bare[0][0], g[2][0][2] - bare[0][1]))
    return bare, f, mat


def map_step(out, mid, fm, files, grid, res, sea_y, log=print):
    """Rules c and d on one map's written files, and the ground of its bare land crossings: the scene entry of its deck file, or None when the map has
    neither. `files` are cut in place."""
    import hashlib
    import tempfile

    import stand_in
    at = lambda x, z: grid[min(max(int((z + 0.5) * res), 0), len(grid) - 1)][min(max(int((x + 0.5) * res), 0), len(grid[0]) - 1)]
    bare, donor, material = bare_necks(fm, files, at)
    if unnamed(fm):
        log('%s: decks: walked cells beside a deck wear tiles the table does not name: %s' % (mid, ', '.join(hex(n) for n in unnamed(fm))))
    if not cells(fm) and not material:
        return None
    dst = os.path.join(out, DECK_FILE % mid)
    with tempfile.TemporaryDirectory() as work:
        faces, png, rates, made_decks = {}, {}, {}, 0
        if cells(fm):
            deck_png, deck_rates = pictures(files, work)
            if deck_png is None:
                log('%s: decks: the map\'s models wear no deck picture: none made' % mid)
            else:
                got = lay(files, dict(fm, id=mid), at, sea_y, deck_png, deck_rates, dst, log=log, faces=faces)
                made_decks = got['made']
                if made_decks:
                    png.update(deck_png)
                    rates.update(deck_rates)
        if material:
            picture = stand_in.material_picture(donor, material.split('|')[0], os.path.join(work, 'neck.png'))
            if picture and stand_in.picture_size(picture)[0] < 3 * stand_in.picture_size(picture)[1]:
                faces['floor_neck'] = [[(x + dx, at(x, z), z + dz) for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))] for x, z in bare]
                png['floor_neck'], rates['floor_neck'] = picture, 0.25
                log('%s: decks: %d walked land crossing(s) had no ground of their own: laid in %s' % (mid, len(bare), material))
        if not any(faces.get(k) for k in png):
            return None
        stand_in.write_faces(dst, {k: v for k, v in faces.items() if k in png}, png, rates)
    return dict(path='letsgo/%s' % (DECK_FILE % mid), source="the decks FireRed has where Let's Go's own pieces do not fit them, and the ground of a walked land crossing that had none",
                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


def fills_off(fills, fm):
    """Rule e: the cells of the fills `fills` that are not planted because they lie on a deck: every one there but a fence."""
    on = cells(fm)
    return {tuple(f['cell']) for f in fills if tuple(f['cell']) in on and f.get('kind') != 'fence'}
