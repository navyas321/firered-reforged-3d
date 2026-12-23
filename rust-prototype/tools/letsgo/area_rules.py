"""The rules that lay one map's Let's Go models on FireRed's grid (design SCENERY-fitted-ten-areas SF-3 to SF-10), for
import_letsgo_field.py and scenery_proof.py. Nothing here names an area: every number is measured from the files.

- model_parts(): every connected part of a model with its own triangles, materials, kind and box (in tiles).
- seams(): where each model of a map stops (SF-3: the middle of the overlap of two bands).
- cull(): the things standing on a cell one walks on, taken away (SF-5), and the things with no FireRed place.
- covered_ground(): the boxes of the things SF-5 took away that lay over the ground (a flower bed): what Let's Go paints under them (SF-5b).
- grass_drop / water_keep: Let's Go encounter grass only on FireRed's tall grass (SF-8); water only on FireRed's water
  cells (SF-9).
- fill(): what each blocking cell left uncovered is filled with (SF-6).
- placed_cells(): the walkable cells a building placed on its entry would stand on (SF-4a).
"""
import contextlib
import collections
import math
import operator
from fractions import Fraction
import re

import scenery_kinds
import world_fit

TREE_REACH = 0.6   # parts of one tree lie within 60 units of each other (terrain.tree_filter's trunk rule)
BOULDER = 2.5      # a rock part no wider than this (cells) is a thing of its own (SF-6's "its rock")
MOUND_HIGH = 0.75      # BUG-b63569f9 (D-1174, M-3): a bare stone cell's rock stands this high over the ground: three steps (world_fit.HIGH), half head height
MOUND_STRETCH = 3.0    # ... by stretching Let's Go's one low rock upward about its foot, at most this much (a piece that would need more is passed over)
MOUND_CHOICES = 4      # D-1282: how many rocks that differ from the neighbours' a mound chooses among (the nearest ones that fit)
MOUND_UP = (1.0, 1.1, 1.2, 1.3)      # D-1282: the heights a mound may take over MOUND_HIGH's (up only: it still covers its cell), chosen by the cell


def cell_hash(x, z):
    """A number fixed by the cell alone (the importer is run again and gives the same mounds); (0, 0) is 0."""
    return ((x * 73856093) ^ (z * 19349663)) & 0x7fffffff
ROCK_WHOLE = 0.9   # R24: Routes 24 and 25 stand a rock fill only from rock pieces at least this wide (cells): a pebble on every cell of a rock mass left it bare


MB_CYCLING_ROAD_WATER = 0x1B


def cycling_water(fm):
    """route17-canals (BUG-18d92d0a): the water under the Cycling Road: open cells of this behaviour, which FireRed draws as water and RED surfs."""
    behaviours, w = fm.get('behaviors') or [], len(fm['tiles'][0])
    return {(i % w, i // w) for i, b in enumerate(behaviours) if b == MB_CYCLING_ROAD_WATER}


def roofed_water(fm):
    """BUG-1aadb31e (Vermilion (11..15,14)): the cells under a roof that stands out over the water: passable cells at the water's own elevation (1, behaviour 0) with no
    way to them from land. FireRed draws water under the roof; a walk deck laid on them stood apart in the sea."""
    cells, behaviours, tiles = fm.get('cells') or [], fm.get('behaviors') or [], fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    if len(cells) != w * h or len(behaviours) != w * h:
        return set()
    low = {(x, z) for z in range(h) for x in range(w) if tiles[z][x] == '.' and cells[z * w + x] >> 12 == 1 and behaviours[z * w + x] == 0}
    out, seen = set(), set()
    for start in low:
        if start in seen:
            continue
        run, land = [start], False
        seen.add(start)
        for x, z in run:
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in low:
                    if n not in seen:
                        seen.add(n)
                        run.append(n)
                elif 0 <= n[0] < w and 0 <= n[1] < h and tiles[n[1]][n[0]] not in 'WX':
                    land = True
        if not land:
            out.update(run)
    return out


def walkable(fm, x, z):
    """A cell one can walk on (WR-4): inside the map, neither blocking nor water. A cell beyond the map's border counts when `fm['beyond']` (beyond_walked)
    names it: a neighbour's walked cell, in this map's frame (a map's trees and fences are measured against it; nothing else sets 'beyond')."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if 0 <= x < w and 0 <= z < h:
        return fm['tiles'][z][x] not in 'XW'
    return (x, z) in fm.get('beyond', ())


def sign_cells(fm):
    """The cells FireRed has a sign on (its sign events). Each takes no tree of the model and no fill, as a walked cell takes none (R4)."""
    return {tuple(s['at']) for s in fm.get('signs', ()) if s.get('at')}


def signs_kept(fm):
    """`fm` as a tree is measured against it: each sign's cell open as a walked one is, so no tree stands on a sign or hangs low over it."""
    at = [(x, z) for x, z in sign_cells(fm) if 0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][0])]
    if not at:
        return fm
    tiles = [list(row) for row in fm['tiles']]
    for x, z in at:
        tiles[z][x] = '.'
    return dict(fm, tiles=[''.join(row) for row in tiles])


BEYOND_DEPTH = 8    # cells: how far past a map's border a neighbour's walked cells are kept (a crown reaches a few cells)


def beyond_walked(fm, maps, depth=BEYOND_DEPTH):
    """neighbour-crowns: the cells a map's FireRed neighbours let one walk on (neither blocking nor water) that lie outside this map, up to `depth` cells past
    its border, put in this map's frame by each connection's offset (a neighbour's cell (xb, zb): down (xb + offset, h + zb), up (xb + offset, zb - hb), left
    (xb - wb, zb + offset), right (w + xb, zb + offset)). From FireRed's tiles alone (world.json): no made file of the neighbour is read, whether it is made
    before this map or after it (R1). A frozenset of (x, z)."""
    return frozenset(beyond_cells(fm, maps, depth))


