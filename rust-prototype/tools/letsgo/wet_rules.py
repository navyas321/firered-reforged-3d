"""The water rule of every map (row pallet-pond-walk-on-water-two-waters; the lead's ruling: FireRed's cells decide where one walks, the look follows).

One step, run on every map after its import, frozen or not (it reads the written files and writes a file of its own, `<map>_wet.glb`):

W1  A walkable FireRed cell whose Let's Go ground lies under Let's Go water (any sample's top surface is water, with a
    ground of Let's Go's under it: a bed below the water's level; where Let's Go draws water and no ground at all the game's own ground fills
    the cell, a hole of the height map, and is not this rule's) gets
    ground of its own place: its samples are set to the level of the cells with Let's Go ground round it (the lowest of them, resolved outward one ring at a time), and a
    quad at that height in the material of the nearest dry cell's ground is written. Bridges need no case of their own: a deck is a land
    surface of the files, so the cell's top is the deck, never the water under it. The import seated the map's fills on the grid before
    this step (standing_glb.seat_fill): a fill piece whose foot's ground the step changes is set down again (standing_glb.seat_again,
    BUG-d0c5aab6): on the grid as raised, or on a map that keeps its own ground, outdoors, on the ground the game draws as the step leaves it
    (terrain.DrawnGround, BUG-b38add71: W2's and W3's cuts change it too).
W2  A FireRed water cell whose Let's Go ground is dry (Let's Go's water is not the top surface of every sample: any dry sample) shows water: it joins the
    map's ponds (`ponds` of the height file, the flat sheet the game draws on FireRed's water cells, S-17), at the level of its own ground
    (the ground there is Let's Go's drawn mesh, which a frozen map cannot cut away, so the sheet lies on it by `LIFT`), unless a pond holds it
    already or the map's height file names a sea level (`water`: the game draws that sea itself). One kind of water per cell: where Let's Go draws water (the cells of W1's test) the sheet is not laid.
W3  BUG-3a792f3a: past the map's edge, on a cell a connected map holds as FireRed water (its 'W' cell by the connection's offset,
    `past_water`), this map's files draw nothing above its own water: everything but water is cut there (`cut_ground` with `PAST`:
    ground, rock, paving, flowers, fences, props), and a tree, hedge or boulder left with no ground at its foot goes whole (`take_trees`).
    Let's Go's Cinnabar Island is wider than FireRed's: 0.20.5 stood its trees, boulders, cliff and ground on Route 20's open sea, past
    Cinnabar's edge, where the W2 cut (the map's own cells) never reached. The level is the map's own: its harbour's sea (`water`), else
    the nearest sample of its water as for W2, else none (all of it is cut). The connected map draws its own water there.

Standard library and the importer's own readers (harbour_rules.classes / write_walk)."""
import contextlib
import hashlib
import json
import math
import os
import struct

import area_rules
import glb_stage
import gf2glb
import glb_merge
import harbour_rules
import hole_outline
import scenery_kinds
import standing_glb
import terrain
import tile_clip
import world_fit


def _top(layers, j, i):
    items = layers.get((j, i))
    return max(items) if items else None


def _cell_samples(x, z, res):
    return [(z * res + dj, x * res + di) for dj in range(res) for di in range(res)]


def shore_levels(level, top, walk, shallow, bank=0.12):
    """SF-9h (BUG-18d92d0a, C): the ground a cell beside water stands at, where it is not over the water's top. `level`: {cell: its ground},
    `top`: {water cell: the water's top}, `walk`: the walkable cells, `shallow`: FireRed's shallow water (WET_BEHAVIOURS). A walkable dry cell beside
    water stands at `top + bank` or higher; a shallow cell is held 0.10 under the top, never deeper. Returns {cell: its new ground} for the
    cells that change only."""
    out = {}
    for c in walk:
        if c not in level:
            continue
        tops = [top[(c[0] + a, c[1] + b)] for a in (-1, 0, 1) for b in (-1, 0, 1) if (a or b) and (c[0] + a, c[1] + b) in top]
        if not tops:
            continue
        want = max(tops) - 0.10 if c in shallow else max(tops) + bank
        if level[c] < want - 1e-9:
            out[c] = round(want, 3)
    return out


LAKE_QUAD_NEAR = 0.1     # tiles: a lake's added quad stands at the level of the lake's own sheets when its nearest sample is this near under it


def lake_quad_level(cell, y, sea, tiles, lakes):
    """lake-quad-level (Route 24): the level of a quad added over a FireRed water cell of a LAKE (`lakes`, the height file's `lake_levels`: not the sea). The nearest
    sample of the water (`sea`: {cell: [(y, name)]}) may be a sheet Let's Go's lake leaves at its own level, a hair under the level the lake's other sheets stand at
    (Route 24: 8.325 beside 8.384), and the quad took it: a step of 0.06 across the river. One body, one level: the quad takes the highest level the sheets
    of its own body (its four-neighbour FireRed water cells) stand at when that is within LAKE_QUAD_NEAR over `y`. `y` itself for the sea, for no lake, for none."""
    if not lakes:
        return y
    h, w = len(tiles), len(tiles[0])
    body, todo = {cell}, [cell]
    while todo:
        x, z = todo.pop()
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n not in body and 0 <= n[0] < w and 0 <= n[1] < h and tiles[n[1]][n[0]] == 'W':
                body.add(n)
                todo.append(n)
    top = max((yy for c in body for yy, _ in sea.get(c, ())), default=y)
    return top if 0 < top - y < LAKE_QUAD_NEAR else y


DUG_MIN = 0.12      # fuchsia-strip: the least a walked cell's ground may lie under the lowest way out of it to be a dug cell
DUG_MAX = 0.5       # ... the most (a deeper hollow is a sunken place FireRed built, not a pit the model dug under walkable land)
PLAIN_BEHAVIOURS = (0x00, 0x02, 0x03)      # ... plain ground, tall grass, long grass: any other behaviour in a hollow keeps it
DUG_CELLS = 12      # ... the most cells one such hollow may have


def dug_cells(fm, level, walk, wet=()):
    """fuchsia-strip: the walkable cells Let's Go's own ground sinks under the land round them with no water over them (Fuchsia's wood-walled basin at (8..10,37), the
    land round it at 0.24, its floor at -0.26): FireRed has flat land there, so the pen rule's no-dig applies without the pond. A DEPRESSION in the sense of a
    priority flood: `level` is {cell: ground}, the flood starts at the walkable cells beside the map's edge or a cell that is not walked land (a blocked, water or
    ledge cell, or `wet`), rising to the lowest way out; a cell with that way out DUG_MIN..DUG_MAX over its own ground is dug. A slope drains downhill and is never
    dug; a hollow with more than DUG_CELLS cells is a valley and stays; a cave (MAP_TYPE_UNDERGROUND, whose floors dip by design) has none. -> {cell}"""
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return set()
    import heapq
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    cells = {c for c in walk if c in level and c not in wet}
    beh = fm.get('behaviors') or []
    out, heap, spill = set(), [], {}
    for c in sorted(cells):
        for n in ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)):
            if n not in cells:
                if not (0 <= n[0] < w and 0 <= n[1] < h) or fm['tiles'][n[1]][n[0]] in 'WL' or n in wet:
                    spill[c] = level[c]
                    heapq.heappush(heap, (level[c], c))
                    break
    while heap:
        k, c = heapq.heappop(heap)
        if spill.get(c) != k:
            continue
        for n in ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)):
            if n in cells and n not in spill:
                spill[n] = max(level[n], k)
                heapq.heappush(heap, (spill[n], n))
    deep = {c for c in cells if c in spill and DUG_MIN <= spill[c] - level[c] <= DUG_MAX}
    seen = set()
    for start in sorted(deep):
        if start in seen:
            continue
        group, todo = set(), [start]
        while todo:
            c = todo.pop()
            if c in group or c not in deep:
                continue
            group.add(c)
            todo += [(c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)]
        seen |= group
        # a cell with a behaviour of its own (rock stairs, a bike slope, a puddle, a cave mouth: FireRed built a basin or a slope there) keeps its hollow
        special = any(beh[c[1] * w + c[0]] not in PLAIN_BEHAVIOURS for c in group) if len(beh) == w * h else False
        if len(group) <= DUG_CELLS and not special:
            out |= group
    return out


def pocket_cells(fm, level, walk):
    """kp-fuchsia-pen: a few walkable cells FireRed walls in with blocked cells on every side (Fuchsia's Kangaskhan pen at (13..17,8..9): log walls standing on a pond's
    bed, -1.26) whose ground lies more than DUG_MAX under the walked land beyond the wall (a shallower dip is a made step or slope of Indigo Plateau's ledges, kept): the pen is land to FireRed, and the model's pit is no part of it.
    `level` is {cell: ground}. A group of walkable cells (4-neighbours) of at most DUG_CELLS, every cell round it a blocked cell inside the map, no behaviour of its own
    in it (stairs, a slope, a puddle: FireRed built that), and a walked cell with ground straight across a wall cell, the lowest of them higher than the group's mean by
    more than DUG_MAX: -> {cell: (the lowest level straight across a wall, that walked cell)}. A cave has none."""
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return {}
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    beh = fm.get('behaviors') or []

    def near(c):
        return ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))
    out, seen = {}, set()
    for start in sorted(walk):
        if start in seen:
            continue
        group, todo = set(), [start]
        while todo:
            c = todo.pop()
            if c in group:
                continue
            group.add(c)
            todo += [n for n in near(c) if n in walk]
        seen |= group
        if len(group) > DUG_CELLS or any(c not in level for c in group):
            continue
        ring = {n for c in group for n in near(c)} - group
        if not all(0 <= n[0] < w and 0 <= n[1] < h and fm['tiles'][n[1]][n[0]] == 'X' for n in ring):
            continue
        if len(beh) == w * h and any(beh[c[1] * w + c[0]] not in PLAIN_BEHAVIOURS for c in group):
            continue
        beyond = {(2 * n[0] - c[0], 2 * n[1] - c[1]) for c in group for n in near(c) if n in ring}
        beyond = {m for m in beyond if m in walk and m not in group and m in level}
        if not beyond:
            continue
        low = min(beyond, key=lambda m: (level[m], m))
        mean = sum(level[c] for c in group) / len(group)
        if level[low] - mean > DUG_MAX:
            out.update({c: (level[low], low) for c in group})
    return out


POOL_CELLS = 24      # pit-walls: the most cells of a walled pool (Fuchsia's two: 10 and 21)


def _round(c):
    return [(c[0] + a, c[1] + b) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b]


def sunk_walled(fm, grid, res, groups):
    """pit-walls (BUG-f9d22097): of the walled `groups` of cells (a pen's walkable pocket, a walled pool), those lying more than DUG_MAX under the walked
    land straight across a wall cell: [(group, that land's lowest level, its cell)]. A cave has none."""
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return []
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    level = lambda c: sum(grid[j][i] for j, i in _cell_samples(c[0], c[1], res)) / (res * res)
    out = []
    for g in groups:
        near = [((x + a, z + b), (x + 2 * a, z + 2 * b)) for x, z in g for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        if not all(n in g or (0 <= n[0] < w and 0 <= n[1] < h and fm['tiles'][n[1]][n[0]] == 'X') for n, _ in near):
            continue
        beyond = {m for n, m in near if n not in g and 0 <= m[0] < w and 0 <= m[1] < h and m not in g and area_rules.walkable(fm, *m) and fm['tiles'][m[1]][m[0]] not in 'WXL'}
        if not beyond:
            continue
        low = min(beyond, key=lambda m: (level(m), m))
        if level(low) - sum(map(level, g)) / len(g) > DUG_MAX:
            out.append((g, level(low), low))
    return out


def joined(cells):
    """The 4-neighbour groups of `cells`, in order."""
    left, out = set(cells), []
    while left:
        group, todo = set(), [min(left)]
        while todo:
            x, z = c = todo.pop()
            if c in left:
                left.discard(c)
                group.add(c)
                todo += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        out.append(group)
    return out


def walled_pools(fm):
    """The groups of FireRed's water cells, each of at most POOL_CELLS."""
    return [g for g in joined((x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W') if len(g) <= POOL_CELLS]


def pit_walls(fm, grid, res, groups):
    """The wall cells round a sunk walled pocket or pool that lie in the pit too: {cell: (the land's level, the land's cell)}. The pit is one hole: its
    pocket raised alone (or its pool filled) left a black ditch along the walls. The pool's own floor is its bed and stays."""
    level = lambda c: sum(grid[j][i] for j, i in _cell_samples(c[0], c[1], res)) / (res * res)
    out = {}
    for g, land, low in sunk_walled(fm, grid, res, groups):
        for c in sorted({n for c_ in g for n in _round(c_)} - g):
            if 0 <= c[1] < len(fm['tiles']) and 0 <= c[0] < len(fm['tiles'][0]) and fm['tiles'][c[1]][c[0]] == 'X' and land - level(c) > DUG_MAX:
                out[c] = (land, low)
    return out


def sink_pool_water(fm, files, grid, res, log=print):
    """pit-walls (R4, the west pen's pond): a sheet of Let's Go's standing above the land round a sunk walled pool goes to just under that land (its water,
    waves and foam rings in `files`, in place). Left alone, and said, when water at that level also lies away from such pools. Returns the files changed."""
    pools = sunk_walled(fm, grid, res, walled_pools(fm))
    if not pools:
        return []
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates = harbour_rules.classes(files, w, h, res)
    body = {n for n, (_, path) in rates.items() if scenery_kinds.is_water(n.split('|')[0]) and _kind(path, n) == gf2glb.KIND_WATER}
    sheet = {}      # cell -> the highest water sheet over it
    for (j, i), items in layers.items():
        tops = [y for y, cls, name in items if cls == 'water' and name in body]
        if tops:
            c = (i // res, j // res)
            sheet[c] = max(tops + [sheet.get(c, -1e9)])
    moves = {}      # the sheet's level -> the level it goes to
    for g, land, _ in pools:
        over = [sheet[c] for c in g if c in sheet]
        if over and max(over) > land + 0.1:
            y = round(max(over), 2)
            moves[y] = min(land - 0.1, moves.get(y, land - 0.1))
    changed = set()
    for old, new in sorted(moves.items()):
        near = {(x + a, z + b) for g, _, _ in pools for x, z in g for a in range(-4, 5) for b in range(-4, 5)}
        away = sorted(c for c, y in sheet.items() if abs(y - old) <= 0.3 and c not in near)
        if away:
            log('%s: pit-walls: a walled pool stands at %.2f above its land, but water at that level also lies at %s: left as it is' % (fm.get('id', '?'), old, away[:6]))
            continue
        for f in files:
            if shift_water(f, old, new - old):
                changed.add(f)
        log('%s: pit-walls: the water of the walled pools brought from %.2f to %.2f, under the land round them' % (fm.get('id', '?'), old, new))
    return sorted(changed)


STEP_LIMIT = 0.3      # walked-steps-one-level: a step inside one walked cell's own ground, over this, is a fault where FireRed has no ledge or stair
STEP_LONGEST = 0.7    # ... a drop bigger than this inside a cell is a wall or a pit FireRed built, kept
STEP_SIDE = 0.15      # ... a walked neighbour lies on a side's level when its ground is within this of that side's


def stair_layer_cells(layers, res):
    """The cells a drawn stair of the model's lies in (`layers` as harbour_rules.classes reads them): no walked quad of ours is laid on one."""
    return {(i // res, j // res) for (j, i), here in layers.items() if any('stair' in t[2].split('|')[0].lower() for t in here)}




def drop_cells(fm, samples, level, walk):
    """walked-steps-one-level (Fuchsia's trench in front of the Center): a walked cell of plain ground whose own samples split in two groups with a gap of more than STEP_LIMIT
    (and at most STEP_LONGEST) between them, with a walked neighbour on the high group's level and another on the low group's, takes the level halfway between them: the drop
    is spread over the cell and the two borders it makes with its neighbours, each half as big (under STEP_LIMIT), where it was one step of the whole gap inside the cell.
    A cave has none, and a cell with a behaviour of its own (stairs, a slope, a ledge) is kept. `samples` is {cell: its ground samples}, `level` {cell: their mean}.
    -> {cell: (the halfway level, the walked neighbour on the high side)}"""
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or fm.get('steps_kept'):      # (a released map keeps its steps as they shipped: import_letsgo_field.wet_map)
        return {}
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    beh = fm.get('behaviors') or []
    near = lambda c: ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))
    out = {}
    for c in sorted(walk):
        if c not in samples or (len(beh) == w * h and beh[c[1] * w + c[0]] not in PLAIN_BEHAVIOURS):
            continue
        q = sorted(samples[c])
        if len(q) < 2:      # a cell with one ground sample has no drop inside it
            continue
        gap, at = max((b - a, i) for i, (a, b) in enumerate(zip(q, q[1:])))
        if not STEP_LIMIT < gap <= STEP_LONGEST:
            continue
        low, high = q[:at + 1], q[at + 1:]
        lo, hi = sum(low) / len(low), sum(high) / len(high)
        side = [n for n in near(c) if n in walk and n in level]
        up = [n for n in side if abs(level[n] - hi) <= STEP_SIDE]
        down = [n for n in side if abs(level[n] - lo) <= STEP_SIDE]
        if up and down:
            out[c] = ((lo + hi) / 2, up[0])
    return out


def plan(fm, files, grid, res, lakes=()):
    """`plan_from` over the surfaces of the written files."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates = harbour_rules.classes(files, w, h, res)
    return plan_from(fm, layers, rates, lambda name: _kind(rates[name][1], name), grid, res, lakes)


def model_layers(md_list, offset, w, h, res, firered):
    """`harbour_rules.classes` read from the models in memory, before a file is written: ({(j, i): [(y, class, material)]}, {material: True},
    {material: its Let's Go kind}). `offset`: the map's own, on top of each model's. `firered`: the map stands on FireRed's ground, the model's land
    is dropped."""
    layers, rates, kinds = {}, {}, {}
    for md in md_list:
        m, (tx, tz, s) = md['rec']['m'], md['root']
        dy = offset if firered else md['offset'] + offset      # a FireRed-ground map moves a model's water as its bridges
        for grp in m['groups']:
            mesh = m['meshes'][grp['mesh']]
            cols = terrain.decode_vertices(mesh)[1]
            pts = [(p[0] * s + tx, p[1] * s + dy, p[2] * s + tz) for p in cols[0]]
            for poly in mesh['polys']:
                mat = m['materials'][poly['material']]
                name = mat['name'] or ''
                short = harbour_rules.picture_part(name)
                if scenery_kinds.is_water(short):
                    cls = 'water'
                elif scenery_kinds.kind(short) in scenery_kinds.STANDING:
                    cls = 'standing'
                elif not firered and (scenery_kinds.kind(short) in ('ground', 'paving', 'bridge', 'walk', 'rock') or harbour_rules.is_walk_surface(short)):
                    cls = 'land'
                else:
                    continue
                kinds[name] = gf2glb.lg_kind(mat.get('shader') or '')
                rates[name] = True
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    for j, i, y in terrain.cover(pts[f[t]], pts[f[t + 1]], pts[f[t + 2]], res, w * res, h * res):
                        layers.setdefault((j, i), []).append((float(y), cls, name))
    return layers, rates, kinds


def level_from_models(fm, md_list, offset, grid, res, firered):
    """G1 (design family G): the levels the water rules give walked cells (raised, pocket, drop, dug, the shore), set into `grid` in the import's own
    chain, before anything is cut: the map's one plan. Returns (sunk, dry), each [[x, z, level]]: `sunk` are the cells under Let's Go's water (the model
    has a bed there, nothing to lay: the water pass draws its ground over them), `dry` the rest (their samples are reshaped and the model's ground is
    laid on them)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates, kinds = model_layers(md_list, offset, w, h, res, firered)
    roofed = area_rules.roofed_water(fm)      # BUG-1aadb31e: under a roof over the water the cells are water, as `apply` reads them
    if roofed:
        fm = dict(fm, tiles=[''.join('W' if (x, z) in roofed else ch for x, ch in enumerate(row)) for z, row in enumerate(fm['tiles'])])
    got = plan_from(fm, layers, rates, kinds.get, grid, res)
    for (x, z), lv, _ in got['raised'] + [r for r in got.get('water', ()) if r[0] in roofed]:      # a roofed cell stands at the water's level
        for j, i in _cell_samples(x, z, res):
            grid[j][i] = lv
    sunk = [[x, z, lv] for (x, z), lv, _ in got['raised'] if (x, z) in got['sunk']]
    return sunk, [[x, z, lv] for (x, z), lv, _ in got['raised'] if (x, z) not in got['sunk']]


def levelled(got, saved):
    """`got['raised']` of a map whose import set the levels itself (`saved`, level_from_models): those cells and levels, each wearing the ground the
    files give it, else the ground of the nearest cell that has one."""
    own = {c: m for c, _, m in got['raised']}
    out = []
    for x, z, lv in saved:
        c, land = (x, z), got['land']
        mat = own.get(c) or land.get(c) or (land[min(sorted(land), key=lambda n: (math.hypot(n[0] - x, n[1] - z), n))] if land else None)
        if mat is not None:
            out.append((c, lv, mat))
    return out


def plan_from(fm, layers, rates, kind_of, grid, res, lakes=()):
    """-> dict(raised=[((x, z), level, material)], dry={(x, z)}, water=[((x, z), level, material)], rates, layers): see the module text. A walkable cell under
    water with no dry walkable cell to take its level from stops with its name."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])

    def any_sunk(x, z):
        """A sample whose top surface is water with a ground of Let's Go's under it (a bed below the water's level)."""
        return any((_top(layers, j, i) or (0, '', ''))[1] == 'water' and any(c == 'land' for _, c, _ in layers[(j, i)]) for j, i in _cell_samples(x, z, res))

    def all_water(x, z):
        """Let's Go's water is the top surface of every sample of the cell."""
        return all((_top(layers, j, i) or (0, '', ''))[1] == 'water' for j, i in _cell_samples(x, z, res))

    ground_kind = {}

    def is_ground(name):
        """Whether the material is of Let's Go's ground kind (read once from its file)."""
        if name not in ground_kind:
            ground_kind[name] = bool(rates.get(name)) and kind_of(name) == gf2glb.KIND_GROUND
        return ground_kind[name]

    walkable = {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z) and fm['tiles'][z][x] != 'L'}
    wet = {c for c in walkable if any_sunk(*c)}
    sunk = frozenset(wet)
    # fuchsia-strip: a walkable cell the model digs a dry basin on (no water over it) is land to FireRed, like the pen: it takes the walked land's level the same way.
    ground_of = {c: sum(grid[j][i] for j, i in _cell_samples(c[0], c[1], res)) / (res * res) for c in walkable}
    dug = dug_cells(fm, ground_of, walkable, wet)
    wet |= dug
    # the whole pen, the cells under a water sheet of Let's Go's too: FireRed gives a pen's walled cells no water (Fuchsia (13..17,8..9): five of its ten were
    # "wet", the other five were no walled group without them, and the pit stayed black)
    pocket = pocket_cells(fm, ground_of, walkable - dug)
    wet |= set(pocket)
    # pit-walls: the wall cells in the same pit as the pen or a walled pool
    walls = pit_walls(fm, grid, res, joined(pocket) + walled_pools(fm))
    drops = drop_cells(fm, {c: [grid[j][i] for j, i in _cell_samples(c[0], c[1], res)] for c in walkable - wet}, ground_of, walkable - wet - stair_layer_cells(layers, res))      # walked-steps-one-level: a drop inside one cell is spread over the cell
    pocket.update(drops)
    wet |= set(pocket)
    # W1: outward from the dry walkable cells: a wet cell takes the lowest level of the cells with ground round it and the ground material of the first of them.
    level, material = {}, {}

    def ground_name(x, z):
        """The material of the ground of Let's Go's the cell wears, or None."""
        lands = [t[2] for t in (_top(layers, j, i) for j, i in _cell_samples(x, z, res)) if t is not None and t[1] == 'land']
        # GRASS-TUFTS E: a raised cell wears a ground, never a card lying on it (a tuft card is the highest 'land' sample of the bank, its material a
        # card's: it drew the cell as straight-edged greens): of each sample the highest land surface of Let's Go's ground kind, the commonest of those;
        # a cell with none (a bridge deck, paving, a cave floor) offers the top surface, as before.
        grounds = []
        for j, i in _cell_samples(x, z, res):
            own = [t for t in layers.get((j, i), []) if t[1] == 'land' and is_ground(t[2])]
            if own and (_top(layers, j, i) or (0, '', ''))[1] == 'land':
                grounds.append(max(own)[2])
        lands = grounds or lands
        return max(sorted(set(lands)), key=lands.count) if lands else None
    for (x, z) in sorted({(x, z) for z in range(h) for x in range(w)} - wet):
        samples = [grid[j][i] for j, i in _cell_samples(x, z, res)]
        level[(x, z)] = sum(samples) / len(samples)
        name = ground_name(x, z)
        if name is not None:
            material[(x, z)] = name
    # a drop whose high neighbour has no ground to give (a bridge's deck, a lawn's edge the game draws) is left as it is: it took the LOWEST level beside it below, and one
    # walked half a tile inside Cerulean's bridge
    left = True
    while left:
        left = [c for c in sorted(drops) if pocket[c][1] not in material and pocket[c][1] not in wet]
        for c in left:
            del drops[c], pocket[c]
            wet.discard(c)
            level[c] = ground_of[c]
            name = ground_name(*c)
            if name is not None:
                material[c] = name
    body_names = {n for n in rates if scenery_kinds.is_water(n.split('|')[0]) and kind_of(n) == gf2glb.KIND_WATER}
    raised, todo = [], set(wet)
    while todo:
        ring = []
        for (x, z) in sorted(todo):
            if (x, z) in pocket and pocket[(x, z)][1] in material:
                ring.append(((x, z), pocket[(x, z)][0], material[pocket[(x, z)][1]], True))
                continue
            if (x, z) in drops:
                continue      # its high neighbour is still to take its own level: never the lowest beside it
            near = [(x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1) if (a or b) and (x + a, z + b) in level and (x + a, z + b) in material]
            if near:
                # water-flood: a neighbour that is FireRed water is a bed, not land: its level is not the land's. With land beside the cell the level is the land's lowest;
                # with none, the water's own level over the cell (the highest sample of the sheet there), else the old lowest.
                land = [c for c in near if fm['tiles'][c[1]][c[0]] != 'W']
                # fuchsia-pen: no dig where FireRed has land. A cell FireRed blocks beside the cell keeps the model's own pit (the pen's log walls stand on a pond's bed, -1.26),
                # so the level comes from the cells FireRed lets one walk; only a cell with no walked land beside it falls back to what is there (and waits a ring while a walked
                # cell of the ring ahead of it has land: `landed` below).
                walked = [c for c in land if fm['tiles'][c[1]][c[0]] != 'X']
                tops = [yy for j, i in _cell_samples(x, z, res) for yy, cls, nm in layers.get((j, i), []) if cls == 'water' and nm in body_names]
                lv = min(level[c] for c in (walked or land)) if land else (max(tops) if tops else min(level[c] for c in near))
                ring.append(((x, z), lv, material[sorted(near, key=lambda c: (math.hypot(c[0] - x, c[1] - z), c))[0]], bool(walked)))
        if not ring and todo <= dug | set(pocket):
            # (a dry cell under its land with no ground of Let's Go's beside it, `pocket`: as the hollows)
            # dry hollows with no ground of Let's Go's round them (a Sevii map's made slopes: Ruin Valley): nothing to take a level and a ground from, and no water over
            # them: they stay as they are. Under water it is a fault, and stops.
            level.update({c: ground_of[c] for c in todo})
            wet -= todo
            dug -= todo
            break
        if not ring:
            raise ValueError("%s: the walkable cells %s are under water and no cell with a ground of its own of Let's Go's is next to them: nothing to take their level and ground from" % (fm.get('id', '?'), sorted(todo)[:4]))
        # shore-ground: a walked cell takes the land beside it, never the water's top while a walked cell beside it is still to take the land's level (Pallet's
        # (7,16) and (8,16): beside the pond's own cells, one ring before the row behind them, they took -0.5, a pit half a tile under the ground round them). A cell
        # with only water beside it waits one ring when a walked cell of the ring ahead of it has land; with none in the ring (a pool of walkable cells with no land
        # beside any of them: Seafoam B3F), it takes the water's level as before.
        if any(landed for _, _, _, landed in ring):
            waiting = [c for c, _, _, landed in ring if not landed and any((c[0] + a, c[1] + b) in todo for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b)]
            ring = [r for r in ring if r[0] not in waiting]
        for c, lv, mat, _ in ring:
            level[c], material[c] = lv, mat
            raised.append((c, round(lv, 3), mat))
            todo.discard(c)
    for c, (lv, low) in sorted(walls.items()):
        if low in material and c not in {r[0] for r in raised}:
            raised.append((c, round(lv, 3), material[low]))
    # water-flood (W1b): a walkable land cell at the edge of a FireRed water cell whose ground lies under that water's level (Vermilion's quay edge, 0.1 to 0.8
    # under the sea). When the land one cell further inland (across from the water) is not below the water, the edge cell is a dip at the shore: it is raised to the
    # water's top + 0.12 in its own ground, as a cell under water is. When that land is also below the water, raising the edge would build a dyke round low ground and the
    # water's level is what is wrong: the cell is left and named in `lowland` (cell, its level, the land inland's lowest, the water's).
    lowland, taken = [], {c for c, _, _ in raised}
    dips = {}
    for (x, z) in sorted(walkable - taken - wet):
        if fm['tiles'][z][x] == 'W' or (x, z) not in level or (x, z) not in material:
            continue
        marks, inland = [], []
        for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + a, z + b)
            if 0 <= n[0] < w and 0 <= n[1] < h and fm['tiles'][n[1]][n[0]] == 'W':
                tops = [yy for j, i in _cell_samples(n[0], n[1], res) for yy, cls, nm in layers.get((j, i), []) if cls == 'water' and nm in body_names]
                if tops:
                    marks.append(max(tops))
                    ic = (x - a, z - b)
                    inland.append(ic if ic in level and 0 <= ic[0] < w and 0 <= ic[1] < h and fm['tiles'][ic[1]][ic[0]] != 'W' else None)
        if marks and level[(x, z)] < min(marks) - 0.05:
            dips[(x, z)] = (min(marks), [c for c in inland if c is not None])
    for c, (wl, inland) in sorted(dips.items()):
        # an inland cell that is itself a dip is raised by this same rule: it is not low ground
        low = [level[i] for i in inland if i not in dips and level[i] < wl - 0.05]
        if low:
            lowland.append((c, round(level[c], 3), round(min(low), 3), round(wl, 3)))
        elif inland:
            raised.append((c, round(wl + 0.12, 3), material[c]))
    missing = sorted({m for _, _, m in raised if m not in rates})
    if missing:
        raise ValueError("%s: the ground material(s) %s of the raised cells have no picture rate in the files" % (fm.get('id', '?'), missing))
    # W2: the FireRed water cells Let's Go's water does not cover in every sample. They are drawn with the map's own water material (the body
    # of its sea: the water kind of the importer's own shader table, its textures and parameters from the file) at the level of the nearest sample of that water; a map that has
    # no such material gets no water here (named by the census).
    body = {n for n in rates if scenery_kinds.is_water(n.split('|')[0]) and kind_of(n) == gf2glb.KIND_WATER}
    sea = {}
    for (j, i), items in layers.items():
        for y, cls, name in items:
            if cls == 'water' and name in body:
                sea.setdefault((i // res, j // res), []).append((y, name))
    dry = {(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'W' and not all_water(x, z)}
    water = []
    if sea:
        for (x, z) in sorted(dry):
            near = min(sorted(sea), key=lambda c: (math.hypot(c[0] - x, c[1] - z), c))
            y, name = min(sorted(sea[near]), key=lambda t: t[1])
            water.append(((x, z), lake_quad_level((x, z), y, sea, fm['tiles'], lakes), name))
    # W7 (BUG-c3924eae): the level of the water over each FireRed water cell, for the bed cut (`cut_ground`'s `deep`): the lowest water surface of
    # Let's Go's own water (a water BODY: never a rock named for the sea, whose foot is not the water's level) in the cell's samples, else the level of the water this step draws there.
    deep = {}
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] == 'W':
                ys = [y for j, i in _cell_samples(x, z, res) for y, cls, name in layers.get((j, i), []) if cls == 'water' and name in body]
                if ys:
                    deep[(x, z)] = min(ys)
    for c, y, _ in water:
        deep.setdefault(c, y)
    tops = dict(deep)      # SF-9h: every FireRed water cell's top, for the land beside it
    # Only a pond that has the two looks side by side: a group of FireRed water cells (four neighbours) that holds a cell this step draws water on
    # (the light one) keeps its bed cut; a pond Let's Go covers whole, or a river with no drawn cell, is left as it is.
    drawn, keep_cells, seen = {c for c, _, _ in water}, set(), set()
    for start in sorted(deep):
        if start in seen:
            continue
        group, todo = set(), [start]
        while todo:
            c = todo.pop()
            if c in group or c not in deep:
                continue
            group.add(c)
            todo += [(c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)]
        seen |= group
        if group & drawn:
            keep_cells |= group
    deep = {c: y for c, y in deep.items() if c in keep_cells}
    # W7b (water-join): no quad is ever shrunk. The water this step draws takes its cell whole and Let's Go's sheet is cut off the cell at its edges (apply), so
    # every join of the two lies on a cell line: no bare strip and no two see-through sheets on top of each other.
    # W7c: the bed lies under the whole of the sheet, not only under FireRed's water cells: the cells of the map beside a kept pond that Let's Go's water
    # also covers (the sheet overruns the pond by a strip), and, at the map's edge, the cells past it that the pond runs on into (the connected map draws its
    # own water there; what is cut is only ground lying more than BED under the water, never land above it).
    if deep:
        for (x, z), y in sorted(deep.items()):
            for a in (-1, 0, 1):
                for b2 in (-1, 0, 1):
                    n = (x + a, z + b2)
                    if n in deep or fm['tiles'][n[1]][n[0]] == 'W' if (0 <= n[0] < w and 0 <= n[1] < h) else False:
                        continue
                    if 0 <= n[0] < w and 0 <= n[1] < h:
                        ys = [yy for j, i in _cell_samples(n[0], n[1], res) for yy, cls, name in layers.get((j, i), []) if cls == 'water' and name in body]
                        if ys:
                            deep.setdefault(n, min(ys))
        for (x, z), y in sorted(list(deep.items())):
            for dx, dz, edge in ((0, 1, z == h - 1), (0, -1, z == 0), (1, 0, x == w - 1), (-1, 0, x == 0)):
                if edge:
                    for k in range(1, 4):
                        for side in (-1, 0, 1):
                            n = (x + dx * k + (side if dx == 0 else 0), z + dz * k + (side if dz == 0 else 0))
                            if not (0 <= n[0] < w and 0 <= n[1] < h):
                                deep.setdefault(n, y)
    # SF-9h (C): land beside water stands over it. A walkable dry cell with a water cell beside it, whose ground is under that water's top + BANK, is
    # raised (W1's quad) to the level of the water's top + BANK; a shallow cell (FireRed's shallow water) is held 0.10 under the top, no deeper.
    wet_beh = set(area_rules.WET_BEHAVIOURS)
    shallow = {(x, z) for z in range(h) for x in range(w) if (fm.get('behaviors') or [0] * (w * h))[z * w + x] in wet_beh and fm['tiles'][z][x] != 'W'}
    done = {c for c, _, _ in raised}
    named = {c for c, _, _, _ in lowland}      # the low ground W1b named and left: the shore rule leaves it too (a dyke round low ground)
    walk_dry = {c for c in walkable if c in level and c not in done and c not in named and fm['tiles'][c[1]][c[0]] != 'W'}
    for c, lv in sorted(shore_levels(level, tops, walk_dry, shallow).items()):
        if c in material:
            raised.append((c, lv, material[c]))
    return dict(raised=raised, sunk=sunk, dug=sorted(dug), lowland=lowland, dry=dry, water=water, rates=rates, layers=layers, sea=sea, deep=deep, land=dict(material))


def past_water(fm, maps):
    """W3: the cells past fm's edge, in its frame, that a connected map holds as FireRed water (a 'W' of its tiles, by the connection's
    offset: neighbour_ground_squares' placing)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = set()
    for c in fm.get('connections', []):
        nb = maps.get(c['map'])
        if nb is None or c['direction'] not in ('down', 'up', 'left', 'right'):
            continue
        tiles = nb['tiles']
        wb, hb, off = len(tiles[0]), len(tiles), c['offset']
        for zb in range(hb):
            for xb in range(wb):
                if tiles[zb][xb] == 'W':
                    out.add({'down': (xb + off, h + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (w + xb, zb + off)}[c['direction']])
    return out


def past_rect(fm, maps):
    """W3b (BUG-c3924eae, v3): every cell of the maps connected to fm, in fm's frame, that lies outside fm's own rectangle (neighbour_ground_squares'
    placing, as past_water): a map draws no water there; the connected map draws its own."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = set()
    for c in fm.get('connections', []):
        nb = maps.get(c['map'])
        if nb is None or c['direction'] not in ('down', 'up', 'left', 'right'):
            continue
        wb, hb, off = len(nb['tiles'][0]), len(nb['tiles']), c['offset']
        for zb in range(hb):
            for xb in range(wb):
                cell = {'down': (xb + off, h + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (w + xb, zb + off)}[c['direction']]
                if not (0 <= cell[0] < w and 0 <= cell[1] < h):
                    out.add(cell)
    return out


def WATER_SHEET(own):
    """W3b's cut: the water kind by name (the sheet and its waves); cut_ground's `kinds` keeps a rock named for the sea out of it."""
    return scenery_kinds.kind(own) == 'water'


def cut_water_over(files, cells):
    """sea-past-edge: a map's own water sheet (and its waves) past its edge goes over every cell of `cells` (the cells a neighbour draws itself, over_neighbour.levels),
    whatever the heights: two maps' files are in their own frames, and a height test left Route 19's sea (a Let's Go sheet that runs 17 tiles past the map's north
    edge) over Fuchsia's plaza as a see-through blue sheet. A rock named for the sea and every other piece stay (`kinds`). Returns the number of triangles dropped or cut."""
    over = {c: float('-inf') for c in cells}
    return sum(cut_ground(f, over, WATER_SHEET, kinds={gf2glb.KIND_WATER, gf2glb.KIND_WAVE}) for f in files) if over else 0


def drawn_past(files, w, h):
    """The cells past the edge of a w x h map on which its files draw anything but water (a triangle's middle)."""
    out = set()
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            if scenery_kinds.kind((mat or '').split('|')[0]) == 'water':
                continue
            x, z = area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3)
            if not (0 <= x < w and 0 <= z < h):
                out.add((x, z))
    return out


def past_levels(fm, maps, files, heights, sea):
    """W3: {(x, z): level} for the cells past fm's edge that a connected map holds as FireRed water and this map's files draw on: the map's
    harbour sea (`water` of its height file), else the level of the nearest sample of its water (`sea` of `plan`, as for W2), else none
    (-inf: all of it is cut)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cells = drawn_past(files, w, h) & past_water(fm, maps)
    out = {}
    for (x, z) in sorted(cells):
        if heights.get('water') is not None:
            out[(x, z)] = heights['water']
        elif sea:
            near = min(sorted(sea), key=lambda c: (math.hypot(c[0] - x, c[1] - z), c))
            out[(x, z)] = min(sorted(sea[near]), key=lambda t: t[1])[0]
        else:
            out[(x, z)] = float('-inf')
    return out


def _kind(path, name):
    """The Let's Go kind a material of a file names (its `extras.lg.kind`, gf2glb's KIND_*: the importer's own class of its shader), None for none."""
    j = harbour_rules._read(path)[0]
    m = next((m for m in j['materials'] if m.get('name') == name), None)
    return ((m or {}).get('extras', {}).get('lg') or {}).get('kind')


def source_color(src, name):
    """The vertex colour (COLOR_0) the water material `name` is drawn with in the file `src`: the commonest value over its primitives, or None when it has none."""
    import collections
    j, b = glb_merge.read(src)
    seen = collections.Counter()
    for me in j['meshes']:
        for p in me['primitives']:
            if 'material' not in p or j['materials'][p['material']].get('name') != name or 'COLOR_0' not in p['attributes']:
                continue
            a = j['accessors'][p['attributes']['COLOR_0']]
            v = j['bufferViews'][a['bufferView']]
            n = {'VEC3': 3, 'VEC4': 4}[a['type']]
            if a['componentType'] != 5126:
                continue
            off = v.get('byteOffset', 0) + a.get('byteOffset', 0)
            st = v.get('byteStride') or n * 4
            for k in range(a['count']):
                seen[tuple(round(x, 4) for x in struct.unpack_from('<%df' % n, b, off + k * st)) + ((1.0,) if n == 3 else ())] += 1
    return seen.most_common(1)[0][0] if seen else None


def write_water(path, cells, rates):
    """`<map>_water.glb`: a flat quad per water cell at its level, in the water material of the file it was taken from, copied whole (its picture(s),
    sampler(s) and Let's Go extras: the game draws it as it draws that file's own water). `cells`: [((x, z), level, material name)]. The
    picture rate of the material over the ground sets the quad's texture coordinates, as for the ground quads. Returns the manifest info."""
    out = glb_merge.Out()
    by_mat = {}
    for cell, level, name in cells:
        by_mat.setdefault(name, []).append((cell, level))
    prims = []
    for name, items in sorted(by_mat.items()):
        rate, src = rates[name]
        j, b = glb_merge.read(src)
        mi = next(k for k, m in enumerate(j['materials']) if m.get('name') == name)
        material = _copy_material(out, j, b, mi)
        pos, uvs, idx = [], [], []
        for (cx, cz), level in items:
            base = len(pos)
            x0, x1, z0, z1 = cx - 0.5, cx + 0.5, cz - 0.5, cz + 0.5
            for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)):
                pos.append((x, level, z))
                uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
            idx += [base, base + 2, base + 1, base, base + 3, base + 2]
        attrs = dict(POSITION=_acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=_acc(out, [(0.0, 1.0, 0.0)] * len(pos), 'VEC3', 5126, 34962),
                     TEXCOORD_0=_acc(out, uvs, 'VEC2', 5126, 34962))
        color = source_color(src, name)      # W7a: the water it is taken from carries a vertex colour (Let's Go's pond: white at 0.898); a quad with none drew dark beside it
        if color is not None:
            attrs['COLOR_0'] = _acc(out, [color] * len(pos), 'VEC4', 5126, 34962)
        prims.append(dict(attributes=attrs,
                          indices=_acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4))
    out.j['meshes'].append(dict(name='wet_water', primitives=prims))
    out.j['nodes'].append(dict(name='wet_water', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])


SHEET_KEEP = 0.01          # a sheet within this of the map's sea level is at it
SHEET_XZ = 0.01            # two triangles whose corners agree to this in the plane are the same triangle (the same sea laid twice)
ROCK_LEVEL = 0.1           # a rock named for the sea laid twice differs by the files' own offset in height, up to this


def _sea_prims(path):
    """[(j, bytearray b, start, [(prim, kind, world positions, indices, mesh used by one node alone)])] of a file's primitives whose material is water
    by its name (scenery_kinds) and whose Let's Go kind is the water sheet (KIND_WATER, 'sheet'), the wave's foam ('foam') or neither (a rock named for the sea, 'rock')."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    out = []
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                mat = j['materials'][p['material']] if 'material' in p else {}
                own = mat.get('name', '').split('|')[0]
                lg = ((mat.get('extras') or {}).get('lg') or {}).get('kind')
                foam = lg == gf2glb.KIND_WAVE or own.startswith('wave')
                if not (scenery_kinds.is_water(own) or foam) or 'indices' not in p:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                out.append((p, 'foam' if foam else 'sheet' if lg == gf2glb.KIND_WATER else 'rock', pos, idx, uses.get(nd['mesh'], 0) <= 1))
        for c in nd.get('children', []):
            stack.append((c, m))
    return j, b, start, out


def drop_duplicate_sheets(files, level=None, lakes=()):
    """water-cover (TWO): Let's Go's area files for one map each carry the same sea (Route 12's files 6, 7 and 8; Route 20's 4 and 5), so every cell
    has two or three sheets at the same level or a hand apart, and a rock named for the sea twice. A triangle of a sheet that another file's sheet
    has too (the same corners in the plane) is kept in ONE file: the one at the map's sea level (`level`, within SHEET_KEEP; None: the level most of
    the sheets lie at), else the highest, among equals the first file; the others' copies are taken out of their index lists in place. A rock named
    for the sea, or a wave's foam, goes as the second copy only when its corners are the same in the plane and in height (ROCK_LEVEL). Nothing else of a file moves; a
    mesh several nodes draw is left. `lakes`: the levels of the lakes the plateau rule lifted (the height file's `lake_levels`): a copy standing at one is the one kept,
    never the copy left underground. Returns the number of triangles dropped."""
    read = [_sea_prims(f) for f in files]
    sig = lambda pos, ks: tuple(sorted((round(pos[k][0] / SHEET_XZ), round(pos[k][2] / SHEET_XZ)) for k in ks))
    seen = {}
    area = {}
    for fi, (_, _, _, prims) in enumerate(read):
        for p, kind, pos, idx, single in prims:
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                y = sum(pos[k][1] for k in ks) / 3
                if kind == 'sheet':
                    seen.setdefault(sig(pos, ks), []).append((fi, y))
                    area[round(y, 2)] = area.get(round(y, 2), 0) + 1
    if level is None and area:
        level = max(sorted(area), key=area.get)

    def keeper(group):
        up = [g for g in group if any(abs(g[1] - lk) <= SHEET_KEEP for lk in lakes)]
        if up:
            return min(up, key=lambda g: g[0])[0]
        near = [g for g in group if level is not None and abs(g[1] - level) <= SHEET_KEEP]
        pool = near or group
        return min(pool, key=lambda g: (-g[1] if not near else abs(g[1] - level), g[0]))[0]
    keep_file = {k: keeper(v) for k, v in seen.items() if len({g[0] for g in v}) > 1}
    rocks = {}
    dropped = 0
    for fi, ((j, b, start, prims), path) in enumerate(zip(read, files)):
        changed = False
        taken = set()
        for p, kind, pos, idx, single in prims:
            if not single:
                continue
            keep = []
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                y = sum(pos[k][1] for k in ks) / 3
                gone = False
                if kind == 'sheet':
                    s = sig(pos, ks)
                    if s in keep_file and keep_file[s] != fi:
                        gone = True
                    elif s in keep_file and (fi, s) in taken:      # the same triangle twice in the keeper: one copy
                        gone = True
                    elif s in keep_file:
                        taken.add((fi, s))
                else:
                    s = (kind, sig(pos, ks))
                    for other_fi, other_y in rocks.get(s, []):
                        if other_fi != fi and abs(other_y - y) <= ROCK_LEVEL:
                            gone = True
                    if not gone:
                        rocks.setdefault(s, []).append((fi, y))
                if gone:
                    dropped += 1
                else:
                    keep += ks
            if len(keep) != len(idx):
                a = j['accessors'][p['indices']]
                v = j['bufferViews'][a['bufferView']]
                fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
                data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                b[off:off + len(data)] = data
                a['count'] = len(keep)
                if 'min' in a:
                    a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
                changed = True
        if changed:
            js = json.dumps(j, separators=(',', ':')).encode()
            js += b' ' * ((4 - len(js) % 4) % 4)
            binary = bytes(b[start:])
            head = struct.pack('<II', len(js), 0x4E4F534A) + js
            total = 12 + len(head) + 8 + len(binary)
            glb_stage.write(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped


def shift_water(path, old, dy, reach=0.3):
    """water-body (one level per body): moves the water of the file `path` that stands at `old` (the world height of a primitive's middle within `reach` of it: the
    sheet, its waves' foam, a rock named for the sea) up by `dy`, in place; every other primitive stays. A primitive whose positions another primitive of the file
    that stays shares is not moved: it is named in the error (loud, never half moved). Returns the number of primitives moved."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    moves, stays = {}, set()
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    seen_mesh = {}
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            seen_mesh[nd['mesh']] = seen_mesh.get(nd['mesh'], 0) + 1
            for p in j['meshes'][nd['mesh']]['primitives']:
                acc = p['attributes']['POSITION']
                mat = j['materials'][p['material']] if 'material' in p else {}
                own = mat.get('name', '').split('|')[0]
                lg = ((mat.get('extras') or {}).get('lg') or {}).get('kind')
                water = scenery_kinds.is_water(own) or lg in (gf2glb.KIND_WATER, gf2glb.KIND_WAVE) or own.startswith('wave')
                ys = [m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3] for x, y, z in harbour_rules._accessor(j, bytes(b), start, acc)]
                if water and ys and abs(sum(ys) / len(ys) - old) <= reach:
                    moves[acc] = dy / m[1][1]
                else:
                    stays.add(acc)
        for c in nd.get('children', []):
            stack.append((c, m))
    if any(seen_mesh.get(k, 0) > 1 for k in {nd['mesh'] for nd in j['nodes'] if 'mesh' in nd} if any(p['attributes']['POSITION'] in moves for p in j['meshes'][k]['primitives'])):
        raise ValueError('%s: a water mesh several nodes draw cannot be moved by one number' % path)
    if moves.keys() & stays:
        raise ValueError('%s: positions shared by water that moves and a primitive that stays: accessors %s' % (path, sorted(moves.keys() & stays)))
    for acc, d in moves.items():
        a = j['accessors'][acc]
        v = j['bufferViews'][a['bufferView']]
        off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        stride = v.get('byteStride', 12)
        for k in range(a['count']):
            o = off + k * stride + 4
            b[o:o + 4] = struct.pack('<f', struct.unpack_from('<f', b, o)[0] + d)
        if 'min' in a:
            a['min'][1] += d
            a['max'][1] += d
    if moves:
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return len(moves)


def water_bodies(maps):
    """water-body: the groups of maps whose water cells ('W') meet across a border (the cell across, on the connected map, is water too): [set of map ids], only
    the groups of two maps or more. `maps`: the maps by id (tiles, connections), the importer's own `border_sea_cells` reading of a border."""
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    water = {mid: {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'} for mid, fm in maps.items() if fm.get('tiles')}
    for mid, cells in water.items():
        for x, z in cells:
            for a, c in ((1, 0), (0, 1)):
                if (x + a, z + c) in cells:
                    parent[find((mid, x, z))] = find((mid, x + a, z + c))
    for mid, fm in maps.items():
        if mid not in water:
            continue
        w, d = len(fm['tiles'][0]), len(fm['tiles'])
        for c in fm.get('connections', []):
            nb = c['map']
            if nb not in water:
                continue
            nw, nd = len(maps[nb]['tiles'][0]), len(maps[nb]['tiles'])
            if c['direction'] in ('up', 'down'):
                z, nz = (0, nd - 1) if c['direction'] == 'up' else (d - 1, 0)
                pairs = [((x, z), (x - c['offset'], nz)) for x in range(w)]
            else:
                x, nx = (0, nw - 1) if c['direction'] == 'left' else (w - 1, 0)
                pairs = [((x, z), (nx, z - c['offset'])) for z in range(d)]
            for (ax, az), (bx, bz) in pairs:
                if (ax, az) in water[mid] and (bx, bz) in water[nb]:
                    parent[find((mid, ax, az))] = find((nb, bx, bz))
    groups = {}
    for key in list(parent):
        groups.setdefault(find(key), set()).add(key[0])
    return [g for g in groups.values() if len(g) > 1]


def body_moves(bodies, record):
    """water-body (one level per body): {map: {old level: new level}} for the bodies that are a lake on high ground, not the sea. `record[map]` = dict(sea=the
    sea level the rules held (height file `sea_level`) or None, lakes=the lifted levels (`lake_levels`), low=the lowest ground under any of the map's water
    cells, or None). A map is a sea map when its held sea level is not under all its water's ground (the sea has a bed under it: `low` <= `sea`); a body with a
    sea map is the sea (Route 12: the rule that holds it at the datum stays) and nothing moves. A body with no sea map and a lifted lake has ONE level, the lowest
    of its lakes (the water stands under every bank): every level of its maps (a plateau's pool still held at the datum under the ground, a lake a few hundredths
    off) goes to it."""
    out = {}
    for body in bodies:
        recs = {m: record[m] for m in body if m in record}
        if any(r.get('sea') is not None and r.get('low') is not None and r['low'] <= r['sea'] for r in recs.values()):
            continue
        lakes = sorted({lv for r in recs.values() for lv in (r.get('lakes') or [])})
        if not lakes:
            continue
        one = lakes[0]
        for m, r in recs.items():
            levels = list(r.get('lakes') or []) + ([r['sea']] if r.get('sea') is not None else [])
            moved = {lv: one for lv in levels if abs(lv - one) > 1e-9}
            if moved:
                out[m] = moved
    return out


COVER_N = 8        # the samples across a cell that say whether a sheet covers it whole; the outer ones lie 1/16 in from the edge, so a sheet up to 0.06 short of an edge (donor sheets end a hair short) still covers the cell


def _sheet_cover(path):
    """{(x, z): {sample: height}} of the sheet triangles (the water kind, not foam or a rock) the file draws, on the importer's cell grid: COVER_N x COVER_N
    samples a cell, a sample covered when a triangle holds it (the samples lie off every corner the cell grid and the quads share).
    Import clock 1.3.1: the samples of all the cells in a triangle's box are tried together in arrays (the very expressions, in doubles); the covered ones are put in
    cell by cell, sample by sample in the order the loops made (x, z, i, k), so the dicts are the same, down to their order (the sums over them run in it)."""
    import numpy as np
    out = {}
    unit = (np.arange(COVER_N) + 0.5) / COVER_N
    for p, kind, pos, idx, single in _sea_prims(path)[3]:
        if kind != 'sheet':
            continue
        for t in range(0, len(idx) - 2, 3):
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [pos[k] for k in idx[t:t + 3]]
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if abs(d) < 1e-12:
                continue
            xs = np.arange(math.floor(min(ax, bx, cx) + 0.5), math.floor(max(ax, bx, cx) + 0.5) + 1)
            zs = np.arange(math.floor(min(az, bz, cz) + 0.5), math.floor(max(az, bz, cz) + 0.5) + 1)
            if not len(xs) or not len(zs):
                continue
            px = ((xs - 0.5)[:, None] + unit[None, :])[:, None, :, None]      # (x, z, i, k)
            pz = ((zs - 0.5)[:, None] + unit[None, :])[None, :, None, :]
            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
            l3 = 1 - l1 - l2
            hit = np.argwhere(np.minimum(np.minimum(l1, l2), l3) >= -1e-9)
            if not len(hit):
                continue
            hx, hz, hi, hk = hit[:, 0], hit[:, 1], hit[:, 2], hit[:, 3]
            height = (l1[hx, hz, hi, hk] * ay + l2[hx, hz, hi, hk] * by + l3[hx, hz, hi, hk] * cy).tolist()
            for x, z, i, k, y in zip(xs[hx].tolist(), zs[hz].tolist(), hi.tolist(), hk.tolist(), height):
                out.setdefault((x, z), {}).setdefault((i, k), y)
    return out


def cover_cells(files, level=None, lakes=()):
    """water-cover part two (TWO): where the sheets of the map's files overlap with DIFFERENT triangles (Route 24's files 2 and 3 split the same sea two ways,
    one file's long quad lies over another's cell quads), a cell is kept ONE sheet. The winner of a cell is a file whose sheet covers it whole (every sample):
    the one at the map's sea level (`level`, within SHEET_KEEP; None: the level most of the sheets lie at), else the highest, among equals the first file, as
    drop_duplicate_sheets chooses. Every other file's sheet is cut at the cells' edges (cut_ground) and the pieces over a cell the winner covers whole go; a
    cell the winner covers in part only keeps both. A copy standing at a lifted lake's level (`lakes`) wins before the sea level does. Run after drop_duplicate_sheets. Returns the number of triangles dropped or cut."""
    cover = [_sheet_cover(f) for f in files]
    if level is None:
        area = {}
        for c in cover:
            for ys in c.values():
                for y in ys.values():
                    area[round(y, 2)] = area.get(round(y, 2), 0) + 1
        level = max(sorted(area), key=area.get) if area else None
    whole = COVER_N * COVER_N
    gone = [{} for _ in files]
    for cell in sorted({c for cv in cover for c in cv}):
        holders = [fi for fi, cv in enumerate(cover) if cell in cv]
        if len(holders) < 2:
            continue
        full = [(fi, sum(cover[fi][cell].values()) / whole) for fi in holders if len(cover[fi][cell]) >= whole]
        if not full:
            continue
        up = [g for g in full if any(abs(g[1] - lk) <= SHEET_KEEP for lk in lakes)]
        near = [g for g in full if level is not None and abs(g[1] - level) <= SHEET_KEEP]
        pool = up or near or full
        win = min(pool, key=lambda g: (g[0],) if up else (-g[1] if not near else abs(g[1] - level), g[0]))[0]
        for fi in holders:
            if fi != win:
                gone[fi][cell] = float('-inf')
    return sum(cut_ground(f, g, which=WATER_SHEET, kinds={gf2glb.KIND_WATER}) if g else 0 for f, g in zip(files, gone))


BARE_POINTS = tuple((-0.375 + 0.25 * i, -0.375 + 0.25 * k) for i in range(4) for k in range(4))      # a cell's 4 x 4 samples


DECK_CLEAR = 0.5      # the deck stands at least this far over the sea it is laid over (tiles)
PIER_REACH = 3      # a pier is at most this many cells across: water on both sides of a walkable cell within this many cells is the sea under a deck


def pier_sea_cells(tiles):
    """route12-pier: the walkable cells of a map (not water `W`, not blocked `X`) that stand between water on two opposite sides, with only walkable cells between them,
    the water at most PIER_REACH cells off on each: a pier or a deck's arm over the sea. FireRed calls them land, so no sheet or bed was laid under them; a seam in the deck
    showed the void. Sorted cells (x, z)."""
    h = len(tiles)
    w = len(tiles[0]) if h else 0
    ch = lambda x, z: tiles[z][x] if 0 <= x < w and 0 <= z < h else None

    def water_within(x, z, dx, dz):
        for k in range(1, PIER_REACH + 1):
            c = ch(x + dx * k, z + dz * k)
            if c == 'W':
                return True
            if c is None or c in 'XL':
                return False
        return False

    out = []
    for z in range(h):
        for x in range(w):
            if ch(x, z) in ('W', 'X', 'L'):
                continue
            if (water_within(x, z, -1, 0) and water_within(x, z, 1, 0)) or (water_within(x, z, 0, -1) and water_within(x, z, 0, 1)):
                out.append((x, z))
    return out


def bare_cells(files, fm, skip=()):
    """water-cover (BARE): FireRed's water cells (`W`) of `fm`, not in `skip`, that no water sheet of `files` covers at half or more of their 4 x 4
    samples (a cut of the step's own, or a sheet the game never drew there, left the cell with the bed showing and no surface). Sorted cells."""
    wet = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'} - set(skip)
    if not wet:
        return []
    cells = {}
    for path in files:
        if not os.path.exists(path):
            continue
        for t in _body_triangles(path):
            for cx in range(math.floor(min(v[0] for v in t) + 0.5), math.floor(max(v[0] for v in t) + 0.5) + 1):
                for cz in range(math.floor(min(v[2] for v in t) + 0.5), math.floor(max(v[2] for v in t) + 0.5) + 1):
                    if (cx, cz) in wet:
                        cells.setdefault((cx, cz), []).append(t)
    out = []
    for c in sorted(wet):
        got = sum(1 for dx, dz in BARE_POINTS if any(_height_on(t, c[0] + dx, c[1] + dz) is not None for t in cells.get(c, [])))
        if got * 2 < len(BARE_POINTS):
            out.append(c)
    return out


def fade_step(mid, fm, files, entry, maps):
    """W9 on a map's own sheets, whatever else the step did on it. True when a file changed (its entry's hash is set again)."""
    if not BANK_ON:
        return False
    beyond = past_water(fm, maps) if maps is not None else set()
    changed = False
    for e, f in zip(entry['scenes'], files):
        if lift_fade(f, fm['tiles'], beyond):
            e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
            changed = True
    return changed


def lift_fade(path, tiles, beyond):
    """W9 (BUG-c3924eae, v3, count 3): the water sheet's vertex alpha is Let's Go's open-water value (the file's highest) on every vertex that lies in the
    interior of FireRed's water: its fade (0.9 down to 0.5 over a strip at the sheet's edge) stays only in the shore half of a shore cell. A cell past the
    map's edge counts as water when `beyond` (the connected maps' water cells, past_water) holds it: the edge that meets a neighbour's water carries the
    open-water value, not the fade (the cut at the neighbour's rectangle exposed it as a seam). Returns the number of vertices set."""
    w, h = len(tiles[0]), len(tiles)
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    isw = lambda c: (0 <= c[0] < w and 0 <= c[1] < h and tiles[c[1]][c[0]] == 'W') or c in beyond
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    done = 0
    edits = []
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                mat = j['materials'][p['material']] if 'material' in p else {}
                if ((mat.get('extras') or {}).get('lg') or {}).get('kind') != gf2glb.KIND_WATER or 'COLOR_0' not in p['attributes']:
                    continue
                ca = j['accessors'][p['attributes']['COLOR_0']]
                if ca['type'] != 'VEC4' or ca['componentType'] not in (5126, 5121, 5123):
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                v = j['bufferViews'][ca['bufferView']]
                size = {5126: 4, 5121: 1, 5123: 2}[ca['componentType']]
                stride = v.get('byteStride', size * 4)
                base = start + v.get('byteOffset', 0) + ca.get('byteOffset', 0)
                fmt = {5126: '<f', 5121: '<B', 5123: '<H'}[ca['componentType']]
                scale = 1.0 if ca['componentType'] == 5126 else float((1 << (8 * size)) - 1)
                alphas = [struct.unpack_from(fmt, b, base + k * stride + 3 * size)[0] / scale for k in range(ca['count'])]
                top = max(alphas) if alphas else 0.0
                if top < 0.85:
                    continue
                for k, (x, y, z) in enumerate(pos):
                    if alphas[k] >= 0.85:
                        continue
                    xx, zz = min(max(x, -0.5), w - 0.5 - 1e-6), min(max(z, -0.5), h - 0.5 - 1e-6)
                    qx, qz = int(math.floor(2 * xx + 1.0)), int(math.floor(2 * zz + 1.0))
                    cx, cz = qx >> 1, qz >> 1
                    if not isw((cx, cz)):
                        continue
                    dx = -1 if qx & 1 == 0 else 1
                    dz = -1 if qz & 1 == 0 else 1
                    if all(isw(n) for n in ((cx + dx, cz), (cx, cz + dz), (cx + dx, cz + dz))):
                        edits.append((base + k * stride + 3 * size, fmt, top * scale if scale != 1.0 else top))
        for c in nd.get('children', []):
            stack.append((c, m))
    for off, fmt, val in edits:
        struct.pack_into(fmt, b, off, val if fmt == '<f' else int(round(val)))
        done += 1
    if done:
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return done


BANK_ON = True
SHORE_DOWN = 0.3     # W8: a bank face runs down to this far under the water

BANK_FILE = '%s_bank.glb'


BED_REFUSED = ('sign', 'bridge', 'fence', 'paving', 'building', 'door', 'prop', 'tree', 'water', 'walk')   # kinds (scenery_kinds.kind) a bed never wears: a prop's picture


def bed_wears(own):
    """BUG-18d92d0a (water-bed-ground): whether a material may be a bed's: ground, cliff, soil, sand or rock; never a prop's picture (a signboard under Route 19's sea, a
    bridge, a fence, a tile, a cave's ceiling `tenjo*`), nor a walk-through card (Route 19's flower cards lie under its sea: their flat faces made its whole bed wear the flower picture)."""
    return scenery_kinds.kind(own) not in BED_REFUSED and not own.startswith('tenjo') and scenery_kinds.standing_piece(own) in (None, 'boulder')


def bed_picture_first(names):
    """one-pond-one-floor (vermilion-slivers, water-dark-patch): under a water sheet no face wears a lawn. A material's name is `own|picture`; a bed whose pick has
    a picture of the same material that is no grass (`grass01_com_soil01_com|soil01_com_soil`, `cliff01_com_grass01_com|cliff01_com`) wears that one, its own sand,
    soil or rock, so no lime floor shows through the water (Fuchsia's and Route 24's beds, 13 maps in all). The names in their order, the pictures that are
    no grass first; a material with only grass pictures keeps them."""
    def grass(n):
        return (n or '').split('|')[-1].startswith('grass')
    return [n for n in names if not grass(n)] + [n for n in names if grass(n)]


NEAR_RING = 1.5     # BANK-RING K3: a pond's own bank material is the commonest steep one within this many cells of its water


ISLAND_FLOORS = ('sevii_floor_sand', 'sevii_floor_rock', 'sevii_floor_path')     # island-flat-bank: the order a cliffless made island's bank and bed take their picture (never grass: an island of grass alone keeps none, test_sevii_bank)


def bank_material(files, top_level, bed=False, island=False, near=None, no_props=False):
    """(file, material name) of the face Let's Go itself draws a bank with on this map: the commonest steep (|normal y| < 0.3) triangle's material that is no
    water, wave or sea rock and reaches down to the water's level; None when the map has none. `island` (BUG-0493bfb0, a made Sevii island): its cliffs are
    made to stand from the ground, half a tile over the sea, so none reaches the water: when none does, the commonest steep material of the files is the pick.
    `near` (BANK-RING K3): the water cells of one pond: only the pieces within NEAR_RING cells of them count; `no_props`: never a prop's picture (a fence, bridge, sign,
    cave ceiling), as for a bed. Both are for a pond's face.
    `bed` (BUG-b2b70abb): a bed whose picture would be a cliff's wears the commonest flat ground Let's Go draws under the water when the files have some (Route 24: grass-and-soil), else the bank's; never plain grass (Pallet's pond: the owner saw a grass floor under the water)."""
    import collections
    seen = collections.Counter()
    src = {}
    island_seen = collections.Counter()
    island_src = {}
    floor = collections.Counter()
    floor_src = {}
    own_floor = {}                                  # a made island's own flat ground pictures (sand first, then rock), wherever they lie
    own_flat = {}                                   # island-flat-bank: every one of a made island's flat floors (sand, rock, path, grass), for an island with no steep piece
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            own = (mat or '').split('|')[0]
            if scenery_kinds.kind(own) == 'water' or scenery_kinds.standing_piece(own) is not None:
                continue
            if bed and not bed_wears(own):
                continue
            if (no_props or near is not None) and not bed_wears(own):
                continue
            if near is not None:
                # BANK-RING K3: Let's Go's own bank at THIS pond: within NEAR_RING cells of its water, and never a prop's picture (a fence, a bridge, a sign)
                if not any(abs(sum(v[0] for v in t) / 3 - cx) <= NEAR_RING + 0.5 and abs(sum(v[2] for v in t) / 3 - cz) <= NEAR_RING + 0.5 for cx, cz in near):
                    continue
            reaches = min(v[1] for v in t) <= top_level + 0.1
            n = [(t[1][k] - t[0][k]) for k in range(3)], [(t[2][k] - t[0][k]) for k in range(3)]
            nx, ny, nz = (n[0][1] * n[1][2] - n[0][2] * n[1][1], n[0][2] * n[1][0] - n[0][0] * n[1][2], n[0][0] * n[1][1] - n[0][1] * n[1][0])
            ln = math.sqrt(nx * nx + ny * ny + nz * nz)
            if bed and island and own in ('sevii_floor_sand', 'sevii_floor_rock'):
                own_floor.setdefault(own, f)
            if island and own in ISLAND_FLOORS:
                own_flat.setdefault(own, f)
            if bed and ln > 1e-9 and abs(ny) / ln > 0.9 and max(v[1] for v in t) <= top_level + 0.05 and not (own.startswith('grass') and not any(k in own for k in ('soil', 'sand', 'cliff', 'rock'))):
                floor[own] += 1                     # BUG-b2b70abb: Let's Go's own flat ground under the water
                floor_src.setdefault(own, f)
            if ln > 1e-9 and abs(ny) / ln < 0.3:
                if reaches:
                    seen[own] += 1
                    src.setdefault(own, f)
                elif island:
                    island_seen[own] += 1
                    island_src.setdefault(own, f)
    if not seen and island:
        seen, src = island_seen, island_src
    if not seen and island and own_flat:
        # island-flat-bank (Water Labyrinth): a made island with no cliff piece has no steep triangle at all: its own flat floor is the picture, sand, else rock, else path (never grass)
        pick = next(m for m in ISLAND_FLOORS if m in own_flat)
        seen, src = collections.Counter({pick: 1}), own_flat
    cliffy = bool(seen) and seen.most_common(1)[0][0].startswith(('cliff', 'sevii_cliff'))
    if floor and cliffy:
        seen, src = floor, floor_src                # a bed in a CLIFF picture (its stripes laid flat) wears the floor Let's Go draws under the water instead
    elif cliffy and own_floor:                      # a made island has none under its water: its own sand, else its own rock floor (BUG-b2b70abb, Sevii)
        pick = 'sevii_floor_sand' if 'sevii_floor_sand' in own_floor else 'sevii_floor_rock'
        seen, src = collections.Counter({pick: 1}), own_floor
    if not seen:
        return None
    own = seen.most_common(1)[0][0]
    j = harbour_rules._read(src[own])[0]
    names = [m.get('name') for m in j['materials'] if (m.get('name') or '').split('|')[0] == own]
    if bed:
        # the same material's other pictures of the map's other files too (the bank file holds only the one it wears)
        for f in files:
            names += [n for n in (m.get('name') for m in harbour_rules._read(f)[0]['materials']) if (n or '').split('|')[0] == own and n not in names]
        names = bed_picture_first(names)
        if names and names[0] not in [m.get('name') for m in j['materials']]:
            src[own] = next(f for f in files if names[0] in [m.get('name') for m in harbour_rules._read(f)[0]['materials']])
    name = names[0] if names else None
    return (src[own], name) if name else None


SIDE_REACH = 0.6    # W8: the land's own side stands up to this far inside the land cell from the shared line (Route 21 North's islets: 0.39)
SIDE_UV = 3.0       # W8: the land's own sides take their picture top-down, u = x / 3 and v = -z / 3 (tiles): a bank face laid here takes the same


SIDE_RATE_MIN = 0.2    # v per tile up a face: under it the picture hardly changes with height (Pallet's 0.07, a little on 12 maps: 0.03..0.16) and is laid top-down as today; 0.5 to 1.04 on the rest


def _side_uv_marked(src, short):
    """True when a material of `src` named `short` (before the `|`) is marked `side_uv` 1 by the importer (Let's Go's Tex01_UV 1: its steep faces carry the side picture in TEXCOORD_1)."""
    j = harbour_rules._read(src)[0]
    return any((m.get('name') or '').split('|')[0] == short and ((m.get('extras') or {}).get('lg') or {}).get('side_uv') == 1 for m in j.get('materials', ()))


def side_rate(src, name):
    """BANK-RING K1: the picture rates of Let's Go's own steep faces (|normal y| < 0.3) of material `name` in the file `src`: (ru, rv) = the median of |du/ds| (u per
    tile along the face) and of dv/dy (v per tile up it), over the faces whose picture changes with height. None when it has no steep face of that material, or none
    whose picture changes with height by SIDE_RATE_MIN per tile or more.
    bank-wall-smear: a material marked `side_uv` 1 (a block's or cliff's side) is laid top-down in TEXCOORD_0 (v the same all the way up a wall: the smear) and keeps its
    real side picture in TEXCOORD_1, about 1.0 of the picture per tile along and 0.35 up. That set is read first; its v runs the way Let's Go's own side reads it, upright
    (the game turns it over: v = 1 - v1), so rv comes back negative: v falls as the wall rises, as the skirt's does."""
    short = (name or '').split('|')[0]
    if _side_uv_marked(src, short):
        got = _side_rate_of(src, short, 1)
        if got:
            return (got[0], -got[1])
    return _side_rate_of(src, short, 0)


def _side_rate_of(src, short, uvset):
    us, vs = [], []
    for mat, tri, uv in harbour_rules.triangles_uv(src, uvset):
        if uv is None or (mat or '').split('|')[0] != short:
            continue
        a, b, c = tri
        e1 = [b[k] - a[k] for k in range(3)]
        e2 = [c[k] - a[k] for k in range(3)]
        n = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
        ln = math.sqrt(n[0] ** 2 + n[1] ** 2 + n[2] ** 2)
        if ln < 1e-9 or abs(n[1]) / ln >= 0.3:
            continue
        hx, hz = -n[2], n[0]                                   # the face's horizontal direction: across its normal
        hl = math.hypot(hx, hz)
        if hl < 1e-9:
            continue
        hx, hz = hx / hl, hz / hl
        rows = [((p[0] - a[0]) * hx + (p[2] - a[2]) * hz, p[1] - a[1], u - uv[0][0], v - uv[0][1]) for p, (u, v) in zip(tri[1:], uv[1:])]
        (s1, y1, u1, v1), (s2, y2, u2, v2) = rows
        det = s1 * y2 - s2 * y1
        if abs(det) < 1e-9:
            continue
        du_s, du_y = (u1 * y2 - u2 * y1) / det, (s1 * u2 - s2 * u1) / det
        dv_s, dv_y = (v1 * y2 - v2 * y1) / det, (s1 * v2 - s2 * v1) / det
        if abs(dv_y) >= SIDE_RATE_MIN:
            us.append(abs(du_s))
            vs.append(dv_y if abs(du_y) < 0.5 * abs(dv_y) else None)
    vs = [v for v in vs if v is not None]
    if not vs:
        return None
    med = lambda xs: sorted(xs)[len(xs) // 2]
    return (med(us), med(vs))


def own_side_index(tris):
    """The steep triangles (|normal y| < 0.3) of the land's own sides, [(material, triangle)] -> {cell: [triangle]} by the cells their box touches. Water,
    waves and standing pieces are no side."""
    out = {}
    for mat, tri in tris:
        own = (mat or '').split('|')[0]
        if scenery_kinds.kind(own) == 'water' or scenery_kinds.standing_piece(own) is not None:
            continue
        a, b, c = tri
        u = [b[k] - a[k] for k in range(3)]
        v = [c[k] - a[k] for k in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        ln = math.sqrt(n[0] ** 2 + n[1] ** 2 + n[2] ** 2)
        if ln < 1e-9 or abs(n[1]) / ln >= 0.3:
            continue
        for cx in range(int(math.floor(min(p[0] for p in tri))), int(math.floor(max(p[0] for p in tri))) + 1):
            for cz in range(int(math.floor(min(p[2] for p in tri))), int(math.floor(max(p[2] for p in tri))) + 1):
                out.setdefault((cx, cz), []).append(tri)
    return out


def own_side_foot(index, ends, d):
    """How low the land's own side reaches under the land edge `ends` (the face's two ends; `d` = (dx, dz), from the water toward the land): the lowest
    y of the steep triangles that stand within SIDE_REACH inside the land cell from the shared line and cover part of the edge; None when there is none."""
    (ax, az), (bx, bz) = ends
    dx, dz = d
    line = ax * abs(dx) + az * abs(dz)            # the shared line's coordinate across the edge
    lo, hi = sorted((az * abs(dx) + ax * abs(dz), bz * abs(dx) + bx * abs(dz)))   # the edge's extent along it
    cells = {(int(math.floor(x)), int(math.floor(z))) for x in (ax + dx * 0.3, bx + dx * 0.3) for z in (az + dz * 0.3, bz + dz * 0.3)}
    seen, foot = [], None
    for cell in cells:
        for tri in index.get(cell, []):
            if any(tri is s for s in seen):
                continue
            seen.append(tri)
            across = [(p[0] * abs(dx) + p[2] * abs(dz) - line) * (dx + dz) for p in tri]   # inside the land cell: > 0
            along = [p[2] * abs(dx) + p[0] * abs(dz) for p in tri]
            if min(across) < -0.1 or max(across) > SIDE_REACH or min(along) > hi - 0.05 or max(along) < lo + 0.05:
                continue
            y = min(p[1] for p in tri)
            foot = y if foot is None else min(foot, y)
    return foot


def own_side_closes(index, ends, d, level):
    """BANK-RING K2 (rule 1b): whether the land's own steep pieces (`own_side_index`) shut the edge `ends` WHOLE, as ('closed', foot, back) or ('over', foot, back), else None.
    At each of four points along the edge (1/8, 3/8, 5/8, 7/8) there must be a steep piece that stands between 0.1 on the water side and SIDE_REACH on the land
    side of the shared line and spans the point; `foot` = the lowest foot of those pieces; `back` = the most any of them stands behind the line. 'closed': the
    foot is at or under the water (+0.02) and the top more than 0.05 over it; 'over': a whole side whose foot stops over the water (the face is laid from it down)."""
    (ax, az), (bx, bz) = ends
    dx, dz = d
    line = ax * abs(dx) + az * abs(dz)
    lo, hi = sorted((az * abs(dx) + ax * abs(dz), bz * abs(dx) + bx * abs(dz)))
    cells = {(int(math.floor(x)), int(math.floor(z))) for x in (ax + dx * 0.3, bx + dx * 0.3) for z in (az + dz * 0.3, bz + dz * 0.3)}
    cells |= {(int(math.floor(x)), int(math.floor(z))) for x in (ax - dx * 0.05, bx - dx * 0.05) for z in (az - dz * 0.05, bz - dz * 0.05)}
    pieces = []
    for cell in cells:
        for tri in index.get(cell, []):
            if any(tri is q[0] for q in pieces):
                continue
            across = [(p[0] * abs(dx) + p[2] * abs(dz) - line) * (dx + dz) for p in tri]     # inside the land cell: > 0
            along = [p[2] * abs(dx) + p[0] * abs(dz) for p in tri]
            if min(across) < -0.1 or max(across) > SIDE_REACH:
                continue
            pieces.append((tri, min(along), max(along), sum(across) / 3, min(p[1] for p in tri), max(p[1] for p in tri)))
    foot, back, top = None, 0.0, None
    for t in (0.125, 0.375, 0.625, 0.875):
        at = lo + (hi - lo) * t
        got = [q for q in pieces if q[1] <= at <= q[2]]
        if not got:
            return None
        foot = min([q[4] for q in got] + ([foot] if foot is not None else []))
        top = max([q[5] for q in got] + ([top] if top is not None else []))
        back = max(back, min(q[3] for q in got))
    if foot <= level + 0.02:
        return ('closed', foot, max(back, 0.0)) if top > level + 0.05 else None      # a side that tops out at the water shuts nothing
    return ('over', foot, max(back, 0.0))


def eased_of(entry, tiles, cells):
    """sevii-lawn-holes: the eased corners of the water cells `cells` on a made Sevii lawn (its lid is class_quads' floor: a cave's is made_faces', with no easing), else None."""
    return hole_outline.eased_corners(tiles, cells) if entry.get('sevii') and not entry.get('cave') else None


def bank_faces(tiles, levels, ground, sides=None, ponds=frozenset(), closes=None, decked=None, deck_over=None, eased=None):
    """W8 (BUG-c3924eae, v3, count 4): [(a, b, top_a, top_b, bottom, (dx, dz))]: for each land cell beside a FireRed water cell whose drawn ground stands over
    the water, a vertical face on the cells' shared line from the ground's edge down to SHORE_DOWN under the water. `levels`: {(x, z): the water's level}
    of the map's water cells; `ground`: GroundAt.at. The face looks toward the water. `sides(ends, (dx, dz))`: how low the land's own side reaches there
    (`own_side_foot`) or None: an edge whose own side reaches the water or below gets no face (it would double the side), one whose side stops above
    the water gets a face from the side's foot down.
    BANK-RING K2: on a water cell of `ponds` (a pond, lake or river inside the map) the edge asks `closes(ends, d, level)` (`own_side_closes`) instead: an edge
    shut WHOLE by its own side ('closed') gets no face, a whole side that stops over the water ('over') a face from its foot down, anything less (a side over
    part of it, one that tops out at the water) a face over the whole edge. A face that ends beside a closed edge of the ring that stands more than 0.05
    behind its line gets a RETURN face, from its end straight into the land to that side: same top and foot, the same normal.
    BANK-UNDER-DECK: `decked(x, z)`: a pier's deck stands over the land at that place and no ground is drawn there. A face stands at the edge of land the files draw; an edge whose land
    beside it (the middle and both ends, a little in) is all decked has none: the face stood under the deck, half a tile in from its edge, and showed below it as a torn wedge
    (Vermilion's pier front).
    sevii-lawn-holes: `eased` ({water cell: its eased corners}, hole_outline): a face on a side of such a cell ends EASE short of the eased corner, and a face stands on the
    diagonal between the two cut points (its direction (sx, sz) is that of the corner), from the lid's triangle down to the same foot.
    BANK-ENDS-AT-THE-DECK (bank-loose-parts): `deck_over(x, z)`: a pier's deck stands over that place, ground drawn there or not. A face whose line, middle and both ends, is under
    the deck on BOTH sides (the land's and the water's, a little in) stands wholly under it: it is not drawn. Its upper edge lay half a tile in from the deck's edge and showed
    in the gap between the deck and the water as a torn wedge, also where the pier's own white tiles are ground (Vermilion's pier front, the first rule's cell with ground)."""
    w, h = len(tiles[0]), len(tiles)
    out = []
    kept = {}      # a closed edge of a pond's ring: (the line's end point) -> [(direction into the land, how far behind)]
    returns = []
    for (cx, cz), lv in sorted(levels.items()):
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, nz = cx + dx, cz + dz
            if not (0 <= nx < w and 0 <= nz < h) or tiles[nz][nx] == 'W':
                continue
            bx, bz = cx + dx * 0.5, cz + dz * 0.5
            ends = [(bx - 0.5 * abs(dz), bz - 0.5 * abs(dx)), (bx + 0.5 * abs(dz), bz + 0.5 * abs(dx))]
            if eased and (cx, cz) in eased:
                ends = [hole_outline.eased_end(e, (bx, bz), (cx, cz), eased[(cx, cz)]) for e in ends]
            tops = []
            for ex, ez in ends:
                ys = ground(ex + dx * 0.05 + 0.02 * abs(dz) * (1 if ex < bx else -1), ez + dz * 0.05 + 0.02 * abs(dx) * (1 if ez < bz else -1))
                tops.append(max(ys) if ys else None)
            if all(t is None for t in tops):
                continue
            if decked is not None and all(decked(px + dx * 0.05, pz + dz * 0.05) for px, pz in ends + [(bx, bz)]):
                continue
            if deck_over is not None and all(deck_over(px + sd * dx * 0.05, pz + sd * dz * 0.05) for px, pz in ends + [(bx, bz)] for sd in (1, -1)):
                continue
            tops = [lv if t is None else t for t in tops]
            pond = (cx, cz) in ponds and closes is not None
            if pond:
                c = closes(ends, (dx, dz), lv)
                if c is not None and c[0] == 'closed':
                    for e in ends:
                        kept.setdefault((round(e[0], 3), round(e[1], 3)), []).append(((dx, dz), c[2]))
                    continue
                foot = c[1] if c is not None else None
            else:
                foot = sides(ends, (dx, dz)) if sides else None
                if foot is not None and foot <= lv + 0.02:
                    continue
            if foot is not None:
                tops = [min(t, foot) for t in tops]
            if max(tops) <= lv + 0.05:
                continue
            out.append((ends[0], ends[1], tops[0], tops[1], lv - SHORE_DOWN, (dx, dz)))
            if pond:
                returns.append((ends, tops, lv - SHORE_DOWN, (dx, dz)))
    for (cx, cz), corners in sorted((eased or {}).items()):
        lv = levels.get((cx, cz))
        if lv is None:
            continue
        for corner in corners:
            k, p, q = hole_outline.cut_points((cx, cz), corner)
            tops = []
            for e in (p, q):
                ys = ground(e[0] + (k[0] - e[0]) * 0.1, e[1] + (k[1] - e[1]) * 0.1)
                tops.append(max(ys) if ys else None)
            if all(t is None for t in tops):
                continue
            tops = [lv if t is None else t for t in tops]
            if max(tops) <= lv + 0.05:
                continue
            out.append((p, q, tops[0], tops[1], lv - SHORE_DOWN, corner))
    for ends, tops, bottom, (dx, dz) in returns:
        for e, top in zip(ends, tops):
            for (kx, kz), back in kept.get((round(e[0], 3), round(e[1], 3)), []):
                if back > 0.05 and (kx, kz) != (dx, dz) and (kx, kz) != (-dx, -dz):
                    far = (e[0] + kx * back, e[1] + kz * back)
                    out.append((e, far, top, top, bottom, (dx, dz)))
    return out


def write_bank(path, faces, src, name, rate=None):
    return write_banks(path, [(faces, src, name, rate)])


def write_banks(path, groups):
    """`<map>_bank.glb`: one vertical quad per face, one primitive per material: `groups` = [(faces, src, name, rate)], the quads in the bank material `name` of the
    file `src`, copied whole, facing the water. `rate` (BANK-RING K1, `side_rate`): (ru, rv): the picture runs on along the world line, u = ru * (x or z), and rises
    with height, v = rv * y, at Let's Go's own scale; None: the top-down picture of the land's own sides (u = x / SIDE_UV, v = -z / SIDE_UV). Returns the manifest info."""
    out = glb_merge.Out()
    prims = []
    for faces, src, name, rate in groups:
        j, b = glb_merge.read(src)
        mi = next(k for k, m in enumerate(j['materials']) if m.get('name') == name)
        material = _copy_material(out, j, b, mi)
        pos, uvs, idx = [], [], []
        for (a, c, ta, tc, bot, (dx, dz)) in faces:
            base = len(pos)
            quad = [(a[0], bot, a[1]), (c[0], bot, c[1]), (c[0], tc, c[1]), (a[0], ta, a[1])]
            # winding: the face's normal looks toward the water, (-dx, -dz)
            e1 = [quad[1][k] - quad[0][k] for k in range(3)]
            e2 = [quad[2][k] - quad[0][k] for k in range(3)]
            nrm = (e1[1] * e2[2] - e1[2] * e2[1], e1[0] * e2[1] - e1[1] * e2[0])      # the cross product's x and z (its y was read here: a face with land to the south looked at the land)
            flip = (nrm[0] * -dx + nrm[1] * -dz) < 0
            for x, y, z in quad:
                pos.append((x, y, z))
                uvs.append((x / SIDE_UV, -z / SIDE_UV) if rate is None else (rate[0] * (x if dz else z), rate[1] * y))
            idx += ([base, base + 2, base + 1, base, base + 3, base + 2] if flip else [base, base + 1, base + 2, base, base + 2, base + 3])
        normals = []
        for (a, c, ta, tc, bot, (dx, dz)) in faces:
            ln = math.hypot(dx, dz)
            normals += [(-dx / ln, 0.0, -dz / ln)] * 4
        prims.append(dict(attributes=dict(POSITION=_acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=_acc(out, normals, 'VEC3', 5126, 34962),
                                          TEXCOORD_0=_acc(out, uvs, 'VEC2', 5126, 34962)),
                          indices=_acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4))
    out.j['meshes'].append(dict(name='wet_bank', primitives=prims))
    out.j['nodes'].append(dict(name='wet_bank', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])


def _acc(out, rows, kind, component, target, minmax=False):
    fmt = {5126: 'f', 5125: 'I'}[component]
    n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[kind]
    data = b''.join(struct.pack('<%d%s' % (n, fmt), *r) for r in rows)
    a = dict(bufferView=out.view(data, dict(target=target)), componentType=component, count=len(rows), type=kind)
    if minmax:
        a['min'] = [min(r[k] for r in rows) for k in range(n)]
        a['max'] = [max(r[k] for r in rows) for k in range(n)]
    out.j['accessors'].append(a)
    return len(out.j['accessors']) - 1


def _copy_material(out, j, b, i):
    """Material `i` of the file (j, b) into `out`, with the pictures and samplers it names (baseColorTexture and the Let's Go extras' `tex` and `cloud`)."""
    def tex(k):
        if k is None or k < 0:
            return k
        t = j['textures'][k]
        img = j['images'][t['source']]
        v = j['bufferViews'][img['bufferView']]
        data = bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])
        key = hashlib.sha256(data).hexdigest()
        if key not in out.images:
            out.j['images'].append(dict(bufferView=out.view(data, {}), mimeType=img.get('mimeType', 'image/png'), name=img.get('name', '')))
            out.images[key] = len(out.j['images']) - 1
        sampler = j['samplers'][t['sampler']] if 'sampler' in t else {}
        sk = json.dumps(sampler, sort_keys=True)
        if sk not in out.samplers:
            out.j['samplers'].append(sampler)
            out.samplers[sk] = len(out.j['samplers']) - 1
        nt = dict(source=out.images[key], sampler=out.samplers[sk])
        if nt not in out.j['textures']:
            out.j['textures'].append(nt)
        return out.j['textures'].index(nt)
    m = json.loads(json.dumps(j['materials'][i]))
    pbr = m.get('pbrMetallicRoughness', {})
    if 'baseColorTexture' in pbr:
        pbr['baseColorTexture']['index'] = tex(pbr['baseColorTexture']['index'])
    lg = m.get('extras', {}).get('lg')
    if lg:
        lg['tex'] = [tex(t) for t in lg.get('tex', [])]
        if 'cloud' in lg:
            lg['cloud'] = tex(lg['cloud'])
    out.j['materials'].append(m)
    return len(out.j['materials']) - 1


def lowest_water(files, heights):
    """BUG-1a1549b5: the lowest water a map draws: the lowest corner of a water triangle of its files, a pond's level, its harbour's sea
    (`water` of its height file); None for none. The field import writes it in the height file (`water_floor`) where it lies under the grid's
    lowest ground, and the game's WR-9 floor goes under it (presentation.rs spawn_floor, models.rs Heights::floor_level): Cerulean's and
    Routes 4, 24 and 25's sea, a sea_00 donor at -0.5 under ground at 6.7 to 8.6, lay under the floor, which showed as a brown pit."""
    lows = [heights['water']] if heights.get('water') is not None else []
    lows += [q['level'] for q in heights.get('ponds', []) if q.get('level') is not None]
    for path in files:
        if not os.path.exists(path):
            continue
        for _, mat, t in world_fit.glb_triangles(path, materials=True):
            if scenery_kinds.kind((mat or '').split('|')[0]) == 'water':
                lows.append(min(v[1] for v in t))
    return min(lows) if lows else None


def PIER(own):
    """The dock pier's cut: all of it but water and the rocks that stand in it."""
    return scenery_kinds.kind(own) not in ('water', 'rock') and 'searock' not in own.lower()


def cut_pier_past_walk(path, fm, margin=16):
    """ssanne-jetty (BUG-2bb4ca64, BUG-85f4b3db): the dock's pier model is cut at the cells' edges to where FireRed has no water: the walk and the blocked cells
    beside it. Nothing of it stands over FireRed's water or past the map. Trimmed by each triangle's middle, and only its walk surfaces near the walk, its big deck
    pieces left a gap across the jetty, their edge strips lay over the sea and a slot stood along one side."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    off = {(x, z): float('-inf') for x in range(-margin, w + margin) for z in range(-margin, h + margin)
           if not (0 <= x < w and 0 <= z < h) or fm['tiles'][z][x] == 'W'}
    return cut_ground(path, off, PIER)


def GROUND(own):
    """W2's cut: the ground (`scenery_kinds.is_ground`), never a tree, hedge or boulder standing on it. A sand face counts (route21-sand-wedges): Let's Go's
    flat sand beside a slab of the sea stood half over FireRed's water, a wedge over the slab's top and out over the sea; it is cut at the cells' edges like any ground."""
    return (scenery_kinds.is_ground(own) or own.startswith('sand')) and scenery_kinds.standing_piece(own) is None


def PAST(own):
    """W3's cut, past the edge: everything but water, never a tree, hedge or boulder (`take_trees` takes those whole)."""
    return scenery_kinds.kind(own) != 'water' and scenery_kinds.standing_piece(own) is None


def _rows(j, b, start, i):
    """The rows of accessor i (any of glTF's component types and widths, the view's stride read)."""
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B', 5122: 'h', 5120: 'b'}[a['componentType']]
    size = struct.calcsize(fmt)
    stride = v.get('byteStride', size * comp)
    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]


def _append(j, b, start, rows, like, indices=False):
    """A new accessor of `rows` at the end of the file's binary chunk (b, a bytearray of the whole file), of the type of accessor `like` (or
    unsigned ints for `indices`); its index."""
    a = j['accessors'][like] if like is not None else dict(type='SCALAR', componentType=5125)
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    ct = 5125 if indices else a['componentType']
    fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B', 5122: 'h', 5120: 'b'}[ct]
    b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
    data = b''.join(struct.pack('<%d%s' % (comp, fmt), *r) for r in rows)
    j['bufferViews'].append(dict(buffer=0, byteOffset=len(b) - start, byteLength=len(data), **({'target': 34963} if indices else
                                                                                          ({'target': 34962} if 'bufferView' in a else {}))))
    b.extend(data)
    new = dict(bufferView=len(j['bufferViews']) - 1, componentType=ct, count=len(rows), type=a['type'])
    if a.get('normalized'):
        new['normalized'] = True
    if 'min' in a or indices:
        new['min'] = [min(r[k] for r in rows) for k in range(comp)] if rows else [0] * comp
        new['max'] = [max(r[k] for r in rows) for k in range(comp)] if rows else [0] * comp
    j['accessors'].append(new)
    return len(j['accessors']) - 1


def _mix(rows, corners, ws, normal=False, floats=True):
    """A new row between the rows of the three `corners` by the weights `ws` (a normal made unit again; a row of integers that are no
    normalized colour, a joint's say, the heaviest corner's)."""
    if not floats:
        return rows[corners[max(range(3), key=lambda q: ws[q])]]
    out = tuple(sum(ws[q] * rows[corners[q]][r] for q in range(3)) for r in range(len(rows[corners[0]])))
    if normal:
        ln = math.sqrt(sum(x * x for x in out))
        out = tuple(x / ln for x in out) if ln > 0 else rows[corners[max(range(3), key=lambda q: ws[q])]]
    return out


BED_DEPTH = 0.3   # W7e: the flat bed under a pond lies this far under its water: exactly where the bank faces (W8, SHORE_DOWN) end, so no slit stands between a bank's foot and the bed
BED_FILE = '%s_bed.glb'
BED = 0.6        # W7: how far under a FireRed water cell's water a piece of ground lies before it is a bed the cut takes (a step: more than the water is deep to walk in)
ABOVE = 1e-3     # how far over a water cell's level a piece of ground may reach before the cut takes the part above
RIM = 0.3        # W7d: a bank wall's top may stand this far over the water and still be a rim in the pond (Pallet's north wall stands 0.25 over it): the cut takes it, water being on both sides


def clip_below(poly, ys, level):
    """The part of a polygon (a list of barycentric weight triples, `ys` the height of each corner) at or under `level`: a list of weights (the
    polygon cut at the water's surface), [] when none of it is. Sutherland-Hodgman on the one plane, the new corners' weights mixed linearly."""
    out = []
    n = len(poly)
    for i in range(n):
        p, q = poly[i], poly[(i + 1) % n]
        yp, yq = ys[i], ys[(i + 1) % n]
        if yp <= level + 1e-9:
            out.append((p, yp))
        if (yp < level - 1e-9 and yq > level + 1e-9) or (yp > level + 1e-9 and yq < level - 1e-9):
            t = (level - yp) / (yq - yp)
            out.append((tuple(p[k] + t * (q[k] - p[k]) for k in range(3)), level))
    return [w for w, _ in out] if len(out) >= 3 else []


CUT_QUICK_MIN = 200      # triangles: a primitive of fewer is judged one by one, as ever


def quiet_triangles(pos, idx, wetset, deep, whole):
    """cut_ground's first question for every triangle of a primitive at once (import clock 1.3.1, the border pass): [True] for each triangle that no cell of `wetset` lies
    under (the cells its corners' box reaches) and whose middle cell is in neither `deep` nor `whole`: such a triangle is kept as it is, whatever else is asked of the rest, so the
    one-by-one code need not see it. The same floats and the same floors as that code makes (the box from the corners, the middle as their sum over three)."""
    import numpy as np
    keys = set(wetset) | set(deep) | set(whole)
    n = len(idx) // 3
    if not keys or n < CUT_QUICK_MIN:
        return None
    cx = [c[0] for c in keys]
    cz = [c[1] for c in keys]
    x_lo, z_lo = min(cx), min(cz)
    wd, hd = max(cx) - x_lo + 1, max(cz) - z_lo + 1
    wet = np.zeros((hd, wd), dtype=np.int64)
    bad = np.zeros((hd, wd), dtype=bool)
    for c in wetset:
        wet[c[1] - z_lo, c[0] - x_lo] = 1
    for c in list(deep) + list(whole):
        bad[c[1] - z_lo, c[0] - x_lo] = True
    acc = np.zeros((hd + 1, wd + 1), dtype=np.int64)      # sums of the wet cells: how many lie in a box
    acc[1:, 1:] = wet.cumsum(axis=0).cumsum(axis=1)
    P = np.array(pos, dtype=float)
    T = np.array(idx[:n * 3], dtype=np.int64).reshape(n, 3)
    xs, zs = P[T, 0], P[T, 2]
    x0 = np.floor(xs.min(axis=1) + 0.5).astype(np.int64) - x_lo
    x1 = np.floor(xs.max(axis=1) + 0.5).astype(np.int64) - x_lo
    z0 = np.floor(zs.min(axis=1) + 0.5).astype(np.int64) - z_lo
    z1 = np.floor(zs.max(axis=1) + 0.5).astype(np.int64) - z_lo
    a0, a1 = np.clip(x0, 0, wd), np.clip(x1 + 1, 0, wd)      # the box clipped to the cells that matter
    b0, b1 = np.clip(z0, 0, hd), np.clip(z1 + 1, 0, hd)
    count = acc[b1, a1] - acc[b0, a1] - acc[b1, a0] + acc[b0, a0]
    mx = np.floor((xs[:, 0] + xs[:, 1] + xs[:, 2]) / 3 + 0.5).astype(np.int64) - x_lo
    mz = np.floor((zs[:, 0] + zs[:, 1] + zs[:, 2]) / 3 + 0.5).astype(np.int64) - z_lo
    inside = (mx >= 0) & (mx < wd) & (mz >= 0) & (mz < hd)
    hit = np.zeros(n, dtype=bool)
    hit[inside] = bad[mz[inside], mx[inside]]
    return ((count == 0) & ~hit).tolist()


def cut_ground(path, level_of, which=GROUND, edges=None, deep=None, above=None, kinds=None, core=None, up=None):
    """The file's ground (the materials `which` says of their own name: GROUND, `scenery_kinds.is_ground`) is taken off the cells of `level_of`
    ({(x, z): water level}) where it lies above that level. A triangle that lies on such cells alone goes when its middle is above the level
    (a frozen map's mesh: its index list is made shorter in place, nothing else of the file moves). BUG-28b42c09: a triangle that lies on
    such a cell and on a cell that is not one is cut at the cells' edges (tile_clip.clip_to_cells): its pieces on the other cells stay, and
    a piece on a water cell stays only at or under the water's level; the pieces' new corners are mixed from the triangle's own (place,
    normal, pictures, colour), written at the end of the file. By its middle alone a triangle whose middle lay on the land kept its part
    over the water, and one whose middle lay on the water took its part over the land with it: 0.20.5's Pallet kept Let's Go's grass and
    path over a quarter of FireRed's pond's east column (x 10), and 652 FireRed water cells of 27 maps drawn on Let's Go's ground kept
    some of their land. Returns the number of triangles dropped or cut; `edges` (a list), when given, has the number of them cut at a
    cell's edge added to it. A tree, hedge or boulder is not ground, whatever
    its material's kind (C39, BUG-85342e11: a boulder's rock material counts as ground outside a cave, and the cut took the faces of the fills'
    boulders at the shore, 231 of them left standing off the grid on 0.20.5's Fuchsia City and Routes 10, 11 and 18, up to 0.6 tile, their
    foot cut away).

    W7 (BUG-c3924eae): `deep` ({(x, z): the water's level}, FireRed's water cells), when given, also takes the ground that lies wholly more than BED
    under the level of its cell (every corner of the piece of the triangle on the cell): Let's Go's pond is water at -0.5 over a bed ground at
    -2.0, and it showed through the water's 0.9 alpha as a dark rectangle beside the cells FireRed adds, which have no ground under them.
    The ground above the level is cut only where `level_of` says so, as before.

    CAVE-FALLS-STAIRS part S: `up` (a normal y), when given, makes only the triangles that face up by more than it candidates: a cave's floor is cut over the
    cells of its stairs and the walls beside them stay (`level_of` of -inf takes the whole of the floor there)."""
    deep = deep or {}
    # BUG-c3924eae (v3, count 2): on a water cell of a pond with added water that Let's Go's own water covers (`above`: {(x, z): level}, the
    # map's own cells of `deep`), a piece of ground over the water's level goes as on any other water cell: nothing but water stands above the water.
    lvl = {**(above or {}), **level_of}
    # water-above, water-caves: FireRed's own water cells of a pond the game's water covers (`core`, a subset of `above`: not the strip it overruns) have
    # nothing but water over them either, for a piece wholly on one (Let's Go's cave cliffs and crystals stand in a cave pool's cells).
    whole = {**(core or {}), **level_of}
    wetset = set(level_of) | set(deep)
    # `kinds`: only the primitives of these Let's Go kinds (gf2glb KIND_*) are cut (W3b: the water sheet and its waves, never a rock named for the sea).
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    dropped = split = 0
    grew = False
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                own = name.split('|')[0]
                if not which(own) or 'indices' not in p:
                    continue
                if kinds is not None and (((j['materials'][p['material']].get('extras') or {}).get('lg') or {}).get('kind') not in kinds):
                    continue
                rows_ = harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])
                if len(rows_) >= CUT_QUICK_MIN:
                    # in arrays: each corner placed by the same operations on each float
                    import numpy as np
                    R = np.array(rows_, dtype=float)
                    pos = list(zip(*[(m[r][0] * R[:, 0] + m[r][1] * R[:, 1] + m[r][2] * R[:, 2] + m[r][3]).tolist() for r in range(3)]))
                else:
                    pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in rows_]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                quiet = quiet_triangles(pos, idx, wetset, deep, whole)
                keep, made = [], []        # made: (corners, weights) of each new vertex, numbered on from the mesh's own
                n_old = len(pos)

                def vertex(ks, ws):
                    for q in range(3):
                        if ws[q] == 1.0:
                            return ks[q]
                    made.append((ks, ws))
                    return n_old + len(made) - 1
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    if quiet is not None and quiet[t // 3]:
                        keep += ks
                        continue
                    if up is not None and terrain.tri_normal_y([pos[k] for k in ks]) <= up:
                        keep += ks
                        continue
                    corners = [(pos[k][0], pos[k][2]) for k in ks]
                    xs, zs = [c[0] for c in corners], [c[1] for c in corners]
                    near = {(cx, cz) for cx in range(math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5) + 1)
                            for cz in range(math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5) + 1)}
                    wet = near & wetset
                    land = None if not wet or uses.get(nd['mesh'], 0) > 1 else tile_clip.clip_to_cells(corners, near - wet)
                    over = None if land is None else tile_clip.clip_to_cells(corners, wet)
                    if over is None and wet and near <= wet and uses.get(nd['mesh'], 0) <= 1 and all(c in lvl for c in near) and len({lvl[c] for c in near}) > 1:
                        # route22-slabs 2 (route22-strip-left): a sliver wholly over cells of DIFFERENT levels was judged by its middle cell alone: Route 23's cliff
                        # slivers, 11 tiles long, stayed a metre over Route 22's low cells because their middle lay over its high terrace. Each part goes by its own cell.
                        land = []
                        over = [poly for c in sorted(near) for poly in (tile_clip.clip_to_cells(corners, {c}) or [])]

                    if over is None:
                        # on no water cell, on water cells alone, or one mesh several nodes draw: by its middle, as it always was (a FireRed water cell of a pond the game covers, `core`, is one: `whole`)
                        cx = sum(pos[k][0] for k in ks) / 3
                        cy = sum(pos[k][1] for k in ks) / 3
                        cz = sum(pos[k][2] for k in ks) / 3
                        cell = area_rules.cell_of(cx, cz)
                        if cell in deep and max(pos[k][1] for k in ks) < deep[cell] - BED:
                            dropped += 1
                        elif cell in whole and cy > whole[cell]:
                            dropped += 1
                        elif cell in whole and max(pos[k][1] for k in ks) > whole[cell] + ABOVE and uses.get(nd['mesh'], 0) <= 1:
                            # the middle is at the water but a corner stands over it (a bank's wall on the cell's edge): the part above goes
                            one = clip_below([(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], [pos[k][1] for k in ks], whole[cell])
                            dropped += 1
                            split += 1
                            if one:
                                ids = [vertex(ks, w) for w in one]
                                for k in range(1, len(ids) - 1):
                                    keep += [ids[0], ids[k], ids[k + 1]]
                        else:
                            keep += ks
                        continue
                    pieces, gone = list(land), 0
                    for poly in over:
                        x = sum(sum(w[q] * pos[ks[q]][0] for q in range(3)) for w in poly) / len(poly)
                        y = sum(sum(w[q] * pos[ks[q]][1] for q in range(3)) for w in poly) / len(poly)
                        z = sum(sum(w[q] * pos[ks[q]][2] for q in range(3)) for w in poly) / len(poly)
                        cell = area_rules.cell_of(x, z)
                        if cell in deep and all(sum(w[q] * pos[ks[q]][1] for q in range(3)) < deep[cell] - BED for w in poly):
                            gone += 1
                        elif cell in lvl and y > lvl[cell]:
                            gone += 1
                        elif cell in lvl and any(sum(w[q] * pos[ks[q]][1] for q in range(3)) > lvl[cell] + ABOVE for w in poly):
                            below = clip_below(poly, [sum(w[q] * pos[ks[q]][1] for q in range(3)) for w in poly], lvl[cell])
                            gone += 1
                            if below:
                                pieces.append(below)
                        else:
                            pieces.append(poly)
                    if not gone:
                        keep += ks     # every piece over the water lies under its level: the triangle stays whole
                        continue
                    dropped += 1
                    split += 1
                    for poly in pieces:
                        ids = [vertex(ks, w) for w in poly]
                        for k in range(1, len(ids) - 1):
                            keep += [ids[0], ids[k], ids[k + 1]]
                if made:
                    for key, ai in sorted(p['attributes'].items()):
                        rows = _rows(j, b, start, ai)
                        a = j['accessors'][ai]
                        floats = a['componentType'] == 5126 or a.get('normalized', False)
                        rows += [_mix(rows, ks, ws, normal=key == 'NORMAL', floats=floats) for ks, ws in made]
                        if floats and a['componentType'] != 5126:
                            rows = [tuple(int(round(v)) for v in r) for r in rows]
                        p['attributes'][key] = _append(j, b, start, rows, ai)
                    p['indices'] = _append(j, b, start, [(k,) for k in keep], None, indices=True)
                    grew = True
                elif len(keep) != len(idx):
                    a = j['accessors'][p['indices']]
                    v = j['bufferViews'][a['bufferView']]
                    fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
                    data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                    b[off:off + len(data)] = data
                    a['count'] = len(keep)
                    if 'min' in a:
                        a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
        for c in nd.get('children', []):
            stack.append((c, m))
    if edges is not None:
        edges.append(split)
    if dropped:
        if grew:
            b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
            j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped


def cut_submerged(path, deep):
    """W7d (BUG-c3924eae): a face of a standing piece (a pond's own bank wall left under its water) with water on BOTH sides, that is: every cell its corners
    touch, 0.1 tile each way, is one of `deep` (the kept pond's water cells), and none of it more than RIM above that cell's level (the wall's rim stands a hand over the water), is taken off. Only steep faces (a wall's); a flat shelf or bed is cut_ground's. A wall with land on one side
    (the pond's outer bank, a shore wall one sees from the land) and anything standing above the water are left. Water and foam pieces and the ground
    (cut_ground) are not this function's. Returns the number of triangles dropped; the index list is shortened in place."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    dropped = 0
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd and uses.get(nd['mesh'], 0) <= 1:
            for p in j['meshes'][nd['mesh']]['primitives']:
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                own = name.split('|')[0]
                if scenery_kinds.is_water(own) or own.startswith('wave') or 'indices' not in p:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                keep = []
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    (ax, ay, az), (bx, by, bz), (cx_, cy_, cz_) = (pos[k] for k in ks)
                    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx_ - ax, cy_ - ay, cz_ - az
                    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
                    norm = math.sqrt(nx * nx + ny * ny + nz * nz)
                    steep = norm > 0 and abs(ny) / norm < 0.5      # a wall's face; a flat shelf or bed is cut_ground's
                    # import-hot-spots: the 27 cells are read only for a steep face (a flat one is kept whatever its cells), and `deep` is the dict itself (a key test)
                    cells = {area_rules.cell_of(pos[k][0] + a, pos[k][2] + c) for k in ks for a in (-0.1, 0.0, 0.1) for c in (-0.1, 0.0, 0.1)} if steep else None
                    if steep and all(c in deep for c in cells) and all(pos[k][1] <= min(deep[c] for c in cells) + RIM for k in ks):
                        dropped += 1
                    else:
                        keep += ks
                if len(keep) != len(idx):
                    a = j['accessors'][p['indices']]
                    v = j['bufferViews'][a['bufferView']]
                    fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
                    data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                    b[off:off + len(data)] = data
                    a['count'] = len(keep)
                    if 'min' in a:
                        a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
        for c in nd.get('children', []):
            stack.append((c, m))
    if dropped:
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped


STRAY_LAND_HIGH = 0.6      # a stray piece of land stands no more than this over the water (a bar at the quay's foot; a real islet stands higher and stays)


def is_land_block(own):
    """The model's land pieces: a grass or soil block (`block01_area09_grass01_com`). A rock or a cliff is not land material."""
    return own.startswith('block') and ('grass' in own or 'soil' in own)


def pier_cells(files):
    """The cells the bridge pieces (a pier's deck, kind 'bridge') of these files cover, by their corners and middles."""
    out = set()
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            if scenery_kinds.kind((mat or '').split('|')[0]) == 'bridge':
                out |= {area_rules.cell_of(v[0], v[2]) for v in list(t) + [tuple(sum(v[k] for v in t) / 3 for k in range(3))]}
    return out


def cut_stray_land(path, wet, level, pier=frozenset()):
    """vermilion-slivers (BUG-1aadb31e): a piece of the model's LAND (`is_land_block`) standing where FireRed has only water or a pier is not land there and goes: a face
    every cell of which (its corners and middles, 0.1 tile each way) is one of `wet` (FireRed's water cells, and any cell past the map's edge, which the caller adds) or
    of `pier` (the cells a bridge's deck covers), that stands no more than STRAY_LAND_HIGH over the water and does not reach down into it (a pillar on the sea bed stays). A face on the line between a land cell and the water touches
    the land cell and stays (a quay's edge); so does anything higher. `level`: {cell: the water's level}. Vermilion's harbour kept the grass block's edge under the pier's end,
    a lime bar just over the sea. Returns the number of triangles dropped; the index list is shortened in place."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    dropped = 0
    sea = max(level.values()) if level else 0.0
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd and uses.get(nd['mesh'], 0) <= 1:
            for p in j['meshes'][nd['mesh']]['primitives']:
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                if not is_land_block(name.split('|')[0]) or 'indices' not in p:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                # per triangle: does it stand in the water or under a pier, over the water and not in it (the flag); a piece (triangles joined by a shared corner) goes
                # only when every one of its triangles has the flag: a block whose lip band qualifies but whose pillar stands in the water is a real block
                flags = []
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    pts = [pos[k] for k in ks] + [tuple(sum(pos[k][c] for k in ks) / 3 for c in range(3))]
                    cells = {area_rules.cell_of(v[0] + a, v[2] + c) for v in pts for a in (-0.1, 0.0, 0.1) for c in (-0.1, 0.0, 0.1)}
                    low = min([level.get(c, sea) for c in cells if c in wet] or [sea])
                    flags.append(all(c in wet or c in pier for c in cells) and min(v[1] for v in pts) >= low - 0.05 and max(v[1] for v in pts) <= low + STRAY_LAND_HIGH)
                parent = {}

                def find(a):
                    while parent.setdefault(a, a) != a:
                        parent[a] = parent[parent[a]]
                        a = parent[a]
                    return a
                for n, t in enumerate(range(0, len(idx) - 2, 3)):
                    for k in idx[t:t + 3]:
                        parent[find(('t', n))] = find(('v', tuple(round(c, 3) for c in pos[k])))
                whole = {}
                for n, ok in enumerate(flags):
                    r = find(('t', n))
                    whole[r] = whole.get(r, True) and ok
                keep = []
                for n, t in enumerate(range(0, len(idx) - 2, 3)):
                    if whole[find(('t', n))]:
                        dropped += 1
                    else:
                        keep += idx[t:t + 3]
                if len(keep) != len(idx):
                    a = j['accessors'][p['indices']]
                    v = j['bufferViews'][a['bufferView']]
                    fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
                    data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                    b[off:off + len(data)] = data
                    a['count'] = len(keep)
                    if 'min' in a:
                        a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
        for c in nd.get('children', []):
            stack.append((c, m))
    if dropped:
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped


# BUG-1f182ae4 (W5, D-1150): shore foam stays only in the shore half of a shore cell (shore_quarter). Foam is the importer's wave kind (the shader
# FieldWaterShader02: pieces that rise over the water, as E6 says of the harbour sea's); a sloping water surface (a fall) is of the water kind and
# is never touched.


def shore_quarter(qx, qz, tiles, beyond=frozenset()):
    """Whether the quarter cell (qx, qz) (a FireRed cell is 2 by 2 of them: cell k's are 2k and 2k+1, the west/north one first) is the shore's:
    on a FireRed water cell it is when the cell beside it on its own side in x or in z, or the one diagonal to it, is not water, or is past the
    map's edge unless a connected map draws water there (`beyond`, past_water: the body runs on, its foam is no shore's); on a cell that is not water it is
    always (nothing there is the foam's to take)."""
    w, h = len(tiles[0]), len(tiles)
    cx, cz = qx >> 1, qz >> 1
    if not (0 <= cx < w and 0 <= cz < h) or tiles[cz][cx] != 'W':
        return True
    dx = -1 if qx & 1 == 0 else 1
    dz = -1 if qz & 1 == 0 else 1
    for nx, nz in ((cx + dx, cz), (cx, cz + dz), (cx + dx, cz + dz)):
        if (nx, nz) in beyond:
            continue
        if not (0 <= nx < w and 0 <= nz < h) or tiles[nz][nx] != 'W':
            return True
    return False


def _flat_area(tri):
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    return abs((bx - ax) * (cz - az) - (cx - ax) * (bz - az)) / 2


def nearest_shore(x, z, tiles):
    """(distance, (nx, nz)) of the nearest cell of the map that is not FireRed water to the point, within two cells; None for none."""
    w, h = len(tiles[0]), len(tiles)
    cx0, cz0 = int(math.floor(x + 0.5)), int(math.floor(z + 0.5))
    best = None
    for cz in range(cz0 - 2, cz0 + 3):
        for cx in range(cx0 - 2, cx0 + 3):
            if not (0 <= cx < w and 0 <= cz < h) or tiles[cz][cx] == 'W':
                continue
            d = math.hypot(max(abs(x - cx) - 0.5, 0.0), max(abs(z - cz) - 0.5, 0.0))
            if best is None or d < best[0]:
                best = (d, (cx, cz))
    return best


def runs_across(tiles, tri):
    """W5, the stub: a foam triangle on a FireRed water cell that stands across the shore nearest to it (its box more than twice as long
    in the way out from the shore as along it), the end of a ribbon that crossed the model's own pond. Foam runs along a shore."""
    x = sum(v[0] for v in tri) / 3
    z = sum(v[2] for v in tri) / 3
    cx, cz = int(math.floor(x + 0.5)), int(math.floor(z + 0.5))
    if not (0 <= cz < len(tiles) and 0 <= cx < len(tiles[0])) or tiles[cz][cx] != 'W':
        return False
    near = nearest_shore(x, z, tiles)
    if near is None:
        return False
    nx, nz = near[1]
    dx, dz = x - nx, z - nz
    ex = max(v[0] for v in tri) - min(v[0] for v in tri)
    ez = max(v[2] for v in tri) - min(v[2] for v in tri)
    out, along = (ez, ex) if abs(dz) >= abs(dx) else (ex, ez)
    return out > 2.0 * max(along, 1e-6) and out > 0.5


_PER_FILE = {}      # water-speed-3: what one file gives the foam test, kept by the file's state (path, size, mtime_ns) for the length of one map's step


def _state_of(path):
    st = os.stat(path)
    return (os.path.abspath(path), st.st_size, st.st_mtime_ns)


def _per_file(kind, path, extra, make):
    """`make()` once per (kind, file state, extra) inside a map's step: a file that has changed (the step rewrites the foam files one after the
    other) has a new state and is read again, so a result is always the one the file's present bytes give."""
    key = (kind,) + _state_of(path) + (extra,)
    got = _PER_FILE.get(key)
    if got is None:
        for k in [k for k in _PER_FILE if k[0] == kind and k[1] == key[1] and k[4] == extra]:
            del _PER_FILE[k]
        got = _PER_FILE[key] = make()
    return got


def _sheet_cells(f):
    """{(gx, gz): [triangle]}: the water-kind triangles of one file by the whole cells their corners span."""
    index = {}
    kinds = {m.get('name', '').split('|')[0]: ((m.get('extras') or {}).get('lg') or {}).get('kind') for m in harbour_rules._read(f)[0].get('materials', [])}
    for _, mat, t in world_fit.glb_triangles(f, materials=True):
        if kinds.get((mat or '').split('|')[0]) != gf2glb.KIND_WATER:
            continue
        for gx in range(math.floor(min(v[0] for v in t)), math.floor(max(v[0] for v in t)) + 1):
            for gz in range(math.floor(min(v[2] for v in t)), math.floor(max(v[2] for v in t)) + 1):
                index.setdefault((gx, gz), []).append(t)
    return index


def _water_sheets(files):
    """A function (x, z) -> True when a water sheet (the water kind, KIND_WATER) of `files` lies under the point seen from above."""
    index = {}
    for f in files:
        if not os.path.exists(f):
            continue
        for cell, ts in _per_file('sheets', f, None, lambda f=f: _sheet_cells(f)).items():
            index.setdefault(cell, []).extend(ts)
    return lambda x, z: any(_height_on(t, x, z) is not None for t in index.get((math.floor(x), math.floor(z)), ()))


def foam_beside_things(path, scene_files, level):
    """A harbour's foam (the wave-kind triangles of `path`) that the dock's own test keeps (a piece no higher than the sea's level stays only where no water sheet lies under it: there it is the surface) (harbour_rules.lone_foam: a foam outline is lone unless
    a drawn thing stands in the water within BESIDE of it; harbour_rules.in_the_water names those things in the files `scene_files`, the sea's own
    materials left out), as a function of a triangle's corners: True for foam beside a thing. `level`: the sea's level (the height file's `water`)."""
    sea_names = set()
    for f in scene_files:
        if os.path.exists(f):
            sea_names |= {m.get('name', '').split('|')[0] for m in harbour_rules._read(f)[0].get('materials', [])
                          if ((m.get('extras') or {}).get('lg') or {}).get('kind') == gf2glb.KIND_WATER}
    wave = {m.get('name', '').split('|')[0] for m in harbour_rules._read(path)[0].get('materials', []) if ((m.get('extras') or {}).get('lg') or {}).get('kind') == gf2glb.KIND_WAVE}
    tris = [t for _, mat, t in world_fit.glb_triangles(path, materials=True) if (mat or '').split('|')[0] in wave]
    others = [f for f in scene_files if f != path and os.path.exists(f)]
    corners = []
    for f in others:
        corners.extend(_per_file('corners', f, (level, frozenset(sea_names)), lambda f=f: harbour_rules.in_the_water_corners([f], level, sea_names)))
    drawn = harbour_rules.beside_index(corners)
    sheets = _water_sheets(scene_files)
    # a piece at the sea's level (harbour_rules.FLAT) is foam like any other and goes; one with no water sheet under it is the surface there, and stays.
    # BUG-2bb4ca64: a foam triangle stays whole only when every corner of it is beside a drawn thing (beside_all): one corner at a pier made the whole
    # strip or sheet stand over open water. The rest of it is the shore-half rule's (take_foam).
    stay = {tuple(tuple(round(c, 3) for c in v) for v in t) for i, t in enumerate(tris)
            if (max(v[1] for v in t) > level + harbour_rules.FLAT and harbour_rules.beside_all(t, drawn))
            or (max(v[1] for v in t) <= level + harbour_rules.FLAT and not sheets(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3))}
    return lambda tri: tuple(tuple(round(c, 3) for c in v) for v in tri) in stay


SLIVER = 0.05     # a ground triangle narrower than this (its shortest height across, in tiles) over open water is a ribbon, not ground


def open_water_quarter(qx, qz, tiles, beyond):
    """Whether the quarter cell (qx, qz) is open water: on a water cell, with the cells beside it (own side in x, in z, and the diagonal) water
    too (a cell past the map's edge counts as water when `beyond` (the connected maps' water cells, `past_water`) holds it). The opposite of
    `shore_quarter`, which leaves everything past the edge alone."""
    w, h = len(tiles[0]), len(tiles)
    isw = lambda cx, cz: tiles[cz][cx] == 'W' if (0 <= cx < w and 0 <= cz < h) else (cx, cz) in beyond
    cx, cz = qx >> 1, qz >> 1
    dx = -1 if qx & 1 == 0 else 1
    dz = -1 if qz & 1 == 0 else 1
    return isw(cx, cz) and all(isw(nx, nz) for nx, nz in ((cx + dx, cz), (cx, cz + dz), (cx + dx, cz + dz)))


def take_slivers(path, tiles, beyond=frozenset()):
    """Water-dress (Route 24 (18,39): a thin green ribbon hanging in the air over the river): a triangle of Let's Go's GROUND (the materials
    `scenery_kinds.is_ground` says, lying or tilted: its normal over 0.3 up, so a thin upright face, a kerb or a pier's edge, is not one) whose shortest height across is under SLIVER (0.05 tile) and
    whose three corners all lie in the open-water part of FireRed's water (`open_water_quarter`: no shore half, no land; past the map's edge
    only where a connected map's water is, `beyond`) is ground across a gap, not ground: it goes (the file's index list is made shorter in place). A thin piece over land, in the
    shore half of a shore cell or across the shore, and a piece of any other material (a plank, a kerb: not ground) stay. Returns the number
    of triangles dropped."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    dropped = 0
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd and uses.get(nd['mesh'], 0) == 1:
            for p in j['meshes'][nd['mesh']]['primitives']:
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                if not scenery_kinds.is_ground(name.split('|')[0]) or 'indices' not in p:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                keep, gone = [], 0
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    a, b2, c = (pos[k] for k in ks)
                    u, v = [b2[q] - a[q] for q in range(3)], [c[q] - a[q] for q in range(3)]
                    cross = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
                    norm = math.sqrt(sum(q * q for q in cross))
                    longest = max(math.dist(a, b2), math.dist(b2, c), math.dist(c, a))
                    thin = norm > 0 and longest > 0 and norm / longest < SLIVER and abs(cross[1]) / norm > 0.3
                    if thin and all(open_water_quarter(int(math.floor(2 * q[0] + 1.0)), int(math.floor(2 * q[2] + 1.0)), tiles, beyond) for q in (a, b2, c)):
                        gone += 1
                    else:
                        keep += ks
                if gone:
                    dropped += gone
                    a_ = j['accessors'][p['indices']]
                    v_ = j['bufferViews'][a_['bufferView']]
                    fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a_['componentType']]
                    off = start + v_.get('byteOffset', 0) + a_.get('byteOffset', 0)
                    data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                    b[off:off + len(data)] = data
                    a_['count'] = len(keep)
                    if 'min' in a_:
                        a_['min'], a_['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
        for c in nd.get('children', []):
            stack.append((c, m))
    if dropped:
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped


def take_foam(path, tiles, beside=None, beyond=frozenset(), bare=frozenset(), level=None):
    """W5 (BUG-1f182ae4): Let's Go's shore foam (a part of a water-kind material, E6's rule, not a name: the wave kind, FieldWaterShader02, whose
    pieces rise over the water) stands at ITS shore. Where FireRed's water is wider than Let's Go's the cut leaves a ribbon of it standing in
    open water (Pallet's pond: 8 triangles at x 8.7 to 8.9, up to 0.22 over the water, across a pond that runs to x 10.5). On FireRed's water
    cells foam stays only in the shore half of a shore cell (`shore_quarter`): a triangle is cut at the quarter cells' edges (tile_clip, in a
    plane where the quarter cells are the unit squares: s = 2x + 0.5) and the pieces off the shore half go; a triangle wholly in it stays whole.
    `beside`: a harbour's foam that rings a drawn thing stays whole wherever it lies (see `foam_beside_things`); a function of a triangle's corners. `beyond`: the connected maps' water cells (`past_water`), where a map's edge is no shore.
    `level` (a harbour's sea level, wave-cut-runs-out): the corners a cut makes on its new straight edge come down to it, so the wave runs out over the
    triangle and does not end in the donor's raised step (a rim 0.2 up). Returns (triangles taken or cut, the foam's area taken off in square cells)."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    dropped, taken, grew = 0, 0.0, False
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd and uses.get(nd['mesh'], 0) == 1:
            for p in j['meshes'][nd['mesh']]['primitives']:
                mat = j['materials'][p['material']] if 'material' in p else {}
                if ((mat.get('extras') or {}).get('lg') or {}).get('kind') != gf2glb.KIND_WAVE or 'indices' not in p:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
                idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
                keep, made = [], []
                n_old = len(pos)

                def vertex(ks, ws):
                    for q in range(3):
                        if ws[q] == 1.0:
                            return ks[q]
                    made.append((ks, ws))
                    return n_old + len(made) - 1
                changed = False
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    if _flat_area([pos[k] for k in ks]) < 1e-9:
                        # no area over the ground (a curtain standing on a line): it draws nothing, and on a quarter's edge no side is its own
                        changed = True
                        dropped += 1
                        continue
                    if beside is not None and beside([pos[k] for k in ks]):
                        keep += ks
                        continue
                    if runs_across(tiles, [pos[k] for k in ks]):
                        changed = True
                        dropped += 1
                        taken += _flat_area([pos[k] for k in ks])
                        continue
                    corners = [(2 * pos[k][0] + 0.5, 2 * pos[k][2] + 0.5) for k in ks]
                    xs, zs = [c[0] for c in corners], [c[1] for c in corners]
                    near = {(qx, qz) for qx in range(math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5) + 1)
                            for qz in range(math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5) + 1)}
                    stay = {q for q in near if shore_quarter(q[0], q[1], tiles, beyond) and q not in bare}      # BANK-RING K4: `bare`: the quarters beside an edge not served
                    pieces = None if stay == near else tile_clip.clip_to_cells(corners, stay)
                    if pieces is None:
                        keep += ks
                        continue
                    changed = True
                    dropped += 1
                    full = 0.5 * abs((corners[1][0] - corners[0][0]) * (corners[2][1] - corners[0][1]) - (corners[2][0] - corners[0][0]) * (corners[1][1] - corners[0][1])) / 4
                    left = 0.0
                    for poly in pieces:
                        ids = [vertex(ks, w) for w in poly]
                        pts = [tuple(sum(w[q] * corners[q][a] for q in range(3)) for a in range(2)) for w in poly]
                        left += abs(sum(pts[r][0] * pts[(r + 1) % len(pts)][1] - pts[(r + 1) % len(pts)][0] * pts[r][1] for r in range(len(pts)))) / 8
                        for k in range(1, len(ids) - 1):
                            keep += [ids[0], ids[k], ids[k + 1]]
                    taken += max(full - left, 0.0)
                if not changed:
                    continue
                if made:
                    for key, ai in sorted(p['attributes'].items()):
                        rows = _rows(j, b, start, ai)
                        a = j['accessors'][ai]
                        floats = a['componentType'] == 5126 or a.get('normalized', False)
                        rows += [_mix(rows, ks, ws, normal=key == 'NORMAL', floats=floats) for ks, ws in made]
                        if key == 'POSITION' and level is not None and floats:
                            ys_, ty_ = m[1][1], m[1][3]
                            low = (level - ty_) / ys_ if ys_ else None
                            if low is not None:
                                rows[n_old:] = [(r[0], min(r[1], low), r[2]) + tuple(r[3:]) for r in rows[n_old:]]
                        if floats and a['componentType'] != 5126:
                            rows = [tuple(int(round(v)) for v in r) for r in rows]
                        p['attributes'][key] = _append(j, b, start, rows, ai)
                    p['indices'] = _append(j, b, start, [(k,) for k in keep], None, indices=True)
                    grew = True
                else:
                    a = j['accessors'][p['indices']]
                    v = j['bufferViews'][a['bufferView']]
                    fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
                    data = struct.pack('<%d%s' % (len(keep), fmt), *keep)
                    b[off:off + len(data)] = data
                    a['count'] = len(keep)
                    if 'min' in a:
                        a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
        for c in nd.get('children', []):
            stack.append((c, m))
    if dropped:
        if grew:
            b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
            j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return dropped, taken


def foam_triangles(files):
    """[(x, z, lowest y, highest y, width across its shorter way, material name, file, (x0, x1, z0, z1) its box)] of every foam triangle (the wave kind)
    of the files, x and z its middle's."""
    out = []
    for path in files:
        if not os.path.exists(path):
            continue
        j = harbour_rules._read(path)[0]
        names = {m.get('name', '') for m in j.get('materials', []) if ((m.get('extras') or {}).get('lg') or {}).get('kind') == gf2glb.KIND_WAVE}
        if not names:
            continue
        for _, mat, t in world_fit.glb_triangles(path, materials=True):
            if (mat or '') in names or (mat or '').split('|')[0] in {n.split('|')[0] for n in names}:
                xs, zs = [v[0] for v in t], [v[2] for v in t]
                out.append((sum(xs) / 3, sum(zs) / 3, min(v[1] for v in t), max(v[1] for v in t), min(max(xs) - min(xs), max(zs) - min(zs)), mat, path,
                            (min(xs), max(xs), min(zs), max(zs))))
    return out


POND_FOAM_NEAR = 4.0   # BANK-RING K4: a pond "had foam" when some of Let's Go's foam lies within this many cells of its water; its strips take the nearest foam's picture and heights


def edge_served(tiles_cell, d, foam, land_cut=False):
    """BANK-RING K4 rule 8: whether Let's Go's foam serves the pond edge of water cell `tiles_cell` toward `d` (water to land): at each of four points along the
    edge (1/8, 3/8, 5/8, 7/8) some foam triangle's box spans the point along the edge and reaches into the band from 0.1 on the water side of the line to SIDE_REACH on
    the land side. `foam`: foam_triangles' rows (the box is item 7).
    `land_cut` (a map that keeps a pond bed): every wave over a cell that is not water is cut away afterwards, so only foam with some of itself over the water serves."""
    cx, cz = tiles_cell
    dx, dz = d
    mx, mz = cx + dx * 0.5, cz + dz * 0.5
    if land_cut:
        line, side = (mx, dx) if dx else (mz, dz)
        low = 0 if dx else 2
        foam = [f for f in foam if (f[7][low] < line - LEFT_OVER if side > 0 else f[7][low + 1] > line + LEFT_OVER)]
    for t in (0.125, 0.375, 0.625, 0.875):
        if not any((f[7][2] <= (mz - 0.5 + t) <= f[7][3] and _band_hit(f[7][0], f[7][1], mx, dx)) if dx else
                   (f[7][0] <= (mx - 0.5 + t) <= f[7][1] and _band_hit(f[7][2], f[7][3], mz, dz)) for f in foam):
            return False
    return True


LEFT_OVER = 0.02     # cells: foam reaching less than this over the water is nothing once the land side is cut off


def _band_hit(lo, hi, line, d):
    """Whether [lo, hi] (a box's extent across the edge) reaches into the band from 0.1 on the water side of `line` to SIDE_REACH on the land side (`d` = +1 when the
    land is toward larger coordinates)."""
    a, b = (line - 0.1, line + SIDE_REACH) if d > 0 else (line - SIDE_REACH, line + 0.1)
    return hi > a and lo < b


def _pond_strip(mid, tangent, ends, depth, near, off):
    """A pond edge's strip as shore_strips' row: along the edge's line through `mid` in direction `tangent`, its two ends moved along it by `ends`:
    ends[0] for the end at -tangent, ends[1] for the end at +tangent; positive runs on past the edge's end, negative cuts back."""
    mx, mz = mid
    tx, tz = tangent
    a = (mx - tx * (0.5 + ends[0]), mz - tz * (0.5 + ends[0]))
    b = (mx + tx * (0.5 + ends[1]), mz + tz * (0.5 + ends[1]))
    return (a[0], a[1], b[0], b[1], depth, near[2], near[3], near[5], near[6], off)


def pond_edges(tiles, ponds):
    """[(cell, (dx, dz))] every edge between a water cell of `ponds` and a cell of the map that is not water (the map's border is no edge)."""
    w, h = len(tiles[0]), len(tiles)
    out = []
    for (x, z) in sorted(ponds):
        if not (0 <= x < w and 0 <= z < h) or tiles[z][x] != 'W':
            continue
        for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, nz = x + d[0], z + d[1]
            if 0 <= nx < w and 0 <= nz < h and tiles[nz][nx] != 'W':
                out.append(((x, z), d))
    return out


def bare_quarters(tiles, ponds, foam, land_cut=False):
    """BANK-RING K4: the quarter cells (shore_quarter's: cell k's are 2k and 2k+1) of a pond's water cells that lie beside an edge Let's Go's foam does not serve and
    beside no edge it does: its foam is taken (take_foam `bare`), the strip lays the foam on the line instead."""
    unserved, kept = set(), set()
    for cell, d in pond_edges(tiles, ponds):
        qs = {(2 * cell[0] + a, 2 * cell[1] + b) for a in (0, 1) for b in (0, 1)
              if (not d[0] or a == (1 if d[0] > 0 else 0)) and (not d[1] or b == (1 if d[1] > 0 else 0))}
        (kept if edge_served(cell, d, foam, land_cut) else unserved).update(qs)
    return frozenset(unserved - kept)


FOAM_HAD = 1.5     # cells: foam this near the middle of a shore edge before W5 means the edge had foam


SAME_SHORE_REACH = 4.0      # sea-foam-gap: foam of the same shore this near the middle of a sea edge that had none within FOAM_HAD still gives it a strip
SAME_SHORE_OUT = 0.75       # and no further out than this on the edge's water side (further out it is another line's)


def same_shore_foam(tiles, cell, d, foam):
    """sea-foam-gap: the foam a sea edge of `cell` toward `d` takes a strip from when none lies within FOAM_HAD of it: the nearest, within SAME_SHORE_REACH, that is
    of the same shore: it stands on the map, its own nearest FireRed shore edge faces the way this one does, and it is no more than SAME_SHORE_OUT out on the water
    side of this one. None where the nearest foam there is is another bank's, round a corner, past the map edge or out on the sea."""
    w, h = len(tiles[0]), len(tiles)
    mx, mz = cell[0] + d[0] * 0.5, cell[1] + d[1] * 0.5
    near = min((t for t in foam if math.hypot(t[0] - mx, t[1] - mz) <= SAME_SHORE_REACH), key=lambda t: math.hypot(t[0] - mx, t[1] - mz), default=None)
    if near is None or not (-0.5 <= near[0] < w - 0.5 and -0.5 <= near[1] < h - 0.5) or (near[0] - mx) * d[0] + (near[1] - mz) * d[1] < -SAME_SHORE_OUT:
        return None
    water = {(x, z) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    _, facing = min(pond_edges(tiles, water), key=lambda e: math.hypot(e[0][0] + e[1][0] * 0.5 - near[0], e[0][1] + e[1][1] * 0.5 - near[1]))
    return near if facing == d else None


def island_pond_levels(heights):
    """{cell: level} of the ponds of a map that also has one sea (its height file naming the sea's level `water`): an island's inland ponds
    (stand_in.island_water). Their bank and foam stand at the pond's own level, not at the sea's sheet that lies under them."""
    if heights.get('water') is None:
        return {}
    return {tuple(c): q['level'] for q in heights.get('ponds', []) if q.get('level') is not None for c in q['cells']}


def shore_strips(tiles, before, after, ponds=(), donor=None, levels=None, land_cut=False):
    """W6 (D-1150): the FireRed shore edges (a water cell and a cell of the map that is not water side by side) that had foam within FOAM_HAD of
    their middle before W5 and have none reaching into their shore half after it each get a strip along the edge on the water side, laid in the material and
    at the height of the nearest foam there was: [(x0, z0, x1, z1, depth, low y, high y, material name, file)] with (x0, z0)-(x1, z1) the edge's
    line (the strip is on the water side of it, `depth` out from it).
    `donor` (lawn-water-notches): a foam row (foam_triangles') to take the picture, depth and heights from where a pond edge has no foam of its own near it: a made
    Sevii map's water edges take Kanto's (`sevii_foam_donor`). A pond's edge is served by the foam `after` W5 only (sevii-foam-nine)."""
    w, h = len(tiles[0]), len(tiles)
    out = []
    ponds = frozenset(ponds)
    levels = levels or {}
    for z in range(h):
        for x in range(w):
            if tiles[z][x] != 'W':
                continue
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, nz = x + dx, z + dz
                if not (0 <= nx < w and 0 <= nz < h) or tiles[nz][nx] == 'W':
                    continue
                mx, mz = x + dx * 0.5, z + dz * 0.5
                if (x, z) in ponds:
                    # BANK-RING K4: a pond's edge Let's Go's foam does not serve gets a strip on its line whether or not W5 took foam there; a served edge keeps the model's foam
                    # whether the edge is served is judged by the foam W5 left (a piece taken off as open water serves nothing); whether the pond had foam at all, and
                    # the picture to lay, by the foam there was (with a donor, a made Sevii map: by what is left, else the donor's)
                    pool = [t for t in (after if donor is not None else before) if abs(t[0] - x) <= POND_FOAM_NEAR + 1 and abs(t[1] - z) <= POND_FOAM_NEAR + 1]
                    if not pool and donor is not None:
                        pool = [donor]
                    # (a pond over the sea's level: foam down at the sea lies under its water and serves nothing)
                    if not pool or ((x, z) not in levels and edge_served((x, z), (dx, dz), after, land_cut)):
                        continue
                    near = min(pool, key=lambda t: math.hypot(t[0] - mx, t[1] - mz))
                    if (x, z) in levels:
                        y = round(levels[(x, z)] + 0.02, 3)
                        near = near[:2] + (y, y) + near[4:]
                    elif donor is not None:
                        # BUG-0493bfb0: a made Sevii map's land edge is an upright bank face: foam rising to the shore stood white against it, so the strip lies flat
                        near = near[:3] + (near[2],) + near[4:]
                    depth = min(max(near[4], 0.15), 0.5)
                    tx, tz = (0, 1) if dx else (1, 0)
                    ends = []
                    for sign in (-1, 1):
                        cw = (x + sign * tx, z + sign * tz)
                        nw = (nx + sign * tx, nz + sign * tz)
                        water = lambda c: 0 <= c[0] < w and 0 <= c[1] < h and tiles[c[1]][c[0]] == 'W'
                        inside = 0 <= cw[0] < w and 0 <= cw[1] < h
                        if inside and not water(cw):
                            ends.append(-depth if dx else 0.0)       # a corner of the water: the strip on the x-facing edge is cut back by the strip's depth, the other runs to the corner (no overlap, no bare square)
                        elif inside and water(cw) and water(nw):
                            ends.append(depth if dx else 0.0)   # a corner of a land cell: the strip on the x-facing edge runs on by its depth to the corner, the other ends at it (one square, once)
                        else:
                            ends.append(0.0)
                    out.append(_pond_strip((mx, mz), (tx, tz), ends, depth, near, (-dx, -dz)))
                    continue
                had = [t for t in before if math.hypot(t[0] - mx, t[1] - mz) <= FOAM_HAD]
                if not had:
                    same = same_shore_foam(tiles, (x, z), (dx, dz), before)
                    if same is None:
                        continue
                    had = [same]
                # the shore half of the edge, on the water side: a foam triangle whose box reaches into it serves the edge
                rx0, rx1 = sorted((mx, mx - dx * 0.5)) if dx else (mx - 0.5, mx + 0.5)
                rz0, rz1 = sorted((mz, mz - dz * 0.5)) if dz else (mz - 0.5, mz + 0.5)

                def served(t):
                    bx0, bx1, bz0, bz1 = t[7]
                    least = LEFT_OVER if land_cut else 0.0      # foam that barely crosses the line is nothing once the land side is cut off
                    across = min(bx1, rx1) - max(bx0, rx0) if dx else min(bz1, rz1) - max(bz0, rz0)
                    return bx0 < rx1 and bx1 > rx0 and bz0 < rz1 and bz1 > rz0 and across > least
                if any(served(t) for t in after):
                    continue
                near = min(had, key=lambda t: math.hypot(t[0] - mx, t[1] - mz))
                depth = min(max(near[4], 0.15), 0.5)
                if dx:
                    out.append((mx, mz - 0.5, mx, mz + 0.5, depth, near[2], near[3], near[5], near[6], (-dx, 0)))
                else:
                    out.append((mx - 0.5, mz, mx + 0.5, mz, depth, near[2], near[3], near[5], near[6], (0, -dz)))
    return out


FOAM_FILE = '%s_foam.glb'

SEVII_FOAM_SOURCES = ('pallet_1.glb', 'pallet_foam.glb')      # lawn-water-notches: Let's Go's own wave pieces of Pallet's sea as the parts step made them (sea_00, before any wet rule), else the strips Pallet's own wet rules laid from them
SEVII_FOAM_DONOR = '_donor-sevii-foam.glb'      # the donor frozen once before the wet pass: one strip of the first row, so no map's wet rules read Pallet's files while Pallet's own are being rewritten


def _donor_row(out, which=None):
    """The first (by position, so the pick never moves) foam row of the first of SEVII_FOAM_SOURCES in `out` that has one; None when none has. `which`: a list
    that receives the name of the file the row came from."""
    for name in SEVII_FOAM_SOURCES:
        rows = foam_triangles([os.path.join(out, name)])
        if rows:
            if which is not None:
                which.append(name)
            return min(rows, key=lambda t: (t[0], t[1]))
    return None


def freeze_sevii_donor(out, log=print):
    """lawn-water-notches: called once by the parent before the wet rules run on any map (import_letsgo_field.water_pass), so the donor never depends on the order the
    maps are made in or on a worker reading Pallet's files while Pallet's own worker rewrites them. Freezes the first row of Pallet's sea as Let's Go's own model left it
    into `SEVII_FOAM_DONOR` (one strip, the row's picture, heights and depth). A file already frozen stays when Pallet's sea has no wave piece left (a run that makes
    only some maps). Returns the path, or None when there is no donor at all."""
    path = os.path.join(out, SEVII_FOAM_DONOR)
    which = []
    row = _donor_row(out, which)
    if row is None:
        kept = os.path.exists(path)
        log("sevii foam donor: no wave piece in %s: %s" % (' or '.join(SEVII_FOAM_SOURCES), 'the one frozen earlier stays' if kept else 'none found, the Sevii islands keep their bare water edges'))
        return path if kept else None
    depth = min(max(row[4], 0.15), 0.5)
    write_foam(path, [(0.0, 0.0, 1.0, 0.0, depth, row[2], row[3], row[5], row[6], (0, 1))], {})
    log("sevii foam donor: frozen from %s (heights %.2f to %.2f, depth %.2f)" % (which[0], row[2], row[3], depth))
    return path


def sevii_foam_donor(out):
    """lawn-water-notches: the one foam row a made Sevii island's water edges take their strip's picture, depth and heights from. The frozen donor of this run
    (`freeze_sevii_donor`), else the row of Pallet's sea as it stands. None when Pallet has none (the island then keeps its bare edge)."""
    rows = foam_triangles([os.path.join(out, SEVII_FOAM_DONOR)])
    if rows:
        return min(rows, key=lambda t: (t[0], t[1]))
    return _donor_row(out)


def island_ponds(tiles):
    """lawn-water-notches: every water cell of a made Sevii island: its water is one laid sea (sevii_sea), which `area_rules.pond_groups` counts as sea, so no cell is a
    pond there; the strip rule treats each water edge of the island as a pond's."""
    return frozenset((x, z) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W')


FOAM_U_PER_TILE = 0.69     # foam-teeth: Let's Go's own wave pieces run u along the shore by this much a tile (cerulean_cave_1f_1: the median of 45 edges, 0.27 to 0.79 over a bend)
FOAM_V_SHORE, FOAM_V_FAR = 0.15, 0.85     # and v across it, from the shore's edge out to the water's end (the same pieces' own range)


def foam_uv(x, z, along, far):
    """foam-teeth: the picture coordinates of a corner of a foam strip: u along the strip (FOAM_U_PER_TILE a tile along its direction `along`, a unit vector,
    counted from the map's origin so collinear strips share one phase), v across it (FOAM_V_SHORE at the shore's edge, FOAM_V_FAR at the far end, `far`). The foam
    picture is one band running along u: one flat rule over the whole map (rate * x, rate * z, as for water) made each metre of a strip cross it twice."""
    return (FOAM_U_PER_TILE * (x * along[0] + z * along[1]), FOAM_V_FAR if far else FOAM_V_SHORE)


def write_foam(path, strips, rates):
    """`<map>_foam.glb`: one quad for each strip of `shore_strips`, in the foam material of the file it was taken from, copied whole (its pictures,
    samplers and Let's Go extras: the game draws it as it draws that file's own foam). The strip rises from its low height out in the water to its
    high one at the shore's edge, as the foam it stands for does; texture coordinates by the picture rate of the material, as for water."""
    out = glb_merge.Out()
    by_mat = {}
    for st in strips:
        by_mat.setdefault((st[7], st[8]), []).append(st)
    prims = []
    for (name, src), items in sorted(by_mat.items()):
        j, b = glb_merge.read(src)
        # `name` is the label world_fit.glb_triangles gives a triangle's material, which it cuts at a '|' unless asked for the pictures: the file's own material
        # is the one with that name, else the one whose name begins with it.
        base = (name or '').split('|')[0]
        mi = next((k for k, m in enumerate(j['materials']) if m.get('name') == name), None)
        if mi is None:
            mi = next(k for k, m in enumerate(j['materials']) if (m.get('name') or '').split('|')[0] == base)
        material = _copy_material(out, j, b, mi)
        own = j['materials'][mi].get('name')
        rate = rates.get(own, rates.get(name, ((1.0, 0.0, 0.0, 1.0), src)))[0]
        pos, uvs, nrm, idx = [], [], [], []
        for x0, z0, x1, z1, depth, lo, hi, _, _, (ox, oz) in items:
            base = len(pos)
            length = math.hypot(x1 - x0, z1 - z0) or 1.0
            along = ((x1 - x0) / length, (z1 - z0) / length)
            for k, (x, z, y) in enumerate(((x0, z0, hi), (x1, z1, hi), (x1 + ox * depth, z1 + oz * depth, lo), (x0 + ox * depth, z0 + oz * depth, lo))):
                pos.append((x, y, z))
                nrm.append((0.0, 1.0, 0.0))
                uvs.append(foam_uv(x, z, along, k >= 2))      # foam-teeth: u along the strip, v across it
            # wound so the quad faces up whichever way the strip runs
            cross = (x1 - x0) * oz * depth - (z1 - z0) * ox * depth
            idx += [base, base + 1, base + 2, base, base + 2, base + 3] if cross < 0 else [base, base + 2, base + 1, base, base + 3, base + 2]
        prims.append(dict(attributes=dict(POSITION=_acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=_acc(out, nrm, 'VEC3', 5126, 34962),
                                          TEXCOORD_0=_acc(out, uvs, 'VEC2', 5126, 34962)),
                          indices=_acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4))
    out.j['meshes'].append(dict(name='wet_foam', primitives=prims))
    out.j['nodes'].append(dict(name='wet_foam', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])


SEA_REACH = 600.0      # tiles: how far past the donor's sheet the sea goes on an open side (far enough that no edge is seen)
SEA_APRON_FILE = '%s_seafar.glb'


def _sea_sheet(sea_path):
    """(material name, [triangle]) of the flat sea sheet of a harbour's sea file: the flat triangles (not the waves) of its commonest water
    material; None for a file with no such sheet."""
    flat = {}
    sea = {m.get('name', '') for m in harbour_rules._read(sea_path)[0].get('materials', []) if ((m.get('extras') or {}).get('lg') or {}).get('kind') == gf2glb.KIND_WATER}
    for name, tri, _ in harbour_rules.triangles_uv(sea_path):
        if name in sea and max(v[1] for v in tri) - min(v[1] for v in tri) < 1e-4:
            flat.setdefault(name, []).append(tri)
    if not flat:
        return None
    name = max(flat, key=lambda n: len(flat[n]))
    return name, flat[name]


def sea_rectangle(sea_path):
    """BUG-bb4a0f42: (x0, x1, z0, z1, y, name, source) of the flat sea sheet of a harbour's sea file: the box of the triangles of its commonest water
    material that lie flat (the sea's own surface, not its waves), at the sea's level `y`; None for a file with no such sheet."""
    sheet = _sea_sheet(sea_path)
    if sheet is None:
        return None
    name, tris = sheet
    vs = [v for t in tris for v in t]
    return (min(v[0] for v in vs), max(v[0] for v in vs), min(v[2] for v in vs), max(v[2] for v in vs), vs[0][1], name)


def sheet_carries_sea(rect, datum, edge_cells, tol=0.05):
    """route20-horizon-wedges: whether the donor sheet `rect` (`sea_rectangle`'s box) is the sea the apron carries on: it lies at the sea's level `datum` (Route 25's lake at 8.46 and the
    lakes of Routes 16 and 17 at 0.0 are no sea), and it reaches every water cell of the open edges `edge_cells` [(x, z)] (a strip of another water body that stops short of an open edge, as
    Cinnabar's north channel or a strip of Route 18's south, is not the sheet that edge's sea is)."""
    x0, x1, z0, z1, y = rect[:5]
    return abs(y - datum) <= tol and bool(edge_cells) and all(x0 - 0.5 <= x <= x1 + 0.5 and z0 - 0.5 <= z <= z1 + 0.5 for x, z in edge_cells)


def sea_holes(sea_path, cells):
    """BUG-2bb4ca64 (the sea bed seen through the sea at S.S. Anne's dock): the sorted `cells` (x, z) whose middle no triangle of the sea file's flat
    sheet lies over. The donor's sheet is a rectangle with rectangular holes where Let's Go drew something else on the water (the ship's berth and
    a pier of Vermilion's); the dock has FireRed's water on those cells and nothing standing there, so the bed showed through."""
    sheet = _sea_sheet(sea_path)
    if sheet is None:
        return []
    tris = [[(v[0], v[2]) for v in t] for t in sheet[1]]
    boxes = [(min(p[0] for p in t), max(p[0] for p in t), min(p[1] for p in t), max(p[1] for p in t), t) for t in tris]

    def under(x, z):
        for x0, x1, z0, z1, ((ax, az), (bx, bz), (cx, cz)) in boxes:
            if x < x0 or x > x1 or z < z0 or z > z1:
                continue
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if abs(d) < 1e-12:
                continue
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            if min(l1, l2, 1 - l1 - l2) >= -1e-9:
                return True
        return False
    return sorted(c for c in cells if not under(*c))


def sea_strips(sea_path, cells):
    """sea-past-the-edge (the S.S. Anne deck's sea in flat plates): the bare parts (x0, x1, z0, z1) of the `cells` whose middle the flat sheet does cover. The donor's
    holes end part way into a cell (z 15.1 to 17.95 at the dock), so the whole-cell quads of `sea_holes` left a strip of bed 0.4 wide at either end of each hole. The
    holes are rectangles: a cell is cut on the sheet's own vertex lines, and a piece of it with no triangle over its middle is bare."""
    sheet = _sea_sheet(sea_path)
    if sheet is None:
        return []
    tris = [[(v[0], v[2]) for v in t] for t in sheet[1]]
    by_cell = {}
    for t in tris:
        for x in range(int(math.floor(min(p[0] for p in t) + 0.5)), int(math.floor(max(p[0] for p in t) + 0.5)) + 1):
            for z in range(int(math.floor(min(p[1] for p in t) + 0.5)), int(math.floor(max(p[1] for p in t) + 0.5)) + 1):
                by_cell.setdefault((x, z), []).append(t)

    def under(x, z, near):
        for (ax, az), (bx, bz), (cx, cz) in near:
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if abs(d) < 1e-12:
                continue
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            if min(l1, l2, 1 - l1 - l2) >= -1e-9:
                return True
        return False
    out = []
    for cx, cz in sorted(cells):
        near = by_cell.get((cx, cz), [])
        if not under(cx, cz, near):
            continue      # sea_holes lays the whole cell
        xs, zs = ({c - 0.5, c + 0.5} | {round(p[k], 3) for t in near for p in t if c - 0.5 < p[k] < c + 0.5} for k, c in ((0, cx), (1, cz)))
        xs, zs = sorted(xs), sorted(zs)
        for z0, z1 in zip(zs, zs[1:]):
            run = None
            for x0, x1 in list(zip(xs, xs[1:])) + [(None, None)]:
                bare = x0 is not None and x1 - x0 > 0.01 and z1 - z0 > 0.01 and not under((x0 + x1) / 2, (z0 + z1) / 2, near)
                if bare:
                    run = [run[0] if run else x0, x1]
                elif run:
                    out.append((run[0], run[1], z0, z1))
                    run = None
    return out


def write_sea_apron(path, sea_path, sides, reach=SEA_REACH, fill=(), strips=()):
    """BUG-bb4a0f42: `<map>_seafar.glb`: the harbour's sea carried on past the edge of the donor's sheet (a rectangle, which ended in a straight edge with
    the sky beyond it), on the map's open `sides` ('up', 'down', 'left', 'right': FireRed's names, up = -z). One flat quad per open side, level with the
    sheet and in the sheet's own material (copied whole, as write_foam does), its picture running on at the sheet's own rate; the quads at the
    corners belong to both sides they touch. `fill` (BUG-2bb4ca64): cells (x, z) inside the sheet it has no triangle on (sea_holes), one quad a row of them. Returns the glb's manifest info, or None when there is no sheet or nothing to lay."""
    rect = sea_rectangle(sea_path)
    if rect is None or not (sides or fill or strips):
        return None
    x0, x1, z0, z1, y, name = rect
    j, b = glb_merge.read(sea_path)
    mi = next(k for k, m in enumerate(j['materials']) if m.get('name') == name)
    rate = next((r for n, t, uv in harbour_rules.triangles_uv(sea_path) if n == name and uv for r in [harbour_rules._uv_rate(t, uv)] if r), (1.0, 0.0, 0.0, 1.0))
    out = glb_merge.Out()
    material = _copy_material(out, j, b, mi)
    west, east = ('left' in sides), ('right' in sides)
    north, south = ('up' in sides), ('down' in sides)
    # the rectangles of open water: each side's strip along the sheet's edge, and the corner blocks where two sides meet
    xa, xb = x0 - (reach if west else 0.0), x1 + (reach if east else 0.0)
    za, zb = z0 - (reach if north else 0.0), z1 + (reach if south else 0.0)
    boxes = []
    if north:
        boxes.append((xa, xb, za, z0))
    if south:
        boxes.append((xa, xb, z1, zb))
    if west:
        boxes.append((xa, x0, z0, z1))
    if east:
        boxes.append((x1, xb, z0, z1))
    boxes += list(strips)
    rows = {}
    for cx, cz in sorted(fill):
        rows.setdefault(cz, []).append(cx)
    for cz, xs in sorted(rows.items()):
        run = [xs[0], xs[0]]
        for cx in xs[1:] + [None]:
            if cx is not None and cx == run[1] + 1:
                run[1] = cx
                continue
            boxes.append((run[0] - 0.5, run[1] + 0.5, cz - 0.5, cz + 0.5))
            run = [cx, cx]
    pos, uvs, nrm, idx = [], [], [], []
    for bx0, bx1, bz0, bz1 in boxes:
        base = len(pos)
        for x, z in ((bx0, bz0), (bx1, bz0), (bx1, bz1), (bx0, bz1)):
            pos.append((x, y, z))
            nrm.append((0.0, 1.0, 0.0))
            uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]      # faces up (the walk quads' winding)
    prim = dict(attributes=dict(POSITION=_acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=_acc(out, nrm, 'VEC3', 5126, 34962),
                                TEXCOORD_0=_acc(out, uvs, 'VEC2', 5126, 34962)),
                indices=_acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4)
    out.j['meshes'].append(dict(name='sea_far', primitives=[prim]))
    out.j['nodes'].append(dict(name='sea_far', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])


STAND_IN_GROUND = ('sevii_floor', 'sevii_top')     # the made Sevii islands' land (stand_in.py): not a Let's Go material name, so scenery_kinds does not know it as ground


_HOLD_GROUND = None      # {(file, decks): (digest of its bytes, its cells' triangles)} while `holding_ground` is open


class holding_ground:
    """A block in which GroundAt keeps each file's cells until the file's bytes change (the border pass of one map)."""

    def __enter__(self):
        global _HOLD_GROUND
        _HOLD_GROUND = {}

    def __exit__(self, *a):
        global _HOLD_GROUND
        _HOLD_GROUND = None


class GroundAt:
    """The heights of the ground the files draw at a place (`at(x, z)`): every triangle of a ground material (scenery_kinds.is_ground) that is
    no tree, hedge or boulder (scenery_kinds.standing_piece), found by cell."""

    def __init__(self, files, decks=False):
        """`decks`: the pier and bridge pieces instead (scenery_kinds.kind 'bridge'), not the ground."""
        self.cells = {}
        for f in files:
            part = None
            if _HOLD_GROUND is not None:
                # the border pass asks again after every neighbour's cut: a file is read only when its bytes are not what they were (held per file, `holding_ground`)
                digest = hashlib.blake2b(glb_stage.read(f), digest_size=16).digest()
                held = _HOLD_GROUND.get((f, decks))
                part = held[1] if held is not None and held[0] == digest else None
            if part is None:
                part = {}
                for _, mat, t in world_fit.glb_triangles(f, materials=True):
                    own = (mat or '').split('|')[0]
                    if decks:
                        if scenery_kinds.kind(own) != 'bridge':
                            continue
                    elif not (scenery_kinds.is_ground(own) or own.startswith(STAND_IN_GROUND)) or scenery_kinds.standing_piece(own) is not None:
                        continue
                    for cx in range(int(math.floor(min(v[0] for v in t))), int(math.floor(max(v[0] for v in t))) + 1):
                        for cz in range(int(math.floor(min(v[2] for v in t))), int(math.floor(max(v[2] for v in t))) + 1):
                            part.setdefault((cx, cz), []).append(t)
                if _HOLD_GROUND is not None:
                    _HOLD_GROUND[(f, decks)] = (digest, part)
            for c, ts in part.items():
                self.cells.setdefault(c, []).extend(ts)

    def at(self, x, z):
        out = []
        for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in self.cells.get((int(math.floor(x)), int(math.floor(z))), []):
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if d == 0:
                continue
            l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
            l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
            if min(l1, l2, 1 - l1 - l2) >= 0:
                out.append(l1 * ay + l2 * by + (1 - l1 - l2) * cy)
        return out


_TREE_PIECES = {}      # {a file's path: (the digest of its bytes, the kinds asked, its mesh nodes' pieces)}: the border pass's, emptied when a map's pass ends (forget_tree_pieces)


def forget_tree_pieces():
    _TREE_PIECES.clear()


def take_trees(path, level_of, ground, kinds=('tree',)):
    """Where FireRed has water the cut takes the ground (cut_ground), and a tree that stood on that ground goes with it (BUG-85342e11: on
    0.20.5's files 1,428 Let's Go trees, most of them fills, stood over W2 sea cells with nothing under them but the sea sheet, half a tile and
    more above it; the game draws no ground of its own on a water cell): every tree piece (scenery_kinds.standing_piece 'tree', read as the
    census reads it: standing_glb) whose foot lies on a cell of `level_of` ({(x, z): water level}) above that level, with no ground drawn
    there above the level after the cut (`ground(x, z)`: the heights of the ground the map's files draw at a place), is dropped from the
    file, its crown with it (a crown follows its trunk), by taking its triangles out of the index lists in place, as cut_ground does. A tree
    on such a cell that still has ground at its foot keeps its place. A mesh several nodes draw loses a triangle only where every node's tree
    there goes. Returns ([(x, z)] of the feet of the trees taken, [(x, z)] of those kept because ground is drawn at their foot). `kinds`: the
    standing pieces taken (scenery_kinds.standing_piece's), W2 trees alone; W3, past the edge, every one."""
    g = standing_glb.Glb(path)
    gone, feet, kept, nodes_of = {}, [], [], {}
    # import clock 1.3.1 (the border pass, Celadon alone for over three minutes): a file's pieces are made from the file alone, so they are made once while its bytes stay what they
    # were (every neighbour's cut asks again) and again after a cut or a taken tree changed the file
    held = _TREE_PIECES.get(path)
    if held is None or held[0] != g.digest or held[1] != tuple(kinds):
        nodes = []
        for path_, _names, m in g.mesh_nodes():
            node = path_[-1]
            mesh = g.j['nodes'][node]['mesh']
            if not any(scenery_kinds.standing_piece(g.j['materials'][p['material']].get('name', '').split('|')[0]) in kinds
                       for p in g.j['meshes'][mesh]['primitives'] if 'material' in p):
                nodes.append((mesh, None, None))
                continue
            got, places, _ = g.pieces(node, m)
            nodes.append((mesh, got, places))
        held = _TREE_PIECES[path] = (g.digest, tuple(kinds), nodes)
    for mesh, got, places in held[2]:
        nodes_of[mesh] = nodes_of.get(mesh, 0) + 1
        if got is None:
            continue
        taken = set()
        for i, p in enumerate(got):
            if p['kind'] not in kinds or p['foot'] is None:
                continue
            x, y, z = places[p['foot']]
            cell = area_rules.cell_of(x, z)
            if cell not in level_of or y <= level_of[cell]:
                continue
            if any(h > level_of[cell] for h in ground(x, z)):
                kept.append((round(x, 3), round(z, 3)))
                continue
            taken.add(i)
            feet.append((round(x, 3), round(z, 3)))
        keys = {v for i, p in enumerate(got) if i in taken or p['follows'] in taken for v in p['verts']}
        gone.setdefault(mesh, []).append(keys)
    dropped = 0
    for mesh, sets in gone.items():
        if len(sets) < nodes_of[mesh]:
            continue        # a node of this mesh holds no tree to take
        keys = set.intersection(*sets)
        if not keys:
            continue
        for p in g.j['meshes'][mesh]['primitives']:
            if 'indices' not in p:
                continue
            ai = p['attributes']['POSITION']
            idx = [k[0] for k in g.read(p['indices'])]
            keep = []
            for t in range(0, len(idx) - 2, 3):
                if all((ai, idx[t + q]) in keys for q in range(3)):
                    dropped += 1
                else:
                    keep += idx[t:t + 3]
            if len(keep) != len(idx):
                a = g.j['accessors'][p['indices']]
                v = g.j['bufferViews'][a['bufferView']]
                fmt = {5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
                struct.pack_into('<%d%s' % (len(keep), fmt), g.bin, v.get('byteOffset', 0) + a.get('byteOffset', 0), *keep)
                a['count'] = len(keep)
                if 'min' in a:
                    a['min'], a['max'] = [min(keep) if keep else 0], [max(keep) if keep else 0]
    if dropped:
        g.save(path)
    return (feet if dropped else []), kept

WATER_THINGS = ('tree', 'hedge', 'boulder')   # water-things: the standing pieces taken from a water cell with no ground over the sheet; bridges, ships, roofs and walls stay by kind
BED_NEAR = 3   # W7f: a bed under the water cells within this many cells of a cell that is not water (the surface shows through only there)


def bedless_near(fm, files):
    """W7f (water-bedless): {(x, z): the sheet's level} of the water cells within BED_NEAR cells (Chebyshev) of a cell that is not water, over which the files
    draw no ground at all (a translucent sheet over the void draws black). Further out the sheet is opaque by its own alpha (0.9 at sea), so a bed is not asked."""
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    levels = {}
    for f in files:
        for t in _body_triangles(f):
            for v in t:
                c = area_rules.cell_of(v[0], v[2])
                if 0 <= c[0] < w and 0 <= c[1] < h and tiles[c[1]][c[0]] == 'W':
                    levels[c] = min(levels.get(c, v[1]), v[1])
    if not levels:
        return {}
    ground = GroundAt(files)
    out = {}
    for (cx, cz), y in levels.items():
        if not any(0 <= cx + dx < w and 0 <= cz + dz < h and tiles[cz + dz][cx + dx] != 'W'
                   for dx in range(-BED_NEAR, BED_NEAR + 1) for dz in range(-BED_NEAR, BED_NEAR + 1)):
            continue
        if any(ground.at(cx + a, cz + b) for a in (-0.3, 0.0, 0.3) for b in (-0.3, 0.0, 0.3)):
            continue
        out[(cx, cz)] = y
    return out


def pool_rim(fm, files):
    """cerulean-cave-1f: {(x, z): the sheet's level} of the cells that are not FireRed water but touch a water cell on a side, that Let's Go's water sheet covers at
    half or more of their 4 x 4 samples and that no ground of the files covers at half: Let's Go's pool runs a cell wider than FireRed's water cells over a pit
    (Cerulean Cave 1F, the strip west of its pool). It is the pool's rim: its sheet is not cut with the sheet over land beside a pond, and it has a bed."""
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    near = {(x + dx, z + dz) for z in range(h) for x in range(w) if tiles[z][x] == 'W' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}
    near = {c for c in near if 0 <= c[0] < w and 0 <= c[1] < h and tiles[c[1]][c[0]] != 'W'}
    if not near:
        return {}
    sheet, ground = {}, {}
    for path in files:
        if not os.path.exists(path):
            continue
        for t in _body_triangles(path):
            for c in _cells_of(t):
                if c in near:
                    sheet.setdefault(c, []).append(t)
        for _, mat, t in world_fit.glb_triangles(path, materials=True):
            if scenery_kinds.is_water((mat or '').split('|')[0]):
                continue
            for c in _cells_of(t):
                if c in near:
                    ground.setdefault(c, []).append(t)
    out = {}
    for c in sorted(sheet):
        wet = [[_height_on(t, c[0] + dx, c[1] + dz) for t in sheet[c]] for dx, dz in BARE_POINTS]
        dry = sum(1 for dx, dz in BARE_POINTS if any(_height_on(t, c[0] + dx, c[1] + dz) is not None for t in ground.get(c, [])))
        if sum(1 for ys in wet if any(y is not None for y in ys)) * 2 >= len(BARE_POINTS) and dry * 2 < len(BARE_POINTS):
            out[c] = min(y for ys in wet for y in ys if y is not None)
    return out


def _cells_of(t):
    """The cells (area_rules.cell_of) a triangle's box reaches."""
    return [(cx, cz) for cx in range(math.floor(min(v[0] for v in t) + 0.5), math.floor(max(v[0] for v in t) + 0.5) + 1)
            for cz in range(math.floor(min(v[2] for v in t) + 0.5), math.floor(max(v[2] for v in t) + 0.5) + 1)]


def bed_not_lawn(name, files):
    """route19-bed-lime (a sea route with no ground of its own under the water): a bed laid in the nearest land's ground picture wears that picture's own lawn, a flat lime
    floor seen through the sea. The same material's picture that is no grass (`rock01_com_grass01_com|rock01_com`) is its sand or rock: -> (file, that name), or None when `name`
    is no grass picture or the material has no other (a material of grass alone keeps it, as `bed_picture_first`)."""
    own = (name or '').split('|')[0]
    if not (name or '').split('|')[-1].startswith('grass'):
        return None
    for f in files:
        for n in (m.get('name') for m in harbour_rules._read(f)[0]['materials']):
            if (n or '').split('|')[0] == own and n != name and bed_picture_first([name, n])[0] == n:
                return f, n
    return None


def bed_step(out, mid, fm, files, entry, heights, res, got, cells, log, rim=()):
    """W7e / W7f: a flat bed under each of `cells` ({(x, z): the water's level}), in the shore's ground, BED_DEPTH under the water. True when a file was added."""
    if not cells:
        return False
    inmap = lambda c: 0 <= c[0] < len(fm['tiles'][0]) and 0 <= c[1] < len(fm['tiles'])
    bed_levels = {}
    for f in files:
        for t in _body_triangles(f):
            for v in t:
                c = area_rules.cell_of(v[0], v[2])
                if c in cells:
                    bed_levels[c] = min(bed_levels.get(c, v[1]), v[1])
    for c, y in cells.items():
        bed_levels.setdefault(c, y)
    land = got.get('land') or {}
    quads, flat = [], {}
    # Only under FireRed's water cells (never under the land beside the pond), in the pond's own bed material: the bank material Let's Go draws the
    # pond's walls and floor with (never the grass of the shore).
    wet = lambda c: fm['tiles'][c[1]][c[0]] == 'W' or c in rim      # the pool's rim (pool_rim) is under the pool's sheet too
    own_bed = bank_material(files, max(bed_levels.values()), bed=True, island=bool(entry.get('sevii'))) if bed_levels else None
    rates_bed = dict(got['rates'])
    if own_bed:
        rates_bed[own_bed[1]] = ((1.0, 0.0, 0.0, 1.0), own_bed[0])
    for c in sorted(c for c in bed_levels if inmap(c) and wet(c)):
        near = [k for k in land if land[k] in got['rates'] and bed_wears(land[k].split('|')[0])]      # the nearest land's GROUND: never its tiles (Celadon's paving)
        if not own_bed and not near:
            break
        k = min(sorted(near), key=lambda q: (math.hypot(q[0] - c[0], q[1] - c[1]), q)) if near else None
        pick = own_bed[1] if own_bed else land[k]
        if not own_bed:
            floor = bed_not_lawn(pick, files)      # route19-bed-lime: the land's ground, in its sand or rock picture, not its lawn
            if floor:
                pick = floor[1]
                rates_bed.setdefault(pick, ((1.0, 0.0, 0.0, 1.0), floor[0]))
        quads.append((c, pick))
        flat[c] = round(bed_levels[c] - BED_DEPTH, 3)
    raise_to_feet(flat, bed_levels, files)
    dst = os.path.join(out, BED_FILE % mid)
    # one-island-slits: on a Sevii island the bed's cells stand at different heights (the shallows raised to the rock's feet beside the deep bed) with no face between them, and each map's
    # bed ends on its border where the map beside has its own: the sea showed through those edges as thin slits. Each step gets its face, each border cell a skirt down to the deepest bed.
    sevii = bool(entry.get('sevii'))
    deep = round(min(bed_levels.values()) - BED_DEPTH, 3) if bed_levels else None
    info = harbour_rules.write_walk(dst, quads, rates_bed, files, heights['grid'], res, flat=flat, risers=sevii, size=(len(fm['tiles'][0]), len(fm['tiles'])) if sevii else None, deep=deep if sevii else None,
                                   cuts=eased_of(entry, fm['tiles'], flat))
    if info:
        entry['scenes'].append(dict(path='letsgo/%s' % (BED_FILE % mid),
                                    source="the wet rules (W7e): a flat bed under every cell of a pond, in the shore's ground, so the cut-out water shows one tone",
                                    sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
        log('%s: wet rules W7e: a flat bed under %d water cell(s)' % (mid, len(quads)))
    return bool(info)


def pond_cell_groups(cells):
    """The four-neighbour groups of `cells`, each a set."""
    left, out = set(cells), []
    while left:
        stack, g = [left.pop()], set()
        while stack:
            c = stack.pop()
            g.add(c)
            for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = (c[0] + d[0], c[1] + d[1])
                if n in left:
                    left.discard(n)
                    stack.append(n)
        out.append(g)
    return out


def _water_cell_of(face):
    """The water cell a bank face stands on the edge of: the face's middle, half a cell back from its line along its direction (dx, dz); for a return face (its
    ends one third of a cell or less apart along the line) the cell of its first end."""
    (ax, az), (bx, bz), _, _, _, (dx, dz) = face
    mx, mz = (ax + bx) / 2, (az + bz) / 2
    return (int(math.floor(mx - dx * 0.5 + 0.5 - (0.0 if dx else 0.0))) if dx else int(math.floor(mx + 1e-6)),
            int(math.floor(mz - dz * 0.5 + 0.5)) if dz else int(math.floor(mz + 1e-6)))


def land_top_at(drawn_at, grid_at, island):
    """sand-pads-on-planks: the heights a bank face tops out at on a land edge: the ground the files draw there, else the height grid. The grid blends toward the water
    cell beside it, so sampled at a point 0.05 inside a shore cell it reads 0.07 to 0.45 under the cell's own height (Five Island: -0.112 at the pad's edge, the pad
    at 0.0): the face stopped under the pad and showed as a strip of wood-striped cliff under a floating sand slab. On a made Sevii island (`island`) the fallback reads
    the grid at the middle of the land cell the point lies in: a made island's cells are flat. Every other map keeps the point's own sample."""
    def at(x, z):
        got = drawn_at(x, z)
        if got:
            return got
        if island:
            return [grid_at(math.floor(x + 0.5), math.floor(z + 0.5))]
        return [grid_at(x, z)]
    return at


def shore_bank_mode(water, bed, tiles):
    """W8: how the bank step runs on a map after the other steps. 'full' when the step drew water or a bed; 'edge' (a face only where a land edge at the shore has none,
    `skip_present`) on any other map with FireRed water cells: the short way of `apply` (nothing raised, drawn, past the edge or bedded) always did that, but a map that
    raised cells or had water past its edge and drew no water or bed skipped the step (Water Labyrinth had no bank at all). None: no water cell."""
    if water or bed:
        return 'full'
    return 'edge' if any('W' in row for row in tiles) else None


def under_the_cliff(face, walls):
    """BUG-48d7ae15: where a cliff already stands on a bank face's edge and reaches its top, the flat face ran up through the cliff's relief (Navel Rock: a slit down
    the wall, grey wedges beside RED): it ends just over the cliff's foot. `walls`: (x, z, low y, high y) of the files' steep triangles. The face, capped or as it was."""
    (ax, az), (bx, bz), ta, tb, bottom, (dx, dz) = face[:6]
    mx, mz, top = (ax + bx) / 2, (az + bz) / 2, max(ta, tb)
    near = [(lo, hi) for wx, wz, lo, hi in walls if abs(wx - mx) <= 0.3 and abs(wz - mz) <= 0.3 and hi > bottom]
    if not near or max(hi for _, hi in near) < top - 0.15 or top - bottom < 1.5:
        return face
    cap = min(lo for lo, _ in near) + 0.1
    return (face[0], face[1], min(ta, cap), min(tb, cap)) + tuple(face[4:]) if cap < top else face


def bank_step(out, mid, fm, files, entry, heights, res, water, log, skip_present=False, ponds=None):
    """W8 (v3, count 4): a face under every land edge at FireRed's shore, down to under the water: the map's own bank material, a file of its own. Run on
    every map with water cells the files draw a sheet over (`skip_present`: not on an edge that already has a steep face, the way the EDGE count reads one), also when the step has no water to draw and no bed to keep (water-edge). True when a file was added."""
    # The level of each water cell: the sheet the files draw there now (after the cuts), else the quad this step drew (a cell nothing of Let's Go's covers).
    ponds = frozenset(ponds or ())       # BANK-RING K2: the cells of the ponds, lakes and rivers inside the map (area_rules.pond_groups); the sea keeps its rule
    levels = {}
    for f in files:
        for t in _body_triangles(f):
            for v in t:
                c = area_rules.cell_of(v[0], v[2])
                if 0 <= c[1] < len(fm['tiles']) and 0 <= c[0] < len(fm['tiles'][0]) and fm['tiles'][c[1]][c[0]] == 'W':
                    levels[c] = min(levels.get(c, v[1]), v[1])
    for c, l, _ in water:
        levels.setdefault(c, l)
    levels.update(island_pond_levels(heights))
    material = bank_material(files, max(levels.values()), island=bool(entry.get('sevii'))) if levels else None
    # BANK-RING K3: each pond (four-neighbour group of its water cells) wears Let's Go's own bank within NEAR_RING cells of its water, never a prop's picture; else the
    # map's pick (above); the sea and a map with no pond keep the pick as it was.
    pond_materials = {}
    for g in (pond_cell_groups(ponds & set(levels)) if ponds and levels else []):
        top_ = max(levels.values())
        pick = (bank_material(files, top_, island=bool(entry.get('sevii')), near=sorted(g))
                or bank_material(files, top_, island=bool(entry.get('sevii')), no_props=True))
        if pick is not None and pick != material:
            pond_materials[frozenset(g)] = pick
    drawn = GroundAt(files)
    # Where the files draw no ground at the land edge (a piece a later step of the import adds), the grid's height there is the edge's top.
    top_at = land_top_at(drawn.at, lambda x, z: terrain.sample(res, heights['grid'], x, z), bool(entry.get('sevii')))
    own = own_side_index([(m, tri) for f in files for _, m, tri in world_fit.glb_triangles(f, materials=True)])
    # BANK-UNDER-DECK: a pier's deck over land with no ground of its own gets no face under it (Vermilion's pier front)
    decks = GroundAt(files, decks=True)
    decked = lambda x, z: bool(decks.at(x, z)) and not drawn.at(x, z)
    deck_over = lambda x, z: bool(decks.at(x, z))      # BANK-ENDS-AT-THE-DECK: the deck over both sides of a face, ground or not
    faces = bank_faces(fm['tiles'], levels, top_at, lambda ends, d: own_side_foot(own, ends, d), ponds=ponds,
                       closes=lambda ends, d, lv: own_side_closes(own, ends, d, lv), decked=decked, deck_over=deck_over,
                       eased=eased_of(entry, fm['tiles'], levels)) if (material or pond_materials) else []
    asked = len(faces)
    if faces and skip_present:
        walls = []
        for f in files:
            for _, mat, t in world_fit.glb_triangles(f, materials=True):
                if scenery_kinds.kind((mat or '').split('|')[0]) == 'water':
                    continue
                ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
                vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
                n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
                ln = math.sqrt(sum(c * c for c in n)) + 1e-12
                if abs(n[1]) / ln < 0.5:
                    walls.append((sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3, min(v[1] for v in t), max(v[1] for v in t)))
        def present(face):
            (ax, az), (bx, bz), ta, tb, bottom, (dx, dz) = face[0], face[1], face[2], face[3], face[4], face[5]
            mx, mz, top = (ax + bx) / 2, (az + bz) / 2, max(ta, tb)
            return any(abs(wx - mx) <= 0.2 and abs(wz - mz) <= 0.2 + (0.5 if dz != 0 else 0) and lo <= bottom + SHORE_DOWN + 0.15 and hi >= top - 0.15 for wx, wz, lo, hi in walls)
        # (a face on a pond's edge is not asked: the ring is whole round a pond, BANK-RING rule 1)
        faces = [fc for fc in faces if _water_cell_of(fc) in ponds or not present(fc)]
        faces = [under_the_cliff(fc, walls) for fc in faces]
    if faces:
        dst = os.path.join(out, BANK_FILE % mid)
        by = {}
        for fc in faces:
            cell = _water_cell_of(fc)
            pick = next((m for g, m in pond_materials.items() if cell in g), material)
            if pick is not None:
                by.setdefault(pick, []).append(fc)
        info = write_banks(dst, [(fs, pick[0], pick[1], side_rate(*pick)) for pick, fs in by.items()])
        entry['scenes'].append(dict(path='letsgo/%s' % (BANK_FILE % mid),
                                    source="the wet rules (W8): a face under every land edge at FireRed's shore, down to under the water",
                                    sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
        log('%s: wet rules W8: %d bank face(s) under the land edges at FireRed\'s shore' % (mid, len(faces)))
        return True
    # one-island-bank (BUG-0493bfb0): a map with FireRed water and no bank says why: how many water cells the files draw a sheet over, whether Let's Go's files gave a bank
    # picture, how many shore edges had no face before the present-face filter (`asked`) and how many after. So an import names the step that laid nothing.
    if any('W' in row for row in fm['tiles']):
        log('%s: wet rules W8: no bank face laid: %d water cell(s) under a sheet of the files, bank picture %s, %d shore edge(s) wanted a face and %d were left after the faces the files already have'
            % (mid, len(levels), 'found' if (material or pond_materials) else 'none', asked, len(faces)))
    return False

def raise_to_feet(flat, levels, files):
    """SLIT (water-pond): a face of the files standing on a bed cell's edge (the game's own cliff pieces in the pond, which end above SHORE_DOWN) whose foot lies
    more than 0.02 over the bed leaves a dark gap between foot and bed: the cell's bed is raised to that foot (never above 0.05 under the water)."""
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            if scenery_kinds.kind((mat or '').split('|')[0]) == 'water':
                continue
            ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
            vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
            n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
            if abs(n[1]) / (math.sqrt(sum(c * c for c in n)) + 1e-12) >= 0.3:
                continue
            mx, mz, foot = sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3, min(v[1] for v in t)
            for a in (-1, 0, 1):
                for b in (-1, 0, 1):
                    c = (round(mx) + a, round(mz) + b)
                    if c not in flat:
                        continue
                    on_edge = (abs(abs(mx - c[0]) - 0.5) < 0.05 and abs(mz - c[1]) < 0.5) or (abs(abs(mz - c[1]) - 0.5) < 0.05 and abs(mx - c[0]) < 0.5)
                    if on_edge and foot - flat[c] > 0.02 and foot < levels[c] - 0.05:
                        flat[c] = round(foot, 3)


# The manifest `apply` and `record_tops` read and write. A pass that runs several maps at once gives each its own file holding that map's entry
# (water-pass-parallel: the maps rewrote the one scenery.json whole, the only thing they shared); the default is the manifest itself.
MANIFEST = 'scenery.json'


def _reads_kept(fn):
    """import-hot-spots: the step of one map reads each of its files about nine times; inside this call a file that has not changed is parsed once
    (world_fit.kept_parses), and what was kept is dropped when the call ends: no state passes to the next map."""
    import functools

    @functools.wraps(fn)
    def run(*a, **k):
        # wet-ground-once: the steps of one map each ask the ground of the same files (GroundAt); a file whose bytes have not changed is binned once a map
        # (held per file by its digest, as the border pass holds it); a file a step rewrote is read again.
        with world_fit.kept_parses(), (holding_ground() if _HOLD_GROUND is None else contextlib.nullcontext()):
            try:
                return fn(*a, **k)
            finally:
                _PER_FILE.clear()
    return run


def shore_tail(out, mid, fm, files, entry, heights, res, got, log, maps, ponds, mpath, manifest):
    """C2 (the Sevii map, M2): what a map that drew no water, raised no cell and cut nothing still gets at its shore, ONE function on both of `apply`'s short
    ways (nothing to do at all; nothing drawn above the level): W8's bank where a land edge stands beside FireRed water, then the bed near the shore
    (W7f), then the sheet's fade: the plain short way's own order, kept exactly (its made output must not change). The manifest is written when any of them added a file. True when something changed. (The long way ends in the same three steps inline, fade first.)"""
    # water-edge: Let's Go's sheet covers every water cell, yet a land edge at the shore still has no face down to the water: W8 lays it.
    added = BANK_ON and any('W' in row for row in fm['tiles']) and bank_step(out, mid, fm, files, entry, heights, res, [], log, skip_present=True, ponds=ponds)
    # water-bedless: no ground under a sheet near the shore: the bed the pond rule lays (W7f) also here.
    added = bool(BANK_ON and bed_step(out, mid, fm, files, entry, heights, res, got, {**bedless_near(fm, files), **got['deep']}, log)) or bool(added)
    faded = fade_step(mid, fm, files, entry, maps)
    if added or faded:
        with open(mpath + '.part', 'w', encoding='utf-8') as fh:
            json.dump(manifest, fh, indent=1)
        os.replace(mpath + '.part', mpath)
    return bool(added) or bool(faded)


def land_beside_pond(raised, ponds):
    """pond-bank-smear (BUG-7740782b): of the walkable cells the model's water covers (`raised`: [(cell, level, material)]) those beside (corners too: the corner cell's quad stayed a step under the level ground round it) a water cell of a
    pond (`ponds`, FireRed's own). Their quads fell from the land's level into the bank's face (Pallet's pond: a lime sheet sloping 0.23 down at the bank's foot over
    land FireRed walks on); they are not written, so the last pass (late_bare) marks their samples as holes and the game draws its own ground there, level."""
    pond = frozenset(ponds or ())
    return {tuple(c) for c, _, _ in raised if any((c[0] + dx, c[1] + dz) in pond for dx in (-1, 0, 1) for dz in (-1, 0, 1) if dx or dz)}


def basin_cells(files):
    """BUG-079e801d (Celadon's fountain was dry): the cells under a fountain's own model, {(x, z)}. The water in its basin is its own: FireRed
    calls those cells blocked land, not water, and the cuts that keep a pond's sheet and foam on FireRed's water cells leave these."""
    got = set()
    for path in files:
        if not os.path.exists(path) or not any(scenery_kinds.is_fountain(m.get('name', '')) for m in harbour_rules._read(path)[0].get('materials', [])):
            continue
        pts = [v for _, mat, t in world_fit.glb_triangles(path, materials=True) if scenery_kinds.is_fountain((mat or '').split('|')[0]) for v in t]
        if pts:
            xs, zs = [v[0] for v in pts], [v[2] for v in pts]
            got |= {(x, z) for x in range(math.floor(min(xs)), math.ceil(max(xs)) + 1) for z in range(math.floor(min(zs)), math.ceil(max(zs)) + 1)
                    if min(xs) <= x <= max(xs) and min(zs) <= z <= max(zs)}
    return got


@_reads_kept
def apply(out, mid, fm, log=print, maps=None, ponds=None):
    """The step on one map of `out`: the raised cells' samples set in its height file and their ground written as `<map>_wet.glb`; the water cells
    drawn as `<map>_water.glb` in the map's own water material, with the pond sheet and the ground above the water level taken off them; both
    files named in scenery.json (their hashes, and the hashes of the files whose ground was cut, set). With `maps` (world.json's maps by id),
    W3 past the map's edge. A map whose entry already names `<map>_wet.glb` or `<map>_water.glb` is left (the step ran). True when it changed
    anything."""
    mpath = os.path.join(out, MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    names = ('%s_wet.glb' % mid, '%s_water.glb' % mid)
    if any(os.path.basename(e['path']) in names + (FOAM_FILE % mid, BANK_FILE % mid, BED_FILE % mid) for e in entry['scenes']):
        return False
    hpath = os.path.join(out, mid + '_height.json')
    heights = json.load(open(hpath, encoding='utf-8'))
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    res = heights['res']
    roofed = area_rules.roofed_water(fm)      # BUG-1aadb31e: under a roof over the water the cells are water to look at
    if roofed:
        fm = dict(fm, tiles=[''.join('W' if (x, z) in roofed else ch for x, ch in enumerate(row)) for z, row in enumerate(fm['tiles'])])
    sunk_sheets = sink_pool_water(dict(fm, id=mid), files, heights['grid'], res, log)
    for e, f in zip(entry['scenes'], files):
        if f in sunk_sheets:
            e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
    got = plan(dict(fm, id=mid), files, heights['grid'], res, heights.get('lake_levels') or ())
    levels_set = heights.get('wet_raised')      # G1: the import set these levels before the cut; this pass only draws over them
    unsaved = []
    if levels_set is not None:
        planned = {c for c, _, _ in got['raised']}
        if mid != 'ssanne_exterior' and entry.get('ground') != 'firered' and not entry.get('cave') and fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            # there the saved cells are the sunk ones: one the files read as dry has ground of its own and gets no quad
            levels_set = [s for s in levels_set if (s[0], s[1]) in planned or (s[0], s[1]) in got['sunk']]
        unsaved = [r for r in got['raised'] if r[0] not in {(x, z) for x, z, _ in levels_set}]
        for c, lv, _ in unsaved:
            log('%s: wet rules: cell %s reads in the files as to be raised to %.2f and the import did not: raised here' % (mid, c, lv))
        got['raised'] = levelled(got, levels_set) + unsaved
    for c, lo, inland, wl in got['lowland']:
        log('%s: wet rules water-flood: land cell %s lies at %s under the water %s beside it and the land inland of it at %s is under it too: left as it is (the water\'s level is in question)' % (mid, c, lo, wl, inland))
    # A harbour's height file names the sea level (`water`): its water is the harbour rules' (R1b, R3), the game draws that sea itself.
    water = [] if heights.get('water') is not None else got['water']
    past = past_levels(fm, maps, files, heights, got['sea']) if maps is not None else {}
    # W5: shore foam stands at its shore (take_foam), whatever else the step does on this map.
    sea = False      # a harbour's foam too stands only in the shore half of a shore cell (its height file naming a sea level no longer skips it)
    foam_before = [] if sea else foam_triangles(files)
    beyond = past_water(fm, maps) if maps is not None else set()
    level = heights.get('water')     # a harbour's sea level: its foam that rings a drawn thing stays (the dock's own test), the rest follows the shore half
    basins = basin_cells(files)
    ring = None
    if level is not None:
        ring = lambda f: foam_beside_things(f, files, level)
    in_basin = lambda t: (round(sum(v[0] for v in t) / 3), round(sum(v[2] for v in t) / 3)) in basins

    def beside(f):
        own = ring(f) if ring else None
        if not basins:
            return own
        return lambda t: in_basin(t) or bool(own and own(t))
    pond_cells = frozenset(ponds or ())
    land_cut = bool(got['deep'])      # W3c cuts the waves to the water cells on such a map: foam on the land side serves no edge (BUG-82ee5a9a)
    bare = bare_quarters(fm['tiles'], pond_cells, foam_before, land_cut) if pond_cells and foam_before else frozenset()      # BANK-RING K4
    foam = [0 if sea else take_foam(f, fm['tiles'], beside(f), beyond, bare, level)[0] for f in files]
    sliv = [take_slivers(f, fm['tiles'], beyond) if any('W' in row for row in fm['tiles']) else 0 for f in files]
    # lawn-water-notches, sevii-foam-nine: a made Sevii map's water edges take Kanto's foam (the donor), as a Kanto pond's edge does, wherever Let's Go's own foam
    # does not stand once W5 has taken off what floats in open water: an edge is judged by the foam that is left.
    donor = sevii_foam_donor(out) if entry.get('sevii') else None
    strip_ponds = island_ponds(fm['tiles']) if donor else pond_cells
    # an edge the foam left does not serve gets a strip on its line: what is left of the model's beside it goes too, so the two never lie over each other
    if strip_ponds and foam_before:
        more = bare_quarters(fm['tiles'], strip_ponds, foam_triangles(files), land_cut)
        if more - bare:
            foam = [n + take_foam(f, fm['tiles'], beside(f), beyond, bare | more, level)[0] for n, f in zip(foam, files)]
    strips = [] if sea else shore_strips(fm['tiles'], foam_before, foam_triangles(files), strip_ponds, donor, island_pond_levels(heights), land_cut)
    if any(foam) or any(sliv) or strips:
        for e, f, n in zip(entry['scenes'], files, [a + b for a, b in zip(foam, sliv)]):
            if n:
                e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
        if strips:
            dst = os.path.join(out, FOAM_FILE % mid)
            info = write_foam(dst, strips, got['rates'])
            entry['scenes'].append(dict(path='letsgo/%s' % (FOAM_FILE % mid),
                                        source="the wet rules (W6): the foam that stood along FireRed's shore, laid along it again where W5 took it off",
                                        sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
        with open(mpath + '.part', 'w', encoding='utf-8') as fh:
            json.dump(manifest, fh, indent=1)
        os.replace(mpath + '.part', mpath)
        log("%s: wet rules W5: %d shore-foam triangle(s) standing in open water taken off, W6: %d strip(s) of foam laid along FireRed's shore (BUG-1f182ae4)" % (mid, sum(foam), len(strips)))
    bed = got['deep']
    if not got['raised'] and not water and not past and not bed:
        log("%s: no walkable cell under water, no water cell to draw, nothing past the edge on a connected map's water (wet rules)" % mid)
        changed_tail = shore_tail(out, mid, fm, files, entry, heights, res, got, log, maps, ponds, mpath, manifest)
        return any(foam) or any(sliv) or bool(strips) or changed_tail
    before = [row[:] for row in heights['grid']]
    # The fills (scenery.json `fills`) stand on the ground as the import seated them (standing_glb.seat_fill): on a map that keeps its own
    # ground, outdoors, the ground the game draws (terrain.DrawnGround), read here before this step cuts it; elsewhere the grid.
    fills_at = [k for k, e in enumerate(entry['scenes']) if e.get('fills')]
    floor = [f for k, f in enumerate(files) if k not in fills_at]
    own_ground = entry.get('ground') != 'firered' and not entry.get('cave') and fm.get('map_type') != 'MAP_TYPE_UNDERGROUND'
    drawn_before = terrain.up_ground(floor) if fills_at and own_ground else None
    for (x, z), lv, _ in got['raised'] if levels_set is None else unsaved:      # what the import did not level (a made Sevii map)
        for j, i in _cell_samples(x, z, res):
            heights['grid'][j][i] = lv
    covered = {c for c, _, _ in water}
    heights['ponds'] = [q for q in [dict(q, cells=[c for c in q['cells'] if tuple(c) not in covered]) for q in heights.get('ponds', [])] if q['cells']]
    trees, stay, past_gone = [], [], []
    level = {c: lv for c, lv, _ in water}
    edges = []
    inmap = lambda c: 0 <= c[0] < len(fm['tiles'][0]) and 0 <= c[1] < len(fm['tiles'])
    rim_pit = pool_rim(fm, files) if bed and heights.get('water') is None else {}      # read before any cut: the sheet and the ground as the model drew them
    counts = [cut_ground(f, level, edges=edges, deep=bed, above={c: y for c, y in bed.items() if inmap(c)}, core={c: y for c, y in bed.items() if inmap(c) and fm['tiles'][c[1]][c[0]] == 'W'}) if water or bed else 0 for f in files]
    cut = sum(counts)
    walls = [cut_submerged(f, bed) if bed else 0 for f in files]
    # vermilion-slivers: a grass or soil block of the model standing where FireRed has only water or a pier (or past the map's edge, which is sea) is not land there
    stray_wet = {c for c in level if c in level} | {(x, z) for x in range(-12, len(fm['tiles'][0]) + 12) for z in range(-12, len(fm['tiles']) + 12) if not inmap((x, z))}
    stray_pier = pier_cells(files)
    stray = [cut_stray_land(f, stray_wet, level, stray_pier) if level else 0 for f in files]
    if sum(stray):
        log('%s: wet rules: %d face(s) of a grass or soil block standing in the water or under a pier are not land there and are cut (vermilion-slivers)' % (mid, sum(stray)))
    walls = [a + b for a, b in zip(walls, stray)]
    if bed:
        log('%s: wet rules W7: %d bed ground triangle(s) and %d bank-wall face(s) with water on both sides cut under the pond' % (mid, cut, sum(walls)))
    counts = [n + k for n, k in zip(counts, walls)]
    cut = sum(counts)
    # W3: past the edge, on a connected map's water, everything but water above this map's level.
    past_counts = [cut_ground(f, past, PAST, edges=edges) if past else 0 for f in files]
    # W3b (v3): a map with water drawn beside Let's Go's draws none inside a connected map's rectangle: its sheet and waves are cut at the edge
    # (the connected map draws its own, at the same level); past an edge with no map they stay, as the sea does.
    rect = past_rect(fm, maps) if maps is not None and (water or bed) else set()
    rect_counts = [cut_ground(f, {c: float('-inf') for c in rect}, WATER_SHEET, edges=edges, kinds={gf2glb.KIND_WATER, gf2glb.KIND_WAVE}) if rect else 0 for f in files]
    past_counts = [a + b for a, b in zip(past_counts, rect_counts)]
    # W3c (owner 12-17, the strip across Pallet's pond): the game's sheet overran a kept pond by a strip over the land beside it (Pallet row 16, 0.4 north
    # of the bank), so water showed on both sides of the bank face and the face stood across the water. On a map that keeps a pond (`bed`), the sheet and
    # waves are cut to the water cells: nothing of them lies over any cell that is not water, at any distance.
    rim = set()
    if bed:
        wh, ww = len(fm['tiles']), len(fm['tiles'][0])
        # No distance bound: the sheet of a kept-pond map lies over no cell that is not water, however far from the pond it overran (the importer's count NONWETALL says so).
        rim = {(x, z) for z in range(wh) for x in range(ww) if fm['tiles'][z][x] != 'W'}
        rim -= basins      # BUG-079e801d: nor the water in a fountain's basin
        rim -= set(rim_pit)      # cerulean-cave-1f: the sheet over the pool's pit beside FireRed's water cells is the pool, not an overrun over land
    rim_counts = [cut_ground(f, {c: float('-inf') for c in rim}, WATER_SHEET, edges=edges, kinds={gf2glb.KIND_WATER, gf2glb.KIND_WAVE}) if rim else 0 for f in files]
    past_counts = [a + b for a, b in zip(past_counts, rim_counts)]

    # v3 (count 2): a triangle of a mesh several nodes draw is judged by its middle alone; when that lay past the edge W3 then cut it at the edge and left
    # the sliver over the map's own water cells (Pallet (9,19), (10,19): 13 triangles 0.5 over the pond). The cut at the water cells runs again over what W3 left.
    if past and (water or bed):
        again = [cut_ground(f, level, edges=edges, deep=bed, above={c: y for c, y in bed.items() if inmap(c)}, core={c: y for c, y in bed.items() if inmap(c) and fm['tiles'][c[1]][c[0]] == 'W'}) for f in files]
        past_counts = [a + b for a, b in zip(past_counts, again)]
    # water-cover (TWO): Let's Go's files for the map carry the same sea twice or three times over (the area's file instanced for each of its parts): one sheet
    # stays over each cell, the one at the map's sea level (a harbour's height file names it).
    sheets_before = [hashlib.sha256(open(f, 'rb').read()).hexdigest() for f in files]
    # the level the rule that set it recorded: a harbour's sea (`water`), else the sea held at the datum (`sea_level`); the lakes the plateau rule lifted (`lake_levels`)
    held = heights.get('water') if heights.get('water') is not None else heights.get('sea_level')
    lakes = heights.get('lake_levels') or []
    dupes = drop_duplicate_sheets(files, held, lakes)
    if dupes:
        log('%s: wet rules water-cover: %d triangle(s) of a sea sheet or sea rock or foam another file of the map draws too taken out' % (mid, dupes))
    covered_twice = cover_cells(files, held, lakes)
    if covered_twice:
        log('%s: wet rules water-cover: %d triangle(s) of a sea sheet cut or taken out over cells another file\'s sheet covers whole' % (mid, covered_twice))
    past_counts = [a + (hashlib.sha256(open(f, 'rb').read()).hexdigest() != h) for a, f, h in zip(past_counts, files, sheets_before)]
    # water-cover (BARE): a FireRed water cell the cuts above left with no sheet at all gets a quad at the level of the nearest sea sample, as W2's.
    if heights.get('water') is None and got['sea']:
        for c in bare_cells(files, fm, skip={c for c, _, _ in water}):
            near = min(sorted(got['sea']), key=lambda k: (math.hypot(k[0] - c[0], k[1] - c[1]), k))
            y, name = min(sorted(got['sea'][near]), key=lambda t: t[1])
            water.append((c, lake_quad_level(c, y, got['sea'], fm['tiles'], lakes), name))
            log('%s: wet rules water-cover: water cell %s had no sheet, one is laid at %s' % (mid, c, y))
    # water-join: one sheet per FireRed water cell. A cell Let's Go's water does not cover whole (its triangles under 1 - COVER_WHOLE of the cell) is an added cell
    # like any other: one quad over all of it, and Let's Go's sheet is cut off every added cell at the cell's edges (the quad's and the cut's edge are the same line).
    if heights.get('water') is None and got['sea']:
        have = {c for c, _, _ in water}
        for c, area in sorted(sheet_area(files, fm['tiles']).items()):
            if c not in have and area < 1 - COVER_WHOLE:
                near = min(sorted(got['sea']), key=lambda k: (math.hypot(k[0] - c[0], k[1] - c[1]), k))
                y, name = min(sorted(got['sea'][near]), key=lambda t: t[1])
                water.append((c, lake_quad_level(c, y, got['sea'], fm['tiles'], lakes), name))
                log('%s: wet rules water-join: water cell %s is covered %.4f by Let\'s Go\'s water, one whole quad is laid at %s' % (mid, c, area, y))
    # route12-pier: the sea under a pier's deck and its arm (FireRed calls those cells land): a quad per cell at the nearest sea's level, laid after the cuts so no cut
    # reads it as water the model's ground stands over; the bed goes under them too (bed_step's rim).
    deck_sea = []
    if heights.get('water') is None and got['sea']:
        have = {c for c, _, _ in water}
        for c in pier_sea_cells(fm['tiles']):
            if c in have:
                continue
            near = min(sorted(got['sea']), key=lambda k: (math.hypot(k[0] - c[0], k[1] - c[1]), k))
            y, name = min(sorted(got['sea'][near]), key=lambda t: t[1])
            samples = [heights['grid'][j][i] for j, i in _cell_samples(c[0], c[1], res)]
            if sum(samples) / len(samples) < y + DECK_CLEAR:      # a ford or a shallow is walked through, never covered
                continue
            deck_sea.append((c, y, name))
        if deck_sea:
            log('%s: wet rules pier-sea: %d walkable cell(s) between water on two sides (a pier and its arm) get sea and bed under them' % (mid, len(deck_sea)))
    if water:
        whole_counts = [cut_ground(f, {c: float('-inf') for c, _, _ in water}, WATER_SHEET, edges=edges, kinds={gf2glb.KIND_WATER}) for f in files]
        past_counts = [a + b for a, b in zip(past_counts, whole_counts)]
    changed = [n > 0 or m > 0 for n, m in zip(counts, past_counts)]
    if water or past:
        # After the cuts: the ground the map's files still draw, for the pieces standing on its water cells and past the edge (take_trees).
        ground = GroundAt(files).at
        for k, f in enumerate(files):
            if water:
                gone, kept = take_trees(f, level, ground, kinds=WATER_THINGS)
                changed[k] = changed[k] or bool(gone)
                trees += gone
                stay += kept
            if past:
                gone, _ = take_trees(f, past, ground, kinds=('tree', 'hedge', 'boulder'))
                changed[k] = changed[k] or bool(gone)
                past_gone += gone
    if not got['raised'] and not water and not any(changed):
        log("%s: wet rules W3: %d cell(s) past the edge on a connected map's water, nothing drawn above the level" % (mid, len(past)))
        # C2: no way out of here skips the shore: the same tail as the short way (the fade, the bank, the bed).
        changed_tail = shore_tail(out, mid, fm, files, entry, heights, res, got, log, maps, ponds, mpath, manifest)
        return any(foam) or any(sliv) or bool(strips) or changed_tail
    for e, f, ch in zip(entry['scenes'], files, changed):
        if ch:
            e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
    def filled(dst):
        shore = land_beside_pond(got['raised'], ponds)      # pond-bank-smear
        info = harbour_rules.write_walk(dst, [(c, m) for c, _, m in got['raised'] if tuple(c) not in shore], got['rates'], files, heights['grid'], res)
        if shore:
            log('%s: wet rules: %d land cell(s) beside a pond take no filled quad, the game draws its own ground there (pond-bank-smear)' % (mid, len(shore)))
        if info:
            # shore-ground: the filled quads wear the ground beside them, close to its edge, and are not written over ground that is there
            import shore_ground
            shore_ground.dress(dst, [f for f in files if os.path.abspath(f) != os.path.abspath(dst)], log=lambda line: log('%s: %s' % (mid, line)))
            info = shore_ground.info(dst) if os.path.exists(dst) else None
        return info
    for name, make in ((names[0], filled),
                       (names[1], lambda dst: write_water(dst, water + deck_sea, got['rates']) if (water or deck_sea) else None)):
        dst = os.path.join(out, name)
        info = make(dst)
        if info:
            entry['scenes'].append(dict(path='letsgo/%s' % name,
                                        source=("the wet rules (W1): ground on the walkable cells Let's Go's water covers" if name == names[0]
                                                else "the wet rules (W2): the FireRed water cells Let's Go's water does not cover, in the map's own water material"),
                                        sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    # CAVE-FALLS-STAIRS part F: a cave's falls are one sheet a column from head to foot (write_fall), in the cave's own water material.
    falls = area_rules.cave_falls(fm) if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' else []
    body = next((n for n, (r_, p_) in sorted(got['rates'].items()) if scenery_kinds.is_water(n.split('|')[0]) and _kind(p_, n) == gf2glb.KIND_WATER), None)
    if falls and body is not None and heights.get('grid') is not None:
        ground = lambda x, z: terrain.sample(heights['res'], heights['grid'], x, z)
        pools = area_rules.cave_pools(fm, {c: lv for c, lv, _ in water}, ground)
        tops = {(x, z): ground(x, z) for g in falls for x, z0 in g for z in (z0 - 1,)}
        plans = area_rules.cave_fall_plan(fm, pools, tops, ground)
        dst = os.path.join(out, FALL_FILE % mid)
        info = write_fall(dst, plans, got['rates'], body)
        entry['scenes'].append(dict(path='letsgo/%s' % (FALL_FILE % mid), source="the wet rules (part F): the cave's falls, one sheet a column from the fall's head to its foot",
                                    sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    # W9 (v3, count 3): the sheet's fade stays at FireRed's shore; the interior and the edge that meets a neighbour's water carry the open-water alpha.
    # water-dress: on every map, whether or not this step added water or a bed (a map where it added nothing kept Let's Go's fade out over the sea).
    fade_step(mid, fm, files, entry, maps)
    # W8 (v3, count 4): a face under every land edge at FireRed's shore, down to under the water: the map's own bank material, a file of its own.
    mode = shore_bank_mode(water, bed, fm['tiles']) if BANK_ON else None
    if mode:
        bank_step(out, mid, fm, files, entry, heights, res, water, log, skip_present=(mode == 'edge'), ponds=ponds)
    # W7e (BUG-c3924eae, the pit on Pallet): Let's Go's water is drawn as a cut-out (alpha-tested), so what lies under it shows through its holes. The
    # bed it was made over is cut (W7); under every cell of the pond a flat bed in the shore's ground, BED_DEPTH under the water, takes its place: one
    # tone under all of the pond, never the void.
    if BANK_ON:
        bed_step(out, mid, fm, files, entry, heights, res, got, {**bedless_near(fm, files), **bed, **rim_pit, **{c: y for c, y, _ in deck_sea}}, log, rim=frozenset(rim_pit) | frozenset(c for c, _, _ in deck_sea))
    # BUG-d0c5aab6, BUG-b38add71: each fill piece whose foot's ground this step changed is set down again on the ground as it is now
    # (standing_glb.seat_again): on a map that keeps its own ground, outdoors, the ground the game draws (W2's and W3's cuts, W1's own ground,
    # the grid where the game draws its own, terrain.DrawnGround); elsewhere the grid W1 raised (the bilinear read of the game's Heights::at).
    reseated = 0
    if fills_at and (got['raised'] or (own_ground and any(changed))):
        if own_ground:
            water_cell = lambda cx, cz: 0 <= cz < len(fm['tiles']) and 0 <= cx < len(fm['tiles'][0]) and fm['tiles'][cz][cx] == 'W'
            old = terrain.DrawnGround(drawn_before, res, before, heights.get('holes'), water_cell).at
            new = terrain.DrawnGround(terrain.up_ground(floor + [p for p in [os.path.join(out, names[0])] if os.path.exists(p)]), res, heights['grid'], heights.get('holes'), water_cell).at
        else:
            old, new = (lambda x, z: terrain.sample(res, before, x, z)), (lambda x, z: terrain.sample(res, heights['grid'], x, z))
        for k in fills_at:
            n = standing_glb.seat_again(files[k], old, new)
            if n:
                entry['scenes'][k]['sha256'] = hashlib.sha256(open(files[k], 'rb').read()).hexdigest()
                reseated += n
    if got['raised'] or water:
        with open(hpath + '.part', 'w', encoding='utf-8') as f:
            json.dump(heights, f)
        os.replace(hpath + '.part', hpath)
    with open(mpath + '.part', 'w', encoding='utf-8') as f:
        json.dump(manifest, f, indent=1)
    os.replace(mpath + '.part', mpath)
    log('%s: wet rules: %d walkable cell(s) raised, %d water cell(s) drawn, %d ground triangle(s) cut, %d tree(s) taken with it (nothing but the '
        'water under them), %d kept on a water cell with ground at the foot, %d fill piece(s) set down again on the ground as the step left it'
        % (mid, len(got['raised']), len(water), cut, len(trees), len(stay), reseated)
        + (' (first feet taken %s)' % sorted(trees)[:5] if trees else ''))
    if past:
        log('%s: wet rules W3: %d cell(s) past the edge on a connected map\'s water, %d triangle(s) cut, %d standing piece(s) taken'
            % (mid, len(past), sum(past_counts), len(past_gone)))
    if sum(edges):
        log("%s: wet rules: %d triangle(s) over a water cell and a cell beside it cut at the cells' edge (BUG-28b42c09)" % (mid, sum(edges)))
    return any(changed) or bool(got['raised']) or bool(water) or any(foam) or any(sliv) or bool(strips)


# BUG-6d255100: where on a water cell the water's top is read: the cell's middle, else the highest of four points a quarter of a cell in.
TOP_POINTS = ((0.0, 0.0), (-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25))


COVER_WHOLE = 1e-4        # water-join: a FireRed water cell keeps Let's Go's water only when its triangles cover at least 1 - this of the cell


def _clip_square(poly, x0, x1, z0, z1):
    """A polygon of (x, z) points cut to the rectangle (Sutherland-Hodgman)."""
    for axis, bound, keep_less in ((0, x0, False), (0, x1, True), (1, z0, False), (1, z1, True)):
        out = []
        for k, p in enumerate(poly):
            q = poly[k - 1]
            pin = p[axis] <= bound if keep_less else p[axis] >= bound
            qin = q[axis] <= bound if keep_less else q[axis] >= bound
            if pin != qin:
                t = (bound - q[axis]) / (p[axis] - q[axis])
                out.append((q[0] + t * (p[0] - q[0]), q[1] + t * (p[1] - q[1])))
            if pin:
                out.append(p)
        poly = out
        if not poly:
            break
    return poly


def sheet_area(files, tiles):
    """{(x, z): area} of the water sheet (kind 5, never foam) of `files` over each FireRed water cell of `tiles`: every body triangle cut to the cell, the
    areas added. 1.0 is exactly one sheet over all of it; under 1 a part is bare; over 1 two sheets lie on each other."""
    wet = {(x, z) for z, row in enumerate(tiles) for x, ch in enumerate(row) if ch == 'W'}
    out = {c: 0.0 for c in wet}
    for path in files:
        if not os.path.exists(path):
            continue
        for t in _body_triangles(path):
            poly = [(v[0], v[2]) for v in t]
            for cx in range(math.floor(min(p[0] for p in poly) + 0.5), math.floor(max(p[0] for p in poly) + 0.5) + 1):
                for cz in range(math.floor(min(p[1] for p in poly) + 0.5), math.floor(max(p[1] for p in poly) + 0.5) + 1):
                    if (cx, cz) in wet:
                        c = _clip_square(poly, cx - 0.5, cx + 0.5, cz - 0.5, cz + 0.5)
                        if len(c) >= 3:
                            out[(cx, cz)] += abs(sum(c[k - 1][0] * c[k][1] - c[k][0] * c[k - 1][1] for k in range(len(c)))) / 2
    return out


def _body_triangles(path):
    """The triangles of the water bodies a file draws, in the file's world: [((x, y, z) * 3)]. A water body is a material that is water by
    its name (scenery_kinds) and of the water kind by its Let's Go shader (`extras.lg.kind` KIND_WATER): a sea, a pond, W2's sheet; never a
    wave's foam (KIND_WAVE) nor a rock named for the sea. Only those primitives are read."""
    j, b, start = harbour_rules._read(path)
    body = {k for k, m in enumerate(j.get('materials', [])) if scenery_kinds.is_water(m.get('name', '').split('|')[0])
            and ((m.get('extras') or {}).get('lg') or {}).get('kind') == gf2glb.KIND_WATER}
    if not body:
        return []

    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        comp = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
        stride = v.get('byteStride', struct.calcsize(fmt) * comp)
        off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]

    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                if p.get('material') not in body or p.get('mode', 4) != 4:
                    continue
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in acc(p['attributes']['POSITION'])]
                idx = [k[0] for k in acc(p['indices'])] if 'indices' in p else list(range(len(pos)))
                out += [(pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]) for t in range(0, len(idx) - 2, 3)]
        stack += [(c, m) for c in nd.get('children', [])]
    return out


def _height_on(t, x, z):
    """The height of triangle `t` over the point (x, z), None where the point is not on it (seen from above) or the triangle stands on edge."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    den = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(den) < 1e-12:
        return None
    l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / den
    l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / den
    if min(l1, l2, 1 - l1 - l2) < -1e-9:
        return None
    return l1 * ay + l2 * by + (1 - l1 - l2) * cy


def water_tops(files, fm):
    """BUG-6d255100: {(x, z): level} for FireRed's water cells (`W`) of `fm`: the top of the water the map's own files draw there (_body_triangles),
    the surface a surfer, his carrier and a swimmer stand on (the game's Scenery::afloat, which takes it with the map's ponds and its harbour's
    sea). Read at the cell's middle; a cell whose middle no water covers takes the highest of the points a quarter in (TOP_POINTS); a cell the
    files draw no water on at any of them is left out."""
    wet = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    best = {}
    for path in files:
        if not wet or not os.path.exists(path):
            continue
        for t in _body_triangles(path):
            xs, zs = [v[0] for v in t], [v[2] for v in t]
            for cx in range(math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5) + 1):
                for cz in range(math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5) + 1):
                    if (cx, cz) not in wet:
                        continue
                    for k, (dx, dz) in enumerate(TOP_POINTS):
                        y = _height_on(t, cx + dx, cz + dz)
                        if y is not None and y > best.get((cx, cz, k), -math.inf):
                            best[(cx, cz, k)] = y
    out = {}
    for (cx, cz, _), y in best.items():
        middle = best.get((cx, cz, 0))
        out[(cx, cz)] = middle if middle is not None else max(out.get((cx, cz), -math.inf), y)
    return {c: round(y, 3) for c, y in out.items()}


def record_tops(out, mid, fm, log=print):
    """BUG-6d255100: the water's top at each FireRed water cell of the map (water_tops over the scenes its scenery.json entry names, after the wet
    rules drew theirs) written in its height file as `water_top`: [[x, z, level]] by cell; none for a map whose files draw no water on its water
    cells. Run on every map of the folder (import_letsgo_field.water_pass), frozen or not. True when the height file changed."""
    hpath = os.path.join(out, mid + '_height.json')
    entry = json.load(open(os.path.join(out, MANIFEST), encoding='utf-8')).get(mid)
    if not isinstance(entry, dict) or not os.path.exists(hpath):
        return False
    heights = json.load(open(hpath, encoding='utf-8'))
    tops = water_tops([os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', [])], fm)
    rows = [[x, z, lv] for (x, z), lv in sorted(tops.items())]
    if heights.get('water_top') == (rows or None):
        return False
    if rows:
        heights['water_top'] = rows
    else:
        heights.pop('water_top', None)
    with open(hpath + '.part', 'w', encoding='utf-8') as f:
        json.dump(heights, f)
    os.replace(hpath + '.part', hpath)
    cells = sum(row.count('W') for row in fm['tiles'])
    log("%s: the water's top recorded on %d of its %d water cell(s) (BUG-6d255100)" % (mid, len(rows), cells))
    return True


FALL_FILE = '%s_fall.glb'


def write_fall(path, plans, rates, name):
    """`<map>_fall.glb` (CAVE-FALLS-STAIRS part F): the sheets of a cave's falls, one strip a column from the fall's north edge (the head) to its south edge
    (the foot), FALL_SHEET_OVER over the line, cut on the cell lines, in the water material `name` of the file `rates[name]` = (rate, src) was taken from; its
    picture runs down the fall (v along the slope, u across). `plans`: area_rules.cave_fall_plan. Returns the manifest info."""
    out = glb_merge.Out()
    rate, src = rates[name]
    j, b = glb_merge.read(src)
    mi = next(k for k, m in enumerate(j['materials']) if m.get('name') == name)
    material = _copy_material(out, j, b, mi)
    pos, uvs, nrm, idx = [], [], [], []
    for p in plans:
        n = math.hypot(p['south'] - p['north'], p['head'] - p['foot'])
        for x in sorted({c[0] for c in p['cells']}):
            base = len(pos)
            for xx, zz, yy, s in ((x - 0.5, p['north'], p['head'], 0.0), (x + 0.5, p['north'], p['head'], 0.0), (x + 0.5, p['south'], p['foot'], n), (x - 0.5, p['south'], p['foot'], n)):
                pos.append((xx, yy + area_rules.FALL_SHEET_OVER, zz))
                nrm.append((0.0, 1.0, 0.0))
                uvs.append((rate[0] * xx, rate[3] * s))
            idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    out.j['meshes'].append(dict(name='wet_fall', primitives=[dict(attributes=dict(POSITION=_acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=_acc(out, nrm, 'VEC3', 5126, 34962),
                                                                                  TEXCOORD_0=_acc(out, uvs, 'VEC2', 5126, 34962)),
                                                                 indices=_acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=material, mode=4)]))
    out.j['nodes'].append(dict(name='wet_fall', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    out.save(path)
    return dict(meshes=1, materials=len(out.j['materials']), images=len(out.j.get('images', [])), skipped=[])