def beyond_cells(fm, maps, depth=BEYOND_DEPTH):
    """The cells of beyond_walked with whose they are: {(x, z) in this map's frame: (the neighbour, its own x, its own z)}."""
    wa, ha = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for c in fm.get('connections', ()):
        nb = maps.get(c['map'])
        if not nb:
            continue
        tiles = nb['tiles']
        wb, hb, off = len(tiles[0]), len(tiles), c['offset']
        for zb in range(hb):
            for xb in range(wb):
                if tiles[zb][xb] in 'XW':
                    continue
                x, z = {'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c['direction']]
                if (0 <= x < wa and 0 <= z < ha) or not (-depth <= x < wa + depth and -depth <= z < ha + depth):
                    continue
                out.setdefault((x, z), (nb, xb, zb))
    return out


def with_beyond(fm, maps):
    """`fm` with the neighbours' walked cells past its border (beyond_walked): what a map's trees and fences are measured against."""
    return dict(fm, beyond=beyond_walked(fm, maps))


SEA_NEAR = 4      # cells: on a map that has sea water, a group of water this near the sea (Chebyshev) is sea: Route 12's groups under its pier stand 3 from it, Route 6's pond 12


def pond_groups(fm, sea=()):
    """Rule P (vp-pond-level): the groups (four-neighbour) of FireRed's water cells of `fm` that are a lake or a pond, the shore they stand under being a walked
    dry cell (neither blocked, water nor ledge) beside them. `sea`: the water cells that are the one sea (import_letsgo_field.border_sea_cells). On a map with
    no sea water every group is a pond. On a map that has sea water the gate is per group: a group that holds a sea cell, touches the map's edge or lies within
    SEA_NEAR cells of the sea is sea (Route 12's groups are one water with the sea, split by the pier's walked cells, which no tile or behaviour tells from
    land: the importer has no other mark of them), any other closed group is a pond (Route 6's). From FireRed's tiles alone."""
    tiles = fm['tiles']
    h, w = len(tiles), len(tiles[0])
    sea = set(sea)
    rest = set(cells_of(fm, 'W'))
    out = []
    while rest:
        group = {rest.pop()}
        todo = list(group)
        while todo:
            x, z = todo.pop()
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in rest:
                    rest.discard(n)
                    group.add(n)
                    todo.append(n)
        if sea and (group & sea or any(x in (0, w - 1) or z in (0, h - 1) for x, z in group)
                    or any(max(abs(x - a), abs(z - b)) <= SEA_NEAR for x, z in group for a, b in sea)):
            continue
        if any(0 <= x + dx < w and 0 <= z + dz < h and walkable(fm, x + dx, z + dz) and tiles[z + dz][x + dx] not in 'WL'
               for x, z in group for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            out.append(group)
    return out


def reached(fm, maps=None):
    """VP-GROUND-DESIGN rule F, question 3 (owner D-1287): the cells a walk can reach, the cells of a stretch of cells that are not blocked (water and ledge
    cells are open: one swims, one jumps) that holds a warp, or a border cell where the map `fm` meets another map whose cell across the border is not blocked
    either (the connection's offset says which; `maps` is every map by id). A cell shut in by blocked cells with no way in (Route 22's north-east corner,
    under Let's Go's hill) is no walked cell for the ground rules. A map none of whose ways in is known (no warp, no border cell leading on) has every
    open cell reached."""
    tiles = fm['tiles']
    h, w = len(tiles), len(tiles[0])
    seeds = {tuple(wp['at']) for wp in fm.get('warps') or [] if wp.get('at')}
    for c in fm.get('connections') or []:
        n = (maps or {}).get(c.get('map'))
        if n is None:
            continue
        nh, nw, off, d = len(n['tiles']), len(n['tiles'][0]), c.get('offset', 0), c['direction']
        if d in ('left', 'right'):
            for z in range(h):
                zn = z - off
                if 0 <= zn < nh and n['tiles'][zn][nw - 1 if d == 'left' else 0] != 'X':
                    seeds.add((0 if d == 'left' else w - 1, z))
        elif d in ('up', 'down'):
            for x in range(w):
                xn = x - off
                if 0 <= xn < nw and n['tiles'][nh - 1 if d == 'up' else 0][xn] != 'X':
                    seeds.add((x, 0 if d == 'up' else h - 1))
    inside = lambda x, z: 0 <= x < w and 0 <= z < h      # noqa: E731
    open_ = {(x, z) for z in range(h) for x in range(w) if tiles[z][x] != 'X'}
    seeds = {s for s in seeds if inside(*s)}
    if not seeds:
        return open_
    front = [s for s in seeds if s in open_]
    # a warp's cell may itself be a wall tile (a door stands in the wall): the cells round it are where one steps from it
    front += [(s[0] + dx, s[1] + dz) for s in seeds if s not in open_ for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if (s[0] + dx, s[1] + dz) in open_]
    seen = set(front)
    while front:
        x, z = front.pop()
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + dx, z + dz)
            if n in open_ and n not in seen:
                seen.add(n)
                front.append(n)
    return seen


def unreached(fm, maps=None):
    """The cells that are not blocked and that no walk reaches (`reached`): the ground rules W, F and S-31 leave them as Let's Go has them."""
    tiles = fm['tiles']
    return {(x, z) for z, row in enumerate(tiles) for x, ch in enumerate(row) if ch != 'X'} - reached(fm, maps)


def closed_ledges(fm):
    """MC-2: the ledge cells ('L') that are no way down: groups of ledge cells side by side (a wall's top decoration) none of
    whose cells has a walkable cell that is not a ledge on its high or low side (the way it is jumped, `behaviors`). Such
    a cell is wall. A ledge with any open side is a ledge."""
    drops = {0x38: (1, 0), 0x39: (-1, 0), 0x3a: (0, -1), 0x3b: (0, 1)}      # world_fill.rs ledge_drop
    w = len(fm['tiles'][0])
    cells = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'L'}
    out = set()
    for group in patches(cells):
        open_ = False
        for x, z in group:
            d = drops.get(fm['behaviors'][z * w + x])
            sides = [(x - d[0], z - d[1]), (x + d[0], z + d[1])] if d else [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
            if any(c not in cells and walkable(fm, *c) for c in sides):
                open_ = True
                break
        if not open_:
            out |= group
    return out


def with_closed_ledges_as_wall(fm):
    """MC-2: the map as a cave sees it: its closed ledge cells are blocked. (A new map dict; `fm` is not changed.)"""
    closed = closed_ledges(fm)
    if not closed:
        return fm, set()
    tiles = [''.join('X' if (x, z) in closed else ch for x, ch in enumerate(row)) for z, row in enumerate(fm['tiles'])]
    return dict(fm, tiles=tiles), closed


MB_LADDER = 0x61     # pokefirered include/constants/metatile_behaviors.h:73


def is_ladder_cell(fm, x, z):
    """MC-3: whether FireRed's cell (x, z) of the map `fm` is a ladder (MB_LADDER): the warp on it is climbed, whatever map it leads to."""
    return fm['behaviors'][z * len(fm['tiles'][0]) + x] == MB_LADDER


def hole_anchors(holes, res):
    """G4 (the owner: Mt. Moon's ladder sits off the hole): the places of the openings Let's Go's own ground has, one per connected run of hole samples
    (`holes`: [row][column] of booleans, `res` samples to a tile): the middle of the run, in tiles (a sample (i, j) covers x from i / res - 0.5)."""
    seen, out = set(), []
    for j, row in enumerate(holes):
        for i, v in enumerate(row):
            if not v or (i, j) in seen:
                continue
            run, todo = [], [(i, j)]
            seen.add((i, j))
            while todo:
                a, b = todo.pop()
                run.append((a, b))
                for na, nb in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if 0 <= nb < len(holes) and 0 <= na < len(holes[nb]) and holes[nb][na] and (na, nb) not in seen:
                        seen.add((na, nb))
                        todo.append((na, nb))
            out.append((sum((a + 0.5) / res - 0.5 for a, _ in run) / len(run), sum((b + 0.5) / res - 0.5 for _, b in run) / len(run), len(run)))
    return out


def hole_sample_runs(holes, res):
    """The openings Let's Go's own ground has: one set of samples (i, j) per connected run of hole samples (`holes`: [row][column] of booleans, `res`
    samples to a tile), in scan order."""
    seen, out = set(), []
    for j, row in enumerate(holes):
        for i, v in enumerate(row):
            if not v or (i, j) in seen:
                continue
            run, todo = set(), [(i, j)]
            seen.add((i, j))
            while todo:
                a, b = todo.pop()
                run.add((a, b))
                for na, nb in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if 0 <= nb < len(holes) and 0 <= na < len(holes[nb]) and holes[nb][na] and (na, nb) not in seen:
                        seen.add((na, nb))
                        todo.append((na, nb))
            out.append(run)
    return out


def hole_runs(holes, res):
    """The openings as sets of FireRed cells (x, z): hole_sample_runs, each sample in the cell it lies in."""
    return [{(i // res, j // res) for i, j in run} for run in hole_sample_runs(holes, res)]


def opening_candidates(foot, runs, res):
    """G4: the runs of samples (hole_sample_runs) that hold a sample in the cell of a ladder at `foot` or in one of the eight round it: the openings the
    ladder could be set in. The one fact every G4 rule reads."""
    c = cell_of(*foot)
    near = {(c[0] + a, c[1] + b) for a in (-1, 0, 1) for b in (-1, 0, 1)}
    return [r for r in runs if any((i // res, j // res) in near for i, j in r)]


def opening_samples(foot, runs, res):
    """G4: the opening a ladder at `foot` is set in: the one run of `opening_candidates`; None when there is none (a way up, no opening under it) or
    when there are two or more (not pairable: no pick by distance is made, the caller says so)."""
    found = opening_candidates(foot, runs, res)
    return found[0] if len(found) == 1 else None


def sample_centre(i, j, res):
    """The tile coordinates of sample (i, j)'s middle (a sample covers `1 / res` tiles square round it)."""
    return (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5


def exact_centre(i, j, res):
    """`sample_centre` as exact fractions: the opening's shape and the samples it holds are decided on these, so no rounding of a float sum
    can put a sample's middle on the wrong side of an edge."""
    return Fraction(2 * i + 1, 2 * res) - Fraction(1, 2), Fraction(2 * j + 1, 2 * res) - Fraction(1, 2)


def shifted_squares(run, res, dx, dz):
    """The shape of an opening moved by (dx, dz) tiles (the floats' own exact values): one square (x0, x1, z0, z1), in tile coordinates, as exact
    fractions, for each sample of `run`. A sample's edges are the same fractions wherever they are named, so two squares of the shape share
    an edge exactly."""
    half, mx, mz = Fraction(1, 2 * res), Fraction(dx), Fraction(dz)
    out = []
    for i, j in sorted(run):
        x, z = exact_centre(i, j, res)
        out.append((x + mx - half, x + mx + half, z + mz - half, z + mz + half))
    return out


def samples_inside(squares, res, width, height):
    """The samples (i, j) of a `width` x `height` tile map whose middle lies inside the shape of `squares` (half open: x0 <= x < x1, z0 <= z < z1):
    the hole samples an opening cut as exactly that shape leaves, whatever fraction of a sample it was moved by. Exact (fractions)."""
    out = set()
    for x0, x1, z0, z1 in squares:
        i0, i1 = max(0, math.floor((x0 + Fraction(1, 2)) * res - Fraction(1, 2))), min(width * res - 1, math.ceil((x1 + Fraction(1, 2)) * res - Fraction(1, 2)))
        j0, j1 = max(0, math.floor((z0 + Fraction(1, 2)) * res - Fraction(1, 2))), min(height * res - 1, math.ceil((z1 + Fraction(1, 2)) * res - Fraction(1, 2)))
        for j in range(j0, j1 + 1):
            for i in range(i0, i1 + 1):
                cx, cz = exact_centre(i, j, res)
                if x0 <= cx < x1 and z0 <= cz < z1:
                    out.add((i, j))
    return out


def left_its_opening(run, warp_cell, res):
    """G4 under D-890: whether a ladder moved onto `warp_cell` has left the opening it was set in (True), or stands in it still (False; a ladder set in
    no opening has not left one). `run` is the ladder's opening (`opening_samples`, one run of hole samples at `res` per tile), or None: the one fact
    both this and the move of the opening read."""
    return run is not None and tuple(warp_cell) not in {(i // res, j // res) for i, j in run}


class LadderOpeningError(Exception):
    pass


class LadderPairingError(Exception):
    pass


def check_left_openings(floor, lefts, listed):
    """G4 under D-890: the ladders of `floor` that left their opening (`lefts`: dicts floor, warp, way, moved) must be exactly the ones `listed`
    (cave_ladders_left.json: {"checked": bool, "left": [{floor, warp, way, moved}]}) holds for that floor; a ladder in an opening that is not listed, or a
    listed one that stayed, stops the import by name. Skipped while the list is not `checked` (the list is then still being made: the import's log line 'G4 n of m ladder(s) set in an opening before; k without one after' says how many left)."""
    if not listed.get('checked'):
        return
    want = sorted((tuple(r['warp']), r['way'], r['moved']) for r in listed['left'] if r['floor'] == floor)
    got = sorted((tuple(r['warp']), r['way'], r['moved']) for r in lefts)
    if want != got:
        whys = '; '.join('%s: %s' % (list(r['warp']), r['why']) for r in lefts if r.get('why'))
        raise LadderOpeningError('G4: %s: the ladders that left their opening are %s, the list holds %s%s' % (floor, got, want, (' (why: ' + whys + ')') if whys else ''))


def ladder_moves(ladders, warps, log):
    """MC-3 under D-899: each FireRed ladder warp (`warps`: [(cell, destination map)], the ones to another floor of the same cave) is paired with the one
    Let's Go ladder (a thing: `centre` is its foot in tiles) on or within one cell of the warp's cell (the cell its foot stands in, `cell_of`; one cell is
    one step in each direction, corners too). No nearest-wins score: a warp with no ladder within one cell, or with two, is NOT pairable: it is logged (`log(line)`) and skipped (D-899 (a)); a ladder that is the only one within one cell of two
    warps cannot stand on both and D-899 does not say which: the import stops by name (LadderPairingError). A ladder
    taken for no warp is taken away by the caller. A ladder stands ON its warp's cell (D-890: a ladder and its opening are one thing, both go to the warp
    cell). Returns ({ladder index: (warp cell, (dx, dz) the move that puts its foot on the cell)}, [warps not paired])."""
    feet = [cell_of(t['centre'][0], t['centre'][1]) for t in ladders]
    near = [[i for i, f in enumerate(feet) if max(abs(f[0] - c[0]), abs(f[1] - c[1])) <= 1] for c, _ in warps]
    claims = collections.Counter(i for ns in near for i in ns if len(ns) == 1)
    out, bare = {}, []
    for (c, to), ns in zip(warps, near):
        if len(ns) != 1:
            log("ladder pairing: warp %s to %s is not pairable: %d Let's Go ladders on or within one cell (D-899), skipped" % (list(c), to, len(ns)))
            bare.append(tuple(c))
        elif claims[ns[0]] > 1:
            raise LadderPairingError('ladder pairing: warp %s to %s: its one ladder %s is also the only ladder within one cell of %d warps; D-899 does not say which warp it stands on'
                                     % (list(c), to, list(feet[ns[0]]), claims[ns[0]]))
        else:
            i = ns[0]
            out[i] = (tuple(c), (c[0] - ladders[i]['centre'][0], c[1] - ladders[i]['centre'][1]))
    return out, bare


def cell_of(x, z):
    return int(math.floor(x + 0.5)), int(math.floor(z + 0.5))


WALL_SLIVER = 0.1      # cave-wall-foot: how far into a walked cell the middle of a wall's triangle may lie and the triangle still be the wall beside it


def wall_foot_beside(fm, corners):
    """cave-wall-foot (SF-10): whether a cave wall's triangle (`corners`: (x, z) in tiles) whose middle lies in a walked cell belongs to the wall beside it, not to
    the cell: its middle is within WALL_SLIVER of a side whose neighbour is not walked, and it reaches over that side. Judged by the middle alone, every other
    triangle of a wall's foot on a cell's edge went (Mt. Moon B2F: the middle 0.02 inside) and black teeth showed between the wall and the floor."""
    mx, mz = sum(p[0] for p in corners) / len(corners), sum(p[1] for p in corners) / len(corners)
    x, z = cell_of(mx, mz)
    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        if walkable(fm, x + dx, z + dz):
            continue
        if 0.5 - ((mx - x) * dx + (mz - z) * dz) < WALL_SLIVER and max((p[0] - x) * dx + (p[1] - z) * dz for p in corners) > 0.5:
            return True
    return False


def part_kind(p, cave):
    """What a part is: a door (by its node), else the most common standing kind of its triangles, else water, walk
    or ground."""
    if scenery_kinds.is_door_node(p['path']):
        return 'door'
    if scenery_kinds.is_fence_node(p['path']):
        return 'fence'      # pewter-own-fence: Pewter's fence wears a house material under `fence_all`
    # (each material is asked once, with how many triangles wear it, in the order the part's triangles first meet them: a part is a few materials over
    # many triangles, and the kind counts below are made by the same adds in the same order as one add for each triangle)
    names = collections.Counter(map(operator.itemgetter(0), p['tris']))
    if p['tris'] and all(scenery_kinds.is_statue_stone(p['path'], n) for n in names):
        return 'prop'        # 0.17.1: Route 23's stone statues (the paving's own material under a statue node)
    if cave and scenery_kinds.is_sign_node(p['path']) and not all(scenery_kinds.is_building_sign(n) for n in names):
        return 'sign'        # MC-4: a cave's sign glass (a `bldg_*` material) is the sign's; outdoors as released (MC-8); CE-6: not a building's own big sign
    count = {}
    for name, n_tris in names.items():
        k = scenery_kinds.kind(name, cave)
        if k == 'rock' and cave:
            k = 'wall'
        count[k] = count.get(k, 0) + n_tris
    if count.get('bridge') and count['bridge'] * 2 >= len(p['tris']):
        return 'bridge'      # CE-3: a bridge (deck, rails, pillars) is never taken away and is no ground, no thing that stands
    standing = {k: n for k, n in count.items() if k in scenery_kinds.STANDING or k == 'wall'}
    if standing:
        return max(standing, key=standing.get)
    if count.get('ladder'):
        return 'ladder'      # MC-3
    if re.search(r'_gate\d+_group', p.get('path') or ''):
        return 'building'      # S-19: a gate's roof is drawn with a light-table material (a 'walk' one): it is still the gate's
    for k in ('water', 'walk'):
        if k in count:
            return k
    return 'rock' if count.get('rock', 0) > count.get('ground', 0) + count.get('paving', 0) else 'ground'


FILL_ABOVE = world_fit.HIGH   # SF-5c: tiles; a prop's fill (a planter's soil) lies at least this far over the bottom of the props round it


def object_of(path):
    """SF-5c: the object a node hangs from: the node after the model's objects node (`*_obj`), e.g. Vermilion's planter
    `town006_00_obj/plant006_00`; None for a node of the model's terrain."""
    segs = (path or '').split('/')
    for k, s in enumerate(segs[:-1]):
        if s.endswith('_obj'):
            return segs[k + 1]
    return None


def prop_fills(parts):
    """SF-5c (BUG-b331d1d2): the keys of the parts of ground that are a prop's own fill (a planter's soil): a part of kind ground that hangs
    from the same object (object_of) as a prop part, lies inside that prop's plan box and between its bottom and its top, and stands at least
    FILL_ABOVE over the bottom of the object's props round it (it is in the prop, not the floor under it). Such a part is the prop's: model_parts
    gives it the prop's kind, so it stands, goes (SF-5) and stays with its prop, and terrain.heightmap never reads it as ground. Vermilion's planter
    in front of its house (town006_00 `plant006_00`: a box of `plant01_area02` round a sheet of `soil05_com_soil01_com`, a material the kinds table
    calls ground) stood on FireRed's walkable cell (13, 18): SF-5 took the box away and left the soil, and the height map read its top, a third of
    a tile over the paving, as the ground there; R2 (the ground meets the placed Fan Club) set it down, the samples it set down and one round them
    were taken from Let's Go's ground and left to the game, and on the Fan Club's front row (13 and 14, 17), which R2's quads do not cover, the
    game drew its kit grass: a flat green patch at the doorstep."""
    by_obj = {}
    for p in parts:
        o = object_of(p.get('path'))
        if o is not None and p['kind'] in ('ground', 'prop'):
            by_obj.setdefault(o, []).append(p)
    out = set()
    for ps in by_obj.values():
        props = [p for p in ps if p['kind'] == 'prop']
        for g in ps:
            if g['kind'] != 'ground':
                continue
            x0, x1, z0, z1 = g['bbox']
            low, top = g['low'], top_of(g)
            holds = [p for p in props if p['bbox'][0] <= x0 and x1 <= p['bbox'][1] and p['bbox'][2] <= z0 and z1 <= p['bbox'][3]
                     and p['low'] <= low and top <= top_of(p)]
            if not holds:
                continue
            bottom = min(p['low'] for p in props if p['bbox'][0] <= x1 and x0 <= p['bbox'][1] and p['bbox'][2] <= z1 and z0 <= p['bbox'][3])
            if low - bottom >= FILL_ABOVE:
                out.add(g['key'])
    return out


def notice_boards(parts):
    """BL-3264: the parts of Let's Go's notice board (a node `signboard_keiziban`). Of it only the glass pane reached the
    game's files and hung in the air beside FireRed's sign: none of it is drawn, and the game stands its signpost on
    FireRed's sign cell."""
    return {p['key'] for p in parts if any(s.startswith('signboard_keiziban') for s in (p.get('path') or '').split('/'))}


def model_parts(m, root, cave, decode, placed=None, tree_of=None, groups=None):
    """Every connected part (as gf2glb.convert names them: group, lowest vertex) with its triangles in tiles (of the groups `groups`
    names, every group when None). `placed`: a world_fit.Placed of the model at `root`, whose vertices are used (and shared) instead of decoding each mesh here.
    With `tree_of(m, mesh, mesh index)` ({vertex: its tree}, gf2glb.tree_ids), a part of a batched tree mesh carries
    `tree` = (group, its tree): `things` takes a tree whole. A part that holds two trees' vertices stops with TreeCrownError."""
    tx, tz, s = root
    out = []
    for gi, grp in enumerate(m['groups']):
        if groups is not None and gi not in groups:
            continue
        mesh = m['meshes'][grp['mesh']]
        if placed is not None:
            n, pos = placed(grp['mesh'])
        else:
            n, cols = decode(mesh)
            pos = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]]
        path = world_fit.bone_path(m, grp['bone'])
        comps = world_fit._components(n, [p['faces'] for p in mesh['polys']])
        owner = {}
        for k, c in enumerate(comps):
            for v in c:
                owner[v] = k
        per = [dict(group=gi, first=min(c), path=path, tris=[]) for c in comps]
        tm = tree_of(m, mesh, grp['mesh']) if tree_of is not None else {}
        if tm:
            for c, p in zip(comps, per):
                ids = {tm[v] for v in c if v in tm}
                if len(ids) > 1:
                    import tree_crowns
                    raise tree_crowns.TreeCrownError(f'TreeCrownPartOfTwo(group {gi}, part {min(c)}): one part holds the vertices of the trees '
                                                     f'at trunk vertices {sorted(ids)}')
                if ids:
                    p['tree'] = (gi, ids.pop())
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                per[owner[f[t]]]['tris'].append((name, (pos[f[t]], pos[f[t + 1]], pos[f[t + 2]])))
        for p in per:
            if not p['tris']:
                continue
            xs = [v[0] for _, tri in p['tris'] for v in tri]
            zs = [v[2] for _, tri in p['tris'] for v in tri]
            p['bbox'] = (min(xs), max(xs), min(zs), max(zs))
            p['centre'] = ((p['bbox'][0] + p['bbox'][1]) / 2, (p['bbox'][2] + p['bbox'][3]) / 2)
            p['low'] = min(v[1] for _, tri in p['tris'] for v in tri)
            p['key'] = (gi, p['first'])
            p['kind'] = part_kind(p, cave)
            out.append(p)
    if not cave:
        # SF-5c: a planter's soil is the planter's (prop_fills): it stands, goes and stays with its box
        fills = prop_fills(out)
        for p in out:
            if p['key'] in fills:
                p['kind'] = 'prop'
                p['fill'] = True
        mark_raised(out)
    return out


RAISED_MIN = 0.2      # raised strip (BUG-65bc14c9): tiles; a strip of ground stands at least this far over the ground round it ...
RAISED_MAX = 0.5      # ... and at most this far (a step of a stair or a plinth is higher, a paving seam lower)
RAISED_PLAN = 3.0     # square tiles; a strip's plan box is no larger (a terrace or a plinth is)
RAISED_RING = 0.5     # tiles; the ground round a strip is read this far outside its plan box
RAISED_WIDTH = 0.5    # tiles; both sides of its plan box at least this: Indigo Plateau's stair treads (2.44 x 0.2) and kerb slivers are steps and edges
RAISED_LAWN = 'grass01_com'  # the lawn cards' material names begin so (grass01_com_plane02, grass01_com_001, grass01_com_soil01_com)


def raised_strips(parts):
    """BUG-65bc14c9 (D-375, SF-5): the keys of the parts of ground that are a raised strip: a part of kind ground whose vertices are all at one height
    (SHEET_FLAT), over no more than RAISED_PLAN square tiles, standing RAISED_MIN to RAISED_MAX over the ground round it (the triangles of the other parts of
    ground and paving within RAISED_RING of its plan box, their median height). Lavender Town's kerb strip: a green strip with a white edge 0.33 over the
    road beside the south houses, which the height map read as ground and one walked on. It is a thing standing on the ground, not ground."""
    out = set()
    others = [p for p in parts if p['kind'] in ('ground', 'paving')]
    for p in parts:
        if p['kind'] != 'ground':
            continue
        x0, x1, z0, z1 = p['bbox']
        if min(x1 - x0, z1 - z0) < RAISED_WIDTH:
            continue
        if any((n or '').startswith(RAISED_LAWN) for n, _ in p['tris']):
            continue  # the model's own lawn cards (Cerulean, Vermilion, Route 11, Viridian): a look question for the owner, not this rule
        ys = [v[1] for _, tri in p['tris'] for v in tri]
        if max(ys) - min(ys) > SHEET_FLAT or (x1 - x0) * (z1 - z0) > RAISED_PLAN:
            continue
        near = []
        for q in others:
            if q is p:
                continue
            qx0, qx1, qz0, qz1 = q['bbox']
            if qx1 < x0 - RAISED_RING or qx0 > x1 + RAISED_RING or qz1 < z0 - RAISED_RING or qz0 > z1 + RAISED_RING:
                continue
            c = _tri_centres(q['tris'])
            if c is not None:
                # (the centre of every triangle of the part made once, then picked by the box in arrays: the same floats as the loop below makes, and `near` is only sorted and read at its middle)
                inside = (c[0] >= x0 - RAISED_RING) & (c[0] <= x1 + RAISED_RING) & (c[1] >= z0 - RAISED_RING) & (c[1] <= z1 + RAISED_RING)
                near.extend(c[2][inside].tolist())
                continue
            for _, tri in q['tris']:
                cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
                if x0 - RAISED_RING <= cx <= x1 + RAISED_RING and z0 - RAISED_RING <= cz <= z1 + RAISED_RING:
                    near.append(sum(v[1] for v in tri) / 3)
        if not near:
            continue
        near.sort()
        if RAISED_MIN <= min(ys) - near[len(near) // 2] <= RAISED_MAX:
            out.add(p['key'])
    return out


def mark_raised(parts):
    """The raised strips of `parts` (raised_strips) are given the prop's kind: they stand, go with SF-5 where one walks, and the height map never reads them."""
    keys = raised_strips(parts)
    for p in parts:
        if p['key'] in keys:
            p['kind'] = 'prop'
            p['raised'] = True
    return parts


def seams(band, w, h):
    """The lines a model's drawing stops at, inside its map (SF-3): {'left'|'right'|'up'|'down': coordinate in tiles}.
    A band edge at the map's own edge is no seam (the model's backdrop goes on beyond it)."""
    x0, x1, z0, z1 = band
    out = {}
    if x0 > 0:
        out['left'] = x0 - 0.5
    if x1 < w:
        out['right'] = x1 - 0.5
    if z0 > 0:
        out['up'] = z0 - 0.5
    if z1 < h:
        out['down'] = z1 - 0.5
    return out


def band_seams(bands, w, h):
    """Seams of each model of a map: where two bands overlap, the middle of the overlap (SF-3)."""
    out = []
    for k, b in enumerate(bands):
        s = seams(b, w, h)
        for j, o in enumerate(bands):
            if j == k:
                continue
            # The overlap along the split: this band's start inside the other's end, or the other way round.
            if 'left' in s and o[0] < b[0] < o[1]:
                s['left'] = (b[0] + o[1]) / 2 - 0.5
            if 'right' in s and o[0] < b[1] < o[1]:
                s['right'] = (o[0] + b[1]) / 2 - 0.5
            if 'up' in s and o[2] < b[2] < o[3]:
                s['up'] = (b[2] + o[3]) / 2 - 0.5
            if 'down' in s and o[2] < b[3] < o[3]:
                s['down'] = (o[2] + b[3]) / 2 - 0.5
        out.append(s)
    return out


def beyond(seam, x, z):
    """Whether a point (tiles) lies past a model's seams (drawn by the model on the other side)."""
    return (('left' in seam and x < seam['left']) or ('right' in seam and x > seam['right']) or
            ('up' in seam and z < seam['up']) or ('down' in seam and z > seam['down']))


def standing_samples(p, ground, dy=0.0):
    """The 4 x 4-per-cell samples where a part stands (SF-5a): its geometry between HIGH and head height (HEAD) above
    the ground; a crown above head height stands on nothing."""
    many = getattr(ground, 'many', None)
    if many is not None and len(p['tris']) > 1:
        # import clock 1.3.1: on a ground that answers many places at once every triangle's ground is read in one go and the triangles that stand in the band are sampled together
        # (world_fit.low_samples_many: the same points as low_samples gives each one); the samples are a set, so the order does not matter
        import numpy as np
        T = np.array([tri for _, tri in p['tris']], dtype=float).reshape(-1, 3, 3)
        g = many((T[:, 0, 0] + T[:, 1, 0] + T[:, 2, 0]) / 3, (T[:, 0, 2] + T[:, 1, 2] + T[:, 2, 2]) / 3) - dy
        ys = T[:, :, 1] - g[:, None]
        band = np.nonzero(~((ys.max(axis=1) <= world_fit.HIGH) | (ys.min(axis=1) >= world_fit.WALK_TOP)))[0]
        if not len(band):
            return set()
        sx, sz = world_fit.low_samples_many(T[band], g[band])
        return set(zip(sx.tolist(), sz.tolist()))
    out = set()
    for _, tri in p['tris']:
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        g = ground(cx, cz)
        out |= world_fit.low_samples(tri, g - dy)
    return out


STACK_GAP = 0.05   # S-30: parts of one prop touch: no more than this (tiles) between one's top and the next's bottom


def top_of(p):
    return max(v[1] for _, tri in p['tris'] for v in tri)


def stacked(props):
    """S-30: a prop (a lamp post) is made of parts one above the other (base, pole, head). Parts whose boxes overlap on the
    ground and whose heights touch are ONE prop: it stands, goes or is checked as a whole, by its lowest part. Judged one
    part at a time a lamp whose pole stood on a path was taken away and its head, whose middle fell in the next cell, hung in
    the air (Viridian City)."""
    n = len(props)
    parent = list(range(n))
    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    tops = [top_of(p) for p in props]
    for i in range(n):
        for j in range(i + 1, n):
            a, b = props[i]['bbox'], props[j]['bbox']
            if a[0] <= b[1] and b[0] <= a[1] and a[2] <= b[3] and b[2] <= a[3]                     and props[i]['low'] <= tops[j] + STACK_GAP and props[j]['low'] <= tops[i] + STACK_GAP:
                parent[find(j)] = find(i)
    groups = {}
    for i in range(n):
        groups.setdefault(find(i), []).append(props[i])
    return list(groups.values())


TRUNK_REACH = 2.0  # a tree's crown parts lie within 200 units of its trunk (terrain.tree_filter)


def border_is_water(fm, maps):
    """world_fill.rs border_is_water: all four blocks of the map's border are water, so what the game lays past its edges is sea. A block is water when every cell that
    shows it, on this map (else on the other maps of the same primary tileset), is a water cell."""
    border = fm.get('border') or []
    if len(border) != 4:
        return False

    def judge(m, block):
        seen = {ch == 'W' for c, ch in zip(m.get('cells') or [], ''.join(m['tiles'])) if c & 0x3ff == block}
        return (seen == {True}) if seen else None

    for block in (b & 0x3ff for b in border):
        own = judge(fm, block)
        if own is None and block < 0x280:      # (the numbers below 0x280 are shared by the primary tileset's maps)
            others = [j for m in maps.values() if not m.get('indoor') and (m.get('tilesets') or [None])[0] == fm['tilesets'][0] for j in [judge(m, block)] if j is not None]
            own = bool(others) and all(others)
        if not own:
            return False
    return True


def sea_apron_sides(fm, maps):
    """The sides the import carries its own sea on past (the apron): the map's open sea sides, and none where the border is water (the game lays the sea there)."""
    return [] if border_is_water(fm, maps) else open_sea_sides(fm)


def open_sea_sides(fm):
    """route20-horizon-wedges (BUG-18d92d0a, BUG-bb4a0f42): the sides of a map the sea goes on past, FireRed's names (up = -z): a side that meets no connected map and whose
    edge row (or column) is half water or more (a canyon's one pool is not a sea: the half rule of import_letsgo_field.sea_beyond_edge). The donor's sea sheet is a rectangle
    that ends inside the picture; on these sides wet_rules.write_sea_apron carries it on to the horizon, as it does for the harbours."""
    tiles = fm['tiles']
    h, w = len(tiles), len(tiles[0])
    joined = {c['direction'] for c in fm.get('connections') or ()}
    edges = {'up': tiles[0], 'down': tiles[h - 1], 'left': [tiles[z][0] for z in range(h)], 'right': [tiles[z][w - 1] for z in range(h)]}
    return [d for d in ('up', 'down', 'left', 'right') if d not in joined and 2 * sum(1 for c in edges[d] if c == 'W') >= len(edges[d])]


def open_edge_water(fm, sides):
    """The water cells (x, z) on the edge row or column of each of `sides` (`open_sea_sides`)."""
    tiles = fm['tiles']
    h, w = len(tiles), len(tiles[0])
    on = {'up': lambda x, z: z == 0, 'down': lambda x, z: z == h - 1, 'left': lambda x, z: x == 0, 'right': lambda x, z: x == w - 1}
    return sorted((x, z) for z in range(h) for x in range(w) if tiles[z][x] == 'W' and any(on[d](x, z) for d in sides))


def water_twin(seen, who, corners, height):
    """route20-horizon-wedges (BUG-18d92d0a item 3, two sheets of one file): whether a water triangle (its three corners (x, z) and its height, world units)
    was already kept by another model of the map. Route 20's two area models (route20_4 and route20_5) each carry the donor's whole sea, the same
    sheets at the same places, so every sheet was drawn twice, lying on itself. `seen` is {key: model}, filled here: the first model to keep a sheet owns it,
    the same model meeting it again (one sheet cut in two draws) is no twin."""
    key = (tuple(sorted((round(x, 2), round(z, 2)) for x, z in corners)), round(height, 2))
    return seen.setdefault(key, who) != who


def seam_cuts(kind, beyond_seam):
    """CE-10: whether a triangle past the seam between two models of one frame is left to the other model: a bridge's piece never is
    (Let's Go's Nugget Bridge is two models' pieces that join at 31.25, the seam between their bands is at 30: the deck had a gap)."""
    return bool(beyond_seam) and kind != 'bridge'


KEEP_BEYOND = ('ground', 'water', 'bridge', 'rock')     # what a map still draws of a carried model past its own cells


DECOR_MARGIN = 0.5      # a cell is under a part when the part's box covers at least this much of it (cells) on both axes


def footprint_cells(bbox, margin=DECOR_MARGIN):
    """The cells a box stands on: those it covers by at least `margin` of a cell on both axes (a cell centre is at its integer, so a cell spans x-0.5..x+0.5)."""
    x0, x1, z0, z1 = bbox
    out = []
    for cz in range(math.floor(z0 + 0.5), math.floor(z1 + 0.5) + 1):
        for cx in range(math.floor(x0 + 0.5), math.floor(x1 + 0.5) + 1):
            if min(x1, cx + 0.5) - max(x0, cx - 0.5) >= margin and min(z1, cz + 0.5) - max(z0, cz - 0.5) >= margin:
                out.append((cx, cz))
    return out


DECOR_LONG = 8.0      # OB-6: a cluster whose box is longer than this on a side (Route 23's colonnades, up to 10 x 27) is judged by the cells its standing triangles cover, not by its box: the box holds the path it lines


def decor_on(cave):
    """OB-6: the decor-house rule runs on every outdoor map (it was a list of the maps it was proven on: celadon, cerulean, saffron_connection). It already refuses every cell one walks on, an entry, water
    and a door, so a map with no such house changes in nothing."""
    return not cave


def decor_buildings(parts, fm, gone, placed, door_nodes, node_of, entry_cells, why=None):
    """BUG-c2364d7b (the node rule, 157c9778bd, stopped the Gym and the Center carrying the houses round them): the keys of the building parts that
    SF-4 left out ("no door found") and no placed building took, under a building node no door of the model hangs under (`door_nodes`; `node_of`
    reads a part's), that are Let's Go's own houses of FireRed's blocked cells. The parts are judged as the houses they make (building_clusters: boxes
    within a quarter tile), by the cluster's whole box, all or none (a wall is a slab thinner than half a cell, a roof a lid: only together do they
    stand on cells): every cell the box stands on is inside the map, is a blocking cell (`X`: a house over water does not stay) and is no entry.
    A building over a cell one walks on, at an entry, or in the water stays out as SF-4 says (the Fighting Dojo's walls over (38, 12))."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cand = []
    for p in parts:
        if p['kind'] != 'building' or p['key'] not in gone or p['key'] in placed:
            continue
        node = node_of(p)
        if node is None or node in door_nodes:
            if why is not None:
                why.append(('node', node, [round(c, 1) for c in p['bbox']]))
            continue
        cand.append(p)
    out = set()
    for cl in building_clusters(cand):
        box = (min(p['bbox'][0] for p in cl), max(p['bbox'][1] for p in cl), min(p['bbox'][2] for p in cl), max(p['bbox'][3] for p in cl))
        cells = footprint_cells(box)
        bad = [(x, z) for x, z in cells if not (0 <= x < w and 0 <= z < h and fm['tiles'][z][x] == 'X' and (x, z) not in entry_cells)]
        if cells and not bad:
            out |= {p['key'] for p in cl}
        elif why is not None:
            why.append(('cluster', len(cl), [round(c, 1) for c in box], len(cells), bad[:4]))
    return out


FOLLOW_TOUCH = 0.1 + 1e-6      # building_of's own gap: a house touches the building it follows when a part of each lies within this (model tiles)
DECOR_ENTRY_PAD = 0.5   # a part of a long decor cluster within this of an entry's cell (the cell's centre) is over it: the entry's stand-in takes its place
DECOR_DOOR_REACH = 0.6  # a door of the model within this of a cluster's box makes it an entry's house, not a decor house
SQUEEZES = tuple((axis, f) for axis in (0, 1) for f in (0.95, 0.9, 0.85))      # D-595's bound: one axis, at most 15%, x before z
# BUG-c2364d7b (owner-for decision, option A, 12-18): Celadon's Gym row is 4.4 deep and FireRed's blocked band behind the Gym 3 rows (27..29): after the 15% squeezes
# a map named here also tries 0.8 and 0.75, and a squeeze on an axis the house only overlaps the carrier on is also tried pinned at the other end (the south
# edge is the one that crosses the road row). Proven on the 1.1.0 files for Celadon only; Saffron Connection's decor clusters are not measured.
DEEP_SQUEEZES = tuple((axis, f) for axis in (0, 1) for f in (0.8, 0.75))
DECOR_DEEP_MAPS = ('celadon',)


def _box_gap(a, b):
    """The distance between two boxes (x0, x1, z0, z1): 0 when they touch or overlap."""
    return math.hypot(max(a[0] - b[1], b[0] - a[1], 0.0), max(a[2] - b[3], b[2] - a[3], 0.0))


def carried_box(box, carrier):
    """A box (x0, x1, z0, z1) of the model where a building placed as `carrier` ({src, dst, k, axis}) stands: the placement maps a model point to
    dst + k * axis * (point - src) on each axis (placed_cells)."""
    kx, kz = carrier['k'] * carrier['axis'][0], carrier['k'] * carrier['axis'][1]
    (sx, sz), (dx, dz) = carrier['src'], carrier['dst']
    return (dx + kx * (box[0] - sx), dx + kx * (box[1] - sx), dz + kz * (box[2] - sz), dz + kz * (box[3] - sz))


def _walls_box(cl, box):
    """The box of what a cluster stands on at walking height: its triangles that start below head height over the cluster's lowest point (an eave or a roof
    above it reaches over cells the walls do not stand on). The cluster's whole box when its parts carry no triangles."""
    ys = [v[1] for p in cl for _, tri in (p.get('tris') or ()) for v in tri]
    if not ys:
        return box
    limit = min(ys) + world_fit.WALK_TOP
    pts = [v for p in cl for _, tri in (p.get('tris') or ()) if min(v[1] for v in tri) <= limit for v in tri]
    if not pts:
        return box
    return (min(v[0] for v in pts), max(v[0] for v in pts), min(v[2] for v in pts), max(v[2] for v in pts))


def standing_cells(cl, box):
    """OB-6: the cells a long cluster of parts stands on, by the placement's own dense measure (`covered_cells`): every triangle of the cluster is sampled at
    `world_fit.SUB` per cell where it lies between HIGH and head height over the cluster's lowest point (`world_fit.low_samples`, the lattice is cut by the triangle's
    size, so a triangle many cells long reaches every cell it crosses), and a cell with half of its samples or more is stood on. A colonnade's box holds the path between its
    columns; its samples do not. The cluster's box cells (`footprint_cells`) when its parts carry no triangles."""
    tris = [tri for p in cl for _, tri in (p.get('tris') or ())]
    ys = [v[1] for tri in tris for v in tri]
    if not ys:
        return footprint_cells(box)
    low = min(ys)
    # every triangle's points in arrays at once (world_fit.low_samples_many: the same points as low_samples one by one; the triangles low_samples passes over are dropped here)
    import numpy as np
    arr = np.array([[tuple(float(x) for x in v) for v in tri] for tri in tris], dtype=float)
    keep = (arr[:, :, 1].max(axis=1) - low > world_fit.HIGH) & (arr[:, :, 1].min(axis=1) - low < world_fit.WALK_TOP)
    if not keep.any():
        return []
    sx, sz = world_fit.low_samples_many(arr[keep], np.full(int(keep.sum()), float(low)))
    if not len(sx):
        return []
    lo_x, lo_z = int(sx.min()), int(sz.min())
    width = int(sz.max()) - lo_z + 1
    count = {}
    for code in np.unique((sx - lo_x) * width + (sz - lo_z)).tolist():      # one entry per distinct sample, as the set was
        c = ((lo_x + code // width) // world_fit.SUB, (lo_z + code % width) // world_fit.SUB)
        count[c] = count.get(c, 0) + 1
    return sorted(c for c, n in count.items() if n >= world_fit.SUB ** 2 / 2)


def house_with_its_other_kinds(whole, present, decor, follow):
    """OB-7: the parts of other kinds under a building's node (its ivy, its steps) belong to it. When a house of `whole` (world_fit's gone_buildings: {box, keys}) stays where
    the model has it (`decor`, a set of keys) or follows a building (`follow`, key -> fit), the parts of it that are no house part of their own stay with it, or follow the
    same way, and are never left out beside it. `present`: the keys of the model's parts. Changes `decor` and `follow` in place."""
    for b in whole:
        ks = {tuple(k) for k in b['keys']} & present
        if ks & set(follow):
            fit = follow[sorted(ks & set(follow))[0]]
            follow.update({k: fit for k in ks - decor - set(follow)})
        elif ks & decor:
            decor |= ks


def buildings_left_out(whole, gone, parts, why, reach):
    """OB-8: the buildings of `whole` that go (every part of them is in `gone`, what is left after the stay and follow steps): [{box, parts, triangles, why}]. The reason is the
    one the decor step named for a cluster in its box, else that no entry took it within `reach`."""
    out = []
    for b in whole:
        ks = {tuple(k) for k in b['keys']} & set(gone)
        if not ks:
            continue
        bx = b['box']
        near = [w for w in why if w[2][0] <= bx[1] and bx[0] <= w[2][1] and w[2][2] <= bx[3] and bx[2] <= w[2][3]]
        out.append(dict(box=[round(c, 2) for c in bx], parts=len(ks), triangles=sum(len(p.get('tris') or ()) for p in parts if p['key'] in ks),
                        why=near[0][0] if near else f'no entry within {reach:g}'))
    return out


def whole_box(cl):
    return (min(p['bbox'][0] for p in cl), max(p['bbox'][1] for p in cl), min(p['bbox'][2] for p in cl), max(p['bbox'][3] for p in cl))


def decor_houses(parts, fm, gone, placed, door_boxes, carriers, entry_cells, occupied, why=None, deep=False):
    """BUG-c2364d7b (design DECOR-HOUSE-CARRY-REVIEW, pick D): the decorative houses Let's Go draws beside the buildings of a town. A decor house is a
    CLUSTER (building_clusters: boxes within a quarter tile) of the building parts SF-4 left out (`gone`) that no placed building took (`placed`), with
    no part of a door, no door of the model (`door_boxes`) within DECOR_DOOR_REACH of its box and no entry cell (`entry_cells`) in its box: judged
    cluster by cluster, never by the node it hangs under (Cerulean's one node holds entry houses and the house beside the Mart).
    1. In place first (#1232): every cell its box stands on is inside the map, blocks (X) and is no entry: it stays where the model has it.
    2. Else it FOLLOWS the placement of the one own building it touches (a part within FOLLOW_TOUCH of that building's kept parts; `carriers`: [{boxes,
       cover, src, dst, k, axis, own}], the carrier is never changed and the house never joins its part set or its fit): moved as the carrier is.
       Landing test: its cells there are non-empty, all X, inside the map, no entry, and none a cell of another placed building (`occupied`, the
       carrier's own cover excepted).
    3. Else one squeeze (SQUEEZES: one axis, 0.95, 0.9, 0.85, x before z, pinned at the face that touches the carrier): the first that lands wins.
    4. Else left out whole (no touching carrier, two, a stand-in: out too), and named in `why`.
    Returns (stay: {keys}, follow: {key: f}) with f the fit moved_part takes ({cx, cz, kx, kz, dx, dz}, which is the carrier's placement and the squeeze
    in one move)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cand = [p for p in parts if p['kind'] in ('building', 'door') and p['key'] in gone and p['key'] not in placed]
    stay, follow = set(), {}
    blocked = lambda x, z: fm['tiles'][z][x] == 'X'
    lands = lambda box, free: [(x, z) for x, z in footprint_cells(box) if not (0 <= x < w and 0 <= z < h and blocked(x, z) and (x, z) not in entry_cells and ((x, z) not in occupied or (x, z) in free))] if footprint_cells(box) else None
    for cl in building_clusters(cand):
        box = (min(p['bbox'][0] for p in cl), max(p['bbox'][1] for p in cl), min(p['bbox'][2] for p in cl), max(p['bbox'][3] for p in cl))
        named = lambda why_: why.append((why_, len(cl), [round(c, 1) for c in box])) if why is not None else None
        if any(p['kind'] == 'door' for p in cl) or any(_box_gap(box, d) <= DECOR_DOOR_REACH for d in door_boxes):
            named('a door')
            continue
        if any(box[0] <= x <= box[1] and box[2] <= z <= box[3] for x, z in entry_cells):
            named('an entry in its box')      # the way in's building stands on the block (block_fit.py)
            continue
        # In place (Celadon, 12-17): by the cells the house's WALLS stand on (the triangles below head height: eaves over a walked row are no wall on it), and
        # left out only on cells one walks on or as a duplicate: a placed building's cover on MOST of its cells (a 0.7-cell overlap at one edge is not).
        wbox = _walls_box(cl, box)
        inplace_why = ''
        wcells = standing_cells(cl, wbox) if max(box[1] - box[0], box[3] - box[2]) > DECOR_LONG else footprint_cells(wbox)      # OB-6: a long cluster by what it stands on
        long_ = max(box[1] - box[0], box[3] - box[2]) > DECOR_LONG
        if not wcells and long_ and 0 <= (box[0] + box[1]) / 2 < w and 0 <= (box[2] + box[3]) / 2 < h:
            # OB-6: a long cluster that stands on no cell by the placement's measure (a canopy, thin pillars: no cell has half of its samples under them) is in nothing's
            # way; it stays where the model has it (Route 23's two colonnades were left out whole as 'no building touched'). SF-5 cuts what stands over a walked cell.
            stay |= {p['key'] for p in cl}
            continue
        if wcells:
            unfit = [(x, z) for x, z in wcells if not (0 <= x < w and 0 <= z < h and blocked(x, z) and (x, z) not in entry_cells)]
            if unfit:
                inplace_why = f'stands on cells FireRed walks or leaves open, e.g. {unfit[:3]}; '      # OB-8: the reason is named
            if not unfit and 2 * sum(1 for c_ in wcells if c_ in occupied) <= len(wcells):
                stay |= {p['key'] for p in cl}
                continue
        bad = lands(box, set())
        touching = [c for c in carriers if any(_box_gap(p['bbox'], b) <= FOLLOW_TOUCH for p in cl for b in c['boxes'])]
        if len(touching) != 1 or not touching[0]['own']:
            named(inplace_why + f'{len(touching)} building(s) touched' + ('' if len(touching) != 1 else ', not its own'))
            continue
        c = touching[0]
        hb = carried_box(box, c)
        cb = (min(carried_box(b, c)[0] for b in c['boxes']), max(carried_box(b, c)[1] for b in c['boxes']),
              min(carried_box(b, c)[2] for b in c['boxes']), max(carried_box(b, c)[3] for b in c['boxes']))
        free = set(c['cover'])
        # (the plain carry, then each squeeze about the face that touches the carrier: the contact is kept)
        tries = [(None, 1.0, False)] + [(ax, f_, False) for ax, f_ in SQUEEZES]
        if deep:
            tries += [(ax, f_, False) for ax, f_ in DEEP_SQUEEZES] + [(ax, f_, True) for ax, f_ in SQUEEZES + DEEP_SQUEEZES]
        for axis, f, flip in tries:
            sq = [1.0, 1.0]
            pin = [0.0, 0.0]
            if axis is not None:
                lo, hi = (hb[0], hb[1]) if axis == 0 else (hb[2], hb[3])
                clo, chi = (cb[0], cb[1]) if axis == 0 else (cb[2], cb[3])
                pin[axis] = lo if lo >= chi - FOLLOW_TOUCH else hi if hi <= clo + FOLLOW_TOUCH else (lo if abs(lo - (clo + chi) / 2) < abs(hi - (clo + chi) / 2) else hi)
                if flip:
                    if lo >= chi - FOLLOW_TOUCH or hi <= clo + FOLLOW_TOUCH:
                        continue        # a contact face on this axis: the pin stays there
                    pin[axis] = lo if pin[axis] == hi else hi
                sq[axis] = f
            kx, kz = c['k'] * c['axis'][0], c['k'] * c['axis'][1]
            (sx, sz), (dx, dz) = c['src'], c['dst']
            # x'' = pin + f * (dst + k * (x - src) - pin) = src + (f k)(x - src) + (pin (1 - f) + f dst - src)
            fit = dict(cx=sx, cz=sz, kx=sq[0] * kx, kz=sq[1] * kz,
                       dx=(pin[0] * (1 - sq[0]) + sq[0] * dx - sx) if axis == 0 else dx - sx,
                       dz=(pin[1] * (1 - sq[1]) + sq[1] * dz - sz) if axis == 1 else dz - sz)
            moved = (sx + fit['kx'] * (box[0] - sx) + fit['dx'], sx + fit['kx'] * (box[1] - sx) + fit['dx'],
                     sz + fit['kz'] * (box[2] - sz) + fit['dz'], sz + fit['kz'] * (box[3] - sz) + fit['dz'])
            bad = lands(moved, free)
            if bad is not None and not bad:
                for p in cl:
                    follow[p['key']] = dict(fit, entry=list(c['entry']), squeeze=(None if axis is None else ('x' if axis == 0 else 'z', f)), box=[round(v, 2) for v in moved])
                break
        else:
            named(f'follows {list(c["entry"])} but stands on cells that refuse it, even squeezed 15%: {bad[:4] if bad else "none"}')
    return stay, follow


def parts_beyond(parts, inside):
    """CE-9: of a model carried to a second map (drawn by two maps), the keys of the pieces that stand on no cell of THIS map
    (by the piece's footprint centre): a building, door, sign, tree or prop belongs to exactly one map, the one whose cells it
    stands on. The ground, water, bridges and rock faces keep their own rules.
    A tree whose parts know it (`tree`, model_parts: its trunk and the crowns hanging from it, tree_crowns.owners) goes or stays
    whole, by where its trunk stands (its parts of a `miki` material, as `things` finds a trunk; a tree with none, by any of its parts): judged part by part,
    Cerulean's town004_00 gave Route 24 the trunk of a tree on the edge and kept its crown, and the crown check stopped the
    import (TreeCrownOwner, town004_00 mesh 66, the 0.20.2 Setup candidate)."""
    out = set()
    trees = {}
    for p in parts:
        if p['kind'] in KEEP_BEYOND:
            continue
        if p.get('tree') is not None:
            trees.setdefault(p['tree'], []).append(p)
        elif not inside(p['centre']):
            out.add(p['key'])
    for ps in trees.values():
        feet = [p for p in ps if any('miki' in (n or '').lower() for n, _ in p['tris'])]
        if not any(inside(p['centre']) for p in (feet or ps)):
            out.update(p['key'] for p in ps)
    return out


def close_pairs(ids, points, reach):
    """[(distance, a, b)] in order for every pair a < b of `ids` (at `points`, (x, z) each) less than `reach` apart. Found by squares of `reach`: a forest has
    thousands of trunks, and every trunk was measured against every other one."""
    at, grid, out = dict(zip(ids, points)), {}, []
    for i, (x, z) in at.items():
        grid.setdefault((int(x // reach), int(z // reach)), []).append(i)
    for a, (x, z) in at.items():
        gx, gz = int(x // reach), int(z // reach)
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                for b in grid.get((gx + dx, gz + dz), ()):
                    if a < b:
                        d = math.hypot(x - at[b][0], z - at[b][1])
                        if d < reach:
                            out.append((d, a, b))
    out.sort()
    return out


def things(parts, by_cell=False):
    """Things that stand and can be taken away whole. A tree is its trunk (parts of a `miki` material within
    TREE_REACH of each other) with the other tree parts whose middle lies within TRUNK_REACH of it, nearest trunk
    first (terrain.tree_filter's rule); a tree part with no trunk near is a tree with the parts whose middles lie in
    each other's boxes (crossed cards). A prop, a fence or a sign is each part. `by_cell` (R24, Routes 24 and 25): the loose
    cards whose middles lie in one cell are ONE thing, so a hedge of hundreds of cards is kept or taken away a cell at a
    time, whole, and not card by card (which left a hedge torn along the edge of a cell FireRed walks on).
    A part of a batched tree mesh that knows its tree (`tree`, model_parts: its trunk and its crown, tree_crowns.owners) is one
    thing with the other parts of that tree, and is never joined to another tree by nearness (C39: SF-5 took a trunk and left its
    crown drawn when the nearest trunk was not the crown's own)."""
    # A tree's shadow on the ground (walk-through, SF-7) belongs to its tree: it goes when the tree goes.
    shadow = lambda p: p['kind'] == 'walk' and all('shadow' in (n or '').lower() for n, _ in p['tris'])
    trees = [p for p in parts if p['kind'] == 'tree' or shadow(p)]
    parent = list(range(len(trees)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    tag = {i: p.get('tree') for i, p in enumerate(trees)}     # each group's tree, where a part of it knows its tree (model_parts)

    def join(i, j):
        ri, rj = find(i), find(j)
        if ri == rj:
            return
        if tag[ri] is not None and tag[rj] is not None and tag[ri] != tag[rj]:
            return           # two trees a batched mesh names are never one thing, joined directly or through a part between them
        parent[rj] = ri
        if tag[ri] is None:
            tag[ri] = tag[rj]
    first_of = {}
    for i, p in enumerate(trees):
        if p.get('tree') is not None:
            join(first_of.setdefault(p['tree'], i), i)
    trunk = [i for i, p in enumerate(trees) if any('miki' in (n or '').lower() for n, _ in p['tris'])]
    # Trunks within TREE_REACH of each other are one tree, the nearest pair first (terrain.tree_filter's rule), so an unnamed trunk between
    # two named trees joins the nearer one whatever order the parts came in.
    for d, a, b in close_pairs(trunk, [trees[i]['centre'] for i in trunk], TREE_REACH):
        join(a, b)
    grid = {}
    for i in trunk:
        grid.setdefault((int(trees[i]['centre'][0] // TRUNK_REACH), int(trees[i]['centre'][1] // TRUNK_REACH)), []).append(i)
    tset = set(trunk)
    loose = []
    for i, p in enumerate(trees):
        if i in tset or p.get('tree') is not None:
            continue
        cx, cz = p['centre']
        gx, gz = int(cx // TRUNK_REACH), int(cz // TRUNK_REACH)
        near = [j for dx in (-1, 0, 1) for dz in (-1, 0, 1) for j in grid.get((gx + dx, gz + dz), [])]
        best = min(near, key=lambda j: math.hypot(trees[j]['centre'][0] - cx, trees[j]['centre'][1] - cz), default=None)
        if best is not None and math.hypot(trees[best]['centre'][0] - cx, trees[best]['centre'][1] - cz) <= TRUNK_REACH:
            join(best, i)
        else:
            loose.append(i)
    lgrid = {}
    for i in loose:
        lgrid.setdefault((int(trees[i]['centre'][0]), int(trees[i]['centre'][1])), []).append(i)
    inbox = lambda c, b: b[0] <= c[0] <= b[1] and b[2] <= c[1] <= b[3]
    for i in loose:
        cx, cz = trees[i]['centre']
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                for j in lgrid.get((int(cx) + dx, int(cz) + dz), []):
                    if i < j and inbox(trees[i]['centre'], trees[j]['bbox']) and inbox(trees[j]['centre'], trees[i]['bbox']):
                        join(i, j)
    if by_cell:
        first = {}
        for i in loose:
            join(first.setdefault(cell_of(*trees[i]['centre']), i), i)
    out = {}
    for i, p in enumerate(trees):
        out.setdefault(('tree', find(i)), []).append(p)
    for p in parts:
        if p['kind'] in ('fence', 'sign', 'building', 'door'):
            out[(p['kind'], p['key'])] = [p]
    for i, ps in enumerate(stacked([p for p in parts if p['kind'] == 'prop'])):
        out[('prop', i)] = ps
    for i, ps in enumerate(stacked([p for p in parts if p['kind'] == 'ladder'])):
        out[('ladder', i)] = ps          # MC-3: a ladder is its parts stacked, as a lamp post is
    res = []
    for (kind, _), ps in out.items():
        x0 = min(p['bbox'][0] for p in ps)
        x1 = max(p['bbox'][1] for p in ps)
        z0 = min(p['bbox'][2] for p in ps)
        z1 = max(p['bbox'][3] for p in ps)
        stem = [p for p in ps if any('miki' in (n or '').lower() for n, _ in p['tris'])]
        if kind in ('prop', 'ladder'):
            stem = [min(ps, key=lambda p: p['low'])]     # S-30: a prop stands where its base stands
        centre = ((sum(p['centre'][0] for p in stem) / len(stem), sum(p['centre'][1] for p in stem) / len(stem)) if stem
                  else ((x0 + x1) / 2, (z0 + z1) / 2))
        res.append(dict(kind=kind, parts=ps, centre=centre, bbox=(x0, x1, z0, z1)))
    return res


PROP_ON_GROUND = 0.3   # S-30: tiles


def prop_off_ground(t, ground, lift=None):
    """S-30: by how much a prop's lowest part stands above (+) or below (-) the ground under it, when more than
    PROP_ON_GROUND, else None. `lift` as in standing_samples_of."""
    base = min(t['parts'], key=lambda p: p['low'])
    x, z = base['centre']
    d = base['low'] + (lift(x, z) if lift else 0.0) - ground(x, z)
    return d if abs(d) > PROP_ON_GROUND else None


RAMP_MOVE = 0.5     # saffron-stairs-ramp: tiles; the seams moved the ground under a piece's foot at least this far (the grid less `without_seams`) ...
RAMP_OFF = 0.5      # ... and its foot then stands at least this far over or under the ground the game draws there
RAMP_LOW = 1.0      # tiles; a wall piece this high or lower is a low wall; a higher one closes the view behind it and stays
RAMP_PIECES = (('stair', 'stairs'), ('flowerbed', 'flowerbed'), ('wall', 'wall'))   # (piece, the beginning of the material names of all its triangles)


def ramp_piece(p):
    """saffron-stairs-ramp: 'stair', 'flowerbed' or 'wall' for a part whose every triangle wears a material of that piece (the Let's Go material's own
    name: stairs01_..., flowerbed01_..., wall01_...: a house's wall is `house_...`, `bldg_..._wall`, `sevii_wall`, and is none), else None. A wall
    is one only when it is low (RAMP_LOW): a high one closes the view behind it. Never a flower or a grass card, a fence, a building or a cliff."""
    names = {(n or '').lower() for n, _ in p['tris']}
    if not names:
        return None
    for piece, start in RAMP_PIECES:
        if all(n.startswith(start) for n in names):
            if piece == 'wall' and max(v[1] for _, tri in p['tris'] for v in tri) - p['low'] > RAMP_LOW:
                return None
            return piece
    return None


RAMP_ROW = 3        # a row: this many pieces of one material in one line (their feet within RAMP_LINE across) is a fence line, kept or taken whole
RAMP_LINE = 0.35    # tiles


def _ramp_rows(feet):
    """[[index, ...]]: the rows of `feet` ({index: (material, x, z)}): pieces of one material whose feet lie in one line along x or along z (across
    spread within RAMP_LINE), RAMP_ROW or more of them."""
    rows = []
    for axis in (0, 1):      # 0: a line along z (one x), 1: a line along x (one z)
        by = {}
        for k, f in feet.items():
            by.setdefault(f[0], []).append(k)
        for ks in by.values():
            ks.sort(key=lambda k: feet[k][1 + axis])
            run = []
            for k in ks:
                if run and feet[k][1 + axis] - feet[run[0]][1 + axis] > RAMP_LINE:
                    if len(run) >= RAMP_ROW:
                        rows.append(run)
                    run = []
                run.append(k)
            if len(run) >= RAMP_ROW:
                rows.append(run)
    return rows


def ramp_pieces(parts, ground, lift, seam, blocked=None):
    """saffron-stairs-ramp (decided 12-21): where the border blend raises or lowers the ground under the model's own stairs, flower beds and low walls, the
    game's ramp stays and the pieces it runs through go. Returns the keys of the parts (each a whole piece) that are taken away: a `ramp_piece` whose
    foot (its lowest vertex, then the least x, z: scenery_kinds.foot) stands on ground the seams moved by more than RAMP_MOVE (`seam(x, z)`: the height
    map less `without_seams`', None when the map has no blend: then nothing is taken) and then stands more than RAMP_OFF over or under the ground
    the game draws there (`ground(x, z)`; `lift(x, z)` is how far the importer moves a part whose middle is at (x, z), as in prop_off_ground).
    A ROW (RAMP_ROW or more pieces of one material in one line) is a fence line and is kept or taken whole: it stays when at least half of its feet stand on or
    beside a cell FireRed blocks (`blocked(x, z)`: Lavender's wall posts along its north cliff), else it goes when more than half of its pieces meet the two tests."""
    if seam is None:
        return set()
    cand = [p for p in parts if ramp_piece(p) is not None]
    feet, hit = {}, {}
    for k, p in enumerate(cand):
        fx, fy, fz = scenery_kinds.foot([v for _, tri in p['tris'] for v in tri])
        feet[k] = (tuple(sorted({(n or '').lower() for n, _ in p['tris']})), fx, fz)
        cx, cz = p['centre']
        hit[k] = abs(seam(fx, fz)) > RAMP_MOVE and abs(fy + (lift(cx, cz) if lift else 0.0) - ground(fx, fz)) > RAMP_OFF
    keep, whole = set(), {}
    for row in _ramp_rows(feet):
        beside = sum(1 for k in row if blocked is not None and any(blocked(feet[k][1] + dx, feet[k][2] + dz) for dx, dz in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1))))
        if beside * 2 >= len(row):
            keep.update(row)
        else:
            go = sum(1 for k in row if hit[k]) * 2 > len(row)
            for k in row:
                whole[k] = whole.get(k, False) or go
    return {p['key'] for k, p in enumerate(cand) if k not in keep and (whole[k] if k in whole else hit[k])}


BED_RIM = 0.12      # tiles over the ground drawn under it: a flower bed this high is a raised box, not a bed laid in the ground
BED_HOLD = 0.25     # of a cell's area: a box holding this much of a walked cell stands on it


def raised_beds(parts, fm, ground, lift=None):
    """saffron-blocks-behind (BUG-ea42e471): the keys of the raised flower beds (brick planters) that stand on a cell one walks on. Their material is a
    walking surface's (the ramp's pieces), so no prop rule saw them: an empty planter stood on the paving west of Silph Co. A bed laid flat in the
    ground stays, as does one over cells FireRed blocks only, or on stairs."""
    out = set()
    for p in parts:
        if ramp_piece(p) != 'flowerbed':
            continue
        x0, x1, z0, z1 = p['bbox']
        cx, cz = p['centre']
        top = max(v[1] for _, tri in p['tris'] for v in tri) + (lift(cx, cz) if lift else 0.0)
        if top - ground(cx, cz) <= BED_RIM:
            continue
        for x in range(cell_of(x0, z0)[0], cell_of(x1, z1)[0] + 1):
            for z in range(cell_of(x0, z0)[1], cell_of(x1, z1)[1] + 1):
                held = max(0.0, min(x1, x + 0.5) - max(x0, x - 0.5)) * max(0.0, min(z1, z + 0.5) - max(z0, z - 0.5))
                if held >= BED_HOLD and walkable(fm, x, z):
                    out.add(p['key'])
    return out


def is_lamp(t):
    """Whether a prop thing is a street lamp: every part wears a material named for a lamp (lamp01_town006_area9, streetlamp01_01_area05)."""
    return t['kind'] == 'prop' and bool(t['parts']) and all(
        any('lamp' in (n or '').lower() for n, _ in p['tris']) and p['tris'] for p in t['parts'])


def lamp_on_water(t, fm, x, z):
    """BUG-18d92d0a step 7: a lamp whose base (the thing's middle, S-30) is on the cell (x, z) that FireRed draws water on. Water is no cell one walks on,
    so the cull kept it; a pier's post or a boat's fittings (no lamp material) are left to the harbour rules."""
    tiles = fm['tiles']
    return is_lamp(t) and 0 <= z < len(tiles) and 0 <= x < len(tiles[z]) and tiles[z][x] == 'W'


def cull(parts, fm, ground, keep=(), log=print, shifts=None, lift=None, by_cell=False, thing_dy=None):
    """SF-5: every thing standing on a cell one walks on is taken away: a tree or prop whose middle stands on such a
    cell; then (WR-4) the things whose triangles cover half or more of such a cell, the worst first, until none does;
    a fence with no FireRed fence run to be fitted onto (world_fit.best_run) is a fence FireRed does not have; a
    building part that belongs to no placed building and stands on a cell one walks on goes the same way (SF-4b).
    `keep`: part keys never taken (buildings placed on their entries). Returns (dropped part keys, kept things)."""
    for p in parts:
        # BUG-65bc14c9: a raised strip (mark_raised) is a thing only over a cell one walks on; over a cell FireRed blocks it stays the ground it was
        if p.get('raised') and not walkable(fm, *cell_of(*p['centre'])):
            p['kind'], p['raised'] = 'ground', False
    runs = world_fit.fence_runs(fm)
    signs, open_signs = sign_cells(fm), signs_kept(fm)
    clear = lambda t: open_signs if t['kind'] == 'tree' else fm     # a sign's cell takes no tree
    keep = set(keep)
    all_things = [t for t in things(parts, by_cell) if not any(p['key'] in keep for p in t['parts'])]
    gone = []
    rest = []
    spared = set()      # the census: the things a cell FireRed blocks keeps that the cull took before this rule
    for t in all_things:
        x, z = cell_of(*t['centre'])
        if t['kind'] == 'fence' and (x, z) in (fm.get('rails') or ()):
            rest.append(t)      # R17: a lane map's fence on its rail is Let's Go's fence on FireRed's rail (its pieces are too thin for the run test)
        elif t['kind'] == 'fence':
            x0, x1, z0, z1 = t['bbox']
            along_x = x1 - x0 >= z1 - z0
            line = (along_x, (z0 + z1) / 2, x0, x1) if along_x else (along_x, (x0 + x1) / 2, z0, z1)
            no_run = world_fit.best_run(line, runs) is None and inside(fm, t)
            if no_run and not walkable(fm, x, z):
                spared.add(id(t))
            (gone if no_run and walkable(fm, x, z) else rest).append(t)   # a fence on a cell FireRed blocks stays
        elif t['kind'] == 'ladder':
            gone.append(t)      # MC-3: a ladder not in `keep` (kept ones were moved onto a warp) has no FireRed place
        elif t['kind'] in ('tree', 'prop', 'building', 'door') and walkable(clear(t), x, z):
            gone.append(t)
        elif lamp_on_water(t, fm, x, z):
            gone.append(t)      # BUG-18d92d0a step 7: a street lamp whose base stands on a water cell has no FireRed place (Vermilion's harbour)
        elif t['kind'] in ('building', 'door') and orphan_on_walkable(t, fm):
            gone.append(t)
        else:
            rest.append(t)
    samples = [standing_samples_of(t, ground, lift, thing_dy) for t in rest]
    alive = [True] * len(rest)
    while True:
        share = {}
        for k, ss in enumerate(samples):
            if alive[k] and rest[k]['kind'] != 'sign':
                for sx, sz in ss:
                    share.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), []).append((sx, sz, k))
        worst = None
        for (x, z), hits in share.items():
            if (x, z) in signs:
                hits = [h for h in hits if rest[h[2]]['kind'] == 'tree']
            if walkable(open_signs, x, z) and len({(a, b) for a, b, _ in hits}) >= world_fit.SUB * world_fit.SUB / 2:
                by = {}
                for _, _, k in hits:
                    by[k] = by.get(k, 0) + 1
                taken = {k: n for k, n in by.items() if walkable(clear(rest[k]), *cell_of(*rest[k]['centre']))}   # only a thing standing on a cell one walks on is taken; one on a cell FireRed blocks stays
                if max(by, key=by.get) not in taken:
                    spared.add(id(rest[max(by, key=by.get)]))      # (the census: the cull's first choice here was a thing on a cell FireRed blocks)
                by = taken
                if not by:
                    continue
                k = max(by, key=by.get)
                if worst is None or by[k] > worst[1]:
                    worst = (k, by[k])
        if worst is None:
            break
        alive[worst[0]] = False
    gone += [t for t, a in zip(rest, alive) if not a]
    kept = [t for t, a in zip(rest, alive) if a and t['kind'] != 'building']
    # S-30: a prop stands ON the ground: its lowest geometry, where it will be drawn, is within PROP_ON_GROUND of the ground
    # under it. One that hangs above it (or is sunk below it) is a piece of something that is not here: taken away.
    off = [t for t in kept if t['kind'] == 'prop' and prop_off_ground(t, ground, lift)]
    gone += off
    kept = [t for t in kept if t not in off]
    # The census (the run stops if it fails): a fence or tree is taken only where FireRed's cell is walkable, so none of those taken has its middle on a
    # cell FireRed blocks. The line says how many of each kind went, all of them on walkable cells.
    cell_rule = [t for t in gone if t['kind'] in ('fence', 'tree')]
    on_blocked = [t for t in cell_rule if not walkable(clear(t), *cell_of(*t['centre']))]
    kinds = {}
    for t in cell_rule:
        kinds[t['kind']] = kinds.get(t['kind'], 0) + 1
    log(f"{fm['id']}: cull census: {len(cell_rule)} fence/tree thing(s) taken on cells FireRed walks {kinds}, {len(on_blocked)} on cells FireRed blocks; {len(spared)} thing(s) on cells FireRed blocks kept that the cull took before")
    if on_blocked:
        raise RuntimeError(f"{fm['id']}: cull took {len(on_blocked)} thing(s) whose middle stands on a cell FireRed blocks: {[t['centre'] for t in on_blocked][:6]}")
    overhead = overhead_decals(parts, ground)
    if overhead:
        log(f"{fm['id']}: {len(overhead)} shadow decal(s) standing over {OVERHEAD_DECAL} tile(s) above the ground are not drawn (BUG-36ea3b24)")
    hung = hung_flowers([p for p in parts if p['key'] not in keep], fm, ground, lift)
    if hung:
        log(f"{fm['id']}: {len(hung)} flower card(s) hanging over a walked cell are not drawn (BUG-e99fce33)")
    return {p['key'] for t in gone for p in t['parts']} | overhead | hung, kept, len(gone)


FLOWER_HUNG = 0.3      # tiles; BUG-e99fce33: a flower card's foot this far over the ground of a walked cell hangs in the air


def hung_flowers(parts, fm, ground, lift=None):
    """The keys of the flower cards (a part every material of which is a flower's, never a flower bed's) that hang over a cell one walks on: the bed they stood
    in was taken or lies lower (Safari Center (10,17) to (11,19), flowers in the air over the walk). `lift` as in standing_samples_of."""
    out = set()
    for p in parts:
        names = [(n or '').lower() for n, _ in p['tris']]
        if not names or not all('flower' in n and 'flowerbed' not in n for n in names) or not walkable(fm, *cell_of(*p['centre'])):
            continue
        up = lift(*p['centre']) if lift else 0.0
        if min(v[1] for _, tri in p['tris'] for v in tri) + up - ground(*p['centre']) > FLOWER_HUNG:
            out.add(p['key'])
    return out


OVERHEAD_DECAL = 1.0     # tiles; BUG-36ea3b24: a shadow decal this far over the drawn ground has no ground to lie on


def overhead_decals(parts, ground, reach=OVERHEAD_DECAL):
    """The keys of the parts that are shadow decals (scenery_kinds.is_shadow_decal: a ground shadow's picture) every vertex of which stands more than `reach`
    over the ground `ground(x, z)` the game draws. In Let's Go Viridian Forest's `shadow01_forest` is a 95 x 95 tile card at the model's own height (y 8.2)
    that the forest shader projects on the floor as the canopy's shade; drawn as it stands it is a grey sheet overhead with the sky showing through. A decal
    that lies on the ground (decal_ground.conform sets it 2 cm over it) is never reached by this."""
    out = set()
    for p in parts:
        if not p['tris'] or not all(scenery_kinds.is_shadow_decal((n or '').split('|')[0].split('/')[-1]) for n, _ in p['tris']):
            continue
        if all(v[1] - ground(v[0], v[2]) > reach for _, tri in p['tris'] for v in tri):
            out.add(p['key'])
    return out


SHEET_FLAT = 0.01   # SF-5b: tiles; a sheet's vertices all lie within this of one height
SHEET_MIN = 1.0     # SF-5b: square tiles; a sheet over less than a cell (a bench's slat, a plinth's top, a can's lid) covers no ground


def is_sheet(p, ground):
    """SF-5b: a part that is a sheet lying on the ground: its vertices at one height (SHEET_FLAT), no more than world_fit.HIGH above or below the
    ground under its middle (`ground(x, z)`, tiles), over at least SHEET_MIN (a flower bed's soil; never a bench's slat or a plinth's top)."""
    ys = [v[1] for _, tri in p['tris'] for v in tri]
    x0, x1, z0, z1 = p['bbox']
    return (max(ys) - min(ys) <= SHEET_FLAT and (x1 - x0) * (z1 - z0) >= SHEET_MIN
            and abs(min(ys) - ground(*p['centre'])) <= world_fit.HIGH)


def covered_ground(parts, taken, ground):
    """SF-5b: the boxes (x0, x1, z0, z1, tiles) of the props SF-5 took away (every part's key in `taken`; a prop is its stacked parts, S-30, as
    `things` makes it) that lay over the ground: a part of the prop is a sheet lying on it (`is_sheet`, `ground` the model's own). Viridian's
    flower bed in front of the Mart (kadan02_002_00: a ring of logs round a sheet of soil) is one; Let's Go paints its ground under such a
    thing for the thing and never shows it (lawn under the bed, the plaza's soil round it). gf2glb.repaint_under gives that ground the paint
    of the ground round it, where it is of a kind no ground round it is."""
    props = [p for p in parts if p['kind'] == 'prop']
    if not any(p['key'] in taken and is_sheet(p, ground) for p in props):
        return []
    out = []
    for ps in stacked(props):
        if all(p['key'] in taken for p in ps) and any(is_sheet(p, ground) for p in ps):
            out.append((min(p['bbox'][0] for p in ps), max(p['bbox'][1] for p in ps), min(p['bbox'][2] for p in ps), max(p['bbox'][3] for p in ps)))
    return out


BUILDING_SCALES = (1.0, 0.95, 0.9, 0.85, 0.8, 0.75)                 # SF-4a: one scale within a quarter


STRICT_PLACED = False   # set by the importer for maps batch 1: a placed building's roofs over the cells one walks on count too


SKY_REACH = 8.0   # R-15b: ground or border may not stand more than this (cells) above the map's highest ground: that is the horizon band


def in_the_sky(kind, top, ground_max, reach=SKY_REACH):
    """R-15b (receipts 12-06 #15, Route 3's green line in the sky): a ground or border part whose top lies above the map's highest ground by more than
    `reach` shows over the horizon as a thin green line (a stray far triangle of the area's ground). `top` and `ground_max` in the same world units."""
    return kind in ('ground', 'paving', 'border') and top > ground_max + reach


SILL_BAND = 0.35      # R-15: the lowest vertices of a building (within this of its lowest point, model units) are its foundation
SILL_LIFT_MAX = 0.6   # R-15: a building is lifted at most this (after scaling) above the ground at its door, so it never floats away from a steep hill


def sill_dy(parts, src_face, dst_face, k, ground, low, walk=None):
    """R-15 (receipts 12-06 #15, Route 2's buildings sunk into their ground): the height added after scaling so the building's foundation stands on
    the ground under all of it, not only at its door: the door's ground, raised to the highest ground under the foundation vertices (never more
    than SILL_LIFT_MAX above the door's). A building's door sill is then never below its fitted ground.
    R-15a (BUG-85342e11, the owner's ruling on the float census): only the ground under foundation vertices on cells one walks on raises it
    (`walk(x, z)`: whether the cell under a world place is one, `walkable`; None counts every vertex). Ground that rises under a building's back,
    over cells one cannot reach, lifted the whole building and its door off the street: on 0.20.5's files 70 buildings stood up to 0.6 above
    their doorstep (Saffron's east gate stand-in, the cave mouths of Mt. Moon, Rock Tunnel, Diglett's Cave and Victory Road)."""
    at_door = ground(dst_face[0], dst_face[1]) - k * low
    top = at_door
    many = getattr(ground, 'many', None)
    for p in parts:
        a = _tri_arrays(p['tris']) if many is not None else None
        if a is not None:
            # (the foundation vertices picked in arrays, in the order the loop below meets them; each one's ground from `many`, its float the one `ground` gives)
            if not len(a[2]):
                continue
            import numpy as np
            W = a[2][~a[3]]
            V = W[W[:, :, 1] - low <= SILL_BAND]
            if not len(V):
                continue
            xs = dst_face[0] + k * (V[:, 0] - src_face[0])
            zs = dst_face[1] + k * (V[:, 2] - src_face[1])
            gs = many(xs, zs) - k * low
            if walk is None:
                top = max(top, float(gs.max()))
            else:
                # setup-speed: only a ground above the lift so far can raise it, and the highest walked one is the answer: ask `walk` from the top down, until one is
                higher = np.nonzero(gs > top)[0]
                for i in higher[np.argsort(-gs[higher], kind='stable')].tolist():
                    if walk(float(xs[i]), float(zs[i])):
                        top = float(gs[i])
                        break
            continue
        for n, tri in p['tris']:
            if scenery_kinds.kind(n) == 'walk':
                continue
            for v in tri:
                if v[1] - low <= SILL_BAND:
                    x, z = dst_face[0] + k * (v[0] - src_face[0]), dst_face[1] + k * (v[2] - src_face[1])
                    if walk is None or walk(x, z):
                        top = max(top, ground(x, z) - k * low)
    top = min(top, at_door + SILL_LIFT_MAX)
    return top


def walked(fm):
    """R-15a: `sill_dy`'s `walk` for a map: whether the cell under a world place is one one walks on (`walkable`)."""
    return lambda x, z: walkable(fm, *cell_of(x, z))



def _world(v, src_face, dst_face, k, dy, kx=1.0, kz=1.0):
    return (dst_face[0] + k * kx * (v[0] - src_face[0]), k * v[1] + dy, dst_face[1] + k * kz * (v[2] - src_face[1]))


def building_floor(parts, k, dy, low=None):
    """R2: the height of a placed building's floor: its lowest foundation vertex after scaling and lifting."""
    if low is None:
        low = min(v[1] for p in parts for _, tri in p['tris'] for v in tri)
    return k * low + dy


def edge_samples(p, q, res):
    """R2: every sample (i, j) of a height grid (`res` per cell, sample i spanning x from i / res - 0.5 to (i + 1) / res - 0.5) whose square the
    straight line from plan point p to plan point q touches, its ends and corners included: the squares are stepped through in the order the line
    crosses their edges (a grid walk), so none is passed over, however short its piece of the line."""
    x0, z0, x1, z1 = (p[0] + 0.5) * res, (p[1] + 0.5) * res, (q[0] + 0.5) * res, (q[1] + 0.5) * res
    i, j = math.floor(x0), math.floor(z0)
    i_end, j_end = math.floor(x1), math.floor(z1)
    di, dj = (x1 > x0) - (x1 < x0), (z1 > z0) - (z1 < z0)
    out = {(i, j)}

    def t_next(a0, a1, cell, step):     # where along the line (0 at p, 1 at q) it crosses the next square edge on this axis; none when it does not move on it
        if step == 0:
            return math.inf
        return ((cell + 1 if step > 0 else cell) - a0) / (a1 - a0)

    while (i, j) != (i_end, j_end):
        tx, tz = t_next(x0, x1, i, di), t_next(z0, z1, j, dj)
        if tx > 1 and tz > 1:
            break
        if tx < tz:
            i += di
        elif tz < tx:
            j += dj
        else:                            # through a corner: the line touches all four squares there
            out.add((i + di, j))
            out.add((i, j + dj))
            i, j = i + di, j + dj
        out.add((i, j))
    return out


def foundation_samples(parts, src_face, dst_face, k, dy, res, width, height, kx=1.0, kz=1.0):
    """R2: {(i, j): y} for the samples of a height grid (`res` per cell, sample (i, j) at x = (i + 0.5) / res - 0.5) under a placed building: inside the
    plan of a triangle of it, y the lowest vertex of the PART that triangle belongs to, after scaling and lifting (the lowest of the parts over a
    sample): where the ground under that part must stop. A light-table sheet lies on the ground: not a wall."""
    out = {}
    for p in parts:
        tris = [(n, tri) for n, tri in p['tris'] if scenery_kinds.kind(n) != 'walk']
        if not tris:
            continue
        y_part = k * min(v[1] for _, tri in tris for v in tri) + dy
        for n, tri in tris:
            t = [_world(v, src_face, dst_face, k, dy, kx, kz) for v in tri]
            xs, zs = [v[0] for v in t], [v[2] for v in t]
            i0, i1 = int(math.floor((min(xs) + 0.5) * res)), int(math.floor((max(xs) + 0.5) * res))
            j0, j1 = int(math.floor((min(zs) + 0.5) * res)), int(math.floor((max(zs) + 0.5) * res))
            (ax, _, az), (bx, _, bz), (cx, _, cz) = t
            # (a wall stands on its plan's edge: a vertical triangle has no plan, so every sample square each edge of it touches is taken too)
            for (px, _, pz), (qx, _, qz) in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                for ei, ej in edge_samples((px, pz), (qx, qz), res):
                    if 0 <= ei < width * res and 0 <= ej < height * res and y_part < out.get((ei, ej), math.inf):
                        out[(ei, ej)] = y_part
            den = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if den == 0:                 # no plan (a vertical triangle): its edges were taken above
                continue
            for j in range(max(0, j0), min(height * res - 1, j1) + 1):
                z = (j + 0.5) / res - 0.5
                for i in range(max(0, i0), min(width * res - 1, i1) + 1):
                    x = (i + 0.5) / res - 0.5
                    u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / den
                    v_ = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / den
                    if u >= 0 and v_ >= 0 and u + v_ <= 1 and y_part < out.get((i, j), math.inf):
                        out[(i, j)] = y_part
    return out


DOOR_STEP = 0.3     # a step RED takes (wet_rules.STEP_LIMIT)


def meet_ground(grid, res, width, height, parts, src_face, dst_face, k, dy, apron_cells, kx=1.0, kz=1.0, front=(), beside=()):
    """R2 (receipts 12-06 #7, Route 4's Center with the grass through its front wall): the ground meets a placed building, never covers it. Under each
    part of it the ground is set down to that part's own lowest vertex wherever it stands above it, whatever the slope; on the cells of its door's
    apron (`apron_cells`: the entry's own and the one in front) to the building's floor (its lowest vertex); nowhere else is the ground set down.
    The ground also meets a building from below (BUG route7-hut-floor, the Underground Path hut standing over an open pit): a building is lifted at
    most SILL_LIFT_MAX above the ground at its door (`sill_dy`), so ground that lies lower than the part above it by no more than that (the pit
    the lift left under the foundation and on the apron) is raised to the part's lowest vertex; ground lower by more (a hall over a drop, a
    ship over water) is left. Mutates `grid` (rows of samples) and returns the set of samples it changed.
    BUG-028f73a1 (Cerulean's wedge at the door): the cells in front of the door (`front`) are raised no higher than the walked cells beside them (`beside`) stand, but never
    further under the floor than a step RED takes: raised whole, a cell in front stood half a tile over its own street, with no ground of the model's under it."""
    floor = building_floor(parts, k, dy)
    target = foundation_samples(parts, src_face, dst_face, k, dy, res, width, height, kx, kz)
    under = dict(target)        # the samples the ground may be raised to meet (below): the foundation's, and the apron's at the floor
    for cx, cz in apron_cells:
        for j in range(max(0, cz * res), min(height * res, (cz + 1) * res)):
            for i in range(max(0, cx * res), min(width * res, (cx + 1) * res)):
                target[(i, j)] = min(floor, target.get((i, j), floor))
                under[(i, j)] = target[(i, j)]
    # (the samples round it too: the ground at a point is read between the four samples round it (terrain.sample), so a point under the
    # building whose square holds a sample is also read from the next sample over; that one is set down too, or it would lift the ground there)
    for (i, j), y in list(target.items()):
        for di in (-1, 0, 1):
            for dj in (-1, 0, 1):
                q = (i + di, j + dj)
                if 0 <= q[0] < width * res and 0 <= q[1] < height * res and y < target.get(q, math.inf):
                    target[q] = y
    changed = set()
    for (i, j), y in target.items():
        if grid[j][i] > y:
            grid[j][i] = y
            changed.add((i, j))
    levels = [sum(grid[j][i] for j in range(cz * res, (cz + 1) * res) for i in range(cx * res, (cx + 1) * res)) / (res * res) for cx, cz in beside]
    if levels:
        most = max(max(levels), floor - DOOR_STEP)
        for cx, cz in front:
            for j in range(cz * res, (cz + 1) * res):
                for i in range(cx * res, (cx + 1) * res):
                    if (i, j) in under:
                        under[(i, j)] = min(under[(i, j)], most)
    for (i, j), y in under.items():
        if 0 < y - grid[j][i] <= SILL_LIFT_MAX + 1e-9:
            grid[j][i] = y
            changed.add((i, j))
    return changed


def own_cells(fm, xs, zs):
    """A building's own cells: FireRed's blocked cells (no water) within a cell of the rectangle its vertices (`xs`, `zs`, in tiles) stand on."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return [(x, z) for z in range(max(0, int(min(zs) + 0.5) - 1), min(h, int(max(zs) + 0.5) + 2))
            for x in range(max(0, int(min(xs) + 0.5) - 1), min(w, int(max(xs) + 0.5) + 2))
            if not walkable(fm, x, z) and fm['tiles'][z][x] != 'W']


def lay_own_ground(mark, grid, res, cells, floor):
    """BUG-290053d1 (Route 7's Underground Path hut over an open pit): in a building's own cell that holds a pit deeper than a building is lifted, every sample under the
    floor is given the floor and joins `mark` (the holes the game draws its own ground over; the model's ground is cut along it). Changes both; returns those samples."""
    laid = set()
    for cx, cz in cells:
        at = [(i, j) for j in range(cz * res, (cz + 1) * res) for i in range(cx * res, (cx + 1) * res) if j < len(grid) and i < len(grid[j])]
        if not at or min(grid[j][i] for i, j in at) >= floor - SILL_LIFT_MAX:
            continue
        for i, j in at:
            if grid[j][i] < floor - 0.1:
                grid[j][i] = floor
                mark[j][i] = True
                laid.add((i, j))
    return laid


TRENCH = 0.18      # a walked cell this far under the ground on two opposite sides of it, level with each other, is a trench in the path


def lay_trenches(fm, mark, grid, res):
    """BUG-290053d1's path (Route 7, rows 9 and 15: a one-row trench of Let's Go's in FireRed's plain path): a walked plain cell lower by `TRENCH` than the two cells
    on opposite sides of it (one of them walked, neither water, level with each other) takes the lower one's level, and its samples join `mark`. So does a pit or
    channel up to two cells wide that lies anywhere across the cells (Route 15), where every cell from one side of it to the other is walked. Returns the samples."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    beh = fm.get('behaviors') or []

    def samples(x, z):
        return [(i, j) for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)]
    level = {(x, z): sum(grid[j][i] for i, j in samples(x, z)) / (res * res) for z in range(h) for x in range(w)}
    plain = lambda c: c in level and fm['tiles'][c[1]][c[0]] == '.' and walkable(fm, *c)
    laid = set()
    for (x, z) in sorted(level):
        if not plain((x, z)) or (len(beh) == w * h and beh[z * w + x]):
            continue
        for a, b in (((x - 1, z), (x + 1, z)), ((x, z - 1), (x, z + 1))):
            if not (a in level and b in level and (plain(a) or plain(b))) or {'W', 'L'} & {fm['tiles'][a[1]][a[0]], fm['tiles'][b[1]][b[0]]}:      # a ledge's foot is its drop, no trench
                continue
            low = min(level[a], level[b])
            if abs(level[a] - level[b]) < 0.1 and low - level[(x, z)] > TRENCH:
                for i, j in samples(x, z):
                    grid[j][i] = low
                    mark[j][i] = True
                    laid.add((i, j))
                break
    return laid | _lay_channels(mark, grid, res, lambda i, j: plain((i // res, j // res)) and not (len(beh) == w * h and beh[(j // res) * w + i // res]))


PIT_CELLS = 24      # a closed pit of blocked cells no larger than this is a fault of the model's, not land


def lay_cave_mouths(fm, mark, grid, res, holes=None):
    """BUG-2ade1ce1 (route10-mouth-torn): the way into a cave from outdoors is one flat floor, the plan's rule for a way out: it lies at the level one leaves it
    from. For every MB_CAVE_DOOR warp: the door cell, the cell before it and the walked cells beside the two take the commonest height of the walked ground up to
    three steps out from the door. A way up stairs is left alone. Changed samples join `mark`. Returns them."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if not fm.get('behaviors'):
        return set()
    at = lambda c: [(i, j) for j in range(c[1] * res, (c[1] + 1) * res) for i in range(c[0] * res, (c[0] + 1) * res)]
    level = lambda c: sum(grid[j][i] for i, j in at(c)) / (res * res)
    behaviour = lambda c: fm['behaviors'][c[1] * w + c[0]]
    flat = lambda c: walkable(fm, *c) and fm['tiles'][c[1]][c[0]] not in 'XWL' and behaviour(c) not in (0x2A, 0x60)
    near = lambda c: ((c[0], c[1] + 1), (c[0] - 1, c[1]), (c[0] + 1, c[1]), (c[0], c[1] - 1))
    laid = set()
    for wp in fm.get('warps', ()):
        x, z = wp['at']
        if not (0 <= x < w and 0 <= z < h) or behaviour((x, z)) != 0x60:
            continue
        front = next((c for c in near((x, z)) if 0 <= c[0] < w and 0 <= c[1] < h and flat(c)), None)
        if front is None:
            continue
        reach, rim = {front}, {front}
        for _ in range(2):
            rim = {n for p in rim for n in near(p) if 0 <= n[0] < w and 0 <= n[1] < h and flat(n) and n not in reach}
            reach |= rim
        said = [round(level(c), 1) for c in sorted(reach)]
        usual = max(sorted(set(said)), key=said.count)
        if 2 * said.count(usual) <= len(said):      # up a slope no height is the usual one: the floor one leaves the door from
            usual = round(level(front), 1)
        side = (1, 0) if front[0] == x else (0, 1)
        floor = [(x, z), front] + [c for base in ((x, z), front) for c in ((base[0] + side[0], base[1] + side[1]), (base[0] - side[0], base[1] - side[1]))
                                   if 0 <= c[0] < w and 0 <= c[1] < h and flat(c)]
        for c in floor:
            for i, j in at(c):
                if abs(grid[j][i] - usual) > 1e-9:
                    grid[j][i] = usual
                    mark[j][i] = True
                    laid.add((i, j))
        # the arch's own cells beside the door: the game draws their holed samples at the grid's height, a block of ground behind whatever stands there
        # (Route 10's tan block behind the sign). Up to a small step they come down with the floor; a cliff's height stays.
        for c in ((x + side[0], z + side[1]), (x - side[0], z - side[1])):
            if holes is None or not (0 <= c[0] < w and 0 <= c[1] < h) or flat(c):
                continue
            for i, j in at(c):
                if holes[j][i] and 0 < grid[j][i] - usual <= ARCH_STEP:
                    grid[j][i] = usual
                    mark[j][i] = True
                    laid.add((i, j))
    return laid


ARCH_STEP = 0.6      # tiles


PATCH_REACH = 4      # cells: how far the low blocked ground beside a lifted patch goes with it


def lay_low_patches(fm, mark, grid, res):
    """BUG-290053d1 (Route 7 round the Underground Path's hut): walked cells FireRed draws on one level (joined, one elevation, no ledge or stairs between) get one
    height, the commonest of them: a small patch of them lying more than TRENCH under it (no more than PIT_CELLS) is lifted to it, and with it the blocked ground
    beside the patch that lies as low, up to PATCH_REACH cells out (Route 7: to the map's edge). A larger low stretch is Let's Go's own slope and stays. Lifted samples join `mark`. Returns them."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if not fm.get('cells') or not fm.get('behaviors'):
        return set()
    at = lambda c: [(i, j) for j in range(c[1] * res, (c[1] + 1) * res) for i in range(c[0] * res, (c[0] + 1) * res)]
    level = {(x, z): sum(grid[j][i] for i, j in at((x, z))) / (res * res) for z in range(h) for x in range(w)}
    walked = {c for c in level if fm['tiles'][c[1]][c[0]] not in 'XWL' and walkable(fm, *c) and fm['behaviors'][c[1] * w + c[0]] != 0x2A
              and fm['cells'][c[1] * w + c[0]] >> 12 not in (0, 15)}
    near = lambda c: ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))
    elevation = lambda c: fm['cells'][c[1] * w + c[0]] >> 12

    def patch(start, take):
        got, todo = {start}, [start]
        while todo:
            c = todo.pop()
            for n in near(c):
                if n in level and n not in got and take(c, n):
                    got.add(n)
                    todo.append(n)
        return got

    laid, seen = set(), set()
    for start in sorted(walked):
        if start in seen:
            continue
        ground = patch(start, lambda a, b: b in walked and elevation(a) == elevation(b))
        seen |= ground
        counted = [round(level[c], 1) for c in ground]
        usual = max(sorted(set(counted)), key=counted.count)
        low = {c for c in ground if level[c] < usual - TRENCH}
        done = set()
        for c in sorted(low):
            if c in done:
                continue
            here = patch(c, lambda a, b: b in low)
            done |= here
            if len(here) > PIT_CELLS:
                continue
            beside, rim = set(), set(here)
            for _ in range(PATCH_REACH):
                rim = {n for p in rim for n in near(p) if n in level and n not in beside and fm['tiles'][n[1]][n[0]] == 'X' and level[n] < usual - TRENCH}
                beside |= rim
            for p in here | beside:
                for i, j in at(p):
                    if grid[j][i] < usual:
                        grid[j][i] = usual
                        mark[j][i] = True
                        laid.add((i, j))
    return laid


def lay_closed_pits(fm, mark, grid, res):
    """Route 7's moat round the Underground Path's hut: blocked cells that lie together more than TRENCH under EVERY cell round them, with walked ground on that rim,
    are no land of FireRed's: they take the walked rim's level and their samples join `mark`. A drop with lower land beyond it, water, and a pit that reaches the
    map's edge stay. Returns the samples."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    at = lambda c: [(i, j) for j in range(c[1] * res, (c[1] + 1) * res) for i in range(c[0] * res, (c[0] + 1) * res)]
    level = {(x, z): sum(grid[j][i] for i, j in at((x, z))) / (res * res) for z in range(h) for x in range(w)}
    walked = lambda c: fm['tiles'][c[1]][c[0]] not in 'XW' and walkable(fm, *c)
    laid, seen = set(), set()
    for start in sorted(level):
        if start in seen or fm['tiles'][start[1]][start[0]] != 'X':
            continue
        near = lambda c: [n for n in ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))]
        beside = [level[n] for n in near(start) if n in level and walked(n)]
        floor = max(beside) if beside else None
        if floor is None or level[start] >= floor - TRENCH:
            continue
        pit, todo, rim, open_ = {start}, [start], [], False
        while todo and not open_:
            c = todo.pop()
            for n in near(c):
                if n not in level:
                    open_ = True
                elif n in pit:
                    continue
                elif fm['tiles'][n[1]][n[0]] == 'X' and level[n] < floor - TRENCH:
                    pit.add(n)
                    todo.append(n)
                else:
                    rim.append(n)
            open_ = open_ or len(pit) > PIT_CELLS
        seen |= pit
        low = max(level[c] for c in pit)
        if open_ or any(fm['tiles'][c[1]][c[0]] == 'W' or level[c] <= low + TRENCH for c in rim):
            continue
        floor = max(level[c] for c in rim if walked(c))
        for c in pit:
            for i, j in at(c):
                if grid[j][i] < floor:
                    grid[j][i] = floor
                    mark[j][i] = True
                    laid.add((i, j))
    return laid


def _lay_channels(mark, grid, res, walked):
    """The runs of samples along a row or a column, two cells long at most, that lie more than TRENCH under the sample at each end, the two ends level with each
    other and every sample from end to end `walked`: they take the lower end's level. Read from the heights as they came, so neither pass feeds the other."""
    H, W = len(grid), len(grid[0])
    was = [row[:] for row in grid]
    laid = set()
    lines = [[(i, j) for i in range(W)] for j in range(H)] + [[(i, j) for j in range(H)] for i in range(W)]
    for line in lines:
        ys = [was[j][i] for i, j in line]
        on = [walked(i, j) for i, j in line]
        a = 0
        while a < len(line) - 2:
            end = None
            for b in range(a + 1, min(len(line), a + 2 * res + 2)):
                if not (on[a] and on[b]):
                    break
                if ys[b] > ys[a] - 0.05:      # back up: the far side, or a rise over the near one
                    end = b
                    break
            if end is not None and end > a + 1 and abs(ys[end] - ys[a]) < 0.1:
                low = min(ys[a], ys[end])
                if low - min(ys[a + 1:end]) > TRENCH:
                    for i, j in line[a + 1:end]:
                        if grid[j][i] < low:
                            grid[j][i] = low
                            mark[j][i] = True
                            laid.add((i, j))
                a = end
            else:
                a += 1
    return laid


def sunk_parts(parts, src_face, dst_face, k, dy, ground, kx=1.0, kz=1.0):
    """R3: [(node name, depth)] for the parts of a placed building that have a vertex below the final ground under it (depth: the
    deepest, cells), the worst first: below means lower than `ground` there at all (`ground` is terrain.sample_lerp: where the samples round a point
    are equal it is that value exactly, so a vertex on ground set to its own height is not below it). A light-table sheet (a doormat, a step) lies on
    the ground and is not counted."""
    worst = {}
    for p in parts:
        for n, tri in p['tris']:
            if scenery_kinds.kind(n) == 'walk':
                continue
            for v in tri:
                x, y, z = _world(v, src_face, dst_face, k, dy, kx, kz)
                d = ground(x, z) - y
                if d > 0 and d > worst.get(n, 0.0):
                    worst[n] = d
    return sorted(worst.items(), key=lambda kv: -kv[1])


STOP_EVERY = 512      # setup-speed: the triangles sampled between two looks at whether a cell is covered already (`first_only`)
_FIRST_ONLY = False


@contextlib.contextmanager
def first_only(on=True):
    """setup-speed: inside, `placed_cells` answers a caller that only asks WHETHER a placement covers a cell (it throws a covering one away whole): it stops
    sampling at the first covered cell. A context, not an argument: the tests that stand a made-up measure in for `placed_cells` keep its arguments.
    A number `on`: the caller only asks whether fewer cells than that are covered (a best fit it must beat): sampling stops once that many are."""
    global _FIRST_ONLY
    was, _FIRST_ONLY = _FIRST_ONLY, on
    try:
        yield
    finally:
        _FIRST_ONLY = was


def placed_cells(parts, src_face, dst_face, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0, closed=(), tall=False, taken=(), apron=(), walked_only=True):
    """SF-4a: the cells one walks on (other than `free`, the entry's own) that a building covers half or more of with
    its standing triangles, placed so its door's face `src_face` lands on `dst_face` and scaled by k on all axes
    about it, standing on `ground`. SF-4d: and each cell of `closed` (the cells one comes out of the entry onto) that its standing
    triangles close round (`walled_in`): a house's walls stand round the cell, not on it, and it has no floor. SF-4e (a stand-in):
    `tall` counts its roofs, eaves and decks at any height too (`_placed_samples`), except over the cells of `apron` (its own way out
    and the cells in front of its door), where only what stands at walking height counts, as SF-4a's measure has it; and the cells of
    `taken` (another building placed on the map stands there) count as cells one walks on. `walked_only`: R-15a's lift (`sill_dy`), the
    ground under the cells one walks on; False, R-15's, the ground under every foundation vertex (next/0.17.0's rule, for the bound:
    `import_letsgo_field.place_building` base). Returns (cells, dy: the height to add after scaling)."""
    walk = walked(fm) if walked_only else None
    free, taken, apron = set(free), set(taken), set(apron)
    half = world_fit.SUB ** 2 / 2

    def covered(samples, over):
        return {c for c in set(samples) | set(over) if c not in free and (walkable(fm, *c) or c in taken)
                and len((samples if c in apron else over).get(c, ())) >= half}
    # setup-speed (inside `first_only`): for a caller that throws a covering placement away whole. Samples only add up, so a cell covered by the triangles so far is covered by
    # all of them: the cells then returned are some of the cells, never none where there are some, and none only after every triangle was sampled.
    stop = (lambda samples, over: len(covered(samples, over)) >= _FIRST_ONLY) if _FIRST_ONLY else None
    if tall:
        samples, over, dy = _placed_samples(parts, src_face, dst_face, k, ground, low, kx, kz, both=True, walk=walk, stop=stop)
    else:
        samples, dy = _placed_samples(parts, src_face, dst_face, k, ground, low, kx, kz, walk=walk, stop=(lambda s_, o_: stop(s_, s_)) if stop else None)
        over = samples
    cells = covered(samples, over)
    if closed and not (_FIRST_ONLY and len(cells) >= _FIRST_ONLY):
        cells |= {c for c in walled_in(samples, closed) if c not in free and walkable(fm, *c)}
    return sorted(cells), dy


def placed_box_cells(parts, src_face, dst_face, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0, walked_only=True):
    """low-pieces-left (1.3.1): the cells one walks on whose body box (`body_box_cells`: the middle half of the cell, BODY_LOW to BODY_HIGH over the ground) a placed
    building reaches into, placed as `placed_cells` places it (door face on `dst_face`, scaled by k, standing on `ground`). A roof's eave or a gate's wall that reaches 0.04 to 0.24
    over the edge of a cell stands in a player's way. Returns (cells, dy)."""
    if low is None:
        low = min(v[1] for p in parts for _, tri in p['tris'] for v in tri)
    dy = sill_dy(parts, src_face, dst_face, k, ground, low, walked(fm) if walked_only else None)
    arrays = [_tri_arrays(p['tris']) for p in parts] if getattr(ground, 'many', None) is not None else [None]
    if all(a is not None for a in arrays):
        # in arrays: each triangle placed by the same operations on each float (as `_placed_samples` places them), the body box asked of them whole
        import numpy as np
        pieces = []
        for a in arrays:
            W = a[2][~a[3]]
            if len(W):
                pieces.append(np.stack([dst_face[0] + k * kx * (W[:, :, 0] - src_face[0]), k * W[:, :, 1] + dy, dst_face[1] + k * kz * (W[:, :, 2] - src_face[1])], axis=2))
        return sorted(body_box_cells(np.concatenate(pieces) if pieces else np.zeros((0, 3, 3)), ground, 0.0, fm, free)), dy
    placed = []
    for p in parts:
        for n, tri in p['tris']:
            if scenery_kinds.kind(n) == 'walk':
                continue
            placed.append([(dst_face[0] + k * kx * (v[0] - src_face[0]), k * v[1] + dy, dst_face[1] + k * kz * (v[2] - src_face[1])) for v in tri])
    return sorted(body_box_cells(placed, ground, 0.0, fm, free)), dy


def walled_in(samples, cells=None):
    """SF-4d: the cells a placed building's standing samples (`_placed_samples`: {cell: {(sample x, sample z)}}) close round: from outside
    the box of every sample, a walk from sample to sample (four ways) that never crosses a standing sample; a cell half or more of whose
    samples it cannot reach is inside the building, under its walls or between them (BUG-487cc81a: the cell one stepped out of Celadon
    Mansion's back door onto stood inside a stand-in house's four walls, with no wall or floor on it, and SF-4a counted it free). An opening
    in the walls at the ground (an arch, a gate's passage) lets the walk in. `cells`: only these are looked at (None: every cell of the box)."""
    sub = world_fit.SUB
    wall = set().union(*samples.values()) if samples else set()
    if not wall:
        return set()
    x0, x1 = min(s[0] for s in wall) - 1, max(s[0] for s in wall) + 1
    z0, z1 = min(s[1] for s in wall) - 1, max(s[1] for s in wall) + 1
    if cells is not None:
        cells = {tuple(c) for c in cells if x0 <= c[0] * sub + sub - 1 and c[0] * sub <= x1 and z0 <= c[1] * sub + sub - 1 and c[1] * sub <= z1}
        if not cells:
            return set()
    seen = {(x0, z0)}
    todo = [(x0, z0)]
    while todo:
        a, b = todo.pop()
        for n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
            if x0 <= n[0] <= x1 and z0 <= n[1] <= z1 and n not in seen and n not in wall:
                seen.add(n)
                todo.append(n)
    look = cells if cells is not None else {(sx // sub, sz // sub) for sx in range(x0, x1 + 1) for sz in range(z0, z1 + 1)}
    out = set()
    for cx, cz in look:
        shut = sum(1 for sx in range(cx * sub, cx * sub + sub) for sz in range(cz * sub, cz * sub + sub)
                   if x0 <= sx <= x1 and z0 <= sz <= z1 and (sx, sz) not in seen)
        if shut >= sub * sub / 2:
            out.add((cx, cz))
    return out


def covered_cells(parts, src_face, dst_face, k, ground, low=None, kx=1.0, kz=1.0, tall=False, fm=None):
    """Every cell, one walks on or not, that a building placed as `placed_cells` places it covers half or more of with its standing
    triangles: its footprint on FireRed's grid, by the same measure (field-footprints.json). `tall`: by every triangle standing above
    a quarter tile, at any height (`_placed_samples`). `fm`: the map, for R-15a's lift (`sill_dy`) as `placed_cells` gives it."""
    samples, _ = _placed_samples(parts, src_face, dst_face, k, ground, low, kx, kz, tall, walk=walked(fm) if fm else None)
    return sorted(c for c, ss in samples.items() if len(ss) >= world_fit.SUB ** 2 / 2)


_TRI_ARRAYS = {}       # id(a part's triangle list) -> (the list, its length, vertices (N, 3, 3), 'walk' mask (N,), centres or None): a pure function of the list, held WITH it so its id cannot be reused
_TRI_HELD = 0          # triangles held in `_TRI_ARRAYS`; past _TRI_CAP the table is emptied, so a map holds at most this many triangles' arrays (eight workers share the PC's memory)
_TRI_CAP = 400000


def _tri_arrays(tris):
    """(vertices (N, 3, 3) as floats, mask of the triangles of kind 'walk') of a part's triangle list [(material, (v, v, v))], made once for the list and kept
    (bounded): the arrays the placement is judged by. None when a coordinate is not a plain float (the caller then measures by the plain code)."""
    global _TRI_HELD
    e = _TRI_ARRAYS.get(id(tris))
    if e is not None and e[0] is tris and e[1] == len(tris):
        return e
    import numpy as np
    if tris and not (type(tris[0][1][0][0]) in (float, int) and type(tris[0][1][2][2]) in (float, int)):
        return None
    if _TRI_HELD + len(tris) > _TRI_CAP:
        _TRI_ARRAYS.clear()
        _TRI_HELD = 0
    V = np.array([tri for _, tri in tris], dtype=float).reshape(len(tris), 3, 3)
    walk = np.array([scenery_kinds.kind(n) == 'walk' for n, _ in tris], dtype=bool)
    e = _TRI_ARRAYS[id(tris)] = (tris, len(tris), V, walk, None)
    _TRI_HELD += len(tris)
    return e


def _tri_centres(tris):
    """(x, z, y) of the centre of every triangle of a part's list, as `sum(v[i] for v in tri) / 3` makes them, in arrays (kept with the list's arrays); None
    when the list's coordinates are no plain floats."""
    e = _tri_arrays(tris)
    if e is None:
        return None
    if e[4] is None:
        V = e[2]
        e = _TRI_ARRAYS[id(tris)] = e[:4] + (((V[:, 0, 0] + V[:, 1, 0] + V[:, 2, 0]) / 3, (V[:, 0, 2] + V[:, 1, 2] + V[:, 2, 2]) / 3,
                                              (V[:, 0, 1] + V[:, 1, 1] + V[:, 2, 1]) / 3),)
    return e[4]


def past_the_warp(parts, src_face, dst_face, k, ground, fm, cells, at, opening, kx=1.0, kz=1.0):
    """safari-center-tan-sheet (BUG-bab8a30e): a way out one walks into (its arrow points the way the building's door faces, so the building stands on the
    walker's side) whose building walls in cells FireRed walks stands past the warp instead, mirrored over the cells' far side: its door faces the walker and
    FireRed draws its roof there. Returns {dst, kxz, axis (0 = x, 2 = z), plane} of the mirrored placement, or None (not such a way out, nothing walled in,
    or the mirror walls cells in too)."""
    behaviours, w = fm.get('behaviors') or [], len(fm['tiles'][0])
    arrows = {world_fit.ARROW_WARPS[b] for b in (behaviours[z * w + x] for x, z in cells if behaviours) if b in world_fit.ARROW_WARPS}
    if arrows != {opening}:
        return None
    inside = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c not in 'XW'} - {tuple(c) for c in cells}

    def shut(dst, ax, az):      # (the tall measure: a house with a door in its front is open at walking height; its roof covers the cells all the same)
        return walled_in(_placed_samples(parts, src_face, dst, k, ground, None, ax, az, tall=True, walk=walked(fm))[0], inside)

    if not shut(dst_face, kx, kz):
        return None
    step = {'up': -0.5, 'down': 0.5, 'left': -0.5, 'right': 0.5}[opening]
    i = 0 if opening in ('left', 'right') else 1
    plane = at[i] + step
    dst = tuple(2 * plane - v if n == i else v for n, v in enumerate(dst_face))
    kxz = (-kx, kz) if i == 0 else (kx, -kz)
    if shut(dst, *kxz):
        return None
    return dict(dst=dst, kxz=kxz, axis=0 if i == 0 else 2, plane=plane)


def _placed_samples(parts, src_face, dst_face, k, ground, low, kx, kz, tall=False, both=False, walk=None, stop=None):
    """The standing samples of a placed building by cell, and its dy (`placed_cells`). `tall` (SF-4e, a stand-in's measure): every
    triangle with any part more than a quarter tile above the ground counts, its walls at any height and the whole of every roof, deck
    and eave over the cells it spans (the Safari Zone's gatehouse stand-in had only roof and deck, 1.5 to 4.7 up, over six rows one
    walks on and the Pokemon Center's front, and the walls between HIGH and HEAD saw none of it). Without `tall`, SF-4a's measure: what
    stands at walking height (between HIGH and HEAD; with STRICT_PLACED, the whole of a triangle not wholly above head height). `both`:
    the two measures in one pass, (walking height, tall, dy).
    With a ground that answers many places at once (`ground.many`, terrain.FrozenGridGround) every triangle is placed, its centre's ground read and
    its heights tested in arrays, the same arithmetic on each float as `_placed_samples_py`'s, and only the triangles that count anything are
    sampled (in their order, so every set is made by the same inserts); any other ground is measured by that plain code."""
    many = getattr(ground, 'many', None)
    if many is None:
        return _placed_samples_py(parts, src_face, dst_face, k, ground, low, kx, kz, tall, both, walk)
    import numpy as np
    arrays = [_tri_arrays(p['tris']) for p in parts]
    if any(a is None for a in arrays):
        return _placed_samples_py(parts, src_face, dst_face, k, ground, low, kx, kz, tall, both, walk)
    if low is None:
        low = min(float(a[2][:, :, 1].min()) for a in arrays if len(a[2]))
    dy = sill_dy(parts, src_face, dst_face, k, ground, low, walk)
    samples, over = {}, {}
    sub, high, head, overhead = world_fit.SUB, world_fit.HIGH, world_fit.WALK_TOP, world_fit.OVERHEAD
    kkx, kkz = k * kx, k * kz
    low_too = not tall or both
    over_too = tall or both
    for a in arrays:
        V, is_walk = a[2], a[3]
        if not len(V):
            continue
        W = V[~is_walk]
        if not len(W):
            continue
        tx = dst_face[0] + kkx * (W[:, :, 0] - src_face[0])
        ty = k * W[:, :, 1] + dy
        tz = dst_face[1] + kkz * (W[:, :, 2] - src_face[1])
        g = many((tx[:, 0] + tx[:, 1] + tx[:, 2]) / 3, (tz[:, 0] + tz[:, 1] + tz[:, 2]) / 3)
        top, bottom = ty.max(axis=1) - g, ty.min(axis=1) - g
        above = top > high
        count = np.zeros(len(W), dtype=bool)
        if low_too:
            count |= above & (bottom < head)
            if STRICT_PLACED:
                count |= above & (bottom <= overhead)
        if over_too:
            count |= above
        picked = np.nonzero(count)[0]
        for first in range(0, len(picked), STOP_EVERY if stop else max(1, len(picked))):
            pick = picked[first:first + STOP_EVERY] if stop else picked
            if low_too:
                # the triangles low_samples samples at all (it passes over one wholly at head height or above): every point of them in arrays, the same points
                # (world_fit.low_samples_many); a cell's samples are a set, so the order they are put in does not matter to anything that reads them
                band = pick[(above & (bottom < head))[pick]]
                if len(band):
                    tri_xyz = np.stack([tx[band], ty[band], tz[band]], axis=2)
                    sx, sz = world_fit.low_samples_many(tri_xyz, g[band])
                    if len(sx):
                        lo_x, lo_z = int(sx.min()), int(sz.min())
                        width = int(sz.max()) - lo_z + 1
                        for code in np.unique((sx - lo_x) * width + (sz - lo_z)).tolist():
                            x, z = lo_x + code // width, lo_z + code % width
                            samples.setdefault((x // sub, z // sub), set()).add((x, z))
            txs, tys, tzs = tx[pick].tolist(), ty[pick].tolist(), tz[pick].tolist()
            for q, tq, bq in zip(range(len(pick)), top[pick].tolist(), bottom[pick].tolist()):
                if not ((low_too and STRICT_PLACED and tq > high and bq <= overhead) or (over_too and tq > high)):
                    continue
                t = [(txs[q][0], tys[q][0], tzs[q][0]), (txs[q][1], tys[q][1], tzs[q][1]), (txs[q][2], tys[q][2], tzs[q][2])]
                if low_too and STRICT_PLACED and tq > high and bq <= overhead:
                    for sx, sz in world_fit.tri_samples(t):
                        samples.setdefault((sx // sub, sz // sub), set()).add((sx, sz))
                if over_too and tq > high:
                    for sx, sz in world_fit.tri_samples(t):
                        over.setdefault((sx // sub, sz // sub), set()).add((sx, sz))
            if stop and stop(samples, over):
                return (samples, over, dy) if both else ((over if tall else samples), dy)
    if both:
        return samples, over, dy
    return (over if tall else samples), dy


def _placed_samples_py(parts, src_face, dst_face, k, ground, low, kx, kz, tall=False, both=False, walk=None):
    """The standing samples of a placed building by cell, and its dy (`placed_cells`). `tall` (SF-4e, a stand-in's measure): every
    triangle with any part more than a quarter tile above the ground counts, its walls at any height and the whole of every roof, deck
    and eave over the cells it spans (the Safari Zone's gatehouse stand-in had only roof and deck, 1.5 to 4.7 up, over six rows one
    walks on and the Pokemon Center's front, and the walls between HIGH and HEAD saw none of it). Without `tall`, SF-4a's measure: what
    stands at walking height (between HIGH and HEAD; with STRICT_PLACED, the whole of a triangle not wholly above head height). `both`:
    the two measures in one pass, (walking height, tall, dy)."""
    if low is None:
        low = min(v[1] for p in parts for _, tri in p['tris'] for v in tri)
    dy = sill_dy(parts, src_face, dst_face, k, ground, low, walk)
    samples, over = {}, {}
    for p in parts:
        for n, tri in p['tris']:
            if scenery_kinds.kind(n) == 'walk':
                continue        # S-22: a light-table sheet lies on the ground it is over: floor, not a wall
            t = [(dst_face[0] + k * kx * (v[0] - src_face[0]), k * v[1] + dy, dst_face[1] + k * kz * (v[2] - src_face[1])) for v in tri]
            cx, cz = sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3
            g = ground(cx, cz)
            top, bottom = max(v[1] for v in t) - g, min(v[1] for v in t) - g
            if not tall or both:
                for sx, sz in world_fit.low_samples(t, g):
                    samples.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
                if STRICT_PLACED and top > world_fit.HIGH and bottom <= world_fit.OVERHEAD:
                    # maps batch 1: a roof or a porch the report counts (a whole triangle standing above a quarter tile, not wholly above head height)
                    for sx, sz in world_fit.tri_samples(t):
                        samples.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
            if (tall or both) and top > world_fit.HIGH:
                for sx, sz in world_fit.tri_samples(t):
                    over.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
    if both:
        return samples, over, dy
    return (over if tall else samples), dy


PIN_SCALES = (0.95, 0.9, 0.85)      # D-595: a door-placed building is scaled down along ONE axis about its door face, by at most 15%


def pinned_axes():
    """D-595 (a): the (kx, kz) pairs of a pinned fit, the smallest change first: one axis at a time, width (x) then depth (z) of each size."""
    return [(a, 1.0) if i == 0 else (1.0, a) for a in PIN_SCALES for i in (0, 1)]


FIT_SHIFTS = tuple(i * 0.5 for i in range(-4, 5))        # SF-14: a footprint fit moves a building by up to two cells
FIT_SCALES = (1.0, 0.85, 0.9, 0.95, 1.05, 1.1, 1.15)    # ... and scales it along ONE axis by up to 15%
# Every behaviour that is water (lane_fit.SURFABLE: ponds, deep and fast water, waterfall, currents) and shallow and underwater: cells the map's letters
# may call land ('.') where the sea is drawn all the same, and that the cut therefore keeps the sea over.
WET_BEHAVIOURS = (0x10, 0x11, 0x12, 0x13, 0x15, 0x16, 0x17, 0x1A, 0x1B, 0x50, 0x51, 0x52, 0x53)
DOOR_BEHAVIOURS = (96, 98, 99, 101)                      # a door or warp cell under a building's face is not a fault


def building_clusters(parts, strict=False):
    """SF-14: the building parts side by side (their boxes within a quarter tile of each other) as one building: [[part]]. `strict`
    (maps batch 1): the steps, thresholds and roofs a building draws with a `walk` material are its own too: each such part joins the one
    building its box touches most (it never joins two buildings, and a `walk` part touching none is nobody's)."""
    # (a part the model draws as a prop but is as big as a house is one of its walls: the gate, lab and dojo parts of Saffron)
    solid = lambda p: p['kind'] in ('building', 'door') or (p['kind'] == 'prop' and max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) >= 1.5)
    walk = [p for p in parts if strict and p['kind'] == 'walk' and not world_fit.walk_through(p.get('path') or '') and 'fence' not in (p.get('path') or '').lower()
            and max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) <= 8.0]
    parts = [p for p in parts if solid(p)]
    parent = list(range(len(parts)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for i, a in enumerate(parts):
        for j in range(i + 1, len(parts)):
            b = parts[j]
            if a['bbox'][0] - 0.25 <= b['bbox'][1] and b['bbox'][0] - 0.25 <= a['bbox'][1]                     and a['bbox'][2] - 0.25 <= b['bbox'][3] and b['bbox'][2] - 0.25 <= a['bbox'][3]:
                parent[find(j)] = find(i)
    out = {}
    for i, p in enumerate(parts):
        out.setdefault(find(i), []).append(p)

    def overlap(a, b):
        return max(0.0, min(a[1], b[1]) - max(a[0], b[0]) + 0.25) * max(0.0, min(a[3], b[3]) - max(a[2], b[2]) + 0.25)
    for w in walk:
        best = max(out.items(), key=lambda kv: max(overlap(w['bbox'], q['bbox']) for q in kv[1]), default=None)
        if best is not None and max(overlap(w['bbox'], q['bbox']) for q in best[1]) > 0:
            best[1].append(w)
    return list(out.values())


def _cover_points(cluster, ground, strict, low=False):
    """The standing samples (tiles) of a cluster of parts that the report counts against an open cell (`_cover`). `low` (SF-15, BUG-f7011e49):
    the census's own sampler (`world_fit.low_samples`, every square a point of the triangle falls in), not the squares whose middle lies in the
    triangle's plan outline: a steep crown card has almost no plan area and the plan sampler never sees it."""
    pts = []
    for p in cluster:
        for n, tri in p['tris']:
            if strict and (world_fit.walk_through(p.get('path') or '') or 'fence' in (p.get('path') or '').lower()):
                continue
            if not strict and scenery_kinds.kind(n) == 'walk':
                continue
            g = ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
            if low:
                pts += [((sx + 0.5) / world_fit.SUB - 0.5, (sz + 0.5) / world_fit.SUB - 0.5) for sx, sz in world_fit.low_samples(tri, g)]
                continue
            if max(v[1] for v in tri) - g > world_fit.HIGH and min(v[1] for v in tri) - g <= world_fit.OVERHEAD:
                # what the report counts against an open cell: standing above a quarter tile, not wholly above head height
                pts += [((sx + 0.5) / world_fit.SUB - 0.5, (sz + 0.5) / world_fit.SUB - 0.5) for sx, sz in world_fit.tri_samples(tri)]
    return pts


def cover_cells(cluster, ground, strict=False):
    """Every cell, one walks on or not, that a cluster of building parts covers by `_cover`'s measure as it stands (more than half of the
    cell's samples): its footprint on FireRed's grid (field-footprints.json). This is the measure of the doorless fit (`_cover`), the one that
    decides whether such a cluster stands on a cell; a building at an entry is measured by `covered_cells`, the placement's own (half or more)."""
    count = {}
    for x, z in set(_cover_points(cluster, ground, strict)):
        c = (math.floor(x + 0.5), math.floor(z + 0.5))
        count[c] = count.get(c, 0) + 1
    return sorted(c for c, n in count.items() if n > world_fit.SUB ** 2 / 2)


def _cover(cluster, fm, ground, free, cx=None, cz=None, strict=False, low=False):
    """The open-cell cover of a cluster of parts: (cells_at(dx, dz, kx, kz), cx, cz, pts); None with no standing sample. `strict` (maps
    batch 1): the report's own measure, every triangle but a walk-through one (tall grass, flowers) or a fence: a gate's roof and steps
    are drawn with a `walk` material and stand over the cells one walks on all the same."""
    import numpy as np
    pts = _cover_points(cluster, ground, strict, low)
    if not pts:
        return None
    pts = np.array(sorted(set(pts)), dtype=float)
    xs0 = [p['bbox'][0] for p in cluster] + [p['bbox'][1] for p in cluster]
    zs0 = [p['bbox'][2] for p in cluster] + [p['bbox'][3] for p in cluster]
    if cx is None:
        cx, cz = (min(xs0) + max(xs0)) / 2, (min(zs0) + max(zs0)) / 2
    free = set(free)
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    beyond = fm.get('beyond', ())
    ok = np.array([[(0 <= x < w and 0 <= z < h and fm['tiles'][z][x] not in 'XW' or (x, z) in beyond) and (x, z) not in free for x in range(-2, w + 2)]
                   for z in range(-2, h + 2)], dtype=bool)

    def cells_at(dx, dz, kx, kz):
        x = cx + kx * (pts[:, 0] - cx) + dx
        z = cz + kz * (pts[:, 1] - cz) + dz
        ci = np.floor(x + 0.5).astype(int) + 2
        cj = np.floor(z + 0.5).astype(int) + 2
        good = (ci >= 0) & (ci < w + 4) & (cj >= 0) & (cj < h + 4)
        key = cj[good] * (w + 4) + ci[good]
        uniq, cnt = np.unique(key, return_counts=True)
        need = world_fit.SUB ** 2 / 2 / (kx * kz)
        return sum(1 for k, c in zip(uniq.tolist(), cnt.tolist()) if (c >= need if low else c > need) and ok[k // (w + 4), k % (w + 4)])
    return cells_at, cx, cz


def footprint_fit(cluster, fm, ground, free=(), strict=False):
    """SF-14 (the footprint fit of a building no door places): a building whose standing walls cover a cell one walks on is moved
    by up to two cells and scaled along one axis by up to 15% (about its middle) to the placement that covers the fewest such
    cells (`free`: door cells, never counted); 0 left is a fit. Returns dict(dx, dz, kx, kz, cx, cz, before, after, parts) with the
    smallest change that reaches the fewest cells, or None when the building covers none to begin with."""
    cov = _cover(cluster, fm, ground, free, strict=strict)
    if cov is None:
        return None
    cells_at, cx, cz = cov
    before = cells_at(0, 0, 1, 1)
    if before == 0:
        return None
    best = None
    for kx, kz in [(a, 1.0) for a in FIT_SCALES] + [(1.0, a) for a in FIT_SCALES[1:]]:
        for dx in FIT_SHIFTS:
            for dz in FIT_SHIFTS:
                n = cells_at(dx, dz, kx, kz)
                cost = (n, abs(dx) + abs(dz) + 10 * (abs(kx - 1) + abs(kz - 1)))
                if best is None or cost < best[0]:
                    best = (cost, dict(dx=dx, dz=dz, kx=kx, kz=kz))
    out = dict(best[1], cx=cx, cz=cz, before=before, after=best[0][0], parts=[p['key'] for p in cluster])
    return out


ROOF_REACH = 0.3     # a trunk with a building over it and over this far round it stands inside the building, not under an eave


def roof_index(houses):
    """{(x, z) whole tile: [(number, triangle)]} of the buildings' triangles, each under every tile its box reaches: built once for a map's trees."""
    out = {}
    for i, tri in enumerate(tri for p in houses for _, tri in p['tris']):
        for x in range(math.floor(min(v[0] for v in tri) - 0.001), math.floor(max(v[0] for v in tri) + 0.001) + 1):
            for z in range(math.floor(min(v[2] for v in tri) - 0.001), math.floor(max(v[2] for v in tri) + 0.001) + 1):
                out.setdefault((x, z), []).append((i, tri))
    return out


def trunk_spot(parts):
    """(trunk parts, x, z): where a tree stands (its `miki` parts, else all)."""
    trunks = [p for p in parts if any('miki' in (n or '').lower() for n, _ in p['tris'])] or parts
    return trunks, sum(p['centre'][0] for p in trunks) / len(trunks), sum(p['centre'][1] for p in trunks) / len(trunks)


def roof_near(index, x, z, reach=ROOF_REACH):
    """The triangles of `index` that can lie over (x, z) or a point `reach` round it."""
    got = {}
    for gx in range(math.floor(x - reach), math.floor(x + reach) + 1):
        for gz in range(math.floor(z - reach), math.floor(z + reach) + 1):
            got.update(index.get((gx, gz), ()))
    return [got[i] for i in sorted(got)]


def tree_under_roof(parts, houses, reach=ROOF_REACH, index=None):
    """A town tree that stands inside a building (Celadon's store front: a Let's Go street tree whose trunk the placed store covers, its crown
    coming out of the wall as a loose bush; Route 8's gate: the leaves hung in the doorway): a building triangle higher than the trunk lies
    over the trunk's middle and over the four points `reach` tiles round it. A tree beside a house, or under its eaves, has at least one of
    them open. The crown may stand above the roof (the gate's tree does): the trunk says where the tree stands."""
    trunks, tx, tz = trunk_spot(parts)
    near = roof_near(index, tx, tz, reach) if index is not None else [tri for p in houses for _, tri in p['tris']]
    if not near:
        return False
    top = max(v[1] for p in trunks for _, tri in p['tris'] for v in tri)
    return _well_under([tri for tri in near if min(v[1] for v in tri) > top], tx, tz, reach)


def _well_under(roof, tx, tz, reach):
    """Whether triangles of `roof` lie over (tx, tz) and over the four points `reach` tiles round it."""
    def over(x, z):
        for a, b, c in roof:
            d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
            if abs(d) < 1e-9:
                continue
            l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
            l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
            if min(l1, l2, 1 - l1 - l2) >= -1e-9:
                return True
        return False

    return all(over(tx + dx, tz + dz) for dx, dz in ((0, 0), (reach, 0), (-reach, 0), (0, reach), (0, -reach)))


def roof_array(houses):
    """The buildings' triangles as crown_inside reads them, (N, 3, 3): made once for a map's trees."""
    import numpy as np
    return np.array([tri for p in houses for _, tri in p['tris']], dtype=float).reshape(-1, 3, 3)


def crown_inside(parts, houses, reach=ROOF_REACH, roof=None):
    """leaves-in-gate-doorway: the triangles of a tree that lie inside a building though its trunk does not stand wholly in it (Route 8's gate: the trunk at its
    west wall, the leaves in the doorway): the middle well under a building triangle higher than the leaf itself (tree_under_roof's reach, so what hangs
    outside the wall or under an eave stays)."""
    import numpy as np
    roof = roof_array(houses) if roof is None else roof
    leaves = [tri for p in parts for _, tri in p['tris']]
    if not len(roof) or not leaves:
        return []
    leaf = np.array(leaves, dtype=float)
    x, z = ((leaf[:, 0, i] + leaf[:, 1, i] + leaf[:, 2, i]) / 3 for i in (0, 2))
    lo, hi = roof.min(axis=(0, 1)), roof.max(axis=(0, 1))
    left = np.nonzero((lo[0] <= x) & (x <= hi[0]) & (lo[2] <= z) & (z <= hi[2]))[0]
    if not len(left):
        return []
    top = leaf[:, :, 1].max(axis=1)
    # only the building triangles over the tree's own box can lie over its leaves: a city's thousands of others are never asked
    # (Saffron: every leaf against every triangle of every building held one map for over an hour)
    room = reach + 1e-6
    near = ((roof[:, :, 0].max(axis=1) >= x[left].min() - room) & (roof[:, :, 0].min(axis=1) <= x[left].max() + room)
            & (roof[:, :, 2].max(axis=1) >= z[left].min() - room) & (roof[:, :, 2].min(axis=1) <= z[left].max() + room)
            & (roof[:, :, 1].min(axis=1) > top[left].min()))
    a, b, c = roof[near, 0], roof[near, 1], roof[near, 2]
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    flat = np.abs(d) >= 1e-9
    a, b, c, d = a[flat], b[flat], c[flat], d[flat]
    low = np.minimum(np.minimum(a[:, 1], b[:, 1]), c[:, 1])
    for dx, dz in ((0, 0), (reach, 0), (-reach, 0), (0, reach), (0, -reach)):
        stays = []
        for part in np.array_split(left, len(left) // 256 + 1):
            px, pz = (x[part] + dx)[:, None] - c[:, 0], (z[part] + dz)[:, None] - c[:, 2]
            l1 = ((b[:, 2] - c[:, 2]) * px + (c[:, 0] - b[:, 0]) * pz) / d
            l2 = ((c[:, 2] - a[:, 2]) * px + (a[:, 0] - c[:, 0]) * pz) / d
            over = (np.minimum(np.minimum(l1, l2), 1 - l1 - l2) >= -1e-9) & (low > top[part][:, None])
            stays.append(part[over.any(axis=1)])
        left = np.concatenate(stays)
        if not len(left):
            return []
    return [leaves[i] for i in left.tolist()]


def tree_fit(parts, fm, ground, free=(), strict=False):
    """SF-15: a tree whose trunk stands on a cell FireRed blocks, with parts below head height over a cell one walks on: centred on
    its trunk's cell and scaled down on the ground (x and z, about the cell's middle) by up to 15% to the first scale that leaves
    none. Returns dict(dx, dz, kx, kz, cx, cz, before, after) (after 0 is a fit; the largest scale that reaches the fewest cells
    otherwise), or None when it covers none to begin with."""
    trunks = [p for p in parts if any('miki' in (n or '').lower() for n, _ in p['tris'])] or parts
    tx = sum(p['centre'][0] for p in trunks) / len(trunks)
    tz = sum(p['centre'][1] for p in trunks) / len(trunks)
    cx, cz = float(round(tx)), float(round(tz))
    if not open_under([v for p in parts for _, tri in p['tris'] for v in tri], fm, free):
        return None      # a tree with no open cell under it covers none: not sampled (a forest's trees stand on blocked cells)
    cov = _cover(parts, fm, ground, free, cx, cz, strict=strict, low=True)
    if cov is None:
        return None
    cells_at, _, _ = cov
    before = cells_at(0, 0, 1, 1)
    if before == 0:
        return None
    best = None
    for dx, dz in ((0.0, 0.0), (cx - tx, cz - tz)):
        for k in (1.0, 0.95, 0.9, 0.85):
            n = cells_at(dx, dz, k, k)
            if best is None or n < best[0]:
                best = (n, dict(dx=dx, dz=dz, kx=k, kz=k))
            if n == 0:
                break
        if best[0] == 0:
            break
    return dict(best[1], cx=cx, cz=cz, before=before, after=best[0])


def open_under(points, fm, free=()):
    """Whether a cell one walks on (not one of `free`) lies under the box of `points`: without one, no sample of those triangles can name a cell."""
    if not points:
        return False
    xs, zs = [v[0] for v in points], [v[2] for v in points]
    return any(walkable(fm, x, z) and (x, z) not in free
               for x in range(math.floor(min(xs) + 0.499999), math.floor(max(xs) + 0.500001) + 1)
               for z in range(math.floor(min(zs) + 0.499999), math.floor(max(zs) + 0.500001) + 1))


KEY_OFF = 0.000013


def tri_key(cx, cz, top):
    """A triangle as `drop` is told it (gf2glb.tri_info: its middle x, z and its top, model units), rounded to a hundredth of a unit, the half-way
    point set off the hundredths' own halves (+0.000013): a cut's keys are made from the placed corners brought back to model units, `drop`'s from the file's
    corners, and a middle on a half hundredth (12580.875) rounded one way here and the other there, so one card of a cut tree stayed drawn (Route 18)."""
    return (round(cx + KEY_OFF, 2), round(cz + KEY_OFF, 2), round(top + KEY_OFF, 2))


def low_crown_cut(parts, fm, ground):
    """SF-15 option A (BUG-f7011e49, the owner's word asked): the triangles of a tree's crown (every part but the trunk, a `miki` material) that
    hang below head height over a cell one walks on, measured with `ground(x, z)` where the tree is drawn (tiles): the triangles to take away.
    The trunk, the rest of the crown and the cell FireRed blocks stay."""
    cut = []
    for p in parts:
        crown = [tri for n, tri in p['tris'] if 'miki' not in (n or '').lower()]
        hit = []
        for tri in crown:
            if not open_under(tri, fm):
                hit.append(False)
                continue
            g = ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
            hit.append(any(walkable(fm, sx // world_fit.SUB, sz // world_fit.SUB) for sx, sz in world_fit.low_samples(tri, g)))
        # BUG-70e70b97: a leaf card (a vertex-joined group of at most CARD_TRIANGLES triangles) goes whole when any triangle of it is cut: a bush on the
        # edge of a walkable cell left the other half of its cards lying about. A larger joined group is a crown surface and keeps the triangle-level cut.
        group = _vertex_groups(crown)
        size = {}
        for gi in group:
            size[gi] = size.get(gi, 0) + 1
        taken = {gi for gi, h in zip(group, hit) if h and size[gi] <= CARD_TRIANGLES}
        cut.extend(tri for tri, h, gi in zip(crown, hit, group) if h or gi in taken)
    return cut


def is_trunk_material(name):
    return any(m in (name or '').lower() for m in ('miki', 'wood', 'shadowtable02'))


def _is_trunk(p):
    return any(is_trunk_material(n) for n, _ in p['tris'])


CARD_TRIANGLES = 8       # BUG-70e70b97: the most triangles of one leaf card (a folded quad has four); a joined group above it is a crown surface


WELD = 0.01      # metres


def _vertex_groups(tris):
    """For each triangle (tiles) the index of its vertex-joined group: triangles that share a corner (to WELD, a centimetre: an exporter's open weld
    leaves faces a few millimetres apart, and a cut by group must not tear such a piece at its rim) are one group."""
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    keys = [[(round(v[0] / WELD), round(v[1] / WELD), round(v[2] / WELD)) for v in tri] for tri in tris]
    seen = set()
    for ks in keys:
        for k in ks[1:]:
            parent[find(k)] = find(ks[0])
        for k in ks:
            if k in seen:
                continue
            seen.add(k)
            for dx in (-1, 0, 1):          # a corner on the edge of a bin joins the neighbour bin's
                for dy in (-1, 0, 1):
                    for dz in (-1, 0, 1):
                        if (dx or dy or dz) and (k[0] + dx, k[1] + dy, k[2] + dz) in parent:
                            parent[find(k)] = find((k[0] + dx, k[1] + dy, k[2] + dz))
    return [find(ks[0]) for ks in keys]


OVER_MIN = world_fit.SUB ** 2 / 2      # the census: a cell is named at 8 of its 16 samples


def _over_cells(sample_sets, fm, free=(), least=None):
    """The cell census over sets of samples (one set per piece): {cell: {index of the piece: its samples there}} for each cell one walks on (not a
    door's, `free`) where the pieces together hold OVER_MIN samples between world_fit.HIGH and head height."""
    free = set(free)
    by_cell = {}
    for i, ss in enumerate(sample_sets):
        for sx, sz in ss:
            by_cell.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), {}).setdefault(i, set()).add((sx, sz))
    return {c: {i: len(s) for i, s in by.items()} for c, by in by_cell.items()
            if walkable(fm, *c) and c not in free and len(set().union(*by.values())) >= (least or OVER_MIN)}


def over_walked(parts, fm, ground, free=(), lift=None, least=None):
    """BUG-2601b098 (OVER-WALKED-CELLS-1221), the one measure: {cell: {part key: its samples there}} for each cell one walks on (not a door's, `free`) under at
    least half of its 16 samples of the `parts` together between 0.25 (world_fit.HIGH) and head height over `ground(x, z)` (where the part is drawn;
    `lift(x, z)`: how far the importer moves a part up whose middle is there, none: not moved), as the census counts. Parts of one key are one piece."""
    by_key = {}
    for p in parts:
        by_key.setdefault(p['key'], set()).update(standing_samples(p, ground, lift(*p['centre']) if lift else 0.0))
    keys = list(by_key)
    named = _over_cells([by_key[k] for k in keys], fm, free, least)
    return {c: {keys[i]: n for i, n in by.items()} for c, by in named.items()}


RUN_GAP = 0.3            # safari-cells part 2: parts of one fence run lie within this of each other (tiles)
RUN_WIDTH = 0.8          # a run is a line: its box is at most this across and twice as long as it is across
SLIVER_MAX = world_fit.SUB * world_fit.SUB // 2 - 1      # 7 of a cell's 16 samples


def moved_part(p, f):
    """A copy of part `p` with the fit `f` of footprint_fit applied to its triangles, box and middle (tiles); `moved` lists the fits
    applied to it (cx, cz, kx, kz, dx, dz), which give the same part again from the model's own."""
    cx, cz, kx, kz, dx, dz = f['cx'], f['cz'], f['kx'], f['kz'], f['dx'], f['dz']
    mv = lambda v: (cx + kx * (v[0] - cx) + dx, v[1], cz + kz * (v[2] - cz) + dz)
    q = dict(p, tris=[(n, tuple(mv(v) for v in tri)) for n, tri in p['tris']])
    xs = [v[0] for _, tri in q['tris'] for v in tri]
    zs = [v[2] for _, tri in q['tris'] for v in tri]
    q['bbox'] = (min(xs), max(xs), min(zs), max(zs))
    q['centre'] = ((q['bbox'][0] + q['bbox'][1]) / 2, (q['bbox'][2] + q['bbox'][3]) / 2)
    # R1: the fits a part was moved by, in order, so that a file naming the part by its key can say where it stands (write_kept).
    q['moved'] = list(p.get('moved', ())) + [[cx, cz, kx, kz, dx, dz]]
    return q


def surfed_cells(fm):
    """pieces-over-water: the water cells one can surf on: a region of FireRed's water (four-neighbour) that has a cell one walks on beside it (a shore one enters it from); a pond
    closed in on all sides by blocked cells is no place anyone is."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    seen, out = set(), set()
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] != 'W' or (x, z) in seen:
                continue
            comp, todo = {(x, z)}, [(x, z)]
            while todo:
                a, b = todo.pop()
                for c in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if 0 <= c[0] < w and 0 <= c[1] < h and fm['tiles'][c[1]][c[0]] == 'W' and c not in comp:
                        comp.add(c)
                        todo.append(c)
            seen |= comp
            if any(walkable(fm, a + i, b + j) for a, b in comp for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                out |= comp
    return out


def water_view(fm):
    """pieces-over-water: the map as the surfer sees it, for the one measure and the moves and cuts of the walked cells: the cells one surfs on (`surfed_cells`) are the cells one walks
    on and every other cell is blocked, so `over_walked`, `fence_cut` and `over_walked_props` run unchanged with the water's surface as the ground. None when no cell is surfed."""
    cells = surfed_cells(fm)
    if not cells:
        return None
    return dict(fm, tiles=[''.join('.' if (x, z) in cells else 'X' for x in range(len(row))) for z, row in enumerate(fm['tiles'])], behaviors=[], warps=[], connections=[])


def water_level(parts):
    """pieces-over-water: the surface a surfer rides at: the height most of the map's water triangles lie at (parts of kind `water`); None when it draws none."""
    count = {}
    for p in parts:
        if p['kind'] == 'water':
            for _, tri in p['tris']:
                y = round(sum(v[1] for v in tri) / 3, 2)
                count[y] = count.get(y, 0) + 1
    return max(count, key=count.get) if count else None


def fence_material_parts(parts, cave=False):
    """Rule 0 (OVER-WALKED-CELLS-1221): the fence a part holds that is not a fence part: a part of another kind (a gate's or a house's) that has triangles of a fence
    MATERIAL is split by material, and its fence triangles are returned as a part of kind fence (the same key and middle) for `fence_cut`. Fence parts are not
    returned: they are cut as they were."""
    out = []
    for p in parts:
        if p['kind'] == 'fence':
            continue
        tris = [(n, t) for n, t in p['tris'] if scenery_kinds.kind(n, cave) == 'fence']
        if tris:
            xs = [v[0] for _, t in tris for v in t]
            zs = [v[2] for _, t in tris for v in t]
            out.append(dict(p, kind='fence', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), low=min(v[1] for _, t in tris for v in t)))
    return out


PROP_STEP = 0.25       # one sample
PROP_REACH = 2.0       # tiles: FIT_SHIFTS' two cells
PROP_OVERLAP = 4       # samples: one row; a planter may lean on a wall, a bench may not stand in a house
PROP_SHIFTS = sorted(((i * PROP_STEP, j * PROP_STEP) for i in range(-8, 9) for j in range(-8, 9) if i or j),
                     key=lambda s: (abs(s[0]) + abs(s[1]), -abs(s[0]), s[0] < 0, s[1] < 0))     # smallest move first, x ahead of z on a tie


def overlap_rise(new, old, others):
    """How many more samples a piece shares with the other kept pieces (`others`) at `new` than it shared at `old`."""
    return len(new & others) - len(old & others)


def _dy_of(t, lift, thing_dy):
    """standing_samples_of's move of each part of `t`: whole by thing_dy for a thing with a standing seat, else by `lift` at the part's middle."""
    whole = thing_dy(t) if thing_dy is not None and t['kind'] in ('tree', 'rock', 'prop') and any(
        scenery_kinds.standing_piece(n) for p in t['parts'] for n, _ in p['tris']) else None
    return lambda p: whole if whole is not None else (lift(*p['centre']) if lift else 0.0)


def _thing_box(t):
    return (min(p['bbox'][0] for p in t['parts']), max(p['bbox'][1] for p in t['parts']), min(p['bbox'][2] for p in t['parts']), max(p['bbox'][3] for p in t['parts']))


BODY_HALF = 0.25       # props-left (1.3.1): RED's body takes the middle half of a cell (0.25 to 0.75 each way) ...
BODY_LOW, BODY_HIGH = 0.25, 1.6      # ... from 0.25 to 1.6 above the ground (this list only)


def _body_box_cells_py(tris, ground, dy=0.0, fm=None, free=()):
    """props-left: the cells one walks on where a triangle of `tris` (tiles) has a point in the space RED's body takes: |x - cell middle| and |z - cell middle| at
    most BODY_HALF, BODY_LOW to BODY_HIGH above the ground (`ground(x, z)` less `dy`). A prop that reaches into it is in a player's way whatever its sample count."""
    out = set()
    step = 0.1
    for tri in tris:
        (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
        if max(ay, by, cy) - (ground((ax + bx + cx) / 3, (az + bz + cz) / 3) - dy) <= BODY_LOW:
            continue
        longest = max(math.dist((ax, ay, az), (bx, by, bz)), math.dist((bx, by, bz), (cx, cy, cz)), math.dist((cx, cy, cz), (ax, ay, az)))
        k = int(max(1, min(48, math.ceil(longest / step))))
        for i in range(k + 1):
            for j in range(k + 1 - i):
                x, y, z = (ax + (bx - ax) * i / k + (cx - ax) * j / k, ay + (by - ay) * i / k + (cy - ay) * j / k, az + (bz - az) * i / k + (cz - az) * j / k)
                c = cell_of(x, z)
                if c in out or abs(x - c[0]) >= BODY_HALF or abs(z - c[1]) >= BODY_HALF:
                    continue
                if BODY_LOW < y - (ground(x, z) - dy) < BODY_HIGH and (fm is None or walkable(fm, *c)) and c not in free:
                    out.add(c)
    return out


_BODY_CHUNK = 400000      # points held in arrays at once by `body_box_cells`


def body_box_cells(tris, ground, dy=0.0, fm=None, free=()):
    """`_body_box_cells_py`'s cells, found in arrays (import clock 1.3.1: a building's body-box measure and a prop's walked a triangle's sample points one by one, each asking
    the ground in plain code). With a ground that answers many places at once (`ground.many`, terrain.FrozenGridGround) every triangle's points are made by the same
    arithmetic on each float, in the same order, and tested in arrays; the cells are a set, so the order does not matter. Any other ground is measured by the plain code."""
    many = getattr(ground, 'many', None)
    if many is None:
        return _body_box_cells_py(tris, ground, dy, fm, free)
    import numpy as np
    T = tris if isinstance(tris, np.ndarray) else np.array(list(tris), dtype=float)      # (N, 3, 3), or the triangles as lists
    if not T.size:
        return set()
    T = T.reshape(-1, 3, 3)
    ax, ay, az, bx, by, bz, cx, cy, cz = (T[:, i, j] for i in range(3) for j in range(3))
    keep = np.nonzero(np.maximum(np.maximum(ay, by), cy) - (many((ax + bx + cx) / 3, (az + bz + cz) / 3) - dy) > BODY_LOW)[0]
    if not len(keep):
        return set()
    steps = {}      # the sample count along the longest side, as the plain code counts it (math.dist per triangle)
    for t, tri in zip(keep.tolist(), T[keep].tolist()):
        (x1, y1, z1), (x2, y2, z2), (x3, y3, z3) = tri
        longest = max(math.dist((x1, y1, z1), (x2, y2, z2)), math.dist((x2, y2, z2), (x3, y3, z3)), math.dist((x3, y3, z3), (x1, y1, z1)))
        steps.setdefault(int(max(1, min(48, math.ceil(longest / 0.1)))), []).append(t)
    found = []
    for k, group in steps.items():
        ij = [(i, j) for i in range(k + 1) for j in range(k + 1 - i)]
        I = np.array([i for i, _ in ij], dtype=float)
        J = np.array([j for _, j in ij], dtype=float)
        per = max(1, _BODY_CHUNK // len(ij))
        for at in range(0, len(group), per):
            g = np.array(group[at:at + per])
            x = ax[g][:, None] + (bx[g] - ax[g])[:, None] * I / k + (cx[g] - ax[g])[:, None] * J / k
            y = ay[g][:, None] + (by[g] - ay[g])[:, None] * I / k + (cy[g] - ay[g])[:, None] * J / k
            z = az[g][:, None] + (bz[g] - az[g])[:, None] * I / k + (cz[g] - az[g])[:, None] * J / k
            ccx, ccz = np.floor(x + 0.5), np.floor(z + 0.5)
            near = (np.abs(x - ccx) < BODY_HALF) & (np.abs(z - ccz) < BODY_HALF)
            x, y, z, ccx, ccz = x[near], y[near], z[near], ccx[near], ccz[near]
            if not len(x):
                continue
            rise = y - (many(x, z) - dy)
            ok = (rise > BODY_LOW) & (rise < BODY_HIGH)
            if ok.any():
                found.append(np.stack([ccx[ok], ccz[ok]], axis=1).astype(np.int64))
    if not found:
        return set()
    cells = np.unique(np.concatenate(found), axis=0).tolist()
    return {(x, z) for x, z in cells if (fm is None or walkable(fm, x, z)) and (x, z) not in free}


LOOSE_SHARE = 10      # a loose piece is at most this share (percent) of its thing's triangles


def loose_box_groups(tris, group, boxcells, dy, foot, total):
    """props-left: of the vertex-joined groups (`group[k]` for `tris[k]`) those that reach into the space RED's body takes and are LOOSE: a small part of the thing
    (at most LOOSE_SHARE percent of its triangles each, not the one that holds its lowest vertex) and at the edge of it: along x or z the group does not lie between
    what stays along the row, so cutting it leaves no gap in it (a fence, a rail). Only a row counts (one side at least twice the other: a block, such as a container, is never
    cut into). The others stay as they are."""
    out = set()
    gs = sorted(set(group))
    if len(gs) < 2:
        return out
    ext = {}
    for g in gs:
        pts = [v for tri, gg in zip(tris, group) if gg == g for v in tri]
        ext[g] = (min(v[0] for v in pts), max(v[0] for v in pts), min(v[2] for v in pts), max(v[2] for v in pts))
    xs = [v[0] for tri in tris for v in tri]
    zs = [v[2] for tri in tris for v in tri]
    lx, lz = max(xs) - min(xs), max(zs) - min(zs)
    if max(lx, lz) < 2 * min(lx, lz):
        return out
    for g in gs:
        mine = [tri for tri, gg in zip(tris, group) if gg == g]
        if g == foot or len(mine) * 100 > LOOSE_SHARE * total or not boxcells(mine, dy):
            continue
        rest = [ext[o] for o in gs if o != g and o not in out]
        a = 0 if lx >= lz else 2          # along the row
        enclosed = bool(rest) and min(r[a] for r in rest) < ext[g][a] and ext[g][a + 1] < max(r[a + 1] for r in rest)
        if not enclosed:
            out.add(g)
    return out


def fence_lines(fm):
    """The lines FireRed's fences run along: [(axis, at, from, to)] - through the middle of each fence cell (a blocked cell of a fence metatile) along the run of its
    fence neighbours; axis 0 a line of one x, axis 1 of one z."""
    fence = set(fm.get('fence_metatiles') or ())
    cells, tiles = fm.get('cells'), fm['tiles']
    if not fence or not cells:
        return []
    w = len(tiles[0])
    on = {(x, z) for z, row in enumerate(tiles) for x, t in enumerate(row) if t == 'X' and cells[z * w + x] & 0x3ff in fence}
    out = []
    for x, z in sorted(on):
        if (x, z - 1) in on or (x, z + 1) in on:
            out.append((0, x, z - 0.5, z + 0.5))
        if (x - 1, z) in on or (x + 1, z) in on:
            out.append((1, z, x - 0.5, x + 0.5))
    return out


def _astride(box, lines):
    """The fence lines a box (x0, x1, z0, z1) stands astride of."""
    return {ln for ln in lines if box[2 * ln[0]] < ln[1] < box[2 * ln[0] + 1] and box[2 - 2 * ln[0]] < ln[3] and box[3 - 2 * ln[0]] > ln[2]}


RESEAT_REACH = 3         # RE-SEAT: cells each way a prop with its middle on a walked cell is moved at most
RESEAT_FLAT = 0.5        # tiles; a bed or planter lower than this may also lie on a FireRed flower cell


NO_BENCH = 'roadbench'      # Let's Go's benches: FireRed draws none outdoors


def reseat(parts, fm, ground, keep=(), lift=None, thing_dy=None):
    """RE-SEAT: a prop of the map's own model (lamp, bench, bed, can) whose middle stands on a cell one walks on is moved, not taken: to the nearest cell within
    RESEAT_REACH that FireRed blocks, is no tree, sign or fence cell and holds no other thing (a flat one also to a flower cell), on the ground, turned as it stood.
    A bench (NO_BENCH) on a walked cell is not moved: it goes. One on a blocked cell stays where it is.
    Returns dict(moved={part key: fit for moved_part}, left_out=[dict(thing, box, why)], notes=[one line each]); what is left out the cull takes."""
    keep = set(keep)
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    ts = [t for t in things([p for p in parts if p['kind'] in ('tree', 'prop', 'sign', 'fence', 'building', 'door')])]
    ts.sort(key=lambda t: (t['centre'], min(p['key'] for p in t['parts'])))
    cell_of_sample = lambda s: (s[0] // world_fit.SUB, s[1] // world_fit.SUB)
    sets = [standing_samples_of(t, ground, lift, thing_dy) for t in ts]
    holds = {}          # cell -> the things in it
    for i, t in enumerate(ts):
        for c in {cell_of_sample(s) for s in sets[i]} | {cell_of(*t['centre'])}:
            holds.setdefault(c, set()).add(i)
    res = dict(moved={}, left_out=[], notes=[])
    for i, t in enumerate(ts):
        if t['kind'] != 'prop' or any(p['key'] in keep for p in t['parts']) or not walkable(fm, *cell_of(*t['centre'])):
            continue
        if any(NO_BENCH in (n or '').lower() for p in t['parts'] for n, _ in p['tris']):
            box = [round(v, 2) for v in _thing_box(t)]
            res['left_out'].append(dict(thing=NO_BENCH, box=box, why='FireRed has no bench outdoors'))
            res['notes'].append(f're-seat: a bench at {box} on a walked cell: not drawn')
            continue
        ys = [v[1] for p in t['parts'] for _, tri in p['tris'] for v in tri]
        flat = max(ys) - min(ys) < RESEAT_FLAT
        flower = lambda x, z: flat and fm['tiles'][z][x] == 'p'
        cx, cz = t['centre']
        ox, oz = cell_of(cx, cz)
        cells = [(x, z) for x in range(ox - RESEAT_REACH, ox + RESEAT_REACH + 1) for z in range(oz - RESEAT_REACH, oz + RESEAT_REACH + 1)
                 if 0 <= x < w and 0 <= z < h and (flower(x, z) or (fm['tiles'][z][x] == 'X' and fill_kind(fm, x, z) not in ('sign', 'fence')
                                                                  and (fm['cells'][z * w + x] & 0x3ff) not in set(fm.get('tree_metatiles') or [])))
                 and not holds.get((x, z), set()) - {i}]
        cells.sort(key=lambda c: ((c[0] - cx) ** 2 + (c[1] - cz) ** 2, c[1], c[0]))      # (a cell's middle is its whole number: cell_of)
        chosen = None
        for x, z in cells:
            fit = dict(cx=cx, cz=cz, kx=1.0, kz=1.0, dx=x - cx, dz=z - cz)
            q = dict(t, parts=[moved_part(p, fit) for p in t['parts']])
            q['centre'] = (x, z)
            if prop_off_ground(q, ground, lift):
                continue
            ss = standing_samples_of(q, ground, lift, thing_dy)
            mine = {}
            for s in ss:
                mine.setdefault(cell_of_sample(s), set()).add(s)
            if any(walkable(fm, *c) and not (0 <= c[0] < w and 0 <= c[1] < h and flower(*c)) and len(m) >= OVER_MIN for c, m in mine.items()):
                continue
            if any(ss & sets[j] for c in mine for j in holds.get(c, ()) if j != i):
                continue
            chosen = (x, z, fit, ss)
            break
        name = next((n for p in t['parts'] for n, _ in p['tris'] if n), '?')
        box = [round(v, 2) for v in _thing_box(t)]
        if chosen is None:
            why = f'no free blocked cell within {RESEAT_REACH}'
            res['left_out'].append(dict(thing=name, box=box, why=why))
            res['notes'].append(f're-seat: {name} at {box}: {why}: not drawn')
            continue
        x, z, fit, ss = chosen
        for c in list(holds):
            holds[c].discard(i)
        sets[i] = ss
        for c in {cell_of_sample(s) for s in ss} | {(x, z)}:
            holds.setdefault(c, set()).add(i)
        for p in t['parts']:
            res['moved'][p['key']] = fit
        res['notes'].append(f're-seat: {name} moved ({fit["dx"]:.2f}, {fit["dz"]:.2f}) to cell ({x}, {z})')
    return res


def over_walked_props(parts, fm, ground, free=(), lift=None, thing_dy=None, keep=(), middle_cull=True, movable=('prop', 'sign')):
    """Rule P (OVER-WALKED-CELLS-1221): each prop or sign (`things`) that holds a cell one walks on named by the census where the cell reaches 8 samples only with it
    (`over_walked`'s measure, over every thing that stays) is
    1. MOVED: the first of PROP_SHIFTS (every shift of up to two cells in steps of a sample, smallest |dx|+|dz| first, x ahead of z) that names no cell through it, keeps
       its base on the ground (prop_off_ground), shares at most PROP_OVERLAP more samples with the other things than it did and stays inside the map; else
    2. CUT BY PIECES: the vertex-joined groups of its triangles (`_vertex_groups`) that have a sample in the named cells, when they are at most half its triangles and none
       holds its lowest vertex, and the rest then names no cell; else
    3. TAKEN WHOLE.
    `keep`: part keys of the things that are never touched (buildings placed on their entries). A thing whose middle stands on a cell one walks on is the cull's
    (SF-5) and neither moves nor counts, unless `middle_cull` is False (the harbour's pier file, which no cull passes). Returns dict(moved={part key: fit for moved_part}, cut=[triangles taken], gone={part keys}, notes=[one line each])."""
    parts = [p for p in parts if p['kind'] in ('tree', 'prop', 'sign', 'fence', 'building', 'door')]
    keep = set(keep)
    ts = [t for t in things(parts) if t['kind'] in ('tree', 'prop', 'sign', 'fence', 'building', 'door')]
    ts = [t for t in ts if not middle_cull or any(p['key'] in keep for p in t['parts'])
          or not (t['kind'] in ('tree', 'prop', 'building', 'door') and walkable(fm, *cell_of(*t['centre'])))]
    ts.sort(key=lambda t: (t['centre'], min(p['key'] for p in t['parts'])))
    free = set(free)
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    sets = [standing_samples_of(t, ground, lift, thing_dy) for t in ts]
    res = dict(moved={}, cut=[], gone=set(), notes=[])
    cell_of_sample = lambda s: (s[0] // world_fit.SUB, s[1] // world_fit.SUB)
    fences = fence_lines(fm)
    held = {}           # sample -> how many things hold it
    in_cell = {}        # cell -> the samples of all things there
    for ss in sets:
        for s in ss:
            held[s] = held.get(s, 0) + 1
            in_cell.setdefault(cell_of_sample(s), set()).add(s)

    def swap(old, new):
        for s in old:
            held[s] -= 1
            if not held[s]:
                del held[s]
                in_cell[cell_of_sample(s)].discard(s)
        for s in new:
            held[s] = held.get(s, 0) + 1
            in_cell.setdefault(cell_of_sample(s), set()).add(s)

    def named_through(ss, i, need_more=False):
        """The cells one walks on that reach 8 samples with `ss` (the samples of thing i) and where `ss` stands; `need_more`: only those that would not reach 8 without it."""
        mine = {}
        for s in ss:
            mine.setdefault(cell_of_sample(s), set()).add(s)
        out = set()
        for c, m in mine.items():
            if not walkable(fm, *c) or c in free:
                continue
            others = {s for s in in_cell.get(c, ()) if held[s] - (s in sets[i]) > 0}
            if len(m | others) >= OVER_MIN and (not need_more or len(others) < OVER_MIN):
                out.add(c)
        return out

    boxcells = lambda tris, dy_t: body_box_cells(tris, ground, dy_t, fm, free)
    for i, t in enumerate(ts):
        if t['kind'] not in movable or any(p['key'] in keep for p in t['parts']):
            continue
        dy_of = _dy_of(t, lift, thing_dy)
        boxed = boxcells([tri for p in t['parts'] for _, tri in p['tris']], dy_of(t['parts'][0]))
        named = named_through(sets[i], i, need_more=True)       # the census's cells: what rule P took before the body box
        need = named | boxed
        if not need:
            continue
        shared = lambda ss: sum(1 for s in ss if held.get(s, 0) - (s in sets[i]) > 0)
        keys = sorted(p['key'] for p in t['parts'])
        old_shared = shared(sets[i])
        x0, x1, z0, z1 = _thing_box(t)
        # 1. MOVE: the first shift that names no cell and leaves the body box clear; where none does, a thing the census named keeps the place rule P took before the box
        chosen, fallback = None, None
        for dx, dz in PROP_SHIFTS:
            if x0 + dx < -0.5 or x1 + dx > w - 0.5 or z0 + dz < -0.5 or z1 + dz > h - 0.5:
                continue
            if t['kind'] == 'prop' and _astride((x0 + dx, x1 + dx, z0 + dz, z1 + dz), fences) - _astride((x0, x1, z0, z1), fences):
                continue      # cerulean-planter: a prop is never moved across a fence
            fit = dict(cx=t['centre'][0], cz=t['centre'][1], kx=1.0, kz=1.0, dx=dx, dz=dz)
            q = dict(t, parts=[moved_part(p, fit) for p in t['parts']])
            q['centre'] = (t['centre'][0] + dx, t['centre'][1] + dz)
            if t['kind'] == 'prop' and prop_off_ground(q, ground, lift):
                continue
            ss = standing_samples_of(q, ground, lift, thing_dy)
            if named_through(ss, i) or shared(ss) - old_shared > PROP_OVERLAP:
                continue
            if boxcells([tri for p in q['parts'] for _, tri in p['tris']], _dy_of(q, lift, thing_dy)(q['parts'][0])):
                if fallback is None:
                    fallback = (dx, dz, fit, ss)
                continue
            chosen = (dx, dz, fit, ss)
            break
        if chosen is None and named and fallback is not None:
            chosen = fallback
        if chosen is not None:
            dx, dz, fit, ss = chosen
            res['moved'].update({k: fit for k in keys})
            swap(sets[i], ss)
            sets[i] = ss
            res['notes'].append(f"prop at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} stands on {len(need)} cell(s) one walks on: moved ({dx:+.2f}, {dz:+.2f}) (OVER-WALKED rule P)")
            continue
        # 2. PIECES
        flat = [(p, n, tri) for p in t['parts'] for n, tri in p['tris']]
        group = _vertex_groups([tri for _, _, tri in flat])
        foot = min(((v[1], v[0], v[2]), group[k]) for k, (_, _, tri) in enumerate(flat) for v in tri)[1]
        low = [world_fit.low_samples(tri, ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3) - dy_of(p)) for p, n, tri in flat]
        hit = {group[k] for k in range(len(flat)) if any(cell_of_sample(s) in named for s in low[k])}
        cut = [k for k in range(len(flat)) if group[k] in hit]
        rest_ss = set().union(*[low[k] for k in range(len(flat)) if group[k] not in hit]) if len(cut) < len(flat) else set()
        old_ok = bool(cut) and foot not in hit and len(cut) * 2 <= len(flat) and not named_through(rest_ss, i)
        if named and not old_ok:
            # 3. OUT
            res['gone'] |= set(keys)
            swap(sets[i], set())
            sets[i] = set()
            res['notes'].append(f"prop at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} stands on {len(need)} cell(s) one walks on and has no place near: taken away (OVER-WALKED rule P)")
            continue
        if old_ok:
            res['cut'] += [flat[k][2] for k in cut]
            swap(sets[i], rest_ss)
            sets[i] = rest_ss
            res['notes'].append(f"prop at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} stands on {len(need)} cell(s) one walks on: {len(hit)} piece(s) of {len(set(group))} cut away (OVER-WALKED rule P)")
        # what is still in RED's body box: a loose piece goes (small part of its thing, an end of it, no gap in a row), nothing else is touched
        left = [k for k in range(len(flat)) if group[k] not in hit]
        loose = loose_box_groups([flat[k][2] for k in left], [group[k] for k in left], boxcells, dy_of(t['parts'][0]), foot, len(flat))
        if loose:
            more = [k for k in left if group[k] in loose]
            res['cut'] += [flat[k][2] for k in more]
            rest2 = set().union(*[low[k] for k in left if group[k] not in loose]) if len(more) < len(left) else set()
            swap(sets[i], rest2)
            sets[i] = rest2
            res['notes'].append(f"prop at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} reaches into the space of RED's body: {len(loose)} loose piece(s) cut away (rule P)")
    return res


BLOCK_FIT_MIN = 0.55      # rule F: a standing piece is scaled onto its block by no more than this (Celadon's rim needs 0.59 across the block)
SLIDE_IN = 0.5            # rule B: a building slides into its block by at most half a cell (Pallet needs 0.25 to 0.5), then across its door by a quarter at most
SLIDE_STEP = 0.25


def _blocked_group(fm, cell):
    """The 4-joined group of cells FireRed blocks (neither walked nor water) that holds `cell`; empty when `cell` is not one."""
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    blocked = lambda x, z: 0 <= x < w and 0 <= z < h and not walkable(fm, x, z) and tiles[z][x] != 'W'
    if not blocked(*cell):
        return set()
    group, todo = {cell}, [cell]
    while todo:
        x, z = todo.pop()
        for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if c not in group and blocked(*c):
                group.add(c)
                todo.append(c)
    return group


def block_cover(mds, cover):
    """A piece fitted onto its block (rule F) stands on every cell of that block, so no filler stands in it: the fountain's oval basin leaves the block's corner cells under
    half covered and a stone stood in each. Sets each fitted block's cells (`md['block_cells']`) to covered whole in `cover` ([row][column])."""
    for md in mds:
        for x, z in md.get('block_cells', ()):
            if 0 <= z < len(cover) and 0 <= x < len(cover[z]):
                cover[z][x] = 1.0
    return cover


def block_fit(cluster, fm, ground, free=(), lift=None):
    """Rule F (OVER-WALKED-CELLS-1221), a fountain or any standing piece no entry places: its BLOCK is the 4-joined group of blocked cells (no water) that holds the cell
    under the middle of its low samples (none there, or a group of more than twice the piece's box: no block). The piece's low box is centred on the block's box and
    scaled along each axis alone by min(1, block side / piece side), never under BLOCK_FIT_MIN. Parts that are ground or `walk` do not move. Returns the fit
    (as moved_part takes it) or None when there is no block, the scale is under the bound, or the fit still names a cell."""
    parts = [p for p in cluster if p['kind'] not in ('ground', 'walk')]
    xs, zs, pts = [], [], []
    for p in parts:
        dy = lift(*p['centre']) if lift else 0.0
        for _, tri in p['tris']:
            ss = world_fit.low_samples(tri, ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3) - dy)
            if ss:
                pts += [((sx + 0.5) / world_fit.SUB - 0.5, (sz + 0.5) / world_fit.SUB - 0.5) for sx, sz in ss]
                xs += [v[0] for v in tri]
                zs += [v[2] for v in tri]
    if not pts:
        return None
    pw, pd = max(xs) - min(xs), max(zs) - min(zs)
    group = _blocked_group(fm, cell_of(sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)))
    if not group or len(group) > 2 * pw * pd:
        return None
    bx0, bx1 = min(c[0] for c in group) - 0.5, max(c[0] for c in group) + 0.5
    bz0, bz1 = min(c[1] for c in group) - 0.5, max(c[1] for c in group) + 0.5
    kx, kz = min(1.0, (bx1 - bx0) / pw), min(1.0, (bz1 - bz0) / pd)
    if kx < BLOCK_FIT_MIN or kz < BLOCK_FIT_MIN:
        return None
    cx, cz = (min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2
    fit = dict(cx=cx, cz=cz, kx=kx, kz=kz, dx=(bx0 + bx1) / 2 - cx, dz=(bz0 + bz1) / 2 - cz, group=sorted(group))
    if over_walked([moved_part(p, fit) for p in parts], fm, ground, free, lift):
        return None
    return fit


def fountain_fit(cluster, aparts, fm):
    """BUG-079e801d (Celadon's fountain): the basin of a fountain takes the whole block of cells FireRed blocks under its middle, with its water, by
    itself: what stands round it in the model (benches) is no part of its box, and the water sheets, which are no standing thing, go with the basin.
    Returns (fit as moved_part takes it, the parts it moves, the box (x0, x1, z0, z1) the model has the basin in) or None."""
    basin = [p for p in cluster if any(scenery_kinds.is_fountain(n) for n, _ in p['tris'])]
    if not basin:
        return None
    x0, x1 = min(p['bbox'][0] for p in basin), max(p['bbox'][1] for p in basin)
    z0, z1 = min(p['bbox'][2] for p in basin), max(p['bbox'][3] for p in basin)
    group = _blocked_group(fm, cell_of((x0 + x1) / 2, (z0 + z1) / 2))
    if not group:
        return None
    bx0, bx1 = min(c[0] for c in group) - 0.5, max(c[0] for c in group) + 0.5
    bz0, bz1 = min(c[1] for c in group) - 0.5, max(c[1] for c in group) + 0.5
    if len(group) != round((bx1 - bx0) * (bz1 - bz0)):
        return None      # no rectangle of cells: not a basin's own block
    kx, kz = (bx1 - bx0) / (x1 - x0), (bz1 - bz0) / (z1 - z0)
    if not all(BLOCK_FIT_MIN <= k <= 1 / BLOCK_FIT_MIN for k in (kx, kz)):
        return None
    water = [p for p in aparts if p['kind'] == 'water' and p['bbox'][0] >= x0 - 0.05 and p['bbox'][1] <= x1 + 0.05
             and p['bbox'][2] >= z0 - 0.05 and p['bbox'][3] <= z1 + 0.05]
    cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
    fit = dict(cx=cx, cz=cz, kx=kx, kz=kz, dx=(bx0 + bx1) / 2 - cx, dz=(bz0 + bz1) / 2 - cz, group=sorted(group))
    return fit, basin + water, (x0, x1, z0, z1)


GATE_STEP = 0.02        # a cave gate is narrowed in steps of this share
GATE_LEAST = 0.8        # and never under this: its posts would close in on the way


def narrowed_gate(parts, fm, ground, free, out, about):
    """D-1460: a cave's gate wider than its block stands with a side face on the walked cell either side, which no slide clears. The widest
    share of its width, about its way in `about` (x, z), across the way its door faces (`out`), with no cell named by `over_walked`; None when
    it stands on none as it is, or when no share down to GATE_LEAST clears them."""
    if not over_walked(parts, fm, ground, free, least=world_fit.SUB):
        return None
    across_x = out[1] != 0
    for i in range(1, int(round((1.0 - GATE_LEAST) / GATE_STEP)) + 1):
        k = round(1.0 - i * GATE_STEP, 4)
        fit = dict(cx=about[0], cz=about[1], kx=k if across_x else 1.0, kz=1.0 if across_x else k, dx=0.0, dz=0.0)
        if not over_walked([moved_part(p, fit) for p in parts], fm, ground, free, least=world_fit.SUB):
            return k
    return None


def building_over_walked(parts, fm, ground, free, out, beyond, allow=None):
    """Rule B (OVER-WALKED-CELLS-1221), a building placed on its block: `parts` are its kept parts where they stand now (tiles), `out` the way its door faces
    (x, z), `beyond(part)` whether a part lies wholly outside the door's wall (a porch, steps). Never cut or hidden: nothing of it is dropped but a porch.
    1. `over_walked` names no cell: done. 2. PORCH OFF: the `beyond` parts with a sample in a named cell, with the rest of their material when all of that
    stands beyond. 3. SLIDE IN: the whole building moves into its block along the door's axis in steps of SLIDE_STEP up to SLIDE_IN, then across it by
    SLIDE_STEP either way; the first slide that names no cell and that `allow((dx, dz))` (the importer: the door stays on its warp cell) lets. Returns dict(off={part keys}, slide=(dx, dz) or None, left=[cells still named])."""
    named = over_walked(parts, fm, ground, free)
    sliver = not named
    if sliver:
        # A building stands on its own block: a wall a quarter cell (one row of samples) over a walked cell, which the half-cell census does not name, slides off too
        # (Route 15's gate). Nothing is dropped for it and nothing is reported when no slide clears it.
        named = over_walked(parts, fm, ground, free, least=world_fit.SUB)
    if not named:
        return dict(off=set(), slide=None, left=[])
    hit = {k for by in named.values() for k in by}
    off = set() if sliver else {p['key'] for p in parts if p['key'] in hit and beyond(p)}
    first = lambda p: sorted({n for n, _ in p['tris']})[0] if p['tris'] else None
    for m in {first(p) for p in parts if p['key'] in off}:
        group = [p for p in parts if first(p) == m]
        if group and all(beyond(p) for p in group):
            off |= {p['key'] for p in group}
    rest = [p for p in parts if p['key'] not in off]
    named = over_walked(rest, fm, ground, free, least=world_fit.SUB if sliver else None)
    if not named:
        return dict(off=off, slide=None, left=[])
    ox, oz = out
    along = [(-ox * a, -oz * a) for a in (SLIDE_STEP * i for i in range(1, int(SLIDE_IN / SLIDE_STEP) + 1))]
    across = (abs(oz) * SLIDE_STEP, abs(ox) * SLIDE_STEP)
    cands = [(a, (0.0, 0.0)) for a in along] + [((0.0, 0.0), (s * across[0], s * across[1])) for s in (1, -1)] \
        + [(a, (s * across[0], s * across[1])) for a in along for s in (1, -1)]
    for a, c in cands:
        dx, dz = a[0] + c[0], a[1] + c[1]
        if allow is not None and not allow((dx, dz)):
            continue
        fit = dict(cx=0.0, cz=0.0, kx=1.0, kz=1.0, dx=dx, dz=dz)
        if not over_walked([moved_part(p, fit) for p in rest], fm, ground, free, least=world_fit.SUB if sliver else None):
            return dict(off=off, slide=(dx, dz), left=[])
    return dict(off=off, slide=None, left=[] if sliver else sorted(named))


def orphan_on_walkable(t, fm):
    """SF-4b: a building part that belongs to no placed building stands on a cell one walks on when it covers half
    of it, at any height (the ground under it may still change: FireRed's own ground, SF-13)."""
    samples = {}
    for p in t['parts']:
        for _, tri in p['tris']:
            for sx, sz in world_fit.tri_samples(tri):
                samples.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
    return any(walkable(fm, *c) and len(ss) >= world_fit.SUB ** 2 / 2 for c, ss in samples.items())


def inside(fm, t):
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    x, z = t['centre']
    return -0.5 <= x <= w - 0.5 and -0.5 <= z <= h - 0.5


def foot_of(t):
    """Q1: (x, y, z, part) of the vertex a thing stands on (tiles): the lowest vertex (then least x, z) of the parts that hold its foot, as
    scenery_kinds.standing_pieces names it: a tree's trunk (a `miki` material), a boulder's rock, else every part."""
    held = [p for p in t['parts'] if any('miki' in (n or '').lower() for n, _ in p['tris'])] if t['kind'] == 'tree' else []
    if not held and t['kind'] == 'rock':
        held = [p for p in t['parts'] if any(scenery_kinds.kind(n) == 'rock' for n, _ in p['tris'])]
    best = None
    for p in held or t['parts']:
        for _, tri in p['tris']:
            for x, y, z in tri:
                if best is None or (y, x, z) < best[:3]:
                    best = (y, x, z, p)
    y, x, z, p = best
    return x, y, z, p


def wants_thing_lift(firered, reshaped, bent):
    """Whether a solid part that is not seated (a fence, a lamp, a bench) moves a second time by the ground's change under its middle
    (`thing_lift`) on top of `lift`: on a model-ground map whose ground was reshaped or bent, where `lift` is only the map's constant offset.
    Never on a FireRed-ground map: there `lift` is already FireRed's ground minus the model's under the part's middle, the whole change, and a
    second one moved Route 5's fences up by twice the change, 9 over their ground and in the sky seen from Cerulean."""
    return not firered and (reshaped is not None or bent)


def thing_move(t, s, tx, tz, lift, stand_at, thing_lift):
    """Q1: how far (tiles) gf2glb draws a tree, hedge or boulder `t` above where the model has it: the one move of the part that holds its foot.
    On FireRed's ground (or reshaped ground the model drew) that part is seated on the ground the game draws (`stand_at`, model units; None where
    the model has no ground of its own); else it moves as gf2glb moves any part: by `lift` at the part's middle, and, for a solid part, by
    `thing_lift` there too (what stands on ground the levelling reshaped moves with it). The middle is the mean of the part's own vertices.
    `s`: model units per tile; (tx, tz): the model's root, tiles."""
    fx, fy, fz, fp = foot_of(t)
    if stand_at is not None:
        g = stand_at((fx - tx) / s, (fz - tz) / s)
        if g is not None:
            return g * s - fy
    if lift is None and thing_lift is None:
        return 0.0
    vs = {(x, z) for _, tri in fp['tris'] for x, _, z in tri}
    mx = (sum(v[0] for v in vs) / len(vs) - tx) / s
    mz = (sum(v[1] for v in vs) / len(vs) - tz) / s
    return ((lift(mx, mz) if lift else 0.0) + (thing_lift(mx, mz) if thing_lift else 0.0)) * s


def standing_samples_of(t, ground, lift=None, thing_dy=None):
    """lift(x, z): how far the importer moves a part up whose middle is there (FireRed's ground, a seam's offset),
    so standing is measured where the part will be drawn. `thing_dy(t)` (Q1): a tree, hedge or boulder moves whole, by one move for every part."""
    out = set()
    whole = thing_dy(t) if thing_dy is not None and t['kind'] in ('tree', 'rock', 'prop') and any(
        scenery_kinds.standing_piece(n) for p in t['parts'] for n, _ in p['tris']) else None
    for p in t['parts']:
        out |= standing_samples(p, ground, whole if whole is not None else (lift(*p['centre']) if lift else 0.0))
    return out


def on_cells(tri, cells):
    """Whether a triangle (tiles) covers a sample of any of the cells."""
    for sx, sz in world_fit.tri_samples(tri):
        if (sx // world_fit.SUB, sz // world_fit.SUB) in cells:
            return True
    x, z = cell_of(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
    return (x, z) in cells


def patches(cells):
    """The cells split into patches of cells side by side (four neighbours): [set of cells]."""
    left, out = set(cells), []
    while left:
        stack = [left.pop()]
        patch = set(stack)
        while stack:
            x, z = stack.pop()
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.discard(c)
                    patch.add(c)
                    stack.append(c)
        out.append(patch)
    return out


def kit_grass(g_cells, have, cave):
    """S-7, S-14: the tall-grass cells drawn with the kit's grass: every cell of a patch (cells side by side) the area's own
    grass (`have`: the cells its models cover) does not cover whole, so a patch is never two kinds; none in a cave, whose
    floor takes the cave's own ground, never the outdoor grass."""
    if cave:
        return set()
    out = set()
    for patch in patches(g_cells):
        if patch - set(have):
            out |= patch
    return out


def ponds(fm, ground, cells=None):
    """S-17: FireRed's water cells as ponds (groups of cells side by side): [{set: {cells}, level}]; a pond's level is one rim
    (0.12) below the lowest ground (`ground(x, z)`) among the cells that are not water beside it, or below its own lowest
    ground when it has no bank (a pond at the map's edge). `cells`: only these water cells (CE-5: the ones Let's Go leaves dry)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    water = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W' and (cells is None or (x, z) in cells)}
    out = []
    for group in patches(water):
        banks = {(x + dx, z + dz) for x, z in group for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))
                 if 0 <= x + dx < w and 0 <= z + dz < h and (x + dx, z + dz) not in group and fm['tiles'][z + dz][x + dx] != 'W'}
        low = min(ground(*c) for c in (banks or group))
        out.append(dict(set=group, level=round(low - 0.12, 3)))
    return out


def cells_of(fm, letters):
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch in letters}


HARBOUR_IDS = ('vermilion', 'ssanne_exterior')      # D-629: the harbour's own rules (R6, R1b) are the harbour maps'; every other map imports as it did


def harbour(fm):
    """True for a harbour map (the dock and Vermilion): the rules that are the harbour's (a shore fence, a fill scaled to its cell) are not the other maps'."""
    return fm.get('id') in HARBOUR_IDS


def standing_boxes(mat_tris):
    """The xz boxes of the triangles that STAND on a cell (`mat_tris`: [(name, material, triangle)]): the ground one walks on (asphalt, paving, grass)
    lies under every cell and stands nothing, so it does not count as something drawn there (Saffron Connection (45..47,22) is asphalt under a
    box: 26 ground triangles touched the cells and kept the box's cover)."""
    return [(min(v[0] for v in t), max(v[0] for v in t), min(v[2] for v in t), max(v[2] for v in t))
            for _, m, t in mat_tris if not scenery_kinds.is_ground(m)]


def standing_triangles(mat_tris):
    """The standing triangles themselves (`mat_tris`: [(name, material, triangle)]), as the xz points of their three vertices: what
    `fence_cells_nothing_touches` tests a cell against (a wide triangle's box is far bigger than the triangle)."""
    return [tuple((v[0], v[2]) for v in t) for _, m, t in mat_tris if not scenery_kinds.is_ground(m)]


def triangle_touches_square(tri, cx, cz, half=0.5):
    """True when the xz triangle `tri` ((x, z) x3) overlaps the open square of cell (cx, cz) (x and z within 0.5 of it): the box test first,
    then the separating-axis test (a triangle and a square are convex: they are apart exactly when one of the square's two axes or one of
    the triangle's three edge normals splits them). `half` is the square's half side (0.5 the cell's own)."""
    x0, x1 = min(p[0] for p in tri), max(p[0] for p in tri)
    z0, z1 = min(p[1] for p in tri), max(p[1] for p in tri)
    if not (x0 < cx + half and x1 > cx - half and z0 < cz + half and z1 > cz - half):
        return False
    corners = ((cx - half, cz - half), (cx + half, cz - half), (cx + half, cz + half), (cx - half, cz + half))
    for i in range(3):
        (ax, az), (bx, bz) = tri[i], tri[(i + 1) % 3]
        nx, nz = az - bz, bx - ax
        if nx == 0 and nz == 0:
            continue
        t = nx * ax + nz * az
        cs = [nx * x + nz * z for x, z in corners]
        # every vertex of the triangle projects on this edge's normal at or on one side of the edge's own line (t), or the whole triangle
        # lies on it: the square is apart when all its corners are beyond the line on the side away from the triangle's third vertex
        ox, oz = tri[(i + 2) % 3]
        side = nx * ox + nz * oz - t
        if side > 0 and max(cs) <= t:
            return False
        if side < 0 and min(cs) >= t:
            return False
        if side == 0 and (max(cs) <= t or min(cs) >= t):
            return False        # a triangle with no area (all on one line): the square must lie across the line
    return True


def fence_cells_nothing_touches(fm, cover, tris):
    """BUG-6e58efa6: the blocked cells FireRed gives a fence (fill_kind) whose cover is 0.5 or more but that no triangle of the map's scenes
    touches, as [(x, z)]. The cover there was set by hand (a building's or a cave mouth's box, a bridge), not by anything drawn, so the fill
    planner skipped the cell and neither a Let's Go piece nor the game's own filler (which stands only under cover 0.5) drew its fence: Route 8
    (21..25,13), Saffron Connection (45..47,22) stood bare, the same in 1.0.0.
    `tris`: the standing triangles (`standing_triangles`: ((x, z) x3)): a cell is touched when a triangle itself overlaps the cell's square,
    not its box (a sea rock 65 tiles wide on Route 21 North has a box over (3,14) and does not cover it). An item of four numbers
    (x0, x1, z0, z1) is a box and counts as the box covers."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    want = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and cover[z][x] >= 0.5 and fill_kind(fm, x, z) == 'fence'}
    touched = set()
    for t in tris:
        if not want:
            break
        if len(t) == 4:
            x0, x1, z0, z1 = t
            tri = None
        else:
            x0, x1 = min(p[0] for p in t), max(p[0] for p in t)
            z0, z1 = min(p[1] for p in t), max(p[1] for p in t)
            tri = t
        # a cell c is touched by the box when x0 < c + 0.5 and x1 > c - 0.5 (likewise z)
        for z in range(max(0, math.floor(z0 - 0.5) + 1), min(h - 1, math.ceil(z1 + 0.5) - 1) + 1):
            for x in range(max(0, math.floor(x0 - 0.5) + 1), min(w - 1, math.ceil(x1 + 0.5) - 1) + 1):
                if (x, z) in want and (tri is None or triangle_touches_square(tri, x, z)):
                    touched.add((x, z))
                    want.discard((x, z))
    return [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if (x, z) in want]


FENCE_BORDER = 0.05     # a model fence this near a cell's edge stands on its border (the posts are thin: a rail edge lies ON the border)


FENCE_RAIL_MIN = 0.4    # route2-fence-posts: a fence piece with a rail is at least this long (Let's Go's rails are 0.5 to 3.5, a post 0.12 to 0.3)


def fence_pieces(fence_tris):
    """route2-fence-posts: the fence triangles (xz triangles ((x, z) x3), in the order given) as pieces: triangles whose xz boxes overlap or touch (to a
    hundredth of a tile) are one piece, so a rail that runs through its posts is ONE piece with them. Returns (piece number of each triangle, {number:
    (x0, x1, z0, z1)}). A piece is WHOLE when its long side is FENCE_RAIL_MIN or more (it has a rail); a post alone, or the side of one, is not."""
    n = len(fence_tris)
    parent = list(range(n))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    boxes = [(min(p[0] for p in t), max(p[0] for p in t), min(p[1] for p in t), max(p[1] for p in t)) for t in fence_tris]
    eps, bucket = 0.01, {}
    for i, (x0, x1, z0, z1) in enumerate(boxes):
        mine = [(a, b) for a in range(math.floor((x0 - eps) * 2), math.floor((x1 + eps) * 2) + 1) for b in range(math.floor((z0 - eps) * 2), math.floor((z1 + eps) * 2) + 1)]
        for key in mine:
            for j in bucket.get(key, ()):
                a0, a1, b0, b1 = boxes[j]
                if x0 <= a1 + eps and a0 <= x1 + eps and z0 <= b1 + eps and b0 <= z1 + eps:
                    parent[find(i)] = find(j)
            bucket.setdefault(key, []).append(i)
    which = [find(i) for i in range(n)]
    out = {}
    for i, g in enumerate(which):
        x0, x1, z0, z1 = boxes[i]
        o = out.get(g)
        out[g] = (x0, x1, z0, z1) if o is None else (min(o[0], x0), max(o[1], x1), min(o[2], z0), max(o[3], z1))
    return which, out


FENCE_ROW_REACH = 1.0   # route4-slanted-rails: a model fence's rail runs along FireRed's fence row when its line lies within one cell of the row's middle
FENCE_ROW_SHARE = 0.5   # ... and at least this share of its length lies beside the row's cells
FENCE_ROW_OVER = 0.25   # a cell is the piece's when it lies over at least this much of the cell's width


def fence_row_beside(want, box, reach=FENCE_ROW_REACH, share=FENCE_ROW_SHARE):
    """route4-slanted-rails (decided 12-21: one fence there, Let's Go's own): the cells of `want` (FireRed's fence cells) that a whole fence piece
    with the box `box` (x0, x1, z0, z1) runs along: Let's Go's fence is not laid on FireRed's grid (Route 4's rails stand at z 5.72 to 5.78, FireRed's row
    is 5, 0.75 off, over the water row below it), so the importer's fence fill and the game's own pickets stood a second fence beside it. The piece runs
    along the row or column whose middle line is within `reach` of its own and which holds the most of its length beside `want` cells (the nearest on a
    tie); it is that row's fence when `share` of its length lies beside them. Returns the cells of that row it lies over (at least FENCE_ROW_OVER of each)."""
    x0, x1, z0, z1 = box
    along_x = (x1 - x0) >= (z1 - z0)
    lo, hi, line = (x0, x1, (z0 + z1) / 2) if along_x else (z0, z1, (x0 + x1) / 2)
    length = hi - lo
    if length <= 0:
        return set()
    best = None
    for row in range(math.floor(line - reach + 0.5), math.floor(line + reach + 0.5) + 1):
        if abs(row - line) > reach:
            continue
        got = {}
        for (cx, cz) in want:
            c, r = (cx, cz) if along_x else (cz, cx)
            if r != row:
                continue
            over = min(hi, c + 0.5) - max(lo, c - 0.5)
            if over >= FENCE_ROW_OVER:
                got[(cx, cz)] = over
        total = sum(got.values())
        if got and total >= share * length:
            if best is None or (total, -abs(row - line)) > best[0]:
                best = ((total, -abs(row - line)), set(got))
    return best[1] if best else set()


FENCE_END_MAX = 1.0     # route5-fence-ends: a rail across its cells' line shorter than a cell is a loose end; a whole cell's length or more is a fence of its own


def fence_end_across(want, box, cells):
    """route5-fence-ends: whether a whole fence piece (box (x0, x1, z0, z1)) is a loose END: shorter than FENCE_END_MAX, and none of the `cells` it touches has a cell of
    `want` (FireRed's fence cells) beside it along the piece's own line, so it does not run along any run of FireRed's fence (a piece that turns a fence's corner has one)."""
    x0, x1, z0, z1 = box
    along_x = (x1 - x0) >= (z1 - z0)
    if max(x1 - x0, z1 - z0) >= FENCE_END_MAX or not cells:
        return False
    step = (1, 0) if along_x else (0, 1)
    return not any((cx + sx * d, cz + sz * d) in want for cx, cz in cells for sx, sz in [step] for d in (-1, 1))


def whole_fence_cells(fm, fence_tris, want=None):
    """route2-fence-posts: for the fence triangles drawn (xz, as `fence_pieces`): (cells, loose). `cells`: the blocked cells FireRed gives a fence (fill_kind;
    or those of `want`) that a WHOLE piece (a rail) stands on or borders (FENCE_BORDER): the fence the model has there is that cell's fence. `loose`:
    the indices of the triangles of every piece that is not whole and borders no such cell but borders a fence cell: posts and slivers a cut left
    (the cell keeps the fill's fence instead; the leftovers go, so no second line stands beside it). A piece that borders no fence cell is none of
    this rule's."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    if want is None:
        want = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c == 'X' and fill_kind(fm, x, z) == 'fence'}
    half = 0.5 + FENCE_BORDER
    which, boxes = fence_pieces(fence_tris)
    touched = {}
    for t, g in zip(fence_tris, which):
        x0, x1 = min(p[0] for p in t), max(p[0] for p in t)
        z0, z1 = min(p[1] for p in t), max(p[1] for p in t)
        for z in range(max(0, math.floor(z0 - half)), min(h - 1, math.ceil(z1 + half)) + 1):
            for x in range(max(0, math.floor(x0 - half)), min(w - 1, math.ceil(x1 + half)) + 1):
                if (x, z) in want and triangle_touches_square(t, x, z, half):
                    touched.setdefault(g, set()).add((x, z))
    whole = {g for g, (x0, x1, z0, z1) in boxes.items() if max(x1 - x0, z1 - z0) >= FENCE_RAIL_MIN}
    # route5-fence-ends: a short rail ACROSS the column or row of fence cells it stands on (no fence cell beside its cells along its own line) is a fence's end the
    # cut left loose over a blocked cell (Route 5 (19,3): 0.59 long, its fence gone west of it); it is no cell's fence, so the fill fences the cell and it goes.
    whole = {g for g in whole if not fence_end_across(want, boxes[g], touched.get(g, ()))}
    cells = set()
    for g in whole:
        cells |= touched.get(g, set())
        cells |= fence_row_beside(want, boxes[g])
    loose = [i for i, g in enumerate(which) if g not in whole and touched.get(g) and not (touched[g] & cells)]
    return cells, loose


POST_SIDE = 0.35       # fence-doubles (Route 8's posts at z 8.75): a fence piece no wider than this either way is a post
POST_BESIDE = 0.25     # a post with a whole piece (a rail) this near, or less, is a fence's post


def fence_cells_a_model_fence_stands_on(fm, cover, fence_tris):
    """vp-fence-doubled (D-1273, G9): the blocked cells FireRed gives a fence (fill_kind) with a cover under 0.5 that the model's OWN fence
    stands on or borders, as [(x, z)]. `fence_tris`: the xz triangles ((x, z) x3) of the fence nodes of the map's scenes. Let's Go's fence is
    not laid on FireRed's grid: Route 2's posts stand at z 26.36 to 26.6, on the border of rows 26 and 27, and FireRed's fence row is 26. The
    fence fill then added a second line at z 26.0 on (16,26) (17,26) (19,26) (20,26) (21,26). A fence the model draws on or beside the cell is
    the cell's fence, whichever FireRed metatile it is (the fence runs of world_fit take only FireRed's five), so the cell is covered."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    want = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and cover[z][x] < 0.5 and fill_kind(fm, x, z) == 'fence'}
    # route2-fence-posts: only a WHOLE piece (a rail, with or without its posts) is the cell's fence; posts alone or a sliver are not (the cut or the cull
    # took the rails): the cell keeps the fill's fence.
    got, _ = whole_fence_cells(fm, list(fence_tris), want)
    return sorted(got, key=lambda c: (c[1], c[0]))


def stone_cells_a_model_wall_touches(fm, cover, tris):
    """vp-cobble-rest (D-1273, G3): the blocked cells FireRed draws as its own stone block (a wall, roof, rock or cliff face: the map's `stone_metatiles`) with a
    cover under 0.5 that a piece of the model's own wall (`tris`: the xz triangles ((x, z) x3) of its rock and building kinds) really lies on, as
    [(x, z)]. Cover counts the area a piece fills, so a thin cliff piece along a cell leaves it under half and the game stood its kit cube there as well
    (Viridian Forest: 43 of 59 cells). The model's wall is that cell's wall: covered by it, no cube. A cell nothing of the model lies on keeps its cube."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    stone = set(fm.get('stone_metatiles') or [])
    want = {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and cover[z][x] < 0.5 and (fm['cells'][z * w + x] & 0x3ff) in stone}
    got = set()
    for t in tris:
        if not want:
            break
        x0, x1 = min(p[0] for p in t), max(p[0] for p in t)
        z0, z1 = min(p[1] for p in t), max(p[1] for p in t)
        for z in range(max(0, math.floor(z0 - 0.5) + 1), min(h - 1, math.ceil(z1 + 0.5) - 1) + 1):
            for x in range(max(0, math.floor(x0 - 0.5) + 1), min(w - 1, math.ceil(x1 + 0.5) - 1) + 1):
                if (x, z) in want and triangle_touches_square(t, x, z):
                    got.add((x, z))
                    want.discard((x, z))
    return sorted(got, key=lambda c: (c[1], c[0]))


def touched_cells(fm, tri_boxes):
    """A grid (rows of booleans, as the map's tiles) of the cells a triangle's xz box overlaps (`tri_boxes`: [(x0, x1, z0, z1)])."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    touched = [[False] * w for _ in range(h)]
    for x0, x1, z0, z1 in tri_boxes:
        # a cell c is touched when x0 < c + 0.5 and x1 > c - 0.5 (likewise z)
        for z in range(max(0, math.floor(z0 - 0.5) + 1), min(h - 1, math.ceil(z1 + 0.5) - 1) + 1):
            row = touched[z]
            for x in range(max(0, math.floor(x0 - 0.5) + 1), min(w - 1, math.ceil(x1 + 0.5) - 1) + 1):
                row[x] = True
    return touched


def fence_cells_a_fill_piece_touches(fm, cover, fill_boxes):
    """The blocked cells FireRed gives a fence (fill_kind) that a Let's Go fill piece lies on although no fence was drawn on them, as [(x, z)]:
    the cover is under 0.5 (the planner found no fence piece to stand there, or the cell was lowered) and a piece standing on the cell's square
    (`fill_boxes`: the xz boxes of the standing triangles of the map's fills scene) covers it. The game stands its plain filler fence on every
    cell under half covered: a white fence beside the rock or stair fill (Saffron Connection (22,1), (27,0)). A cell nothing touches keeps its
    fence, a cell with a drawn piece has its cover already."""
    touched = touched_cells(fm, fill_boxes)
    return [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and cover[z][x] < 0.5 and touched[z][x] and fill_kind(fm, x, z) == 'fence']


# kerb-mounds (12-22): the metatiles of the towns' line things, read from FireRed's own pictures; the kind table and FireRed's lists named none of them, or called them
# "stone", so their cells took grassy rock mounds along the streets. (tileset, metatile) -> what FireRed draws there.
# Why no kind was known: room-kinds.json names rooms' metatiles only; the outdoor kinds come from FireRed's behaviours (none of these has one of its own),
# world_fit.FENCES and a map's `fence_metatiles` (the common railings only, not a town's own tileset), and `stone_metatiles`, which takes in a town's
# hedges and rails by their grey and dark pixels. So a blocked cell of these was a rock: a mound.
_LINES = {
    ('secondary/saffron_city', 'fence'): (0x319, 0x31A, 0x31C, 0x31D, 0x31E, 0x320, 0x322, 0x323, 0x325, 0x326, 0x328, 0x329, 0x32A, 0x32D, 0x32E, 0x30D,
                                          0x318, 0x344, 0x345, 0x346, 0x347,      # the blue rail
                                          0x312, 0x313, 0x31F),      # its handrails (every-thing-has-maker)
    ('secondary/saffron_city', 'mailbox'): (0x32F,),      # the one mailbox: Let's Go has none, it is made in the tile's colour
    ('secondary/fuchsia_city', 'fence'): (0x2AC, 0x2AF, 0x337, 0x33F),                                        # white posts round a pond
    ('secondary/fuchsia_city', 'hedge'): (0x293, 0x294, 0x295, 0x29B, 0x29C),             # the pens' hedge walls
    ('secondary/fuchsia_city', 'kerb'): (0x338,),                                         # a low grey stone wall
    ('primary/general', 'hedge'): (0x005, 0x13D, 0x13E, 0x13F, 0x146, 0x14D, 0x157),                           # round clipped bushes and the flat hedge rows
    # round clipped bushes of one town's or route's own tiles
    ('secondary/viridian_city', 'hedge'): (0x285, 0x286, 0x287, 0x28D),
    ('secondary/lavender_town', 'hedge'): (0x2E0,),                                       # Route 12
    # Vermilion's gangway to the S.S. ANNE (x 23, z 35..39): its striped awning, the paving under it and plain pier paving. No post, no rail: nothing stands there.
    ('secondary/vermilion_city', 'bare'): (0x2D5, 0x2DD),
    ('primary/general', 'bare'): (0x1C1, 0xDB, 0xDC, 0xDD),      # (0xDB..0xDD: the plain sand of the exit paths of the Safari Zone and the forests)
    # outdoor-things (12-22), the road to the League (Route 23's gates, the Indigo Plateau's walk): a Pokemon statue on its plinth (the cell with the plaque),
    # its head in the cell above (no thing of its own), and the short white round pillars.
    ('secondary/indigo_plateau', 'statue'): (0x29F, 0x2EF, 0x324, 0x2E0, 0x31C),
    ('secondary/indigo_plateau', 'bare'): (0x297, 0x2B7, 0x2D8, 0x307),
    ('secondary/indigo_plateau', 'pillar'): (0x2C6, 0x2C7, 0x2E8, 0x2E9, 0x2EA, 0x2EB),
    # outdoor-things: Ruin Valley's two tall pillars beside its sealed door (their tops; the feet are walked)
    ('secondary/sevii_islands_67', 'obelisk'): (0x32E, 0x367),
    # the Memorial Pillar, two cells by three: one thing stood from its middle left cell, the other five take nothing
    ('secondary/sevii_islands_45', 'memorial'): (0x2D0,),
    ('secondary/sevii_islands_45', 'bare'): (0x2C8, 0x2C9, 0x2D1, 0x2D8, 0x2D9),
    # Two Island's market stall: the awning, its two poles, the goods on stands, crates, pots and baskets
    ('secondary/sevii_islands_123', 'awning'): (0x2A8, 0x2A9, 0x2AA, 0x2B0, 0x2B2),
    ('secondary/sevii_islands_123', 'pole'): (0x2B8, 0x2BA),
    ('secondary/sevii_islands_123', 'crate'): (0x2A0, 0x2A1, 0x2A3, 0x2AB, 0x2B3),
    ('secondary/sevii_islands_123', 'pot'): (0x2B9, 0x2BC),
    ('secondary/sevii_islands_123', 'basket'): (0x2BB,),
    # the brown wooden posts, two a cell: a row along the cell (`post`) or down it (`post column`)
    ('primary/general', 'post'): (0x0E6, 0x0E8, 0x0F8, 0x0F9),
    ('primary/general', 'post column'): (0x0EA, 0x0EB, 0x0F1, 0x0F2, 0x0F3),
    # the posts of Four Island and of Three Island's roof lines
    ('secondary/sevii_islands_45', 'post'): (0x2BF,),
    ('secondary/sevii_islands_123', 'post'): (0x31C, 0x31D, 0x31E, 0x31F),
    # white railings FireRed draws beside a gate or a pond, or behind a roof's top: the map's fence run
    ('primary/general', 'fence'): (0x227,),
    ('secondary/celadon_city', 'fence'): (0x2B0, 0x2B1, 0x2B2, 0x32E, 0x32F, 0x336),
    ('secondary/cerulean_city', 'fence'): (0x2AC,),
    ('secondary/sevii_islands_45', 'fence'): (0x2FD, 0x2FE, 0x2FF),
    ('secondary/sevii_islands_123', 'fence'): (0x324, 0x327, 0x32A, 0x32C),
    ('secondary/fuchsia_city', 'post'): (0x308, 0x309, 0x30A),
    ('secondary/viridian_forest', 'post column'): (0x28B, 0x28D, 0x2A6, 0x2A7),
}
POSTS = ('post', 'post column')
# the white railings added for the release after 1.3.2 (their own row, the-white-railings-stand)
EXIT_SAND = frozenset(("primary/general", m) for m in (0xDB, 0xDC, 0xDD))      # the plain sand of the Safari's and the forests' exit paths (its own row)
LATER_RAILS = frozenset([('primary/general', 0x227), ('secondary/cerulean_city', 0x2AC), ('secondary/fuchsia_city', 0x2AC), ('secondary/fuchsia_city', 0x2AF),
                         ('secondary/fuchsia_city', 0x337)]
                        + [('secondary/celadon_city', m) for m in (0x2B0, 0x2B1, 0x2B2, 0x32E, 0x32F, 0x336)]
                        + [('secondary/sevii_islands_123', m) for m in (0x324, 0x327, 0x32A, 0x32C)]
                        + [('secondary/sevii_islands_45', m) for m in (0x2FD, 0x2FE, 0x2FF)])
# the kinds a piece is made or cut for; a fence takes the map's fence run, `bare` takes nothing
MADE_LINES = ('hedge', 'kerb', 'statue', 'pillar', 'obelisk', 'memorial', 'awning', 'pole', 'crate', 'pot', 'basket', 'mailbox') + POSTS


def post_stands(fm, x, z, covered):
    """outdoor-things: whether a post cell takes the made posts. Where the fill would put the map's own fence it still does; the posts are made where nothing
    would show them: a cell FireRed's other rules call no fence, or one held covered (a tree's crown, a roof's edge) with no fence and no building drawn on it
    (`fm['line_cells']`, the import's own; without it a covered cell is left as it is)."""
    if covered:
        return 'line_cells' in fm and (x, z) not in fm['line_cells']
    return fill_kind(fm, x, z) != 'fence'
LINE_METATILES = {(tileset, m): kind for (tileset, kind), ids in _LINES.items() for m in ids}


def line_kind(fm, x, z):
    """'fence', 'hedge', 'kerb', 'mailbox' or 'bare' (nothing stands there) for a blocked cell of `_LINES`, else None."""
    metatile = fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff
    tilesets = fm.get('tilesets') or []
    index = 0 if metatile < 640 else 1
    return LINE_METATILES.get((tilesets[index], metatile)) if len(tilesets) > index else None


def round_bush(fm, x, z):
    """BUG-a03647f9 (bushes-green-blocks): whether the cell's picture is FireRed's round bush (primary 0x005), a `hedge` line's cell that takes a round bush and
    not the flat hedge's block (Route 10's column of them beside the Center)."""
    return fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff == 0x005 and (fm.get('tilesets') or [''])[0] == 'primary/general'


def line_no_cube(fm, fills):
    """kerb-mounds: the line cells the game must not stand its own block on (<map>_walls.json, `no_cube`): where nothing stands (`bare`: the game would stand a stone
    block on the gangway's awning cell) and where the fill's own thing is drawn (a low rail or wall leaves the cell's side open to the walls rule)."""
    drawn = {tuple(f['cell']) for f in fills if f.get('drawn')}
    return sorted((x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row)
                  if ch == 'X' and line_kind(fm, x, z) and (line_kind(fm, x, z) == 'bare' or (x, z) in drawn))


# BUG-9f8873ae: FireRed draws a rock in the sea over four water cells (top left, top right, bottom left, bottom right); every fill pass reads blocked land ('X') only, so
# none stood. primary/general's three pictures of it.
SEA_ROCKS = ((0x110, 0x111, 0x118, 0x119), (0x1CB, 0x1CC, 0x1D3, 0x1D4), (0x212, 0x213, 0x21A, 0x21B))


def sea_rocks(fm):
    """Where FireRed's sea rocks stand, as (x, z) in cell coordinates: the common corner of each rock's four cells."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    mid = lambda x, z: fm['cells'][z * w + x] & 0x3ff
    return [(x + 0.5, z + 0.5) for z in range(h - 1) for x in range(w - 1)
            if fm['tiles'][z][x] == 'W' and (mid(x, z), mid(x + 1, z), mid(x, z + 1), mid(x + 1, z + 1)) in SEA_ROCKS
            and all(fm['cells'][(z + j) * w + x + i] & 0xc00 for i in (0, 1) for j in (0, 1))]      # never where one surfs


SEA_ROCK_SIZE = 2.0      # cells: FireRed's sea rock is pictured over two cells by two
SEA_ROCK_SUNK = 0.45     # the share of its height that stands under the water


def rock_verts(p):
    """The places of a part's triangles (`model_parts`), in tiles."""
    return [v for _, tri in p['tris'] for v in tri]


def sea_rock_part(parts):
    """Let's Go's own sea rock: of a model's parts wearing `searock02_com`, the one nearest in shape to two cells by two (the least out of square, then the nearest in
    size), or None. Each part is one connected thing, as `model_parts` gives it."""
    def shape(p):
        xs, ys, zs = zip(*rock_verts(p))
        return max(xs) - min(xs), max(zs) - min(zs), max(ys) - min(ys)
    rocks = [p for p in parts if any((m or '').split('|')[0].split('/')[-1].startswith('searock02') for m, _ in p['tris'])]
    rocks = [p for p in rocks if min(shape(p)) > 0.05]
    if not rocks:
        return None
    w_d = lambda p: shape(p)[:2]
    return min(rocks, key=lambda p: (round(max(w_d(p)) / min(w_d(p)), 1), abs(max(w_d(p)) - SEA_ROCK_SIZE), p['key']))


def sea_rock_source(fm, level, path, lets_go=None):
    """The sea rocks of a map as a source of the fills scene: (file, places (x, y, z, scale) about the water's `level`); None without any. `lets_go`: (file, width, height)
    of Let's Go's own rock written with its foot at 0, scaled to FireRed's two cells; without it the made rock is written to `path`."""
    at = sea_rocks(fm)
    if not at:
        return None
    if lets_go:
        file, wide, high = lets_go
        k = round(SEA_ROCK_SIZE / wide, 3)
        return file, [(x, level - SEA_ROCK_SUNK * high * k, z, k) for x, z in at]
    import import_letsgo_rooms as rooms
    rooms.sea_rock_piece(path, 1.0, 1.0)
    return path, [(x, level, z, 1.0) for x, z in at]


# every-thing-has-maker: the sign boards FireRed draws with no sign event of its own, so their cells took a mound or nothing: they take a Let's Go sign.
SIGN_METATILES = {('primary/general', 0x002), ('primary/general', 0x003), ('secondary/saffron_city', 0x30C), ('secondary/saffron_city', 0x33C)}


def sign_tile(fm, metatile):
    tilesets, index = fm.get('tilesets') or [], 0 if metatile < 640 else 1
    return len(tilesets) > index and (tilesets[index], metatile) in SIGN_METATILES


def signs_without_a_board(fm, cover, boards):
    """The blocked cells with a sign of FireRed's that something else holds covered (a roof, a crown: `cover` half or more) while no board stands on them
    (`boards`: the cells a model's sign part or a placed sign stands on). The thing over the cell took FireRed's sign away (R15): it is opened to the fill
    and to the game's own post. A door's cell is left: its board is the building's."""
    w = len(fm['tiles'][0])
    behaviours = fm.get('behaviors') or []
    out = []
    for x, z in (tuple(s['at']) for s in fm.get('signs', []) if s.get('at')):
        if not (0 <= z < len(fm['tiles']) and 0 <= x < w) or fm['tiles'][z][x] != 'X' or cover[z][x] < 0.5 or (x, z) in boards:
            continue
        if behaviours and behaviours[z * w + x] in DOOR_BEHAVIOURS:
            continue
        if fill_kind(fm, x, z) == 'sign' or sign_tile(fm, fm['cells'][z * w + x] & 0x3ff):
            out.append((x, z))
    return sorted(out)


def things_without_a_piece(fm, cover, pieces, held=()):
    """A FireRed thing without a piece is made (R15, batch 6 beside FireRed): the blocked tree and fence cells something holds covered (`cover` half or more)
    while no piece of their kind stands on them. `pieces`: {cell: the kinds of the model's pieces over it}; `held`: cells whose thing comes another way (a
    building's, a planned fence, an instanced tree, a bridge). A cell under a building keeps the building. The caller opens them to the fill."""
    out = []
    for z, row in enumerate(fm['tiles']):
        for x, c in enumerate(row):
            if c != 'X' or cover[z][x] < 0.5 or (x, z) in held:
                continue
            kind = fill_kind(fm, x, z)
            if kind in ('tree', 'fence') and not {kind, 'building'} & set(pieces.get((x, z), ())):
                out.append((x, z))
    return sorted(out)


def signs_under_water(fm, cover, dry):
    """The blocked cells with a sign of FireRed's that only a water sheet holds covered (`cover` half or more, `dry`, the cover without water, under half): the water pass
    trims the sheet to the water's own cells later, and no sign stood there (the placard by Fuchsia's pen, (11, 10))."""
    return sorted((x, z) for x, z in (tuple(s['at']) for s in fm.get('signs', []) if s.get('at'))
                  if 0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][0]) and fm['tiles'][z][x] == 'X' and cover[z][x] >= 0.5 and dry[z][x] < 0.5)


# safari-hill-lumps-133 (BUG-18fb0872): the blocked cells of these metatiles of secondary/fuchsia_city are part of a big tree (crown tops 757..759, crown
# 765..767, trunk rows 773..783, their forest-column and edge forms: 772 and 780 are a crown's right side and the leaves at its foot, where no tree stands beside it)
SAFARI_BIG_TREES = frozenset(640 + n for n in (117, 118, 119, 124, 125, 126, 127, 132, 133, 134, 135, 139, 140, 141, 142, 143, 147, 149, 150, 151, 152, 153, 154, 157, 158,
                                             159, 160, 161, 162, 163, 164, 165, 166, 167))
BIG_TREE_CROWN = 766      # the middle of a big tree's crown: FireRed draws one for each tree
BIG_TREE_NEXT = 758      # under a 766 this is the next tree's crown (a forest column, one tree every two rows)
BIG_TREE_CLEAR = 2.0      # tiles; a big tree's crown never comes lower than this over a cell one walks on
BIG_TREE_WIDE = 3.0      # cells: the three columns FireRed draws one in
BIG_TREE_HIGH = 1.2      # tiles; a tree piece lower than this is a hedge or a bush: a tree cell takes it only where no tree fits
BIG_TREE_TALL = 2.6      # tiles: at least this high


def big_tree_cells(fm):
    """The blocked cells FireRed draws a big tree (or part of one) in."""
    w = len(fm['tiles'][0])
    if 'secondary/fuchsia_city' not in (fm.get('tilesets') or ()):
        return set()
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X' and (fm['cells'][z * w + x] & 0x3ff) in SAFARI_BIG_TREES}


def big_trees(fm):
    """One (crown cell, trunk cell) for each big tree: the crown is FireRed's 766, the trunk stands a row below it, in the crown's own cell where the next tree's
    crown (758) starts there or the cell below is not blocked. The trunk never stands on a cell one walks on."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cells = big_tree_cells(fm)
    out = []
    for x, z in sorted(cells):
        if (fm['cells'][z * w + x] & 0x3ff) != BIG_TREE_CROWN:
            continue
        below = z + 1 < h and (x, z + 1) in cells and (fm['cells'][(z + 1) * w + x] & 0x3ff) != BIG_TREE_NEXT
        out.append(((x, z), (x, z + 1) if below else (x, z)))
    return out


def crown_over_walked(fm, ground, tri):
    """Whether a crown triangle (where it stands, in tiles) hangs lower than BIG_TREE_CLEAR over a cell one walks on, measured over its corners and middle."""
    points = list(tri) + [tuple(sum(v[k] for v in tri) / 3 for k in range(3))]
    return any(walkable(fm, int(math.floor(p[0] + 0.5)), int(math.floor(p[2] + 0.5))) and
               p[1] - ground(p[0], p[2]) < BIG_TREE_CLEAR for p in points)


def own_tree(fm, x, z):
    """Does FireRed draw a tree on the cell: one of the map's tree metatiles, or its big Safari tree."""
    metatile = fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff
    return metatile in set(fm.get('tree_metatiles') or []) or (metatile in SAFARI_BIG_TREES and 'secondary/fuchsia_city' in (fm.get('tilesets') or ()))


def fill_kind(fm, x, z):
    """The kind of thing a blocking cell shows by FireRed's own tile (SF-6): a tree, a sign, a fence, else rock;
    a building's bare cells take a tree (where FireRed draws no wall there: `wall_cells` take nothing). R6: a blocked cell on a water's edge (a quay, a pier's side) takes a fence, never a boulder."""
    w = len(fm['tiles'][0])
    metatile = fm['cells'][z * w + x] & 0x3ff
    if own_tree(fm, x, z):
        return 'tree'      # one of FireRed's trees; its big Safari tree too, which the tree rule knows only the general tileset's crowns (the import stands one big tree for each: big_trees)
    if sign_tile(fm, metatile) or any(tuple(s.get('at', ())) == (x, z) for s in fm.get('signs', [])) or any(
            p.get('kind') == 'sign' and tuple(p['at']) == (x, z) for p in fm.get('props', [])):
        return 'sign'
    if metatile in world_fit.FENCES or metatile in set(fm.get('fence_metatiles') or []) or (x, z) in (fm.get('rails') or ()) or line_kind(fm, x, z) == 'fence':
        return 'fence'      # R17: and a lane map's rail; D-716: and any metatile that draws a post or railing (the map's `fence_metatiles`, as world_fill.rs is_fence reads it)
    for p in fm.get('props', []):
        if p.get('kind') in ('house', 'lab') and p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1]:
            # A building's own cells its Let's Go building leaves bare take undergrowth (the kit's rule, WR-3): a
            # second building on them would be a building FireRed does not have.
            return 'tree'
    if quay_edge(fm, x, z):
        return 'fence'
    return 'rock'


def quay_edge(fm, x, z):
    """R6: whether (x, z) is a cell of a harbour on the water's edge."""
    w = len(fm['tiles'][0])
    return harbour(fm) and any(0 <= x + dx < w and 0 <= z + dz < len(fm['tiles']) and fm['tiles'][z + dz][x + dx] == 'W' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))


DOOR_LINE = 2      # pewter-museum-rocks: how far in front of a door (cells, in a straight line) no mound stands


def kindless_beside_walk(fm):
    """BUG-70e70b97 (gaps-new-cells): the blocked cells of no kind (FireRed's metatile is no tree, fence, stone, bush or signpost, so the game's own filler stands
    nothing on it: world_fill.rs, D-716) that touch a cell one walks on (8 neighbours): the player meets them, and they showed bare ground or a 0.22 pebble
    (Fuchsia's strip south of the lake, Viridian Forest's (1,9), Route 2's (12,2)). They take a mound like a stone cell. Outdoors only (a cave's rock has its own rule).
    Not the cells in front of a door (pewter-museum-rocks): a warp's own cell, and the cells in a straight line from it at most DOOR_LINE away with only cells one
    walks on between, stand clear: a person-high mound there hid the hero at the museum's door. Every other kindless cell takes its mound as before (D-1210)."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return set()
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    clear = set()
    for wp in fm.get('warps') or []:
        if not wp.get('at'):
            continue
        ax, az = wp['at']
        clear.add((ax, az))
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            for n in range(1, DOOR_LINE + 1):
                c = (ax + dx * n, az + dz * n)
                clear.add(c)
                if not walkable(fm, *c):
                    break
    stone, bush = set(fm.get('stone_metatiles') or []), set(fm.get('bush_metatiles') or [])
    out = set()
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] != 'X' or (x, z) in clear:
                continue
            mid = fm['cells'][z * w + x] & 0x3ff
            if mid in stone or mid in bush or fill_kind(fm, x, z) != 'rock' or fm['behaviors'][z * w + x] == 0x84:
                continue
            if any(walkable(fm, x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b):
                out.add((x, z))
    return out


def bare_kindless(kindless, dry, line_cells, building_cells):
    """safari-cells part 1: of the kindless cells a player meets, the ones left bare, which take the mound. A cell under half covered (`dry`, the cover
    without a lake's water sheet) is bare unless a line piece holds it, or a building holds it AND something of the building stands over it (cover above 0):
    a building's bounding box (`building_cells`) holds the cells beside its front too (Cinnabar (12,11) and (16,11), 39 cells on 16 maps), where no
    triangle of it stands; holding them left FireRed's blocked cells bare and the mound planner never saw them."""
    return {(x, z) for x, z in kindless
            if dry[z][x] < 0.5 and (x, z) not in line_cells and not ((x, z) in building_cells and dry[z][x] > 0)}


def mound_cells(fm, lowered=()):
    """BUG-b63569f9 + BUG-70e70b97: the cells that take a mound: the outdoor stone cells a D-260 lowering did not touch (they already hold a Let's Go thing), and
    every blocked cell of no kind a player meets (`kindless_beside_walk`), lowered or not."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return set()
    w = len(fm['tiles'][0])
    stone = set(fm.get('stone_metatiles') or [])
    cells = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row)
             if ch == 'X' and (fm['cells'][z * w + x] & 0x3ff) in stone and (x, z) not in lowered}
    return {c for c in cells | kindless_beside_walk(fm)
            if not line_kind(fm, *c) and not sign_tile(fm, fm['cells'][c[1] * w + c[0]] & 0x3ff)}      # kerb-mounds: a line is never a mound, nor is a sign board


def turn_thing(t, quarters):
    """D-1282 (stone-rows-turn): the thing turned `quarters` quarter-turns about the vertical through its middle (`centre`), as gf2glb.convert's `place` turns the
    file (x' = x cos + z sin, z' = -x sin + z cos): its triangles and every part's box. Its middle, foot and height stay; a quarter-turn swaps the sides of a box."""
    quarters %= 4
    if quarters == 0:
        return t
    c, s = (1, 0, -1, 0)[quarters], (0, 1, 0, -1)[quarters]
    cx, cz = t['centre']

    def at(v):
        dx, dz = v[0] - cx, v[2] - cz
        return (cx + dx * c + dz * s, v[1], cz - dx * s + dz * c)
    parts = []
    for p in t['parts']:
        x0, x1, z0, z1 = p['bbox']
        xs, zs = zip(*[at((x, 0.0, z))[::2] for x in (x0, x1) for z in (z0, z1)])
        parts.append(dict(p, tris=[(n, tuple(at(v) for v in tri)) for n, tri in p['tris']], bbox=(min(xs), max(xs), min(zs), max(zs))))
    return dict(t, parts=parts, _foot={})


def _stands_in(t):
    """The box (x0, x1, z0, z1) of a thing as it stands: every part but its shadow on the ground."""
    boxes = [p['bbox'] for p in t['parts'] if p.get('kind') != 'walk'] or [p['bbox'] for p in t['parts']]
    return min(b[0] for b in boxes), max(b[1] for b in boxes), min(b[2] for b in boxes), max(b[3] for b in boxes)


def planted(t):
    """A tree as a fill plants it: on its own middle where its trunks' middle would put more of it than FILL_WIDEST's half to one side (it moves; its crown is several
    parts, round a trunk that need not be in the middle of them)."""
    if t['kind'] != 'tree':
        return t
    if '_planted' not in t:
        x0, x1, z0, z1 = _stands_in(t)
        cx, cz = t['centre']
        over = max(cx - x0, x1 - cx, cz - z0, z1 - cz) > FILL_WIDEST / 2 + 0.01
        t['_planted'] = dict(t, centre=((x0 + x1) / 2, (z0 + z1) / 2), _foot={}) if over else t
    return t['_planted']


def cell_fit(t):
    """R6: the scale that makes a thing at most FILL_WIDEST cells across (1.0 when it already is): the widest side of its parts' boxes, a tree's of them all together."""
    if t['kind'] != 'tree':
        return _part_fit(t)
    x0, x1, z0, z1 = _stands_in(t)
    return _fit(max(x1 - x0, z1 - z0))


def single_trees(t):
    """A grove is several trees in one thing, too wide to shrink to a cell (FILL_LEAST): it is planted by its single trees, each on a cell of its own. A tree here is a trunk
    (its parts by the batched mesh's `tree`, else lying within TRUNK_APART) with the parts nearest it; a part that is itself wider than a tree may be (a sheet of leaves over
    the whole grove) goes with none. Where the parts do not tell two trees apart the grove stays whole, and a smaller tree is asked before it."""
    if t['kind'] != 'tree' or _fit_of_box(_stands_in(t)) >= FILL_LEAST:
        return [t]
    if '_singles' not in t:
        widest = FILL_WIDEST / FILL_LEAST
        trunks = []      # [(tag, [trunk part])]
        for p in t['parts']:
            if not _is_trunk(p) or _fit_of_box(p['bbox']) < FILL_LEAST:
                continue
            near = next((ps for tag, ps in trunks if (tag == p.get('tree') if p.get('tree') is not None else
                         tag is None and math.dist(ps[0]['centre'], p['centre']) <= TRUNK_APART)), None)
            if near is None:
                trunks.append((p.get('tree'), [p]))
            else:
                near.append(p)
        at = [(sum(p['centre'][0] for p in ps) / len(ps), sum(p['centre'][1] for p in ps) / len(ps)) for _, ps in trunks]
        crowns = [[] for _ in trunks]
        for p in t['parts']:
            if _is_trunk(p) or len(trunks) < 2:
                continue
            i = min(range(len(trunks)), key=lambda i: (p.get('tree') is None or trunks[i][0] != p.get('tree'), math.dist(at[i], p['centre'])))
            b = p['bbox']
            if max(b[1] - at[i][0], at[i][0] - b[0], b[3] - at[i][1], at[i][1] - b[2]) <= widest / 2:
                crowns[i].append(p)
        out = []
        for (_, ps), leaves, c in zip(trunks, crowns, at):
            if leaves:
                one = dict(kind='tree', parts=ps + leaves, centre=c, _foot={})
                x0, x1, z0, z1 = _stands_in(one)
                out.append(dict(one, bbox=(x0, x1, z0, z1)))
        t['_singles'] = out or [t]
    return t['_singles']


def _fit_of_box(b):
    return _fit(max(b[1] - b[0], b[3] - b[2]))


def _part_fit(t):
    return _fit(max(max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) for p in t['parts']))


def _fit(side):
    return 1.0 if side <= FILL_WIDEST else round(FILL_WIDEST / side, 2)


def sources(things_by_model, kind):
    """The things of a kind a fill can take, in RC-3's order: [(model name, thing)] of the map's own models first,
    then of the same area's, then any (the caller orders `things_by_model` so)."""
    out = []
    for name, ts in things_by_model:
        for t in ts:
            if t['kind'] == kind:
                # saffron-road-squares: a shadow decal is no part of a thing a fill plants (`things` joins a tree's shadow to its tree; planted, the decal's
                # 112 small triangles drew black squares on Saffron's road), and a thing of decals alone is no thing.
                parts = [p for p in t['parts'] if not is_decal_part(p)]
                # vforest-crownless-trunks: a tree thing of trunk parts alone (its crown is another piece of the model) is no tree a fill plants: bare poles on the blocked cells
                if kind == 'tree' and parts and all(_is_trunk(p) for p in parts):
                    continue
                if parts:
                    out.append((name, t if len(parts) == len(t['parts']) else dict(t, parts=parts)))
    return out


def is_decal_part(p):
    """saffron-road-squares: a part whose every triangle wears a shadow decal's material (scenery_kinds.is_shadow_decal)."""
    return bool(p['tris']) and all(scenery_kinds.is_shadow_decal((n or '').split('|')[0].split('/')[-1]) for n, _ in p['tris'])


FILL_WIDEST = 1.5            # R6 (0.18.0): a fill is never wider than a cell and a half: a wider one is scaled to fit its cell
FILL_SCALES = (1.0,)          # SF-6a: a fill keeps its size: the nearest thing of its kind whose low geometry clears
FILL_LEAST = 0.75            # a fill tree is never shrunk under this (12-22): a smaller tree of its kind is asked first, and only where there is none does it shrink further
TRUNK_APART = 0.3            # tiles: trunk parts this near are one trunk (a grove's split into single trees)
FILL_SHRINK = (0.75,)         # the cells one walks on; only if none can, the nearest at 0.75 (its count reported)


_STRICT_FILL = False   # set by fill(strict=True): footprint() then counts what the report counts


def footprint(t, k, ky=1.0):
    """Where a thing reaches when its middle is on cell (0, 0) and its foot at height 0, scaled by k on all axes
    about its foot: {(dx, dz): [(sample x, sample z, height)]} of its points up to 3 cells above head height (whole
    cell offsets keep the samples; blocks_walk measures them against each cell's own ground)."""
    cache = t.setdefault('_foot', {})
    key = (k, _STRICT_FILL) if ky == 1.0 else (k, _STRICT_FILL, ky)
    if key not in cache:
        low = min(v[1] for p in t['parts'] for _, tri in p['tris'] for v in tri)
        cx, cz = t['centre']
        cells = {}
        for p in t['parts']:
            for _, tri in p['tris']:
                q = [((v[0] - cx) * k, (v[1] - low) * k * ky, (v[2] - cz) * k) for v in tri]
                for sx, sz, y in world_fit.low_points(q, -3.0, world_fit.HEAD + 3.0):
                    cells.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), []).append((sx, sz, y))
                if _STRICT_FILL and t['kind'] != 'fence' and max(v[1] for v in q) > world_fit.HIGH and min(v[1] for v in q) <= world_fit.OVERHEAD:
                    # the report's own measure (maps batch 1): a triangle that stands above a quarter tile and starts no higher than
                    # head height (2.0) covers all of its footprint: a crown sloping up from 1.0 covers the cell under its low edge
                    lo_, hi_ = min(v[1] for v in q), max(v[1] for v in q)
                    for sx, sz in world_fit.tri_samples(q):
                        cells.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), []).append((sx, sz, (lo_, hi_)))
        cache[key] = cells
    return cache[key]


def ways_in(fm):
    """S-3: the cells a way in leads over, which nothing may be drawn on or over: every cell one walks on within two
    steps of a warp (a door and the two cells before it), the cell an arrow warp leads into, and the open cells of the two rows beside each
    edge that joins another map (where the player comes in). {(x, z)}."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = set()
    for wp in fm.get('warps', []):
        x, z = wp['at']
        for dx in range(-2, 3):
            for dz in range(-2, 3):
                if abs(dx) + abs(dz) <= 2 and walkable(fm, x + dx, z + dz):
                    out.add((x + dx, z + dz))
    # stills10-diglett-entrances-sealed: the cell an arrow warp walks one into (MB_*_ARROW_WARP: a cave's way out FireRed draws open in its wall,
    # the Diglett's Cave entrances' (4, 7)) is a way in too: no fill stands on it (a rock fill sealed all six of the caves' ways out).
    behaviors = fm.get('behaviors') or []
    for wp in fm.get('warps', []):
        x, z = wp['at']
        step = world_fit.ARROW_WARP_STEP.get(behaviors[z * w + x]) if behaviors else None
        if step is not None:
            out.add((x + step[0], z + step[1]))
    for c in fm['connections']:
        for rows in range(2):
            cells = {'up': [(i, rows) for i in range(w)], 'down': [(i, h - 1 - rows) for i in range(w)],
                     'left': [(rows, j) for j in range(h)], 'right': [(w - 1 - rows, j) for j in range(h)]}[c['direction']]
            out.update(cell for cell in cells if walkable(fm, *cell))
    return out


def _hits(y, foot, g, top):
    """Whether a footprint point of height y (a number, or a strict triangle's (low, high)) over a cell of ground g counts against it: a number
    between HIGH and `top`; a triangle (the report's own measure: its high above a quarter tile, its low not above OVERHEAD, whatever the ground
    under it stands at)."""
    if isinstance(y, tuple):
        return foot + y[1] - g > world_fit.HIGH and foot + y[0] - g <= world_fit.OVERHEAD
    return world_fit.HIGH < foot + y - g < top


def reaches(fm, t, x, z, k, ground=None, taken=None, ways=(), ky=1.0, min_hit=None):
    """The cells one walks on that a thing placed at cell (x, z), scaled by k, stands on (SF-5a): half or more of the
    cell's samples hold its geometry between HIGH and head height above that cell's own ground, counted with what
    `taken` already holds there ({cell: samples}: the fills placed before it, so neighbours do not add up). A cell of
    `ways` (ways_in) counts whatever height the geometry is at above HIGH: a crown over a way in is in the way too."""
    ground = ground or (lambda x, z: 0.0)
    foot = ground(x, z)
    half = world_fit.SUB * world_fit.SUB / 2 if min_hit is None else min_hit      # min_hit: a fence rail, which stands on NO cell one walks on
    out = []
    signs = sign_cells(fm) if t.get('kind') != 'sign' else ()
    for (dx, dz), pts in footprint(t, k, ky).items():
        cx, cz = x + dx, z + dz
        sign = (cx, cz) in signs
        if not (sign or walkable(fm, cx, cz)):
            continue
        g = ground(cx, cz)
        top = float('inf') if (cx, cz) in ways else world_fit.WALK_TOP
        hit = {(sx + x * world_fit.SUB, sz + z * world_fit.SUB) for sx, sz, y in pts if _hits(y, foot, g, top)}
        # a sign's cell is stood ON at half of it, whatever `min_hit`: a fence's rail passing its edge is the fence's
        if len(hit | (taken or {}).get((cx, cz), set())) >= (world_fit.SUB * world_fit.SUB / 2 if sign else half):
            out.append((cx, cz))
    return out


def add_taken(fm, t, x, z, k, ground, taken, ways=(), ky=1.0):
    """Records where a placed fill stands on cells one walks on (its samples there, in the map's sample grid)."""
    ground = ground or (lambda x, z: 0.0)
    foot = ground(x, z)
    signs = sign_cells(fm) if t.get('kind') != 'sign' else ()
    for (dx, dz), pts in footprint(t, k, ky).items():
        cx, cz = x + dx, z + dz
        if (cx, cz) in signs or walkable(fm, cx, cz):
            g = ground(cx, cz)
            top = float('inf') if (cx, cz) in ways else world_fit.WALK_TOP
            taken.setdefault((cx, cz), set()).update((sx + x * world_fit.SUB, sz + z * world_fit.SUB) for sx, sz, y in pts
                                                     if _hits(y, foot, g, top))


def blocks_walk(fm, t, x, z, k, ground=None, taken=None, ways=(), ky=1.0, min_hit=None):
    """Whether a thing placed at cell (x, z), scaled by k, stands on a cell one walks on (SF-5a)."""
    return bool(reaches(fm, t, x, z, k, ground, taken, ways, ky, min_hit))

def fill(fm, cover, things_by_model, rocks_by_model, ground=None, min_rock=0.0, strict=False, more=None, mound=()):
    global _STRICT_FILL
    _STRICT_FILL = strict
    try:
        return _fill(fm, cover, things_by_model, rocks_by_model, ground, min_rock, more, mound)
    finally:
        _STRICT_FILL = False


FENCE_TOUCH = 0.06      # fence-fill-whole: tiles; a post touches a rail when their boxes (plan, and height) lie this near or overlap


def _fence_box(p):
    ys = [v[1] for _, tri in p['tris'] for v in tri]
    return p['bbox'], (min(ys), max(ys))


FENCE_TALL = 0.25       # fence-fill-whole: tiles; a part at least FENCE_RAIL_MIN long and this tall is a whole fence by itself (Cerulean's picket panels: 2.7 to 2.9 long, 0.4 tall, foot on the
                        # model's ground); a rail is 0.12 tall at most (read from the parts of Route 2, Viridian, Route 22, Route 17, Cerulean and Pallet: fixer3-runs\\fence-parts.md)
FENCE_SPAN = 0.8        # two rails over the same posts are one piece when their runs overlap this much of the shorter one, on one line in plan


def whole_fences(pool):
    """fence-fill-whole: [(model name, thing)] of WHOLE fences made of the fence things of `pool` (each one part), per model:
    - a part at least FENCE_RAIL_MIN long and FENCE_TALL tall is a whole fence by itself (a panel: rail and pickets in one mesh);
    - a rail (a part at least FENCE_RAIL_MIN long, lower than FENCE_TALL) with the posts (the shorter parts) that touch it, in plan and in height, is ONE piece: the rail's own
      underside stands on what the posts stand on, so a piece seated by its lowest vertex keeps the rail at the height Let's Go set it over its ground (Route 2's fill took a
      lone rail 0.07 high and set it down on the grass: one thin grey rod). All the rails that touch the same posts over the same run (an upper and a lower rail) are one piece.
    A rail no post touches makes none: it is never a donor alone while a whole one exists. A post two pieces touch is in both."""
    by = {}
    for name, t in pool:
        by.setdefault(name, []).extend(t['parts'])
    out = []
    for name, parts in by.items():
        boxes = [_fence_box(p) for p in parts]
        long_ = [i for i, (b, _) in enumerate(boxes) if max(b[1] - b[0], b[3] - b[2]) >= FENCE_RAIL_MIN]
        tall = [i for i in long_ if boxes[i][1][1] - boxes[i][1][0] >= FENCE_TALL]
        rails = [i for i in long_ if i not in set(tall)]
        short = [i for i in range(len(parts)) if i not in set(long_)]
        for i in tall:
            b = boxes[i][0]
            out.append((name, dict(kind='fence', parts=[parts[i]], bbox=b, centre=((b[0] + b[1]) / 2, (b[2] + b[3]) / 2))))
        posts_of = {}
        for i in rails:
            (x0, x1, z0, z1), (y0, y1) = boxes[i]
            posts_of[i] = {j for j in short if boxes[j][0][0] <= x1 + FENCE_TOUCH and boxes[j][0][1] >= x0 - FENCE_TOUCH and boxes[j][0][2] <= z1 + FENCE_TOUCH
                           and boxes[j][0][3] >= z0 - FENCE_TOUCH and boxes[j][1][0] <= y1 + FENCE_TOUCH and boxes[j][1][1] >= y0 - FENCE_TOUCH}
        rails = [i for i in rails if posts_of[i]]
        parent = {i: i for i in rails}

        def find(a):
            while parent[a] != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a

        def run(i):      # (along x?, the line's cross coordinate, from, to)
            (x0, x1, z0, z1), _ = boxes[i]
            return (True, (z0 + z1) / 2, x0, x1) if x1 - x0 >= z1 - z0 else (False, (x0 + x1) / 2, z0, z1)
        for a in rails:
            for b in rails:
                if a < b and posts_of[a] & posts_of[b]:
                    ra, rb = run(a), run(b)
                    shorter = min(ra[3] - ra[2], rb[3] - rb[2])
                    if ra[0] == rb[0] and abs(ra[1] - rb[1]) <= FENCE_TOUCH and min(ra[3], rb[3]) - max(ra[2], rb[2]) >= FENCE_SPAN * shorter:
                        parent[find(a)] = find(b)
        groups = {}
        for i in rails:
            groups.setdefault(find(i), []).append(i)
        for rs in groups.values():
            ps = sorted(set().union(*(posts_of[i] for i in rs)))
            ks = rs + ps
            bx = (min(boxes[k][0][0] for k in ks), max(boxes[k][0][1] for k in ks), min(boxes[k][0][2] for k in ks), max(boxes[k][0][3] for k in ks))
            out.append((name, dict(kind='fence', parts=[parts[k] for k in ks], bbox=bx, centre=((bx[0] + bx[1]) / 2, (bx[2] + bx[3]) / 2))))
    return out


FENCE_ROOF = 6.0     # tiles; a fence this far over the lowest fence of its model is a roof's railing (Celadon's department store: 9.1; the highest terrace read: 4.5)


def _off_roofs(pool):
    """A roof's railing is no fence a fill plants on the ground (Route 16 and Celadon stood its flat lattice panel, turned across the fence's line)."""
    low = {}
    for name, t in pool:
        low[name] = min([low.get(name, float('inf'))] + [p.get('low', 0.0) for p in t['parts']])
    return [(name, t) for name, t in pool if min(p.get('low', 0.0) for p in t['parts']) - low[name] <= FENCE_ROOF]


def _pool(kind, things_by_model, rocks_by_model, min_rock, posts_too=False, whole=False, own=False):
    """The things of a kind a fill can take from these models, in their order: [(model name, thing)]. `own`: the models are the map's own."""
    if kind == 'rock':
        # MC-11: a cave's stone (boulders(cave=True)) is one thing of all its parts, judged and placed by the whole stone
        rocks = [(n, p) for n, ps in rocks_by_model for p in ps]
        if min_rock:
            # R24: the pieces a cell's rock can be: whole rocks (at least `min_rock` across, with a body), when the models have any
            whole = [s for s in rocks if max(s[1]['bbox'][1] - s[1]['bbox'][0], s[1]['bbox'][3] - s[1]['bbox'][2]) >= min_rock
                     and has_a_body(s[1]) and not is_cliff_face(s[1])]
            rocks = whole or rocks
        return [(n, dict(kind='rock', parts=p.get('stone') or [p], centre=p['centre'])) for n, p in rocks]
    pool = [(n, one) for n, t in sources(things_by_model, kind) for one in single_trees(t) if kind != 'tree' or is_tree_sized(one)]
    if kind == 'sign':
        pool = [s for s in pool if not is_speck(s[1])]      # fuchsia-pen-placard: the map's own too
    if kind == 'sign' and not own:
        # OWN-SIGN (c, d): another model's sign is as tall as a post, or is the road sign (which goes first); a League board is lent to no map
        road = lambda t: any('bm_signboard01_01' in (m or '') for p in t['parts'] for m, _ in p['tris'])
        league = lambda t: any('bm_signboard05' in (m or '') for p in t['parts'] for m, _ in p['tris'])
        pool = sorted((s for s in pool if not league(s[1]) and (road(s[1]) or is_sign_sized(s[1]))), key=lambda s: not road(s[1]))
    if kind == 'fence':
        pool = _off_roofs(pool)
        # vp-small-pieces G9: a fence a fill draws is a piece a cell wide, never a lone post. Where the models have none, a wider rail (scaled to
        # fit its cell), and only where they have no rail at all the posts: no fence cell is left open.
        # `posts_too`: the last resort of a cell no model of any tier has a rail for (_fill asks again with it).
        if whole:
            # fence-fill-whole: a donor is a WHOLE fence (a rail and the posts that touch it); none in these models = none here (the caller asks the next tier)
            pool = whole_fences(pool)
        pool = [s for s in pool if is_fence_sized(s[1])] or [s for s in pool if is_fence_sized(s[1], FILL_WIDEST_FENCE)] or (pool if posts_too else [])
        pool = [(n, slice_wide_fence(t)) for n, t in pool]      # route17-fence-rails: a wide fence is cut to its middle cell, never scaled down to fit it
    return pool


def _fill(fm, cover, things_by_model, rocks_by_model, ground=None, min_rock=0.0, more=None, mound=()):
    """SF-6, S-3: each blocking cell under half covered gets a thing of its kind (the map's own models first, then the
    others in the order the caller gives them; nearest first) at its own size, the first whose low geometry stands on no cell one walks
    on and covers no way in (SF-5a, SF-6a, ways_in); if none can, the first of them at 0.75 that does; if none does,
    nothing is drawn there (`dropped`): never a fill on a cell one walks on or over a way in.
    `more` (R1): the pool's last tier, a function giving (things_by_model, rocks_by_model) of further models. It is asked once,
    and only when a cell has no thing of its kind in the models given, or none of them fits at its own size: that cell then takes
    the first of the further models' that fits at its own size; only if none does either is a thing shrunk (the models given
    first, then the further ones). What a cell gets is the same whether or not an earlier cell asked for them.
    [{cell, kind, scale, shrunk, intrudes, source: {model, group, first, at, parts, low}}] (source None if Let's Go
    has no such thing in the models read, or the cell was dropped)."""
    ways = ways_in(fm)
    out = []
    pools = {}
    spans = {}      # _thing_high's answers for this map
    late = {}      # the last tier, once asked for: 'models' = (things_by_model, rocks_by_model), then {kind: pool}
    taken = {}

    def late_models():
        if 'models' not in late:
            late['models'] = more()
        return late['models']

    def late_pool(kind):
        if more is None:
            return []
        if 'models' not in late:
            late['models'] = more()
        if kind not in late:
            late[kind] = _pool(kind, late['models'][0], late['models'][1], min_rock)
        return late[kind]

    def ranked(pool, x, z):
        order = {}
        for n, _ in pool:
            order.setdefault(n, len(order))
        return sorted(pool, key=lambda s: (order[s[0]], math.hypot(s[1]['centre'][0] - x, s[1]['centre'][1] - z)))

    def first(candidates, scales, x, z, min_hit=None, wide=False):
        return next(((n, t, k) for n, whole in candidates for t in [planted(whole)] for k in [cell_fit(t) * f for f in scales]
                     if (wide or t['kind'] != 'tree' or k >= FILL_LEAST) and not blocks_walk(fm, t, x, z, k, ground, taken, ways, 1.0, min_hit)), None)
    mound_pools = {}

    def whole_rocks(models_):
        return [(n, dict(kind='rock', parts=p.get('stone') or [p], centre=p['centre'])) for n, ps in models_[1] for p in ps
                if max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) >= ROCK_WHOLE and has_a_body(p) and not is_cliff_face(p)]

    def rim(x, z):
        w_, h_ = len(fm['tiles'][0]), len(fm['tiles'])
        if x in (0, w_ - 1) or z in (0, h_ - 1):
            return True
        return any(walkable(fm, x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b)

    mound_key = {}      # cell -> the source rock (its first part's key) of the mound stood on it
    mound_turn = {}      # cell -> the quarter-turns of the mound stood on it (D-1282)

    def round_(x, z, edge_only=False):
        """The source rocks of the mounds already stood on the cells round (x, z): the 8 cells, or the 4 that share an edge."""
        near = ((1, 0), (-1, 0), (0, 1), (0, -1)) if edge_only else tuple((a, b) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b)
        return {mound_key[(x + a, z + b)] for a, b in near if (x + a, z + b) in mound_key}

    def place_mound(x, z):
        """M-2 to M-5 (D-1174): the nearest whole rock (the map's own, its neighbours', then the area's) stretched upward about its foot to MOUND_HIGH over
        the ground, a rim cell's kept inside its own cell; None (today's fill) when no whole rock can."""
        if 'own' not in mound_pools:
            mound_pools['own'] = whole_rocks((things_by_model, rocks_by_model))
        tiers = [mound_pools['own']]
        if more is not None:
            if 'models' not in late:
                late['models'] = more()
            if 'far' not in mound_pools:
                mound_pools['far'] = whole_rocks(late['models'])
            tiers.append(mound_pools['far'])
        for pool in tiers:
            fits = []
            for n, t in ranked(pool, x, z):
                k = cell_fit(t)
                if rim(x, z):
                    side = max(max(q['bbox'][1] - q['bbox'][0], q['bbox'][3] - q['bbox'][2]) for q in t['parts'])
                    k = min(k, round(1.0 / side, 2)) if side > 1.0 else k
                ys = [v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri]
                high = (max(ys) - min(ys)) * k
                if high <= 0:
                    continue
                ky = max(1.0, MOUND_HIGH / high)
                if ky > MOUND_STRETCH:
                    continue
                if blocks_walk(fm, t, x, z, k, ground, taken, ways, ky):
                    continue
                key = t['parts'][0]['key']
                fits.append((n, t, k, ky, key))
                # D-1282 (vp-stone-rows): the nearest rock that fits is not taken for every cell of a run. The MOUND_CHOICES nearest rocks that fit are
                # kept; the cell takes the one its place in its 2 x 2 block names (stable: two imports give the same result; four rocks colour a run so
                # no two touching cells match), or, when a neighbour already stands on that rock, the nearest of the others that no neighbour has, then
                # that no cell sharing an edge has.
                if len(fits) >= MOUND_CHOICES:
                    break
            if fits:
                near4, near8 = round_(x, z, edge_only=True), round_(x, z)
                pick = sorted(fits, key=lambda f: (str(f[0]), f[4]))[(x % 2 + 2 * (z % 2)) % len(fits)]      # in one order for every cell
                for avoid in (near8, near4):
                    if pick[4] not in avoid:
                        break
                    pick = next((f for f in fits if f[4] not in avoid), pick)
                n, t, k, ky, key = pick
                # the height varies too, upward only (a mound still covers its cell), by the cell's hash, inside MOUND_STRETCH and where it blocks no walk
                for up in sorted(MOUND_UP, key=lambda u: u != MOUND_UP[(cell_hash(x, z) >> 4) % len(MOUND_UP)]):
                    kyv = min(MOUND_STRETCH, ky * up)
                    if kyv == ky or not blocks_walk(fm, t, x, z, k, ground, taken, ways, kyv):
                        ky = kyv
                        break
                mound_key[(x, z)] = key
                # D-1282 (stone-rows-turn): and the turn: a quarter-turn about its middle, by the cell's hash, that no cell sharing an edge has (two of the four are placed before
                # a cell: one is always free), the next of the four where the turned rock would stand on a cell one walks on
                lent = [mound_turn[c_] for c_ in ((x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)) if c_ in mound_turn]
                first = (cell_hash(x, z) * 2654435761 >> 15) % 4
                quarter, turned = 0, t
                for q_ in sorted((q_ for q_ in range(4) if q_ not in lent), key=lambda q_: (q_ - first) % 4):
                    cand = turn_thing(t, q_)
                    if q_ == 0 or not blocks_walk(fm, cand, x, z, k, ground, taken, ways, ky):
                        quarter, turned = q_, cand
                        break
                mound_turn[(x, z)] = quarter
                return n, turned, k, ky, quarter
        return None

    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if ch != 'X':
                continue
            made = line_kind(fm, x, z)
            if made in POSTS:
                if not post_stands(fm, x, z, cover[z][x] >= 0.5):
                    if cover[z][x] >= 0.5:
                        continue
                    made = None      # the map's own fence stands for them, as it did
            elif cover[z][x] >= 0.5 and made not in ('statue', 'mailbox'):      # BUG-301412b0: a statue stands wherever FireRed draws one, also before a gate that reaches into its cell
                continue
            kind = fill_kind(fm, x, z)
            if made is None and kind in ('rock', 'tree') and not own_tree(fm, x, z) and (x, z) in (fm.get('wall_cells') or ()):
                cover[z][x] = 1.0      # mounds-in-buildings: FireRed draws its building here; no rock or bush stands for a wall (BUG-d4e4501a)
                continue
            if made == 'bare':
                cover[z][x] = 1.0      # FireRed draws the floor there: no fill, and the game draws no block of its own
                continue
            if made is None and kind == 'rock' and fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff in (fm.get('bush_metatiles') or ()):
                out.append(dict(cell=[x, z], kind=kind, scale=1.0, shrunk=False, intrudes=0, low=True, source=dict(      # V7: FireRed's bush takes the made bush, no boulder
                    model='made:hedge:bush', made='hedge', group=0, first=0, at=[0.0, 0.0], parts=[[0, 0]], low=0.0)))
                continue
            if made in MADE_LINES:
                out.append(dict(cell=[x, z], kind=kind, scale=1.0, shrunk=False, intrudes=0, low=True, source=dict(
                    # one file a colour: a stone thing is the colour of its own metatile, so the metatile is in the model's name (a hedge is one green)
                    model=('made:hedge:bush' if round_bush(fm, x, z) else 'made:hedge') if made == 'hedge' else 'made:%s:%d' % (made.replace(' ', '_'), fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff),
                    made=made, group=0, first=0, at=[0.0, 0.0], parts=[[0, 0]], low=0.0)))
                continue
            if (x, z) in ways:
                # stills10-diglett-entrances-sealed: a blocked cell that is a way in is the cell an arrow warp leads into (FireRed's way out, drawn
                # open in its wall); no fill stands on it, whatever the models cover (Victory Road's two ways out had a rock on them).
                out.append(dict(cell=[x, z], kind=kind, source=None, dropped=True))
                continue
            mounded = None
            if (x, z) in mound and kind == 'rock':
                mounded = place_mound(x, z)
                if mounded is not None:
                    name, t, k, ky, quarter = mounded
                    add_taken(fm, t, x, z, k, ground, taken, ways, ky)
                    p = t['parts'][0]
                    out.append(dict(cell=[x, z], kind=kind, scale=k, stretch=round(ky, 3), mound=True, shrunk=False, intrudes=0, source=dict(
                        model=name, group=p['key'][0], first=p['key'][1], at=[round(t['centre'][0], 2), round(t['centre'][1], 2)], turn=quarter * 90,
                        parts=[list(q['key']) for q in t['parts']],
                        low=round(min(v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri), 3))))
                    continue
            if kind == 'fence':
                # G9: a fence cell takes a rail that stands on NO cell one walks on (a 1.0 to 1.5 rail centred on its cell reaches a quarter cell
                # into its neighbours, and a walkable neighbour must have none of it: min_hit=1), at its size, then at 0.75; the posts only
                # where no rail of any tier fits. Never a cell left open while any piece of fence exists.
                chosen, shrunk, near, far = None, False, [], []
                for stage in ('whole', False, True):      # fence-fill-whole: a whole fence of the map, then the area's, then the kit's; only then a rail alone, then posts
                    posts_too = stage is True
                    near = ranked(_pool(kind, things_by_model, rocks_by_model, min_rock, posts_too, stage == 'whole', own=True), x, z)
                    far = ranked(_pool(kind, late_models()[0], late_models()[1], min_rock, posts_too, stage == 'whole'), x, z) if more is not None else []
                    for scales, sh in ((FILL_SCALES, False), (FILL_SHRINK, True)):
                        chosen = first(near, scales, x, z, 1) or first(far, scales, x, z, 1)
                        if chosen is not None:
                            shrunk = sh
                            break
                    if chosen is not None:
                        break
                if not near and not far:
                    out.append(dict(cell=[x, z], kind=kind, source=None))
                    continue
                if chosen is None:
                    out.append(dict(cell=[x, z], kind=kind, source=None, dropped=True))
                    continue
                intrudes = 0
            else:
                if kind not in pools:
                    pools[kind] = _pool(kind, things_by_model, rocks_by_model, min_rock, own=True)
                near = ranked(pools[kind], x, z)
                chosen, far, tall_shrunk = None, [], False
                if kind == 'tree' and fill_kind(fm, x, z) == 'tree':      # (every tree of FireRed's, Route 16's row as the Safari's big ones: never a hedge where a tree fits)
                    tall = lambda pool: [s for s in pool if _high_kept(s[1], 1.0, spans) >= BIG_TREE_HIGH]
                    safari = (fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff) in SAFARI_BIG_TREES and 'secondary/fuchsia_city' in (fm.get('tilesets') or ())
                    tiers = [tall(near)] + ([tall(ranked(late_pool(kind), x, z))] if safari and more is not None else [])      # (the further models are read for the big trees only)
                    for scales in (FILL_SCALES, FILL_SHRINK):
                        chosen = chosen or next((c for c in (first(t, scales, x, z) for t in tiers) if c is not None), None)
                        if chosen is not None:
                            tall_shrunk = scales is FILL_SHRINK
                            break
                # row T: the map's own trees and boulders are asked at both sizes before any other model's
                mine = [s for s in near if s[0] in (fm.get('own_models') or ())] if kind in ('tree', 'rock') else []
                shrunk_own = False
                if chosen is None:
                    chosen = first(mine, FILL_SCALES, x, z)
                    shrunk_own = chosen is None and first(mine, FILL_SHRINK, x, z)
                    chosen = chosen or shrunk_own or first(near, FILL_SCALES, x, z)
                if chosen is None and more is not None:
                    far = ranked(late_pool(kind), x, z)
                    chosen = first(far, FILL_SCALES, x, z)
                if not near and not far:
                    out.append(dict(cell=[x, z], kind=kind, source=None))
                    continue
                shrunk = chosen is None or bool(shrunk_own)
                intrudes = 0
                if chosen is None:
                    chosen = first(near, FILL_SHRINK, x, z) or first(far, FILL_SHRINK, x, z)
                    if chosen is None and kind == 'tree':      # no tree of the kind is small enough: the nearest shrinks past FILL_LEAST before a cell is left bare
                        chosen = first(near, FILL_SCALES + FILL_SHRINK, x, z, wide=True) or first(far, FILL_SCALES + FILL_SHRINK, x, z, wide=True)
                        shrunk = chosen is not None and chosen[2] < cell_fit(chosen[1])
                    if chosen is None:
                        out.append(dict(cell=[x, z], kind=kind, source=None, dropped=True))
                        continue
            name, t, k = chosen
            add_taken(fm, t, x, z, k, ground, taken, ways)
            p = t['parts'][0]
            out.append(dict(cell=[x, z], kind=kind, scale=k, shrunk=shrunk, intrudes=intrudes, **(dict(mound_fallback=True) if (x, z) in mound else {}), source=dict(
                model=name, group=p['key'][0], first=p['key'][1], at=[round(t['centre'][0], 2), round(t['centre'][1], 2)],
                parts=[list(q['key']) for q in t['parts']],
                low=round(min(v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri), 3), **({'slice': True} if t.get('slice') else {}))))
    return out

def is_cliff_face(p):
    """S-28: a piece made of a Let's Go cliff material (cliff01_com_..., a terrain wall) is no rock: stood on a blocked cell as a
    fill it was a thin brown plank on the grass (Route 2 drew 175 of them in rows)."""
    names = [n for n, _ in p['tris']]
    return sum(1 for n in names if re.match(r'cliff\d', n or '')) * 2 > len(names)


def has_a_body(p):
    """S-28: a boulder has a body: its shortest side (width, depth or height) is at least a quarter of its longest. A flat card
    (a rock's soft-edged mask laid on the ground) is no boulder."""
    ys = [v[1] for _, tri in p['tris'] for v in tri]
    sides = (p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2], max(ys) - min(ys))
    return max(sides) > 0 and min(sides) >= 0.25 * max(sides)


LOW_HIGH = 0.5      # plain-blocks: a low thing is at most this high (tiles) at the scale it stands at
TOY_SCALE = 0.5      # a low thing shrunk below this to fit its cell is a toy: the cell takes the made-by-rule hedge instead
MADE_HEDGE = 'made:hedge'      # the `source.model` of that hedge
RUN_HIGH = 1.0      # a thing taken once across a run of blocked cells keeps its own size: a hedge may be this high
RUN_SLACK = 0.25      # a thing may stand this much (cells) longer than its run, over the run's end cells' edges
RUN_MIN = 3      # the shortest run (an odd number of cells in a line) a whole thing is taken across
LOW_CHOICES = 4      # plain-blocks: the nearest low things that fit; the cell's place in its 2 x 2 block names one (as the mounds do)


def low_pool(things_by_model, rocks_by_model):
    """plain-blocks (1.3.1): the things a blocked cell the import drew nothing on may stand, in the map's own order: [(model name, thing)] of WHOLE rocks, whole fences
    and small trees (bushes) of the models given. Never a made-up piece: each is a thing of Let's Go's own, whole."""
    rocks = [(n, dict(kind='rock', parts=p.get('stone') or [p], centre=p['centre'])) for n, ps in rocks_by_model for p in ps
             if max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) >= ROCK_WHOLE and has_a_body(p) and not is_cliff_face(p)]
    fences = _pool('fence', things_by_model, rocks_by_model, 0.0, False, True)
    bushes = sources(things_by_model, 'tree')
    return rocks + fences + bushes


def _thing_high(t, k):
    ys = [v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri]
    return (max(ys) - min(ys)) * k if ys else 0.0


def _high_kept(t, k, kept):
    """_thing_high, the thing walked once: `kept` ({id(t): (t, its height at scale 1)}) is one map's. A thing's height is its own, and a fill
    asks every thing of a pool for every cell (Saffron: every triangle of every thing, cell after cell)."""
    got = kept.get(id(t))
    if got is None:
        got = kept[id(t)] = (t, _thing_high(t, 1.0))      # (the thing held with its height, so its id stays its)
    return got[1] * k


def _inside_cell(t):
    """The scale that keeps a thing inside its own cell (1.0 when it already is): the widest side of its parts' boxes at most one cell."""
    side = max(max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) for p in t['parts'])
    return 1.0 if side <= 1.0 else round(1.0 / side, 2)


class LowFills:
    """plain-blocks (1.3.1, D-260, D-703): a blocked cell the import drew nothing on (its fill was dropped because it lay over a cell one walks on, no thing of its kind
    fits it, or it lies in the plain body of a building the game draws no slab for) takes a LOW thing of the map's own: a whole rock, fence or bush at most LOW_HIGH high
    at the scale it stands at (never stretched), kept inside its own cell and standing on no cell one walks on or over a way in. The map's own models first, then the
    neighbours', then `more()` (the area's) as every fill does. None when no thing of any tier fits: the cell is left as it was.
    One object for a whole map: the pools are read once, and a cell avoids the rock its neighbours stand."""

    def __init__(self, fm, things_by_model, rocks_by_model, ground, more=None):
        self.fm, self.ground, self.more = fm, ground, more
        self.tiers = [low_pool(things_by_model, rocks_by_model)]
        self.late = None
        self.ways = ways_in(fm)
        self.keyed = {}      # cell -> the first part's key of the thing stood on it
        self.spans = {}      # _thing_high's answers for this map

    def _tiers(self):
        yield self.tiers[0]
        if self.more is not None:
            if self.late is None:
                models_ = self.more()
                self.late = low_pool(models_[0], models_[1])
            yield self.late

    def pick(self, x, z, kind):
        """The fill record for cell (x, z) (its kind 'rock' or 'fence': a fence cell takes a fence first), or None."""
        fm = self.fm
        for pool in self._tiers():
            order = {}
            for n, _ in pool:
                order.setdefault(n, len(order))
            first = 'fence' if kind == 'fence' else 'rock'
            ranked = sorted(pool, key=lambda s: (s[1]['kind'] != first, order[s[0]], math.hypot(s[1]['centre'][0] - x, s[1]['centre'][1] - z)))
            if kind == 'fence' and quay_edge(fm, x, z):      # R6, rock on the jetty: a quay's end takes a fence, never a boulder
                ranked = [s for s in ranked if s[1]['kind'] == 'fence']
            fits = []
            for n, t in ranked:
                k = _inside_cell(t)
                high = _high_kept(t, k, self.spans)
                if high <= 0 or high > LOW_HIGH + 1e-9:
                    continue
                if blocks_walk(fm, t, x, z, k, self.ground, {}, self.ways, 1.0, 1):
                    continue
                fits.append((n, t, k, t['parts'][0]['key']))
                if len(fits) >= LOW_CHOICES:
                    break
            if not fits:
                continue
            near = {self.keyed[(x + a, z + b)] for a in (-1, 0, 1) for b in (-1, 0, 1) if (a or b) and (x + a, z + b) in self.keyed}
            fits.sort(key=lambda f: (str(f[0]), f[3]))
            pick = fits[(x % 2 + 2 * (z % 2)) % len(fits)]
            if pick[3] in near:
                pick = next((f for f in fits if f[3] not in near), pick)
            n, t, k, key = pick
            if k < TOY_SCALE:
                # R15 (D-1313): a cell whose bush would be shrunk to a toy takes the made-by-rule hedge instead: a block of the cell's size (import_letsgo_rooms.hedge_piece)
                self.keyed[(x, z)] = key
                return dict(cell=[x, z], kind=kind, scale=1.0, shrunk=False, intrudes=0, low=True, source=dict(
                    model=MADE_HEDGE, made='hedge', group=0, first=0, at=[0.0, 0.0], parts=[[0, 0]], low=0.0))
            self.keyed[(x, z)] = key
            p = t['parts'][0]
            return dict(cell=[x, z], kind=kind, scale=k, shrunk=False, intrudes=0, low=True, source=dict(
                model=n, group=p['key'][0], first=p['key'][1], at=[round(t['centre'][0], 2), round(t['centre'][1], 2)],
                parts=[list(q['key']) for q in t['parts']],
                low=round(min(v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri), 3), **({'slice': True} if t.get('slice') else {})))
        return None

    def pick_run(self, cells, kind):
        """vermilion-quay-wedge (R15, D-1313): a run of neighbouring blocked cells in a line (`cells`, ordered along it, `axis` the same x or the same z) takes a thing of the
        map's own ONCE across the whole run at its own size (never one shrunk copy a cell). The longest odd window of the run (at least RUN_MIN cells) that holds a
        thing at scale 1, at most RUN_HIGH high, whose length lies along the run and whose width fits one cell, standing on no cell one walks on: the fill record of the
        window's middle cell, and the window's cells. None when none fits."""
        fm = self.fm
        n = len(cells)
        if n < RUN_MIN:
            return None
        along = 0 if cells[0][1] == cells[-1][1] else 1
        for length in range(n if n % 2 else n - 1, RUN_MIN - 1, -2):
            for start in range(0, n - length + 1):
                window = cells[start:start + length]
                x, z = window[length // 2]
                for pool in self._tiers():
                    order = {}
                    for nm, _ in pool:
                        order.setdefault(nm, len(order))
                    first = 'fence' if kind == 'fence' else 'rock'
                    ranked = sorted(pool, key=lambda s: (s[1]['kind'] != first, order[s[0]], math.hypot(s[1]['centre'][0] - x, s[1]['centre'][1] - z)))
                    for nm, t in ranked:
                        xs = [v for q in t['parts'] for v in (q['bbox'][0], q['bbox'][1])]
                        zs = [v for q in t['parts'] for v in (q['bbox'][2], q['bbox'][3])]
                        wx, wz = max(xs) - min(xs), max(zs) - min(zs)
                        long_side, short_side = (wx, wz) if along == 0 else (wz, wx)
                        high = _high_kept(t, 1.0, self.spans)
                        if long_side <= 1.0 + 1e-9 or long_side > length + RUN_SLACK or short_side > 1.0 + RUN_SLACK or high <= 0 or high > RUN_HIGH + 1e-9:
                            continue
                        if blocks_walk(fm, t, x, z, 1.0, self.ground, {}, self.ways, 1.0, 1):
                            continue
                        p = t['parts'][0]
                        self.keyed[(x, z)] = p['key']
                        return window, dict(cell=[x, z], kind=kind, scale=1.0, shrunk=False, intrudes=0, low=True, source=dict(
                            model=nm, group=p['key'][0], first=p['key'][1], at=[round(t['centre'][0], 2), round(t['centre'][1], 2)],
                            parts=[list(q['key']) for q in t['parts']],
                            low=round(min(v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri), 3), **({'slice': True} if t.get('slice') else {})))
        return None


TREE_MIN = 1.5     # S-29: a tree fill is at least this wide (cells), as a tree is


SIGN_MIN = 1.0     # vp-sign-block: a sign fill is at least this high (cells); the kit's own signpost, which the game stands on every sign cell a file leaves bare, is 1.51


SPECK = 0.25       # a thing smaller than this (cells) every way is nothing one sees: a nail, a label split off its board


def is_speck(t):
    """fuchsia-pen-placard (BUG-165d6e27): Fuchsia's model holds a sign-named sliver (six triangles, a twentieth of a cell). Taken as the fill of the
    placard's cell in the pen's fence, nothing stood there to be seen."""
    points = [v for p in t['parts'] for _, tri in p['tris'] for v in tri]
    return bool(points) and all(max(v[i] for v in points) - min(v[i] for v in points) < SPECK for i in range(3))


def is_sign_sized(t):
    """vp-sign-block: a sign FireRed blocks a cell with is drawn by a thing as tall as a post. Let's Go's `signboard01_01_area02` is a stone slab
    (0.6 to 0.8 high, no post): taken as the fill it stood in the cell of the kit's signpost, a post through a white block (G10 of the census)."""
    ys = [y for p in t['parts'] for _, tri in p['tris'] for _, y, _ in tri]
    return not ys or max(ys) - min(ys) >= SIGN_MIN


FENCE_MIN = 1.0      # vp-small-pieces G9: a fence fill is at least this wide (cells): a rail. A post is 0.1 to 0.3 wide, a flat card 0.2
FILL_WIDEST_FENCE = 99.0


def _clip_tri_to_window(tri, x0, x1, z0, z1):
    """The triangle `tri` (three (x, y, z) corners) cut to the plan window x0..x1, z0..z1 (Sutherland-Hodgman on the plan, heights carried along each edge), as triangles."""
    poly = list(tri)
    for axis, bound, keep_below in ((0, x0, False), (0, x1, True), (2, z0, False), (2, z1, True)):
        out = []
        for a, b in zip(poly, poly[1:] + poly[:1]):
            ina = a[axis] <= bound if keep_below else a[axis] >= bound
            inb = b[axis] <= bound if keep_below else b[axis] >= bound
            if ina:
                out.append(a)
            if ina != inb:
                f = (bound - a[axis]) / (b[axis] - a[axis])
                out.append(tuple(a[i] + f * (b[i] - a[i]) for i in range(3)))
        poly = out
        if len(poly) < 3:
            return []
    return [(poly[0], poly[k], poly[k + 1]) for k in range(1, len(poly) - 1)]


def slice_wide_fence(t):
    """route17-fence-rails: a fence donor wider than a fill may be (FILL_WIDEST) is a long run of the model's (Route 17's guard rail is 9 cells across). Scaled to fit one
    cell by `cell_fit` it came out 0.17 of its size: a rail 0.12 high and 0.02 thick lying on the ground, and its posts as thin as hairs. The cell takes the run's middle
    cell instead, at its own size: the thing's triangles cut to the cell about its middle (the thing's file is cut the same way, import_letsgo_field.place_fills), marked
    `slice`. A donor that is not wider comes back as it is."""
    boxes = [p['bbox'] for p in t['parts'] if 'bbox' in p]
    if not boxes or max(max(b[1] - b[0], b[3] - b[2]) for b in boxes) <= FILL_WIDEST + 0.05:
        return t
    cx, cz = t['centre']
    parts = []
    for p in t['parts']:
        tris = [(m, c) for m, tri in p['tris'] for c in _clip_tri_to_window(tri, cx - 0.5, cx + 0.5, cz - 0.5, cz + 0.5)]
        if tris:
            xs = [v[0] for _, c in tris for v in c]
            zs = [v[2] for _, c in tris for v in c]
            parts.append(dict(p, tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs))))
    if not parts:
        return t
    return dict(t, parts=parts, slice=True, bbox=(min(p['bbox'][0] for p in parts), max(p['bbox'][1] for p in parts), min(p['bbox'][2] for p in parts), max(p['bbox'][3] for p in parts)))


def is_fence_sized(t, widest=FILL_WIDEST + 0.05):
    """vp-small-pieces G9: a fence FireRed blocks a cell with is drawn by a piece a cell wide, a rail (1.0 to FILL_WIDEST across: it is never scaled
    down). The fence fill took ONE part, the nearest, and on Route 2 (40 cells), Pewter and Route 3 that part was a lone post (16 triangles, a quarter of a
    cell across, no rail): a row of bare sticks. `widest` None-like large: any rail, wider ones scaled to fit their cell by cell_fit."""
    boxes = [p['bbox'] for p in t['parts'] if 'bbox' in p] or ([t['bbox']] if 'bbox' in t else [])
    if not boxes:
        return True
    side = max(max(b[1] - b[0], b[3] - b[2]) for b in boxes)
    return FENCE_MIN <= side <= widest


def is_tree_sized(t):
    """S-29: a tree FireRed blocks a cell with is drawn by a thing as wide as a tree. A low shrub or a hedge piece (a fifth of a cell
    across) stood on every cell of a tree row drew it as one long dark streak of undergrowth (Route 2)."""
    if 'bbox' not in t:
        return True
    x0, x1, z0, z1 = t['bbox']
    return max(x1 - x0, z1 - z0) >= TREE_MIN


def stones(parts):
    """MC-11 (BUG-cc0edacb): the parts of one mesh that meet at a corner's place are one stone, as gf2glb's standing pieces are (a piece is the
    triangles joined by a shared vertex or a shared place). Victory Road's rubble (its column blocks and column drums) is drawn flat-shaded: each
    face, or two or three faces, has corners of its own, so a part (joined by a shared vertex) is a face of a stone, not the stone. [[part]] in
    the parts' order, each stone's parts in theirs."""
    stones_, at = [], {}
    parent = list(range(len(parts)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for i, p in enumerate(parts):
        for _, tri in p['tris']:
            for v in tri:
                k = (p['key'][0], round(v[0], 3), round(v[1], 3), round(v[2], 3))
                if k in at:
                    parent[find(i)] = find(at[k])
                else:
                    at[k] = i
    index = {}
    for i, p in enumerate(parts):
        r = find(i)
        if r not in index:
            index[r] = len(stones_)
            stones_.append([])
        stones_[index[r]].append(p)
    return stones_


def stone(ps):
    """One stone (`stones`) as one part, for the rules that read a part (has_a_body, is_cliff_face, the fill's box and middle): its first part's
    key, all its triangles and box, and `stone`, its parts (what a fill of it draws)."""
    tris = [t for p in ps for t in p['tris']]
    xs = [v[0] for _, tri in tris for v in tri]
    zs = [v[2] for _, tri in tris for v in tri]
    bbox = (min(xs), max(xs), min(zs), max(zs))
    return dict(ps[0], tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), low=min(p['low'] for p in ps), stone=list(ps))


def is_ceiling(p):
    """seafoam-b3f-plates: a part drawn wholly in a cave's ceiling picture (`tenjo*`, the model's roof over the cave) is no rock: Seafoam's 1F, B1F, B2F
    and B3F fills were every one a ceiling piece (322, 292, 258, 371), a slab or a cube of the roof stood on a blocked cell of the floor."""
    return bool(p['tris']) and all((name or '').lower().startswith('tenjo') for name, _ in p['tris'])


def has_grass(p):
    """A part that wears a grass, lawn or leaf picture on any of its triangles: by the kinds table (`scenery_kinds.is_grass`, `is_foliage`; a material name `a|b`
    names two) or by the material's own name, which names each picture blended on it (`rock01_com_grass01_com` is rock with a grass top)."""
    return any(scenery_kinds.is_grass(seg) or scenery_kinds.is_foliage(seg) or any(w in seg.lower() for w in ('grass', 'lawn', 'leaf'))
               for n, _ in p['tris'] for seg in str(n).split('|'))


def bare_stones(cave, rocks_by_model):
    """In a cave a fill takes no stone with grass or leaves on it (Route 20's rock01_com_grass01_com stood in Seafoam's ice): [(model, rocks)] with those parts left out of each model's
    rocks. A bare rock of the same outdoor model stays, and a cell whose every stone had grass takes the nearest bare one that fits (the fill's own choice among what is left)."""
    return [(n, [p for p in rocks if not has_grass(p)]) for n, rocks in rocks_by_model] if cave else list(rocks_by_model)


def own_stones(cave, rocks_by_model, own):
    """In a cave a fill's rock is the cave's own: [(model, rocks)] of the models of this map (`own`) where they hold a rock, else what `rocks_by_model` holds (a cave
    whose model has no rock still takes a bare neighbour's). Outdoors every model's."""
    mine = [(n, rocks) for n, rocks in rocks_by_model if n in own and rocks]
    return mine if cave and mine else list(rocks_by_model)


def late_stones(cave, late, rocks_by_model, own):
    """The last tier's rocks (the other models of the area, asked for when a cell no rock fits at its own size): in a cave with a rock of its own there are none (the own
    rock is shrunk instead: Diglett's Cave stood Route 2's grass-topped rocks on its walls); otherwise the bare ones in a cave, all outdoors."""
    if cave and any(rocks for n, rocks in rocks_by_model if n in own):
        return []
    return bare_stones(cave, late)


def cave_donors(cave, things_by_model, rocks_by_model, own, more):
    """(things, rocks, the last tier) the fills of a map draw from. A cave's fill takes cave pieces only (BUG-d0ba3668, BUG-29bccbe5, BUG-d497c68c: Route 2's rope
    fence stood on Diglett's Cave walls, a leaf bush on a rock): its own models' (`own`), and no last tier of outdoor models. Outdoors every model's."""
    if not cave:
        return things_by_model, rocks_by_model, more
    return [s for s in things_by_model if s[0] in own], [s for s in rocks_by_model if s[0] in own], None


def cave_fill_left(cave, fill):
    """A cave's cell no cave piece takes is rock: the plan's made rock mass stands on it (cave_plan.wall_cells)."""
    if cave:
        for f in fill:
            if not f.get('source'):
                f['kind'] = 'rock'
    return fill


# FireRed's mountain, the general tileset's metatiles of its wall and top (cliffs-as-boulders); 159 and 183 are the single round rocks, 116 is black, 137 and 145 stairs, 169 a cave's door.
MOUNTAIN = (set(range(104, 116)) | set(range(117, 137)) | set(range(138, 145)) | set(range(146, 159)) | set(range(160, 164)) | {168, 170, 171, 178, 179, 186, 187, 271}
            | set(range(176, 183)) | {184, 185} | set(range(497, 503)))


def mountain_cells(fm):
    """cliffs-as-boulders (BUG-74d4b493): the blocked cells outdoors on which FireRed draws its mountain: each is the cliff's, never a single boulder's."""
    if fm.get('indoor') or not str((fm.get('tilesets') or ('',))[0]).endswith('general'):
        return set()
    w = len(fm['tiles'][0])
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X' and (fm['cells'][z * w + x] & 0x3ff) in MOUNTAIN}


def point_down(p):
    """A crystal that stands on its point: its lowest tenth is under 0.4 as wide as its upper half. A cave model's hanging crystals are such (Cerulean: rows of
    them stood on the floor)."""
    if not all((name or '').lower().startswith('crystal') for name, _ in p['tris']):
        return False      # a boulder's foot is narrow too; only the crystals were seen turned over
    pts = [v for _, tri in p['tris'] for v in tri]
    low, high = min(v[1] for v in pts), max(v[1] for v in pts)

    def width(a, b):
        band = [v for v in pts if low + a * (high - low) <= v[1] <= low + b * (high - low)]
        return max(max(v[k] for v in band) - min(v[k] for v in band) for k in (0, 2)) if band else 0.0
    return width(0.0, 0.1) < 0.4 * width(0.5, 1.0)


def is_shard(p):
    """BUG-2ade1ce1: a crystal lower than 0.4 of a cell is the floor's own sparkle, no stone of a cell: stood alone it read as a flat pink splash and pale
    shards on Cerulean Cave's floor."""
    if not p['tris'] or not all((name or '').lower().startswith('crystal') for name, _ in p['tris']):
        return False
    ys = [v[1] for _, tri in p['tris'] for v in tri]
    return max(ys) - min(ys) < 0.4


def is_column(p):
    """BUG-0b7aa320: a piece wholly in a cliff column's picture (`column*`): stood on cells it made rows of one stone drum."""
    return bool(p['tris']) and all((name or '').lower().startswith('column') for name, _ in p['tris'])


def boulders(parts, cave=False):
    """Rock parts small enough to stand as a thing of their own (SF-6's rock for a rock cell). MC-11: a cave model's rock is the whole stone
    (`stones`, its parts in `stone`), judged whole: a stone's face alone is no rock (stood on a blocked cell it was a thin dark slab tilted in
    Victory Road's floor, BUG-cc0edacb). A cave model's rocks are read only by its own map's fills (MC-8: a cave's things are never a fill
    for another map), so the rule reaches no other map."""
    rocky = [p for p in parts if p['kind'] in ('rock', 'wall') and not is_ceiling(p)]
    if cave:
        rocky = [stone(ps) if len(ps) > 1 else ps[0] for ps in stones(rocky)]
        rocky = [p for p in rocky if not point_down(p) and not is_column(p) and not is_shard(p)]      # the pieces that stand on the cave's floor; no cliff column
    return [p for p in rocky if p['bbox'][1] - p['bbox'][0] <= BOULDER and p['bbox'][3] - p['bbox'][2] <= BOULDER
            and not is_cliff_face(p) and has_a_body(p)]


# CAVE-FALLS-STAIRS-1221 part W (BUG-32280478): one definition of a cave's water for every cave, model or Sevii.
MB_WATERFALL, MB_HOT_SPRINGS = 0x13, 0x28
MB_CURRENTS = range(0x50, 0x54)
CAVE_POND_RIM = 0.12      # a pool lies one rim under the lowest ground beside it when Let's Go's own water does not cover it (stand_in.POND_RIM)
CAVE_BED_UNDER = 0.3      # a pool's floor lies this far under its level (wet_rules.SHORE_DOWN)


def cave_water(fm):
    """The cells of a cave FireRed draws water on: its water tiles ('W'), every wet behaviour (WET_BEHAVIOURS: currents, falls, deep and shallow water)
    on a cell that is no wall, and its hot springs (MB_HOT_SPRINGS). A cell of a warp is no water but for a drowned warp (`drowned_warps`). A fall's cells
    in a wall stay wall."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    behaviours = fm.get('behaviors') or []
    if len(behaviours) != w * h:
        raise ValueError(f"{fm.get('id')}: {len(behaviours)} metatile behaviours for {w * h} cells (world.json): its water cannot be read")
    warps = {tuple(wp['at']) for wp in fm.get('warps', [])}
    out = set()
    for z in range(h):
        for x in range(w):
            ch, b = fm['tiles'][z][x], behaviours[z * w + x]
            if (x, z) in warps:
                continue
            if ch == 'W' or b == MB_HOT_SPRINGS or b in MB_CURRENTS or (ch != 'X' and b in WET_BEHAVIOURS):
                out.add((x, z))
    return out | drowned_warps(fm, out)


def drowned_warps(fm, water):
    """A warp on a wet behaviour (WET_BEHAVIOURS) whose other four neighbours are all water (`water`: the cave's water without warps), wall (or off the
    map) or another such warp: one surfs onto it, so it is the pool's water (Seafoam B3F (23,9), (24,9) and B4F (8,17), (9,17), warps on a current among
    water). A warp with a floor cell beside it stays a warp on the floor: the largest set of wet warps that hold this together."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    behaviours = fm['behaviors']
    tiles = fm['tiles']
    drowned = {tuple(wp['at']) for wp in fm.get('warps', []) if behaviours[wp['at'][1] * w + wp['at'][0]] in WET_BEHAVIOURS}
    while True:
        out = set()
        for x, z in drowned:
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = (x + dx, z + dz)
                if 0 <= n[0] < w and 0 <= n[1] < h and n not in water and n not in drowned and tiles[n[1]][n[0]] != 'X':
                    out.add((x, z))
                    break
        if not out:
            return drowned
        drowned -= out


def cave_falls(fm):
    """The cave's falls: groups of joined waterfall cells (MB_WATERFALL) that are no wall and no warp: [set of cells]."""
    return patches({c for c in cave_water(fm) if fm['behaviors'][c[1] * len(fm['tiles'][0]) + c[0]] == MB_WATERFALL})


def cave_wet(fm):
    """A copy of the map whose letter is 'W' on every cell of `cave_water`: what the height passes and the wet rules read in a model cave. The map's own
    cells and behaviours do not change; a cave whose water is its 'W' alone comes back equal."""
    water = cave_water(fm)
    if all(fm['tiles'][z][x] == 'W' for x, z in water):
        return fm
    tiles = [list(row) for row in fm['tiles']]
    for x, z in water:
        tiles[z][x] = 'W'
    return dict(fm, tiles=[''.join(row) for row in tiles])


def cave_pools(fm, model_levels, ground):
    """The cave's pools: each group of joined water cells without the falls is ONE pool with ONE level: Let's Go's own water level where the model's water
    (`model_levels`: {cell: level}) covers half or more of the pool's cells, else one rim under the lowest ground (`ground(x, z)`) of the cells round it.
    [{set, level, drawn}] (`drawn`: the level is Let's Go's own water's)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    falls = {c for g in cave_falls(fm) for c in g}
    out = []
    for group in sorted(patches(cave_water(fm) - falls), key=min):
        seen = [model_levels[c] for c in group if c in model_levels]
        drawn = len(seen) * 2 >= len(group)
        if drawn:
            level = round(min(seen), 3)
        else:
            banks = {(x + dx, z + dz) for x, z in group for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))
                     if 0 <= x + dx < w and 0 <= z + dz < h and (x + dx, z + dz) not in group}
            level = round(min(ground(*c) for c in (banks or group)) - CAVE_POND_RIM, 3)
        out.append(dict(set=group, level=level, drawn=drawn))
    return out


def pool_floor(grid, res, pools):
    """The grid with the samples over a pool's cells lowered to CAVE_BED_UNDER under its level, never raised (a copy)."""
    out = [row[:] for row in grid]
    for pool in pools:
        bed = round(pool['level'] - CAVE_BED_UNDER, 3)
        for j, row in enumerate(out):
            for i, v in enumerate(row):
                if v > bed and cell_of((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) in pool['set']:
                    row[i] = bed
    return out


FALL_RISE = 1.0      # a row of fall is one cave level (FireRed draws one row of fall a level): the head is held between foot + 1 and foot + this x rows
FALL_SHEET_OVER = 0.05      # the fall sheet lies this far over the fall's line


def cave_fall_plan(fm, pools, tops, ground):
    """CAVE-FALLS-STAIRS part F: for each fall (cave_falls) the foot pool (the pool that touches its south row: the fall's foot level), the head (the pool
    that touches its north row: its level; else the drawn top of the blocked cells north of it, `tops` {cell: top}, held between foot + 1.0 and foot +
    FALL_RISE x rows). A head pool whose level is one rim under its banks and lies under the foot is lifted, in `pools`, to one level over the foot (Seafoam
    B3F: its banks are rock the model draws low); a head under the foot from Let's Go's own water raises ValueError naming the map.
    [{cells, north, south, head, foot, rows}]."""
    out = []
    for group in sorted(cave_falls(fm), key=min):
        zs = [z for _, z in group]
        z0, z1 = min(zs), max(zs)
        xs = sorted({x for x, _ in group})
        rows = z1 - z0 + 1
        level_at = lambda cells: next((p['level'] for p in pools if any(c in p['set'] for c in cells)), None)
        foot = level_at([(x, z1 + 1) for x in xs])
        if foot is None:
            # no pool under it: its bottom, the lower of the ground beyond and its own last ground (the rock a fall runs into stands higher than the fall)
            foot = round(min(min(ground(x, z1 + 1.0), ground(x, z1 + 0.375)) for x in xs), 3)
        upper = next((p for p in pools if any((x, z0 - 1) in p['set'] for x in xs)), None)
        if upper and not upper['drawn'] and upper['level'] < foot:
            upper['level'] = round(foot + FALL_RISE, 3)
        head = level_at([(x, z0 - 1) for x in xs])
        if head is None:
            seen = [tops[(x, z0 - 1)] for x in xs if (x, z0 - 1) in tops]
            head = max(seen) if seen else foot + FALL_RISE
            head = round(min(max(head, foot + FALL_RISE), foot + FALL_RISE * rows), 3)
        elif head < foot:
            raise ValueError(f"{fm.get('id')}: the fall at x {xs[0]}..{xs[-1]}, z {z0}..{z1} has its head pool ({head}) under its foot pool ({foot}): the cave's water levels disagree")
        out.append(dict(cells=group, north=z0 - 0.5, south=z1 + 0.5, head=head, foot=foot, rows=rows))
    return out


def fall_grid(grid, res, plans):
    """The grid with the samples over a fall's cells on the straight line from its head (north edge) to its foot (south edge) (a copy)."""
    out = [row[:] for row in grid]
    for p in plans:
        for j, row in enumerate(out):
            z = (j + 0.5) / res - 0.5
            if not p['north'] <= z < p['south']:
                continue
            for i in range(len(row)):
                if cell_of((i + 0.5) / res - 0.5, z) in p['cells']:
                    row[i] = round(p['head'] + (p['foot'] - p['head']) * (z - p['north']) / (p['south'] - p['north']), 3)
    return out


STAIRS_BEHAVIOUR = 0x2A
OWN_TREADS = 0.6      # a floor whose up-facing area is this share level (within TREAD_FLAT) over a run already has Let's Go's own treads
TREAD_FLAT = 0.02
TREADS_A_CELL = 4      # treads laid a cell: one a sample (res 4)


def _tri_area_up(tri):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ny = (bz - az) * (cx - ax) - (bx - ax) * (cz - az)      # y of the cross product (up-facing when positive in this winding or its mirror)
    return abs(ny) / 2.0
