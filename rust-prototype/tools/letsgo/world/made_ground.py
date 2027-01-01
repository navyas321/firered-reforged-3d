"""The made ground of an added place (FORM.md, "Added zones"), by rule from its zone file: a face over every half of every cell at its height
(walked ground by its kind, a mass of rock's lid, the bed under water) and a closed wall on every side where two heights differ. Pure but for
the material it is given to wear."""
import collections
from functools import cache
import math
import struct

import added_cells
import made_ice
import made_land
import skirt

UNITS = 100.0
COURSES = (1, 2, 2, 3)      # D-1665: how many courses a cave's rock stands, by its step from the walk (the fourth and on: three)
TOP = 1.0      # cells: how far a mass of rock's flat top stands over the highest walk beside it (one whole course)
GATE_ROCK, GATE_DEEP = 2.25, 4     # cells: how high the rock stands by a cave's gate (its lid's top: 2.35 over the walk), and how many rows north of its door it reaches
LID, GATE_OVER, LID_FREE = 2.37, 2.5, 1.45
MOUND_OVER = 1.56      # cells over the door's floor: the rock behind a mound's door (its slab and dark are 1.48 tall)      # a gate's lid; the one sheet over its rear; how far behind the arch that begins (Let's Go's own gates)
BAND_REACH = 6      # cells: how far along its row a band's top is looked for (rule X)
KERB = 0.5      # cells: rock with one height all round it and no top stands half a course over that ground
LEAN = 0.5      # cells: how far back from its foot a cave's wall runs
PIT = 1.0      # cells: how deep the pit of a ladder down lies
BED = 0.4      # cells: how far under the water's height its bed lies
CAP = 0.2      # cells: the half of the level top on a cave wall one cell wide
TURN = round(0.5 * (1 - math.sqrt(0.5)), 4)      # cells: how far a cave wall's corner point moves along its diagonal: onto the arc of radius LEAN through its two neighbours
COURSED = ("course_", "bank_")      # roles whose sides are banded as Let's Go's courses
WALL_OUT = 0.2      # cells: how far out from its line a town's or a route's side in water stands: the land runs out to the upright wall there
TALL = 1.5         # cells: a ground with a top this much over it at a corner point stands its corner on the corner line (no cap leans there)
NARROW = 0.35      # cells: a piece between two feet of walls under one crest that would stand narrower is none (the higher ground's corner stands on the lower wall's line)
EDGE = 1e-6


def stair_rise(zone, stairs, x, z):
    """What one cell of the flight through (x, z) climbs, by the walked heights at its two ends."""
    z0, z1 = z, z
    while (x, z0 - 1) in stairs:
        z0 -= 1
    while (x, z1 + 1) in stairs:
        z1 += 1
    high = lambda zz: zone['heights'][zz][x] / 100 if 'heights' in zone and 0 <= zz < len(zone['cells']) and zone['cells'][zz][x] != '#' else None
    north, south = high(z0 - 1), high(z1 + 1)
    if north is not None and south is not None:
        rise = (north - south) / (z1 - z0 + 1)
        # the plan's own middle of the head cell says the climb where the ground at the foot lies lower than the flight ends: else one column
        # of a flight climbed nearly twice its neighbour's and it stood as two halves (BUG-5e1a7bc1)
        said = 2 * (north - zone['heights'][z0][x] / 100) if 'heights' in zone else rise
        return said if 0 < said < rise - 0.05 else rise
    # an end is shut (a sign stone at the head): the column beside it in the same flight says the climb, or one flight had two heights
    for way in (-1, 1):
        n = x + way
        while (n, z) in stairs:
            a, b = z, z
            while (n, a - 1) in stairs:
                a -= 1
            while (n, b + 1) in stairs:
                b += 1
            top = zone['heights'][a - 1][n] if 'heights' in zone and a > 0 and zone['cells'][a - 1][n] != '#' else None
            foot = zone['heights'][b + 1][n] if 'heights' in zone and b + 1 < len(zone['cells']) and zone['cells'][b + 1][n] != '#' else None
            if top is not None and foot is not None:
                return (top - foot) / 100 / (b - a + 1)
            n += way
    return 1.0


FALL_ROW = added_cells.OPEN_STEP / 100


LANE_GROUND = ('sand', 'path')      # the grounds FireRed draws a boulder's lane in (Navel Rock's is its sand path)


def boulder_lanes(zone):
    """{(x, z)}: the boulders FireRed draws (zone `boulders`) and the sand it draws beside them, followed over its own sand cells. No rule
    for shut cells takes one: Navel Rock's two boulders by the gate and the lanes behind them lay under one slab of rock (BUG-5e1a7bd7)."""
    if 'lanes' in zone:      # read ahead of shut_ground (laid), which writes sand on shut cells: a cliff's foot was a lane (Kindle Road)
        return {tuple(c) for c in zone['lanes']}
    cells, floor, kinds = zone.get('cells', []), zone.get('floor'), zone.get('floor_kinds', {})
    stones = {(x + i, z + k) for x, z, wide, deep in zone.get('boulders', ()) for i in range(wide) for k in range(deep)}
    if not floor:
        return stones
    sand = lambda x, z: (0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] != '~' and kinds.get(floor[z][x]) in LANE_GROUND)
    out, todo = set(), [(x + a, z + b) for x, z in stones for a in (-1, 0, 1) for b in (-1, 0, 1)]
    while todo:
        x, z = todo.pop()
        if (x, z) not in out and (x, z) not in stones and sand(x, z):
            out.add((x, z))
            todo += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
    return out | stones


def closed(zone):
    """`zone` with every walk that rock walls in on all sides made rock too, as high as what stands beside it (FireRed lets cells inside a
    cliff be walked that nothing comes to): such a cell was a square pit. A walk with a door or a thing in it, or that reaches anything but
    rock (water, the zone's edge), stays."""
    cells, walls = zone.get('cells', []), zone.get('walls')
    if not walls:
        return zone
    held = {tuple(s['cell']) for s in zone.get('spots', []) if s.get('cell')} | {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', [])}
    held |= set(flights(zone, 'waterfall')) | boulder_lanes(zone)
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    out, letters, high = [list(r) for r in cells], [list(r) for r in walls], [list(r) for r in heights]
    seen = set()
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if c != '.' or (x, z) in seen:
                continue
            walk, todo, rock = [], [(x, z)], True
            seen.add((x, z))
            while todo:
                a, b = todo.pop()
                walk.append((a, b))
                for m, n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if not (0 <= n < len(cells) and 0 <= m < len(cells[n])) or cells[n][m] not in '.#':
                        rock = False
                    elif cells[n][m] == '.':
                        if (m, n) not in seen:
                            seen.add((m, n))
                            todo.append((m, n))
                    elif walls[n][m] != 'r':
                        rock = False
            if rock and not held.intersection(walk):
                for a, b in walk:
                    out[b][a], letters[b][a] = '#', 'r'
                    high[b][a] = max([heights[b][a]] + [heights[n][m] for m, n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)) if cells[n][m] == '#'])
    return dict(zone, cells=[''.join(r) for r in out], walls=[''.join(r) for r in letters], heights=high)


def cornered(zone):
    """`zone` with the corner of a walk's ledge as high as the ledge: a rock cell with two rock neighbours at right angles, both as much as
    LEDGE higher, and no other neighbour over it. Left low it was a square pit in the corner of the lawn above (BUG-5e1a7bc1)."""
    walls, heights = zone.get('walls'), zone.get('heights')
    if not walls or not heights or zone.get('kind') not in ('town', 'route'):
        return zone
    cells, out, stood = zone['cells'], [list(r) for r in heights], []
    at = lambda x, z: heights[z][x] if 0 <= z < len(cells) and 0 <= x < len(cells[z]) else 0
    rock = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#' and walls[z][x] == 'r'
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if not rock(x, z):
                continue
            here = heights[z][x]
            for a, b in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
                high = at(x + a, z)
                if (rock(x + a, z) and rock(x, z + b) and at(x, z + b) == high and 0 < high - here <= LEDGE * 100
                        and at(x - a, z) <= here and at(x, z - b) <= here):
                    out[z][x] = high
                    stood.append((x, z))
    return dict(zone, heights=out, corners=stood)


COURSE_UP = 0.6      # the most a course's stored normal points up: flatter, the piece writer gives its triangle the ground's picture
PIER_EDGE = 0.2      # a pier's deck shows this much edge over the wood under it (Vermilion's)
BANK = 0.5      # cells above the water from which a shut shore cell's bank is face enough

def laid(zone, under=(), taken=(), wells=()):
    """`zone` as its ground and its rock are laid: closed(), and floor under the cells `under` a building stands on, so no mass shows inside its
    arch (a hall may reach over water or past the zone: its shut cells alone), and under the cells `taken` by furniture; no face at all over the
    cells `wells` (a stair down)."""
    if zone.get('boulders') and 'lanes' not in zone:
        zone = dict(zone, lanes=sorted(list(c) for c in boulder_lanes(zone)))
    bare = {tuple(c) for c in zone.get('lot_rock', ())}      # a building's cells its piece leaves bare, beside rock: rock (rule D)
    if bare and zone.get('walls'):
        zone = dict(zone, walls=[''.join('r' if (x, z) in bare and zone['cells'][z][x] == '#' else c for x, c in enumerate(row)) for z, row in enumerate(zone['walls'])])
    legs = {(c[0], c[1]) for c in zone.get('gate_legs', ())}      # under a gate's legs FireRed's rock stays: its floor is its way (rule B)
    under = [c for c in under if tuple(c) not in legs]
    drawn = zone.get('cells', [])
    zone = decked(cornered(closed(zone)))
    cells = zone.get('cells', [])
    walled = {(x, z) for z, row in enumerate(drawn) for x, c in enumerate(row) if c == '.' and cells[z][x] == '#'}
    shut = {(x, z) for x, z in (*under, *taken) if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#'}
    if shut:
        zone = dict(zone, cells=[''.join('.' if (x, z) in shut else c for x, c in enumerate(row)) for z, row in enumerate(cells)])
    zone = based(gate_floored(shut_ground(zone), shut), shut, walled)
    return dict(zone, wells=sorted(wells)) if wells else zone


def based(zone, floored, walled):
    """Rule Y (BUG-5e1a7bc1): `zone` with the `bases` of its buildings: the runs of FireRed's south wall (`south_faces` 'U', side by side in a
    row) with no rock of FireRed's north of one of their cells: the floor laid under a building (`floored`) or a walk closed() shut (`walled`).
    A shut walk beside that floor lies as the floor does, at the door's height."""
    marks = zone.get('south_faces')
    if not marks or not floored:
        return zone
    runs = []
    for z, row in enumerate(marks):
        for x, mark in enumerate(row):
            if mark == 'U':
                if runs and runs[-1][-1] == (x - 1, z):
                    runs[-1].append((x, z))
                else:
                    runs.append([(x, z)])
    bases = [run for run in runs if any((x, z - 1) in floored or (x, z - 1) in walled for x, z in run)]
    cells, heights, floor = [list(r) for r in zone['cells']], [list(r) for r in zone.get('heights') or ()], zone.get('floor')
    floor = [list(r) for r in floor] if floor else None
    for x, z in walled:
        beside = next(((a, b) for a, b in ((x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)) if (a, b) in floored), None)
        if beside:
            a, b = beside
            cells[z][x] = '.'
            if heights:
                heights[z][x] = heights[b][a]
            if floor:
                floor[z][x] = floor[b][a]
    out = dict(zone, cells=[''.join(r) for r in cells], bases=bases)
    if heights:
        out['heights'] = heights
    if floor:
        out['floor'] = [''.join(r) for r in floor]
    return out


def gate_floored(zone, floored):
    """`zone` with each cell laid under a cave gate (`floored` of its `gate_floors` [x, z, the door's height, the door's floor letter])
    at the door's height and in its floor: FireRed's rock there keeps its own terrace, which stood as steps of lawn in front of the arch."""
    under = [g for g in zone.get('gate_floors', ()) if (g[0], g[1]) in floored]
    if not under:
        return zone
    out = dict(zone)
    if 'heights' in zone:
        out['heights'] = [list(row) for row in zone['heights']]
    if 'floor' in zone:
        out['floor'] = [list(row) for row in zone['floor']]
    for x, z, height, letter in under:
        if 'heights' in out and height is not None:
            out['heights'][z][x] = height
        if 'floor' in out and letter.strip():
            out['floor'][z][x] = letter
    if 'floor' in out:
        out['floor'] = [''.join(row) for row in out['floor']]
    return out


def mound_of(zone, door):
    """The rock of a mound a gate stands in, or None. A mound is told by its sides: in the three rows north of the door the cells three columns
    west and east of it are no rock (walked, water, shut ground of another kind). It is the rock of the two columns at each side of the door's,
    from the door's row to four rows north, whatever that joins behind."""
    x, z = door
    walls = zone.get('walls') or []
    rock = lambda u, v: 0 <= v < len(walls) and 0 <= u < len(walls[v]) and walls[v][u] == 'r'
    if any(rock(u, v) for u in (x - 3, x + 3) for v in range(z - 3, z)):
        return None
    return {(u, v) for u in range(x - 2, x + 3) for v in range(z - 4, z + 1) if rock(u, v) and (u, v) != (x, z)} or None


BARE = ('sand', 'rock', 'greystone')      # a ground a shut cell takes from the walk round it
LEDGE_CELLS = 'v<>^'      # a jump ledge's cell, by the way it is jumped (FORM.md)
NO_GROUND = ('stairs', 'plank', 'waterfall', 'ladder')      # a letter that is a thing on the ground, no ground of its own


def shut_ground(zone):
    """`zone` with a town's or a route's cell that has no ground of its own wearing the sand or the rock round it, where every ground in the
    eight cells round it is that one: a shut cell of no letter (a fence, a sign, a rock's foot, under a gate) took the zone's plain ground,
    and a ledge's cell comes with the grass letter wherever it lies: strips of lawn on a beach and on a ledge of rock (BUG-5e1a7bd1,
    BUG-5e1a7bc5). The sea, a flight and a ledge beside it are no second ground."""
    cells, floor, kinds = zone.get('cells', []), zone.get('floor'), zone.get('floor_kinds', {})
    if not floor or zone.get('kind') not in ('town', 'route'):
        return zone
    out = [list(row) for row in floor]
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            bare_cell = c in '.#' and floor[z][x] == ' '
            ledge = c in LEDGE_CELLS and (floor[z][x] == ' ' or kinds.get(floor[z][x]) == 'grass')
            if not (bare_cell or ledge):
                continue
            for far in (1, 2):      # the inside of a shut mass has no ground beside it: the ground two cells off (BUG-5e1a7bd1)
                near = [floor[b][a] for b in range(max(0, z - far), min(len(floor), z + far + 1))
                        for a in range(max(0, x - far), min(len(floor[b]), x + far + 1)) if cells[b][a] != '~' and cells[b][a] not in LEDGE_CELLS]
                near = [l for l in near if l != ' ' and kinds.get(l) not in NO_GROUND]
                round_ = set(near)
                if far == 2 and len(round_) > 1:      # two cells off, a ground that holds three in four is the one (a gate's foot on a beach)
                    round_ = {l for l in round_ if 4 * near.count(l) >= 3 * len(near)} or round_
                if round_:
                    break
            if len(round_) == 1 and kinds.get(next(iter(round_))) in BARE:
                out[z][x] = next(iter(round_))
    return dict(zone, floor=[''.join(row) for row in out])


def decked(zone):
    """`zone` with the cells of a harbour's hall (`hall_deck` [[x, z, height]]) as pier: walked, planks, at that height, no rock on them.
    FireRed's roof there is Let's Go's house; without a floor it stood in the sea."""
    deck = zone.get('hall_deck')
    if not deck:
        return zone
    kinds = zone.get('floor_kinds', {})
    letter = next((k for k, v in kinds.items() if v == 'plank'), 'Y')
    cells = [list(row) for row in zone['cells']]
    floor = [list(row) for row in zone.get('floor') or ['.' * len(row) for row in zone['cells']]]
    heights = [list(row) for row in zone.get('heights') or [[0] * len(row) for row in zone['cells']]]
    walls = [list(row) for row in zone['walls']] if zone.get('walls') else None
    for x, z, h in deck:
        cells[z][x], floor[z][x], heights[z][x] = '.', letter, h
        if walls:
            walls[z][x] = ' '
    out = dict(zone, cells=[''.join(r) for r in cells], floor=[''.join(r) for r in floor], heights=heights, floor_kinds=dict(kinds, **{letter: 'plank'}))
    if walls:
        out['walls'] = [''.join(r) for r in walls]
    return out


def flights(zone, of='stairs'):
    """{(x, z) of a walked cell of a flight (or, `of` 'waterfall', of a fall): (its middle's height, what the cell climbs)}."""
    kinds, floor = zone.get('floor_kinds', {}), zone.get('floor')
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    stairs = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c not in '#~ ' and floor and kinds.get(floor[z][x], plain) == of}
    heights = zone.get('heights') or [[0] * len(row) for row in zone['cells']]
    # a fall out of the rock (FORM.md `fall_shut`): its shut cells are water too, and its column climbs half a cell a row
    shut = {tuple(c) for c in zone.get('fall_shut', ())} if of == 'waterfall' else set()
    stairs |= shut
    under = {x for x, _ in shut}
    out = {(x, z): (heights[z][x] / 100, FALL_ROW if x in under else stair_rise(zone, stairs, x, z)) for x, z in stairs}
    if of == 'stairs':      # a shut flight past a way out climbs as the zone's heights say, the north end higher
        out.update({(x, z): (heights[z][x] / 100, added_cells.OPEN_STEP / 100) for x, z in shut_flights(zone)})
    return out


def shut_flights(zone):
    """{(x, z)}: the shut cells floored as stairs: FireRed's rock stair past a way out (added_cells writes that letter on no other shut
    cell). One kind of flight: nothing of any maker's stands on them."""
    kinds, floor = zone.get('floor_kinds', {}), zone.get('floor')
    return {(x, z) for z, row in enumerate(zone.get('cells', ())) for x, c in enumerate(row) if c == '#' and floor and kinds.get(floor[z][x]) == 'stairs'}


def shut_sand(zone):
    """{(x, z)}: the shut cells of a town or a route FireRed draws as a path's sand (walls letter `g`): the sand it draws past a way out on
    BLOCKED cells (BUG-5e1a7bc4). The made ground lays path there and nothing of any maker's stands on it."""
    walls = zone.get('walls')
    if zone.get('kind') not in ('town', 'route') or not walls:
        return set()
    return {(x, z) for z, row in enumerate(zone.get('cells', ())) for x, c in enumerate(row) if c == '#' and walls[z][x] == 'g'}


def sunk_bed(zone):
    """How far under its water's line a fall's ground lies: a bed, as under a pool; nothing where no water can be made (`dry_falls`)."""
    return 0.0 if zone.get('dry_falls') else BED


def carried(zone):
    """{(x, z) outside the grid: the edge cell it lies past} where a cave's rock goes on to where the camera stops seeing: past a shut edge
    cell, and past an open one no way reaches (FireRed's black round the map, MT. EMBER SUMMIT PATH 2F: the black past the map stood there
    as tall wedges, BUG-5e1a7c8a)."""
    cells = zone['cells']
    if zone.get('kind') != 'cave' or not cells:
        return {}
    w, h = len(cells[0]), len(cells)
    reached = {tuple(c) for door in zone.get('doors', ()) for c in door['cells']}
    if reached:
        left = list(reached)
        while left:
            x, z = left.pop()
            for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if 0 <= b < h and 0 <= a < w and (a, b) not in reached and cells[b][a] not in '# ':
                    reached.add((a, b))
                    left.append((a, b))
    lost = lambda x, z: bool(reached) and cells[z][x] != ' ' and (x, z) not in reached      # a blank cell is a summit's sky
    out = {}
    for z in range(-skirt.BORDER_REACH, h + skirt.BORDER_REACH):
        for x in range(-skirt.BORDER_REACH, w + skirt.BORDER_REACH):
            cx, cz = min(max(x, 0), w - 1), min(max(z, 0), h - 1)
            if (x, z) != (cx, cz) and (cells[cz][cx] == '#' or lost(cx, cz)):
                out[x, z] = cx, cz
    return out


def steps(zone, past):
    """{(x, z) of a shut cell, in the grid or past it: its steps through shut cells from a cell that is not shut}."""
    cells = zone['cells']
    shut = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'} | set(past)
    edge = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c != '#']
    # a cell that touches such a cell by a corner alone is one step too: else the ledge was pinched out on every inside corner of a room
    out, n = {}, 0
    corner = {(x + dx, z + dz): 1 for x, z in edge for dx in (-1, 1) for dz in (-1, 1) if (x + dx, z + dz) in shut}
    while edge:
        n += 1
        new = []
        for x, z in edge:
            for cell in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if cell in shut and cell not in out:
                    out[cell] = n
                    new.append(cell)
        if n == 1:
            new += [cell for cell in corner if cell not in out]
            out.update({cell: 1 for cell in corner if cell not in out})
        edge = new
    return out


def no_spine(far):
    """`far` (steps()) with a raised course one cell wide laid level with the mass about it: in the snow it stood out of a small white mound
    as bare rock (BUG-5e1a7c4b). A course stays where its cell lies in a two by two of raised cells."""
    raised = lambda x, z: far.get((x, z), 0) >= 2
    block = lambda x, z: any(all(raised(x + dx * i, z + dz * j) for i in (0, 1) for j in (0, 1)) for dx in (-1, 1) for dz in (-1, 1))
    return {(x, z): 1 if n >= 2 and not block(x, z) else n for (x, z), n in far.items()}


def under_the_snow(zone, past, far):
    """`far` (steps()) of a place FireRed draws icy: a shut cell it draws white (`snow_white`) stands two courses at most, and past the edge
    the mass stands no course over its edge cell. A third course in open snow stood as flat teal plates of bare wall where FireRed draws
    none (BUG-5e1a7c4b)."""
    white = {tuple(c) for c in zone.get('snow_white', ())}
    out = {c: min(n, 2) if c in white else n for c, n in far.items()}
    for c, edge in past.items():
        if c in out and edge in out:
            out[c] = min(out[c], out[edge])
    return out


def components(cells):
    """The patches of `cells` joined side by side, each a set."""
    left, out = set(cells), []
    while left:
        patch, todo = set(), [min(left)]
        left.discard(todo[0])
        while todo:
            x, z = todo.pop()
            patch.add((x, z))
            for cell in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if cell in left:
                    left.discard(cell)
                    todo.append(cell)
        out.append(patch)
    return out


def tiered(tops, rock, south):
    """`tops` {top cell: height} stood in FireRed's drawn order: a patch is over another where a column runs from it down to that one over
    nothing but rock, a south-wall row ('S' in `south`) among it, and stands TOP over the highest top under it, never under its own height.
    Patches a run of bare rock joins with no such column stand level, at the higher; so do two each over the other."""
    patches = components(set(tops))
    of = {cell: n for n, patch in enumerate(patches) for cell in patch}
    over, level = set(), set()
    for (x, z), n in of.items():
        for dx, dz in ((1, 0), (0, 1)):
            a, b, wall = x + dx, z + dz, False
            while (a, b) in rock and (a, b) not in of:
                wall = wall or bool(dz) and south[b][a] == 'S'
                a, b = a + dx, b + dz
            if (a, b) != (x + dx, z + dz) and of.get((a, b), n) != n:
                (over if wall else level).add((n, of[a, b]))
    group = list(range(len(patches)))

    def top_of(n):
        while group[n] != n:
            n = group[n]
        return n
    for a, b in level:
        if (a, b) not in over and (b, a) not in over:
            group[top_of(a)] = top_of(b)
    for a, b in over:
        if (b, a) in over:
            group[top_of(a)] = top_of(b)
    high = {}
    for n, patch in enumerate(patches):
        high[top_of(n)] = max(high.get(top_of(n), tops[min(patch)]), tops[min(patch)])
    for _ in patches:      # as many rounds as there are patches: a ring of three ends there too
        for a, b in over:
            a, b = top_of(a), top_of(b)
            if a != b:
                high[a] = max(high[a], round(high[b] + TOP, 4))
    return {cell: high[top_of(n)] for cell, n in of.items()}


def own_tops(zone, rock):
    """{top cell: height} as each patch of the zone's `tops` stands by itself: a course over the highest walk nearest it."""
    heights = zone.get('heights') or [[0] * len(row) for row in zone['cells']]
    marked = zone.get('tops') or [' ' * len(row) for row in zone['cells']]
    tops = {}
    for patch in components({(x, z) for x, z in rock if marked[z][x] == 'T'}):
        high = round(max(heights[z][x] for x, z in patch) / 100 + TOP, 4)
        tops.update({cell: high for cell in patch})
    return one_terrace(zone, rock, tops)


def one_terrace(zone, rock, tops):
    """`tops` with a terrace that turns by a corner at one height (MT. EMBER, BUG-5e1a7bc1). Two patches that meet by a corner, rock on both
    other cells, are one terrace; a patch whose height came from a walk at the head of its face stands a course over the walk at its foot,
    where that makes the two level. A walk is reached straight through bare rock; the head is one way, the foot the other."""
    heights = zone.get('heights')
    if not heights:
        return tops
    cells = zone['cells']
    walk = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '#~ '

    def reached(patch, dx, dz):
        out = set()
        for x, z in patch:
            a, b = x + dx, z + dz
            while (a, b) in rock and (a, b) not in tops:
                a, b = a + dx, b + dz
            if walk(a, b):
                out.add(round(heights[b][a] / 100 + TOP, 4))
        return out

    out = dict(tops)
    for patch in components(set(tops)):
        high = tops[min(patch)]
        meets = {tops[x + a, z + b] for x, z in patch for a, b in ((1, 1), (1, -1), (-1, 1), (-1, -1))
                 if (x + a, z + b) in tops and (x + a, z + b) not in patch and (x + a, z) in rock and (x, z + b) in rock
                 and (x + a, z) not in tops and (x, z + b) not in tops}
        got = {way: reached(patch, *way) for way in ((1, 0), (-1, 0), (0, 1), (0, -1))}
        heads = [way for way in got if high in got[way]]
        # its height came from one side's walk alone, the head of its face: east, west or north (FireRed draws no face to climb southward)
        if len(heads) != 1 or heads[0] == (0, 1):
            continue
        (dx, dz), = heads
        feet = {low for low in got[-dx, -dz] if low < high}
        if feet and max(feet) in meets:
            out.update({cell: max(feet) for cell in patch})
    return out


def risen(zone):
    """(how many of the zone's tops FireRed's drawn order stands higher, how many tops it has)."""
    rock = rocks(zone)
    before = own_tops(zone, rock) if rock else {}
    patches = components(set(before))
    if zone.get('south_walls') is None:
        return 0, len(patches)
    after = tiered(before, rock, zone['south_walls'])
    return sum(after[min(p)] > before[min(p)] for p in patches), len(patches)


SHUT_UP = 1.0      # cells: what a shut mass beside a sand walk stands over it


def lips(cells, heights, faces):
    """{(x, z)}: the rock cells that are a cliff's lip: walked ground of their own height on one side and water or lower ground on the other.
    FireRed's ground ends there and falls away; raised, it stood a ridge on the way (BUG-5e1a7c45)."""
    inside = lambda a, b: 0 <= b < len(cells) and 0 <= a < len(cells[b])
    walk = lambda a, b: inside(a, b) and cells[b][a] not in '#~ '
    lower = lambda a, b, high: inside(a, b) and (cells[b][a] == '~' or walk(a, b) and heights[b][a] / 100 <= high - 0.2)
    return {(x, z) for (x, z), (high, _) in faces.items()
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))
            if walk(x + dx, z + dz) and abs(heights[z + dz][x + dx] / 100 - high) < EDGE and lower(x - dx, z - dz, high)}


def stood_up(zone, cells, heights, rock, faces):
    """Raises in `faces` a shut rock cell that lies level with a sand walk beside it, with rock behind it, and the cell behind: flat at the
    walk's own height it read as ground one can walk on, where FireRed draws rock taller than a man (Navel Rock, BUG-5e1a7bd7). A rock one
    cell deep is a ledge's or a shore's edge and stays, and so does a lip (lips)."""
    floor, kinds = zone.get('floor'), zone.get('floor_kinds', {})
    if not floor:
        return
    up, edge = {}, lips(cells, heights, faces)
    for (x, z), (high, _) in faces.items():
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a, b, behind = x + dx, z + dz, (x - dx, z - dz)
            if (x, z) in edge or behind in edge:
                continue
            if (0 <= b < len(cells) and 0 <= a < len(cells[b]) and cells[b][a] not in '#~ ' and kinds.get(floor[b][a]) == 'sand'
                    and abs(heights[b][a] / 100 - high) < EDGE and behind in rock and abs(faces.get(behind, (high + 9,))[0] - high) < EDGE):
                up[x, z] = up[behind] = round(high + SHUT_UP, 4)
    for cell, high in up.items():
        faces[cell] = (high, 'rock')


def kept_cells(zone, cells, heights, faces):
    """{(x, z)}: the rock cells FireRed puts a thing or a way on (boulder_lanes, a spot, a door, a flight, a fall) and the lips."""
    kept = boulder_lanes(zone) | shut_flights(zone) | doorways(zone) | {tuple(c) for c in zone.get('fall_shut', ())}
    return kept | {tuple(s['cell']) for s in zone.get('spots', ()) if s.get('cell')} | lips(cells, heights, faces)


def clear_of_walks(zone, cells, heights, tops, faces):
    """A rock cell a walk touches does not lie level with that walk, unless its own drop shows it (BUG-5e1a7bd7): flat at the walk's height
    it read as open ground, and FireRed draws cliff there. From the walk straight across the cell, on through the rock cells level with it,
    the first thing that differs decides: higher rock, or higher ground under a wood, a fence or a house, and the whole run rises to it; nothing
    higher behind one cell alone, and it stands a kerb over its walk. A cell FireRed puts a thing or a way on stays (boulder_lanes, a spot, a
    door, a flight, a fall)."""
    if not zone.get('floor'):
        return
    walls, falls = zone.get('walls') or [], flights(zone, 'waterfall')
    kept = kept_cells(zone, cells, heights, faces)
    inside = lambda a, b: 0 <= b < len(cells) and 0 <= a < len(cells[b])
    walk = lambda a, b: inside(a, b) and cells[b][a] not in '#~ '
    level = lambda cell, high: cell in faces and abs(faces[cell][0] - high) < EDGE
    ways = ((1, 0), (-1, 0), (0, 1), (0, -1))
    up = {}
    for (x, z), (high, _) in faces.items():
        if (x, z) in kept:
            continue
        for dx, dz in ways:
            if not (walk(x + dx, z + dz) and abs(heights[z + dz][x + dx] / 100 - high) < EDGE):
                continue
            run, (a, b) = [(x, z)], (x - dx, z - dz)
            while level((a, b), high) and (a, b) not in kept:
                run.append((a, b))
                a, b = a - dx, b - dz
            far = tops[a, b] if (a, b) in tops else faces[a, b][0] if (a, b) in faces else None
            if far is None and inside(a, b) and cells[b][a] == '#' and walls and walls[b][a] not in 'r ':
                far = heights[b][a] / 100
            if far is not None and far > high + 0.05:
                for cell in run:
                    up[cell] = max(far, up.get(cell, far))
    for run in zone.get('bases', ()):      # a building's base rises whole or not at all (rule Y)
        stands = [c for c in run if c in faces and c not in kept]
        raised = [up.pop(c) for c in stands if c in up]
        if raised and len(raised) == len(stands):
            up.update(dict.fromkeys(stands, min(raised)))
    for cell, high in up.items():
        faces[cell] = (high, 'rock')
    # (read on the ground as it now stands: the upper cell of a cliff two cells thick is no thin rim once the lower one stands beside it)
    rims = {}
    for (x, z), (high, _) in faces.items():
        if (x, z) in kept:
            continue
        lower = lambda a, b: walk(a, b) and heights[b][a] / 100 <= high - 0.2
        seen = (any(lower(x + i, z + k) for i in (-1, 0, 1) for k in (-1, 0, 1))
                or any(inside(x + i, z + k) and cells[z + k][x + i] == '~' for i, k in ways)
                or any((x + i, z + k) in falls and falls[x + i, z + k][0] <= high - 0.2 for i, k in ways))
        if not seen and any(walk(x + i, z + k) and abs(heights[z + k][x + i] / 100 - high) < EDGE and not level((x - i, z - k), high) for i, k in ways):
            rims[x, z] = high + KERB
    for cell, high in rims.items():
        faces[cell] = (high, 'rock')


# The sides of a rock cell that bear one of FireRed's lines, by its `rock_lines` code (`layers/wall_kinds.py`); 'a' and 'b' are the outer
# tiles of two lines that run into one rim, which bear none of their own.
LINE_SIDES = {'4': 'W', '6': 'E', '2': 'S', '8': 'N', '1': 'SW', '3': 'SE', '7': 'NW', '9': 'NE', '5': '', 'a': '', 'b': ''}
TERRACE = 0.5      # cells: a terrace stands half a course over the highest thing at the foot of its lines
LINED = 4      # a mass of fewer lines from its foot to its top keeps its heights


def rock_terraces(zone, now=None):
    """{rock cell: its height}: FireRed's rock read as a contour map (BUG-5e1a7bc1, design/rock-steps-joints-1231.md). Rock cells that touch
    with no line between are one terrace, with one height: half a course over the highest thing at the foot of its lines, walk or lower
    terrace (over water, no lower than the water's land). A walk level with it (a side that bears no line, or beside a cell with none) gives it
    that walk's height, and where the foot stands higher only the cells that touch that walk keep it. A walk at a line's end and stairs give
    nothing. Only the masses of LINED lines or more whose order holds; a cell of no known tile is in none. `now`: {cell: height} as the rock
    stands without this, which the order of a cell given no height of its own is asked by."""
    marks = zone.get('rock_lines')
    rock = rocks(zone) if marks else set()
    if not rock:
        return {}
    cells, heights = zone['cells'], zone['heights']
    stairs = flights(zone)
    sides = {c: LINE_SIDES[marks[c[1]][c[0]]] for c in rock if marks[c[1]][c[0]] in LINE_SIDES}
    outer = {c for c in sides if marks[c[1]][c[0]] in 'ab'}
    inside = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z])
    walked = lambda c: inside(*c) and cells[c[1]][c[0]] not in '#~ ' and c not in stairs
    watered = lambda c: inside(*c) and cells[c[1]][c[0]] == '~'
    beside = ((1, 0, 'E', 'W'), (-1, 0, 'W', 'E'), (0, 1, 'S', 'N'), (0, -1, 'N', 'S'))

    def rise(a, b):      # the lines crossed from `a` to `b`, its east or south neighbour: up 1, down -1
        if a in outer and b not in outer:
            return 1
        if b in outer and a[1] == b[1] and a not in outer:
            return -1
        s, t = sides[a], sides[b]
        return ('W' in t) - ('E' in s) if a[1] == b[1] else ('N' in t) - ('S' in s)
    terrace, terraces = {}, []
    for first in sorted(sides):
        if first in terrace:
            continue
        terrace[first] = n = len(terraces)
        terraces.append([first])
        todo = [first]
        while todo:
            x, z = cell = todo.pop()
            for dx, dz, _, _ in beside:
                q = (x + dx, z + dz)
                if q in sides and q not in terrace and (rise(cell, q) if dx + dz > 0 else rise(q, cell)) == 0:
                    terrace[q] = n
                    terraces[n].append(q)
                    todo.append(q)
    over = [set() for _ in terraces]      # the terraces each stands over, one line down
    foot, level, held = [[] for _ in terraces], [[] for _ in terraces], {}
    footed = [False] * len(terraces)
    for c in sides:
        x, z = c
        for q in ((x + 1, z), (x, z + 1)):
            if q in sides and (k := rise(c, q)):
                low, high = (c, q) if k > 0 else (q, c)
                if terrace[low] != terrace[high]:
                    over[terrace[high]].add(terrace[low])
        for dx, dz, side, back in beside:
            q = (x + dx, z + dz)
            if side in sides[c] and inside(*q) and cells[q[1]][q[0]] not in '# ':
                footed[terrace[c]] = True
            if walked(q):
                walk = heights[q[1]][q[0]] / 100
                if side in sides[c]:
                    foot[terrace[c]].append(walk)
                elif not sides[c] or back in sides[c]:      # a walk at a line's end says nothing
                    level[terrace[c]].append(walk)
                    held[c] = max(walk, held.get(c, walk))
            elif watered(q):
                foot[terrace[c]].append(heights[q[1]][q[0]] / 100 + added_cells.BANK / UNITS - TERRACE)
    high = [max([f + TERRACE for f in foot[n]] + ([max(level[n])] if level[n] else []), default=None) for n in range(len(terraces))]
    for _ in terraces:      # each stands over the ones below it, as far up as the order runs (a ring of lines stops here)
        changed = False
        for n, under in enumerate(over):
            least = max((high[k] + TERRACE for k in under if high[k] is not None), default=None)
            if least is not None and (high[n] is None or least > high[n] + EDGE):
                high[n], changed = least, True
        if not changed:
            break
    new = {c: round(held[c] if c in held else high[terrace[c]], 4) for c in sides if c in held or high[terrace[c]] is not None}
    below, above = [int(f) for f in footed], [0] * len(terraces)      # lines from the foot up to each, and over each to the top
    for _ in terraces:
        changed = False
        for b, under in enumerate(over):
            for a in under:
                if below[a] and below[b] < below[a] + 1 <= len(terraces):
                    below[b], changed = below[a] + 1, True
                if above[a] < above[b] + 1 <= len(terraces):
                    above[a], changed = above[b] + 1, True
        if not changed:
            break
    out = {}
    for mass in components(rock):
        lined = [terrace[c] for c in mass if c in terrace]
        if max((below[n] + above[n] for n in lined if below[n]), default=0) < LINED:
            continue
        stands = {**(now or {}), **new}
        backward = lineless = 0
        for x, z in mass:
            for q in ((x + 1, z), (x, z + 1)):
                if (x, z) not in sides or q not in sides or (x, z) not in stands or q not in stands:
                    continue
                s, t = sides[x, z], sides[q]
                drawn = ('W' in t) - ('E' in s) if q[1] == z else ('N' in t) - ('S' in s)
                climbed = stands[q] - stands[x, z]
                lineless += not drawn and abs(climbed) > 0.01
                backward += bool(drawn) and abs(climbed) > 0.01 and climbed * drawn < 0
        if backward <= 4 and lineless * 20 <= len(mass):
            out.update({c: new[c] for c in mass if c in new})
    return out


def worn_rock(tops, out):
    """A face cell with rock at its own height on two sides or more is top of the wall to look at: it wears rock, not the ground it
    continues (BUG-5e1a7bc1: a square of lawn lay on top of the wall). The rock beside is what wears rock, a top or a face, as it stood
    before any cell here was turned."""
    rock = {**{c: h for c, h in tops.items()}, **{c: h for c, (h, ground) in out.items() if ground == 'rock'}}
    for (x, z), (own, ground) in list(out.items()):
        beside = (rock.get(n) for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))
        if ground not in ('rock', 'lid') and sum(h is not None and abs(h - own) < 0.01 for h in beside) >= 2:
            out[x, z] = (own, 'rock')


def rock_field(zone, way=None):
    """({top cell: its height}, {face cell: (its height, the ground it wears)}) of a town's or a route's rock. A cell of the zone's `tops` is a
    top: flat, all that touch at one height, a course over the highest walk nearest any of them (a rock cell's own height). Every other rock
    cell is a face, flat too: counted outward through rock from the walked cells and the tops together, a ring at a time, it takes the height and
    the ground of the nearest, the higher on a tie. Water is no source. A patch of faces with no top beside it and one height all round (the
    water's land counted) stands half a course over that."""
    rock = rocks(zone)
    if not rock:
        return {}, {}
    stones = {(x + i, z + k) for x, z, wide, deep in zone.get('boulders', ()) for i in range(wide) for k in range(deep)}
    # the maker hands a boulder's cell as floor, for the boulder to stand on: no walk, the rock beside takes nothing from it (BUG-5e1a7bc1)
    cells = [''.join('#' if c == '.' and (x, z) in stones else c for x, c in enumerate(row)) for z, row in enumerate(zone['cells'])]
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    marked = zone.get('tops') or [' ' * len(row) for row in cells]
    floor, kinds = zone.get('floor'), zone.get('floor_kinds', {})
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    tops = own_tops(zone, rock)
    top = set(tops)
    lot = {tuple(c) for c in zone.get('lot_rock', ())}      # a building's bare cells (rule D): rock for the ring alone, no link between two tops
    lot_floor = {(g[0], g[1]) for g in zone.get('gate_floors', ())} if lot else set()
    if zone.get('south_walls') is not None:
        tops = tiered(tops, rock - lot, zone['south_walls'])
    face = rock - top
    faced = zone.get('south_faces')      # FireRed's south-wall tiles (BUG-5e1a7bc1)
    stairs, falls, shut_stairs = flights(zone), flights(zone, 'waterfall'), shut_flights(zone)
    near = lambda x, z: ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))

    def source(x, z):      # (height, the ground it wears) a top or a walked cell hands the face beside it
        if (x, z) in tops:
            return tops[x, z], 'rock'
        if (x, z) in shut_stairs:      # its north edge, on the ground of the walk at its anchored end
            ground = next((kinds.get(floor[n][x], plain) for n in (*range(z + 1, len(cells)), *range(z - 1, -1, -1))
                           if (x, n) not in shut_stairs and cells[n][x] not in '#~ '), 'rock')
            return round(heights[z][x] / 100 + abs(stairs[x, z][1]) / 2, 4), ground
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z])) or cells[z][x] in '#~ ' or (x, z) in falls:
            return None
        if (x, z) in stairs:      # a flight hands on the level of the walk at its head, from head to foot: its cheeks stand upright
            z0 = z
            while (x, z0 - 1) in stairs:
                z0 -= 1
            led = z0 - 1 >= 0 and cells[z0 - 1][x] not in '#~ '
            high = heights[z0 - 1][x] / 100 if led else heights[z0][x] / 100 + abs(stairs[x, z0][1]) / 2
            # and wears the ground of the walk at its head: lawn beside a flight that leaves rock was green shelves across it
            return round(high, 4), kinds.get(floor[z0 - 1][x], plain) if led and floor else plain
        return round(heights[z][x] / 100, 4), plain if not floor else kinds.get(floor[z][x], plain)

    def water(x, z):      # the height of the water's land beside, which keeps a patch from being a lump of one height
        if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '~':
            return round(heights[z][x] / 100 + added_cells.BANK / UNITS, 4)
        return None
    out = {}
    # a band is the flank of the top at its own row's end, reached through bands of its own side (rule X): no nearer top hands it a height
    banded, marks = {}, zone.get('band_faces')
    for x, z in face if marks else ():
        side = marks[z][x]
        step = {'W': 1, 'E': -1}.get(side)
        if not step:
            continue
        for far in range(1, BAND_REACH + 2):
            at = x + step * far
            if (at, z) in tops:
                banded[x, z] = tops[at, z]
                break
            if not (0 <= at < len(marks[z]) and (at, z) in face and marks[z][at] == side):
                break
    for patch in components(face):
        round_ = {n for cell in patch for n in near(*cell) if n not in patch}
        given = [f for n in round_ if (f := source(*n))]
        levels = [h for h, _ in given] + [h for n in round_ if (h := water(*n)) is not None]
        if not given or (not any(n in tops for n in round_) and max(levels) - min(levels) < EDGE):
            under = min(levels) if levels else max(heights[z][x] for x, z in patch) / 100
            out.update({cell: (round(under + KERB, 4), 'lid') for cell in patch})
            continue
        todo = set(patch)
        for x, z in todo & banded.keys():
            out[x, z] = (banded[x, z], 'rock')
        todo -= banded.keys()
        while todo:
            ring = {}
            for x, z in todo:
                found = [(n, f) for n in near(x, z) if (f := out.get(n) if n in patch else source(*n))]
                if (x, z) in lot:      # the rock beside hands it its height, never the building's own floor
                    found = [(n, f) for n, f in found if n not in lot_floor]
                # FireRed draws a mass with top tiles and corner tiles: a cell that touches a top by a corner alone, rock between, is of it
                found += [((x + dx, z + dz), (tops[x + dx, z + dz], 'rock')) for dx in (-1, 1) for dz in (-1, 1)
                          if (x + dx, z + dz) in tops and (x + dx, z) in rock and (x, z + dz) in rock]
                if faced and faced[z][x] == 'U':      # a south wall is the wall of the rock north or beside it, never of a top south of it
                    south = [n for n, _ in found if n in tops and n[1] > z]
                    if south and any(n in tops and n[1] <= z for n, _ in found):
                        found = [(n, f) for n, f in found if n not in south]
                    if (x, z - 1) in tops:      # the wall of the top north of it: nothing from a top beside it or by a corner (rule U2)
                        found = [(n, f) for n, f in found if n not in tops or n == (x, z - 1)]
                found = [f for _, f in found]
                if found:
                    ring[x, z] = max(found, key=lambda f: (f[0], f[1] == 'rock', f[1]))
            if not ring:
                # every cell left was refused its neighbours (a bare cell walled in by its building's floor): asked again for good, the
                # making never ended (five_island). The rock beside such a cell hands it its height after all
                for x, z in todo:
                    beside = [f for n in near(x, z) if (f := out.get(n) if n in patch else (tops[n], 'rock') if n in tops else None)]
                    if beside:
                        ring[x, z] = (max(f[0] for f in beside), 'rock')
            if not ring:      # and with no rock beside any, each is the lid of its lowest neighbour (rule D)
                for x, z in todo:
                    levels = [f[0] for n in near(x, z) if (f := source(*n))] + [h for n in near(x, z) if (h := water(*n)) is not None]
                    out[x, z] = (round((min(levels) if levels else heights[z][x] / 100) + KERB, 4), 'lid')
                break
            out.update(ring)
            todo -= set(ring)
    filled(tops, out, near)
    # a ledge's corner stands as cornered() raised it: the nearest walk, the lawn below, left it low, and the side run was cut there
    for x, z in (*zone.get('corners', ()), *zone.get('upper', ())):      # and so does the column behind a ledge's face (added_cells)
        if (x, z) in out and heights[z][x] / 100 > out[x, z][0]:
            out[x, z] = (round(heights[z][x] / 100, 4), out[x, z][1])
    for x, z, floor_ in zone.get('gate_legs', ()):      # the rock under a gate's leg: no lower than Let's Go's bank beside its own gate (rule B)
        if (x, z) in out and out[x, z][0] < floor_ / 100 + KERB - EDGE:
            out[x, z] = (round(floor_ / 100 + KERB, 4), 'rock')
        elif (x, z) in out:
            out[x, z] = (out[x, z][0], 'rock')
    before = (dict(tops), dict(out))
    stood_behind_mouths(zone, rock, tops, out)
    gate_rock = {c for c in rock if (tops.get(c), out.get(c)) != (before[0].get(c), before[1].get(c))}
    # a rock cell no walk touches is rock to look at, not the beach carried on: level with the walk and laid as sand it was a wall nobody
    # saw (BUG-5e1a7bd7); the cells a walk touches keep their ground, the maker stands a rock on them (make_zone.made_blocked)
    walked = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '#~ '
    for (x, z), (high, ground) in list(out.items()):
        if ground == 'sand' and not any(walked(x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1)):
            out[x, z] = (high, 'rock')
    stood_up(zone, cells, heights, rock, out)
    for run in zone.get('bases', ()):      # a building's base stands a course over the walk at its foot (rule Y)
        foot = [heights[z + 1][x] / 100 for x, z in run if z + 1 < len(cells) and cells[z + 1][x] not in '#~ ']
        held_ = kept_cells(zone, cells, heights, out)
        for c in run:
            if foot and c in out and c not in held_:
                out[c] = (round(min(foot) + TOP, 4), 'rock')
    clear_of_walks(zone, cells, heights, tops, out)
    mouth_open(zone, heights, tops, out)
    flight_sides(zone, heights, tops, out)
    worn_rock(tops, out)
    held = kept_cells(zone, cells, heights, out) | gate_rock | {tuple(c) for c in (*zone.get('corners', ()), *zone.get('upper', ()))}
    held |= {(x, v) for x, z in (tuple(m) for m in zone.get('mouths', ())) for v in (z - 1, z - 2)}
    filled_last(cells, tops, out, near, held)
    for cell in lips(cells, heights, out):      # the cliff's own rocky edge: in the way's ground the lip read as open way
        if out[cell][1] in ('path', 'sand'):      # (a lawn's bank shows its own edge)
            if way is not None:      # `way`: {cell: the way's ground it lay in}, for the rim's own dress (rule B2)
                way[cell] = out[cell][1]
            out[cell] = (out[cell][0], 'rock')
    marked = zone.get('rim_rock')      # FireRed's rim rock over water: the mass's pale top, never the walked ground beside it (rule R)
    for (x, z), (high, ground) in list(out.items()) if marked else ():
        if marked[z][x] == 'R' and ground not in ('rock', 'lid'):
            out[x, z] = (high, 'rock')
    rim = {c for c in lips(cells, heights, out) if out[c][1] == 'rock'}      # the band runs on through its corner cells (rule B1)
    for (x, z), (high, ground) in list(out.items()):
        if ground in ('path', 'sand') and (x, z) not in rim and any(n in rim and abs(out[n][0] - high) < EDGE for n in near(x, z)):
            if way is not None:
                way[x, z] = ground
            out[x, z] = (high, 'rock')
    for x, z, side in zone.get('slants', ()):      # behind a slanting coast's cell FireRed draws the cliff's rocky crest (BUG-5e1a7c46)
        if (x + side, z) in out:
            out[x + side, z] = (out[x + side, z][0], 'rock')
    return tops, out


def flight_sides(zone, heights, tops, faces):
    """The rock beside a flight and beside the walk at its head stands no higher than that head: a course over it the head was a notch with
    a dark floor, and the notch's sides two thin boards over the ground (BUG-5e1a7c08)."""
    cells, stairs = zone['cells'], flights(zone)
    for x, z in stairs:
        head = z
        while (x, head) in stairs:
            head -= 1
        if head < 0 or cells[head][x] in '#~ ':
            continue
        high = round(heights[head][x] / 100, 4)
        for side in ((x - 1, z), (x + 1, z), (x - 1, head), (x + 1, head)):
            if side in tops and tops[side] > high:
                tops[side] = high
            if side in faces and faces[side][0] > high:
                faces[side] = (high, faces[side][1])


def stood_behind_mouths(zone, rock, tops, faces):
    """FireRed draws a cave's mouth as a hole in a rock face. The rock it draws round a gate rises round it and no further: every rock cell
    whose middle lies within a cell of the gate body's sides and rear, north of the rows under its feet, stands at the gate's height times its
    size (the zone's `mouth_bodies` [x0, x1, rear, arch, size, door x, door z]; with none, a size 1 gate on each door of `mouths` and
    `mound_doors`). A cell with a walked cell close north of it keeps its height: the mass would hide the walk."""
    cells = zone['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    walked = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '#~ '
    bodies = zone.get('mouth_bodies') or [gate_body(x, z) for x, z in (*zone.get('mouths', ()), *zone.get('mound_doors', ()))]
    for x0, x1, rear, _, size, x, z in bodies:
        high = round(heights[z][x] / 100 + GATE_ROCK * size, 4)
        for u, v in rock:
            if x0 - 1 <= u + 0.5 <= x1 + 1 and rear - 1 <= v + 0.5 and v <= z - 2 and not any(walked(u, v - k) for k in range(1, GATE_DEEP + 1)):
                tops[u, v] = max(high, tops.get((u, v), faces.get((u, v), (0.0,))[0]))
                faces.pop((u, v), None)
    # A gate in a mound: the whole mound stands round it, lower than the gate that stood there alone, so no walk guard holds it.
    for (x, z), mound, body in zip(zone.get('mouths', ()), zone.get('mounds', ()), bodies):
        if not mound:
            continue
        floored = {(g[0], g[1]) for g in zone.get('gate_floors', ())} | {(x, z - 1), (x, z - 2)}
        for c in [tuple(c) for c in mound if tuple(c) not in floored and tuple(c) in rock]:
            tops[c] = round(heights[z][x] / 100 + GATE_ROCK * body[4], 4)
            faces.pop(c, None)
    # A door in a mound told by its sides (a brick front, Ruin Valley): its rock behind stands whole, the walk guard held it low.
    floored = {(g[0], g[1]) for g in zone.get('gate_floors', ())}
    for x, z in zone.get('mound_doors', ()):
        for c in (mound_of(zone, (x, z)) or ()):
            if c[1] < z and c not in floored and c in rock:
                tops[c] = round(heights[z][x] / 100 + GATE_ROCK, 4)
                faces.pop(c, None)
    # Over the lid nothing but one level sheet across its rear, as on Let's Go's own gates: FireRed's rock under it stood there in blocks.
    high_of = lambda c: tops.get(c, faces.get(c, (0.0,))[0])
    mounds = {tuple(d) for d in zone.get('mound_doors', ())}
    for x0, x1, rear, arch, size, x, z in bodies:
        if (x, z) in mounds:
            # A door in a mound has no lid: the row behind it stands over its slab, else the dark's roof stood out of the mound.
            want = round(heights[z][x] / 100 + MOUND_OVER, 4)
            for c in [(u, z - 1) for u in range(x - 2, x + 3) if (u, z - 1) in rock and all((i, z - 1) in rock for i in range(min(u, x), max(u, x)))]:
                if want > high_of(c):
                    tops[c] = want
                    faces.pop(c, None)
            continue
        floor = heights[z][x] / 100
        under = [(u, v) for u, v in rock if min(u + 1, x1) - max(u, x0) > 0.2 and min(v + 1, arch) - max(v, rear) > 0.2]
        back = {c for c in under if arch - (c[1] + 0.5) >= LID_FREE * size}
        sheet = any(high_of(c) > floor + LID * size for c in back)
        for c in under:
            if c in back and not sheet:
                continue
            want = round(floor + GATE_OVER * size, 4) if c in back else min(high_of(c), round(floor + GATE_ROCK * size, 4))
            if want != high_of(c):
                tops[c] = want
                faces.pop(c, None)


def gate_body(x, z, size=1.0):
    """[x0, x1, rear, arch, size, x, z] of Let's Go's cave gate stood on the door cell (x, z): its own box, measured."""
    return [x + 1.0 - 2.56 * size, x + 1.0 + 1.56 * size, z + 0.5 - 3.66 * size, z + 0.5 - 1.25 * size, size, x, z]


def unlike_box(a, b):
    """(x0, x1, z0, z1): the smallest box on the half cells round every face that one of the made grounds `a` and `b` (faces()) has and
    the other has not, and half a cell more on every side; None where the two are the same (tall-corners-design-2, rule A)."""
    def points(item):
        if len(item) == 3 and all(isinstance(v, (int, float)) for v in item):
            yield tuple(round(v, 3) for v in item)
        else:
            for part in item:
                yield from points(part)
    keyed = lambda ground: {(role, tuple(points(face))) for role, found in ground.items() for face in found}
    unlike = [p for _, face in keyed(a) ^ keyed(b) for p in face]
    if not unlike:
        return None
    ends = lambda axis: (math.floor(2 * min(p[axis] for p in unlike)) / 2 - 0.5, math.ceil(2 * max(p[axis] for p in unlike)) / 2 + 0.5)
    return (*ends(0), *ends(2))


def shut_face(zone, door):
    """`zone` with the way at `door` never opened: its cell shut rock as high as the cell beside it, no mouth and no way cut for it. FireRed
    draws it as rock until a script lays the hole (make_zone.grounds_of draws this face's ground there)."""
    x, z = door
    walls = zone['walls']
    beside = x - 1 if x > 0 and walls[z][x - 1] == 'r' else x + 1
    set_ = lambda rows, v: [row[:x] + v + row[x + 1:] if n == z else row for n, row in enumerate(rows)]
    out = dict(zone, cells=set_(zone['cells'], '#'), walls=set_(walls, 'r'), doors=[d for d in zone.get('doors', []) if [x, z] not in d.get('cells', [])],
               mouths=[m for m in zone.get('mouths', []) if list(m) != [x, z]])
    if 'floor' in zone:
        out['floor'] = set_(zone['floor'], ' ')
    if 'heights' in zone:
        out['heights'] = [list(row) for row in zone['heights']]
        out['heights'][z][x] = zone['heights'][z][beside]
    own = [abs((b[0] + b[1]) / 2 - x - 0.5) < 1.5 and abs(b[5] - z - 0.5) < 4 for b in zone.get('mouth_boxes', [])]
    for key in ('mouth_boxes', 'mouth_darks'):
        out[key] = [v for v, its in zip(zone.get(key, []), own) if not its]
    out['mouth_bodies'] = [b for b in zone.get('mouth_bodies', []) if list(b[5:7]) != [x, z]]
    if 'mounds' in zone:
        out['mounds'] = [m for m, c in zip(zone['mounds'], zone.get('mouths', ())) if list(c) != [x, z]]
    return out


def mouth_cells(zone):
    """{(x, z)}: the cells a cave gate stands over, three wide and two deep behind its door cell. A wall of ours stood there pokes into
    the arch (BUG-5e1a7bc5)."""
    out = {(x + a, z - b) for x, z in zone.get('mouths', ()) for a in (-1, 0, 1) for b in (1, 2)}
    cells = zone.get('cells', [])
    for (x0, x1, _, _, _, z1), dark in zip(zone.get('mouth_boxes', ()), zone.get('mouth_darks', ())):      # and what of its own way through is seen
        out |= {(x, z) for z in range(math.floor(dark), math.floor(z1) + 1) for x in range(math.floor(x0), math.floor(x1) + 1)
                if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#'
                and min(x1, x + 1) - max(x0, x) > 0.02 and min(z1, z + 1) - max(dark, z) > 0.02}
    return out


def mouth_open(zone, heights, tops, faces):
    """The two rows behind a cave gate's door cell lie at its floor: the gate's black dark stands there (make_zone.GATE_MOUTH), and rock
    raised in them stood in front of it, a brown face with steps inside the arch (BUG-5e1a7bc5)."""
    for x, z in (tuple(m) for m in zone.get('mouths', ())):
        for v in (z - 1, z - 2):
            if (x, v) in tops or (x, v) in faces:
                tops.pop((x, v), None)
                faces[x, v] = (round(heights[z][x] / 100, 4), 'rock')


def filled(tops, faces, near):
    """A face cell with the rock of three sides standing half a course or more over it takes the lowest of the three: nearest-walk heights
    left such a cell a dark square hole in the mass's top. Repeated while one is left."""
    done = False
    while not done:
        done = True
        for cell, (high, _) in list(faces.items()):
            found = [f for n in near(*cell) if (f := (tops[n], 'rock') if n in tops else faces.get(n)) and f[0] >= high + 0.5]
            if len(found) >= 3:
                faces[cell] = min(found, key=lambda f: f[0])
                done = False


def filled_last(cells, tops, faces, near, held):
    """The holes filled once more, after the steps that raise the walks' rock (BUG-5e1a7bc1): a rock cell, top or face, not `held`, with rock
    standing half a course or more over it on three sides, or on two opposite ones, takes the lowest of those heights. It only raises, and
    never moves a cell at the zone's edge. Repeated while one is left."""
    inside = lambda a, b: 0 <= b < len(cells) and 0 <= a < len(cells[b])
    done = False
    while not done:
        done = True
        for cell in sorted({*tops, *faces}):
            sides = near(*cell)
            if cell in held or not all(inside(*n) for n in sides):
                continue
            high = tops[cell] if cell in tops else faces[cell][0]
            up = [tops[n] if n in tops else faces[n][0] if n in faces else None for n in sides]
            over = [h is not None and h >= high + 0.5 for h in up]
            if sum(over) >= 3 or over[0] and over[1] or over[2] and over[3]:      # near: east, west, south, north
                new = min(h for h, o in zip(up, over) if o)
                if cell in tops:
                    tops[cell] = new
                else:
                    faces[cell] = (new, 'rock')
                done = False


def flat_hole(zone, x, z):
    """Whether FireRed draws a hole flat in the floor of the cell (a ladder's sunk pit is none)."""
    floor = zone.get('floor')
    return bool(floor) and 0 <= z < len(floor) and 0 <= x < len(floor[z]) and zone.get('floor_kinds', {}).get(floor[z][x]) == 'pit'


def way_up(zone, x, z):
    """Whether the cell (x, z) holds a ladder up: Let's Go's stands free before a wall, no mouth in it (design/ladder-pocket-design-1231.md)."""
    floor = zone.get('floor', [])
    return 0 <= z < len(floor) and 0 <= x < len(floor[z]) and zone.get('floor_kinds', {}).get(floor[z][x]) == 'ladder_up'


def doorways(zone):
    """The cells of a place's doors: a cave's wall stands upright beside one. A hole in the floor is a door and no mouth in a wall, and
    a way out that is a gap in the wall (`notches`) is none either: its walls lean and turn round as every wall's."""
    gaps = {(n[6], n[7]) for n in zone.get('notches', ())}
    return {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', []) if not flat_hole(zone, *c) and tuple(c) not in gaps and not way_up(zone, *c)}


def ways_down(zone):
    """The cells of a cave's ladders down: a way (a door), and no mouth in a wall. The pit is cut into the floor under the walls' feet."""
    floor = zone.get('floor')
    if zone.get('kind') != 'cave' or not floor:
        return set()
    return {(x, z) for z, row in enumerate(floor) for x, c in enumerate(row) if zone.get('floor_kinds', {}).get(c) == 'ladder'}


def mouths(zone):
    """`doorways` whose walls stand upright: a way down is none (BUG-5e1a7c83)."""
    return doorways(zone) - ways_down(zone)


def pits_cut(zone, half):
    """(`half` with every way down's pit half laid as the floor south of it, {cell: (the pit's height, the floor's)}): the walls are built
    on the floor, and faces() cuts the pit into it after. A pit side built with the rock stood upright from the pit's bottom to the crest
    and the leaning walls beside it ended in points against it."""
    cut = {}
    out = dict(half)
    for x, z in ways_down(zone):
        for i in (2 * x, 2 * x + 1):
            if out.get((i, 2 * z), (0, ''))[1] == 'pit' and (i, 2 * z + 1) in out:
                cut[x, z] = out[i, 2 * z][0], out[i, 2 * z + 1][0]
                out[i, 2 * z] = out[i, 2 * z + 1]
    return out, cut


SHORE = 0.5      # cells: the round of a floor's outer corner at still water (the crest's own radius)


def floor_turns(zone, half):
    """[(x, z, a, b)]: the outer corners of a made cave's floor at still water, the corner toward (a, b) of the cell's middle: the two
    cells beside it that way and the one across are water, and the cell is one level floor (ice keeps its frost's square edge)."""
    if zone.get('kind') != 'cave':
        return []
    rows = zone['cells']
    wet = lambda x, z: 0 <= z < len(rows) and 0 <= x < len(rows[z]) and rows[z][x] == '~'
    falls = set(flights(zone, 'waterfall')) | set(flights(zone))
    out = []
    for z, row in enumerate(rows):
        for x, c in enumerate(row):
            own = {half.get((i, j)) for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1)}
            if c != '.' or (x, z) in falls or len(own) != 1 or None in own or next(iter(own))[1] in ('lid', 'pit', 'bed', 'ice', 'thin_ice', 'plank'):
                continue
            for a, b in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
                round_ = [(x + a, z), (x, z + b), (x + a, z + b)]
                if all(wet(*q) and q not in falls for q in round_):
                    out.append((x, z, a, b))
    return out


def shore_round(shapes, turns, half):
    """`shapes` with each floor turn's quarter cell drawn onto a quarter circle of SHORE about the cell's middle: every piece in the
    quarter is halved across its far sides first, so the arc has no joint over 30 degrees. The bed is laid under what the floor left."""
    if not turns:
        return shapes
    for x, z, a, b in turns:
        centre = (x + 0.5, z + 0.5)
        uv = lambda p: ((p[0] - centre[0]) * a, (p[2] - centre[1]) * b)
        within = lambda points: all(-1e-6 <= t <= SHORE + 1e-6 for p in points for t in uv(p))

        def moved(p):
            u, v = uv(p)
            if u <= 1e-6 or v <= 1e-6:
                return p
            k = max(u, v) / math.hypot(u, v)
            return (round(centre[0] + a * u * k, 4), p[1], round(centre[1] + b * v * k, 4))

        def halves(points):      # the piece cut at u = SHORE / 2, then each part at v = SHORE / 2
            parts = [list(points)]
            for axis in (0, 1):
                cut = []
                for part in parts:
                    for sign in (1, -1):
                        kept = []
                        for n, p in enumerate(part):
                            q = part[(n + 1) % len(part)]
                            dp, dq = sign * (uv(p)[axis] - SHORE / 2), sign * (uv(q)[axis] - SHORE / 2)
                            if dp <= 1e-6:
                                kept.append(p)
                            if (dp < -1e-6 and dq > 1e-6) or (dp > 1e-6 and dq < -1e-6):
                                t = dp / (dp - dq)
                                kept.append(tuple(round(p[i] + (q[i] - p[i]) * t, 4) for i in range(3)))
                        kept = [p for n, p in enumerate(kept) if p != kept[n - 1]]
                        if len(kept) >= 3 and kept not in cut:
                            cut.append(kept)
                parts = cut
            return parts

        def split(line, other):      # a banded side from upright `line` to `other`, halved where it spans the quarter's edge
            n = max(len(line), len(other))
            mid = [tuple(round((line[min(i, len(line) - 1)][c] + other[min(i, len(other) - 1)][c]) / 2, 4) for c in range(3)) for i in range(n)]
            return [(line, mid), (mid, other)]

        for role, pieces in list(shapes.items()):
            if role == 'bed':
                continue
            out = []
            for piece in pieces:
                banded = len(piece) == 2 and isinstance(piece[0], list)
                points = [p for line in piece for p in line] if banded else list(piece)
                if not within(points):
                    out.append(piece)
                elif banded:
                    out += [type(piece)(([moved(p) for p in l], [moved(p) for p in r])) for l, r in split(*piece)]
                else:
                    for part in halves(points):      # a fan of the part, as quads
                        part = [moved(p) for p in part]
                        out += [(part[0], c, d, d) for c, d in zip(part[1:], part[2:])]
            shapes[role] = out
        floor = half[2 * x + (a > 0), 2 * z + (b > 0)][0]
        low = half.get((2 * (x + a) + (a < 0), 2 * z + (b > 0)), (floor - BED, 'bed'))[0]
        steps = [(SHORE, 0.0), (SHORE, SHORE / 2), (SHORE, SHORE), (SHORE / 2, SHORE), (0.0, SHORE)]
        arc = [moved((centre[0] + a * u, low, centre[1] + b * v)) for u, v in steps]
        corner = (centre[0] + a * SHORE, low, centre[1] + b * SHORE)
        for p, q in zip(arc, arc[1:]):
            up = (q[2] - corner[2]) * (p[0] - corner[0]) - (q[0] - corner[0]) * (p[2] - corner[2]) > 0      # it looks up
            shapes.setdefault('bed', []).append((corner, p, q, q) if up else (corner, q, p, p))
    return shapes


def flank(zone, way, dx):
    """Whether the rock `dx` cells east (1) or west (-1) of the way cell `way` leans: standing upright beside the way alone, with leaning rock
    going on beside it, it left two upright fins across the line (BUG-5e1a7bee). It does where rock lies south of the way (a ladder in a
    notch: that rock comes down to the floor) or where the line goes on as a floor's side of the same rock. A mouth's sides stay upright."""
    cells = zone.get('cells', [])
    at = lambda x, z: cells[z][x] if 0 <= z < len(cells) and 0 <= x < len(cells[z]) else ' '
    x, z = way
    return at(x + dx, z) == '#' and (at(x, z + 1) == '#' or any(
        at(x, z + d) not in '#~ ' and (x, z + d) not in doorways(zone) and at(x + dx, z + d) == '#' for d in (-1, 1)))


def pier_heads(zone):
    """The cells of a building's front (`walls` 'h') that a walked pier runs into (One Island's harbour, below a south door): planks, no bush."""
    cells, walls, floor, kinds = zone.get('cells', []), zone.get('walls'), zone.get('floor'), zone.get('floor_kinds', {})
    if not (walls and floor):
        return set()
    pier = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.' and kinds.get(floor[z][x]) == 'plank'}
    return {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row)
            if c == '#' and walls[z][x] == 'h' and any(n in pier for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))}


def tops_of(dress):
    """{letter: cells its mass rises} of a dress."""
    return {'r': 1.0, **{letter: edge['top'] for letter, edge in dress.get('edges', {}).items() if edge.get('top')}}


def rocks(zone):
    """{(x, z)}: the rock cells of a town or a route. A cave's mass comes down by its corners instead (faces())."""
    walls = zone.get('walls')
    if not walls or zone.get('kind') not in ('town', 'route'):
        return set()
    stones = {(x + i, z + k) for x, z, wide, deep in zone.get('boulders', ()) for i in range(wide) for k in range(deep)}
    return {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '#' and walls[z][x] == 'r'} - stones


LEDGE = 0.5      # cells: the rise of a walk's own bank


def lean_of(high, low, low_role):
    """How far back from its line the top of an open-air rock side lies: half its height, at most LEAN; over water, half its height over the
    land's own level at that water (the part below stands upright)."""
    foot = low + BED + added_cells.BANK / UNITS if low_role == 'bed' else low
    return max(0.0, min(LEAN, round((high - foot) / 2, 4)))


def summit_edge(zone):
    """The last row of floor of a summit (a cave under the open sky), else None. FireRed draws the mountain's flank falling away south of it:
    the shut cells past this row go down a course a step, where a cave's mass rises (BUG-5e1a7bdb: Navel Rock's cut RED off at the waist)."""
    if zone.get('kind') != 'cave' or not zone.get('sky'):
        return None
    return max((z for z, row in enumerate(zone['cells']) if any(c not in '# ' for c in row)), default=None)


def flight_end(zone, stairs, x, z, step, plain):
    """The ground of the walk at one end of the flight through (x, z) (`step` -1 its north end, 1 its south), if it is trodden ground (sand,
    rock, a dirt path, planks); else the zone's `plain` ground."""
    cells, floor, kinds = zone['cells'], zone.get('floor'), zone.get('floor_kinds', {})
    while (x, z) in stairs:
        z += step
    if not floor or not (0 <= z < len(cells)) or cells[z][x] in '#~ ':
        return plain
    kind = kinds.get(floor[z][x], plain)
    return kind if kind in BARE + ('path', 'plank') else plain


def pale_floor(zone):
    """Whether a cave's walked floor is mostly FireRed's pale ground: what is left of its plain floor is the darker band FireRed draws across
    it, not the dress's own floor (BUG-5e1a7c22: Ruby Path B4F's band was brown earth). Both dresses (make_zone, sinnoh_dress.floor_of)."""
    if zone.get('kind') != 'cave' or not zone.get('floor'):
        return False
    kinds = [zone.get('floor_kinds', {}).get(c) for row in zone['floor'] for c in row if c != ' ']
    return 0 < kinds.count('cave') < kinds.count('pale')


def surface(zone, tops):
    """{(i, j) of a half cell: (height in cells, role)}. A role is a kind of ground, 'lid' (the top of a mass: a shut cell whose letter has a
    height in `tops` {letter: cells}; in a cave a shut cell of no letter is rock too) or 'bed'."""
    cells, walls, kinds = zone['cells'], zone.get('walls'), zone.get('floor_kinds', {})
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    plain = added_cells.PLAIN.get(zone.get('kind'), 'ground')
    floor = zone.get('floor')
    kind_at = lambda x, z: kinds.get(floor[z][x], plain) if floor else plain
    cave = zone.get('kind') == 'cave'

    def ground_round(x, z):      # sand or pale where it is the commonest ground walked round a ladder's cell, a tie none (BUG-5e1a7c22)
        around = collections.Counter(kind_at(a, b) for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
                                     if 0 <= b < len(cells) and 0 <= a < len(cells[b]) and cells[b][a] not in '# '
                                     and kind_at(a, b) not in ('ladder', 'ladder_up')).most_common(2)
        if around and (len(around) == 1 or around[0][1] > around[1][1]) and around[0][0] in ('sand', 'pale'):
            return around[0][0]
        return None

    stairs, falls = flights(zone), flights(zone, 'waterfall')
    past = carried(zone)
    far = steps(zone, past) if cave else {}
    if zone.get('zone', '').startswith(made_ice.SNOWED):
        far = under_the_snow(zone, past, no_spine(far))
    course = lambda cell: COURSES[min(far.get(cell, len(COURSES)), len(COURSES)) - 1]
    edge = summit_edge(zone)
    fall = lambda cell: -1 if edge is not None and cell[1] > edge else 1
    wells = {tuple(c) for c in zone.get('wells', ())}
    heads = pier_heads(zone)
    sand = shut_sand(zone)
    tops_, faced = rock_field(zone)
    out = {}
    up = tops.get('r', 0)
    # a cave's rock stands on whole courses (BUG-5e1a7c44): its cell's height to the nearest whole course, a half going down, so walks at
    # parts of a course round one mass leave its top level and no line of its sides folds through three heights
    whole = lambda h: math.ceil(h / up - 0.5 - 1e-9) * up if up else h
    wrote = {}      # the half cells laid so, and their height: the only ones the step below may lower
    for (x, z), (cx, cz) in past.items():
        h = heights[cz][cx] / 100
        rock = cave and up and fall((x, z)) == 1
        here = round((whole(h) if rock else h) + tops.get('r', 0) * course((x, z)) * fall((x, z)), 4), 'lid'
        for i in (2 * x, 2 * x + 1):
            out[i, 2 * z] = out[i, 2 * z + 1] = here
            if rock:
                wrote[i, 2 * z] = wrote[i, 2 * z + 1] = here[0]
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if (x, z) in wells or (c == ' ' and zone.get('kind') not in ('town', 'route')):      # blank: no floor, nothing there (FORM.md)
                continue
            h = heights[z][x] / 100
            if c == '~':
                here = [(h - BED, 'bed')] * 2
            elif c == '#' and (x, z) not in falls and (x, z) not in stairs:
                letter = walls[z][x] if walls else ' '
                if letter == ' ' and zone.get('kind') == 'cave':
                    letter = 'r'
                if (x, z) in tops_ or (x, z) in faced:      # a mass of rock: its flat top, or a face's flat on the ground it continues
                    for i in (2 * x, 2 * x + 1):
                        out[i, 2 * z] = out[i, 2 * z + 1] = (tops_[x, z], 'rock') if (x, z) in tops_ else faced[x, z]
                    continue
                top = 0 if ledge_turn(zone, x, z) else tops.get(letter, 0) * (course((x, z)) * fall((x, z)) if cave and letter == 'r' else 1)
                if any(0 <= n < len(cells) and 0 <= m < len(cells[n]) and cells[n][m] == '~' and heights[z][x] - heights[n][m] >= BANK * 100
                                              for m, n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))):
                    top = 0      # a bank a step above the water is that cell's face already: no block stands on it
                own = kind_at(x, z)      # a shut cell on a beach is drawn with the sand it was given (shut_ground)
                under = 'path' if (x, z) in sand else own if own in BARE and zone.get('kind') in ('town', 'route') else plain
                rock = bool(top) and cave and letter == 'r' and fall((x, z)) == 1
                here = [((whole(h) if rock else h) + top, 'lid') if top else (h, 'plank' if (x, z) in heads else under)] * 2
                if rock:
                    for i in (2 * x, 2 * x + 1):
                        wrote[i, 2 * z] = wrote[i, 2 * z + 1] = round(here[0][0], 4)
            elif (x, z) in stairs or (x, z) in falls:      # the north half higher; the cell's middle height between them
                quarter = (stairs.get((x, z)) or falls[x, z])[1] / 4
                under = h - sunk_bed(zone) if (x, z) in falls else stairs[x, z][0]      # whose ground is a bed under the water's line
                # a flight is a slope of the ground and each end of it wears that end's walk: lawn under a stair between sand showed as a
                # green line at its foot (BUG-5e1a7bd1); a fall is a slope of water
                north, south = ('waterfall', 'waterfall') if (x, z) in falls else (flight_end(zone, stairs, x, z, step, plain) for step in (-1, 1))
                here = [(under + quarter, north), (under - quarter, south)]
            else:
                kind = kind_at(x, z)
                if flat_hole(zone, x, z):      # the hole's piece is clear round its edge: the floor under it is its neighbours' (BUG-5e1a7c22)
                    around = [kind_at(a, b) for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
                              if 0 <= b < len(cells) and 0 <= a < len(cells[b]) and cells[b][a] not in '# ' and not flat_hole(zone, a, b)]
                    kind = max(sorted(set(around)), key=around.count) if around else plain
                floor_kind = ground_round(x, z) if cave and kind in ('ladder', 'ladder_up') else None
                here = [(h, floor_kind or kind)] * 2
                if cave and kind_at(x, z) == 'ladder':      # a ladder down stands in a pit in the cell's north half
                    here = [(h - PIT, 'pit'), (h, floor_kind or plain)]
            for half, (high, role) in enumerate(here):
                for i in (2 * x, 2 * x + 1):
                    out[i, 2 * z + half] = round(high, 4), role
    out = sea_past(zone, slanted(zone, walk_seen(zone, seen_over(zone, out, wrote, up))))
    for notch in zone.get('notches', ()) if cave and up else ():
        lower_round(zone, out, wrote, notch)
    half = one_level(out, wrote, up) if cave and up else out
    return half


def ledge_turn(zone, x, z):
    """Whether (x, z) is the lone shut cell of a cave where two ledge runs meet: the ledge's own turn, floor at its height and no rock
    (D-2364 rule B; DOTTED HOLE 1F (11,7))."""
    cells = zone['cells']
    at = lambda a, b: cells[b][a] if 0 <= b < len(cells) and 0 <= a < len(cells[b]) else ' '
    return (zone.get('kind') == 'cave' and at(x, z) == '#' and any(at(x, z + d) in '<>' for d in (-1, 1)) and any(at(x + d, z) in '^v' for d in (-1, 1))
            and not any(at(x + a, z + b) == '#' for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))))


def rock_at(zone, x, z):
    """Whether (x, z) is a shut cell of a cave's own rock."""
    cells, walls = zone['cells'], zone.get('walls')
    return 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#' and (not walls or walls[z][x] in 'r ') and not ledge_turn(zone, x, z)


def notch_top(zone, half, notch):
    """The one level of the rock round a way out (`notch`, a row of the zone's `notches`): the lower of the rock cells beside its gap as
    `half` (surface()'s) lays them; None where neither side is rock."""
    x, z, dx, dz = notch[:4]
    sides = [(x - dz * s, z + dx * s) for s in (1, -1)]
    found = [half[2 * u + a, 2 * v + b][0] for u, v in sides if rock_at(zone, u, v) for a in (0, 1) for b in (0, 1) if (2 * u + a, 2 * v + b) in half]
    return min(found) if found else None


def lower_round(zone, half, wrote, notch):
    """The rock round a way out brought down to one level, never raised (design cave-way-out-anew, W3): two cells to each side of the gap's
    cell and two behind it, so nothing stands over the gap and the mass further back climbs from there (one_level)."""
    x, z, dx, dz = notch[:4]
    high = notch_top(zone, half, notch)
    if high is None:
        return
    for a in range(-2, 3):
        for b in range(3):
            u, v = x - dz * a + dx * b, z + dx * a + dz * b
            if (a, b) == (0, 0) or not rock_at(zone, u, v):
                continue
            for q in ((2 * u + i, 2 * v + j) for i in (0, 1) for j in (0, 1)):
                if q in half and half[q][0] >= high:
                    half[q] = high, half[q][1]
                    wrote[q] = high


def one_level(half, wrote, up):
    """`half` (surface()'s) with a cave's deep rock climbing one course a half cell: a rock half cell that touches no ground by a side
    stands no more than a course over the lowest rock it touches, by a side or a corner, till nothing moves. It only lowers, and only
    rock still at the height surface() laid it on whole courses (`wrote`): rock lowered for somebody stood, or flanking a summit, stays."""
    ground = lambda q: q in half and half[q][1] not in ('lid', 'pit')
    deep = [q for q, h in wrote.items() if q in half and half[q] == (h, 'lid') and not any(ground((q[0] + a, q[1] + b)) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
    moved = True
    while moved:
        moved = False
        for i, j in deep:
            near = [half[i + a, j + b][0] for a in (-1, 0, 1) for b in (-1, 0, 1) if (a or b) and (i + a, j + b) in half and half[i + a, j + b][1] == 'lid']
            if near and half[i, j][0] > min(near) + up + EDGE:
                half[i, j] = round(min(near) + up, 4), 'lid'
                moved = True
    return no_tooth(half, wrote)


def no_tooth(half, wrote):
    """`half` with no course of cave rock half a cell wide (BUG-5e1a7c44, rule S): a rock half cell of a cell that is not level, laid on whole
    courses (`wrote`, though lowered since for somebody stood) and standing over both half cells beside it in its row or its column, comes down to the higher of those two, again till
    nothing moves. A slope takes its whole half cell (LEAN), so such a one had no top left and stood as a point."""
    moved = True
    while moved:
        moved = False
        for i, j in wrote:
            here = half.get((i, j))
            if not here or here[1] != 'lid':
                continue
            x, z = 2 * (i // 2), 2 * (j // 2)
            if len({half[q][0] for q in ((x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)) if q in half}) == 1:
                continue      # a level cell, a wall one cell wide among them
            for a, b in (((i - 1, j), (i + 1, j)), ((i, j - 1), (i, j + 1))):
                if a in half and b in half and here[0] > max(half[a][0], half[b][0]) + EDGE:
                    half[i, j] = here = max(half[a][0], half[b][0]), 'lid'
                    moved = True
    return half


def laid_cuts(zone, half):
    """{(x, z): (height, ground)} of the zone's cut corner cells (`cuts`: [x, z, the side its rock lies on]) that are laid, with the ground
    behind each: the walked ground on its outer sides (the lower), else that of the next cut cell of its line. A cell whose rock does not
    stand half a course over it stays square. (BUG-5e1a7bc1; the walk's half cells alone are read, so laid and unlaid fields say the same.)"""
    cells = zone['cells']
    walked = lambda q: 0 <= q[1] // 2 < len(cells) and 0 <= q[0] // 2 < len(cells[0]) and cells[q[1] // 2][q[0] // 2] not in '#~ '
    marked = {(x, z): side for x, z, side in zone.get('cuts', ())}
    out, more = {}, True
    while more:
        more = False
        for (x, z), side in marked.items():
            inner = half.get((2 * x + (side > 0), 2 * z + 1))
            if (x, z) in out or not inner:
                continue
            beside = [half[q] for q in ((2 * x - 1 if side > 0 else 2 * x + 2, 2 * z + 1), (2 * x + (side > 0), 2 * z - 1)) if q in half and walked(q)]
            ground = min(beside) if beside else next((out[c] for c in ((x + side, z - 1), (x - side, z + 1)) if c in out and marked[c] == side), None)
            if ground and inner[0] - ground[0] >= KERB - EDGE:
                out[x, z], more = ground, True
    return out


def slanted(zone, half):
    """surface()'s half cells with each cell of a slanting coast (`slants`: [x, z, the side its land lies on]) laid as sea but for the quarter
    against the land behind, which takes that land's height; slant_points() carries its edge out to the cell's diagonal."""
    if zone.get('kind') not in ('town', 'route'):
        return half
    for x, z, side in zone.get('slants', ()):
        east = side > 0
        land = half.get((2 * x + 2 if east else 2 * x - 1, 2 * z + 1))
        sea = next((half[q] for q in ((2 * x - 1 if east else 2 * x + 2, 2 * z + 1), (2 * x + east, 2 * z - 1)) if q in half and half[q][1] == 'bed'), None)
        if land and sea and land[1] != 'bed':
            half.update({(i, j): sea for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1)})
            rim_cut = zone.get('rim_rock') and zone['rim_rock'][z][x] == 'R' and land[1] not in ('rock', 'lid')      # the rim's own cut corner (rule R)
            half[2 * x + east, 2 * z + 1] = (land[0], 'rock') if land[1] in ('path', 'sand') or rim_cut else land      # the rim's band by a way (rule B1)
    marked = {(x, z): side for x, z, side in zone.get('cuts', ())}
    for (x, z), ground in laid_cuts(zone, half).items():      # a slanting inland wall: all but the quarter against the rock is the ground behind
        inner = 2 * x + (marked[x, z] > 0), 2 * z + 1
        half.update({(i, j): ground for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1) if (i, j) != inner})
    return half


def slant_points(zone, half):
    """{(vi, vj) lattice point: (dx, dz) in cells} that moves the square corners of a slanting coast's land quarter onto one straight line,
    the cell's diagonal from corner to corner (FireRed's tile)."""
    out = {}
    for x, z, side in zone.get('slants', ()):
        q = 2 * x + (side > 0), 2 * z + 1
        if q in half and half[q][1] != 'bed':
            move = -0.25 * side, -0.25
            out[2 * x + 1 + side, 2 * z + 1] = out[2 * x + 1, 2 * z + 2] = move
    if zone.get('kind') not in ('town', 'route'):
        return out
    marked = {(x, z): side for x, z, side in zone.get('cuts', ())}
    for x, z in laid_cuts(zone, half):      # and so does a laid inland wall's
        side = marked[x, z]
        out[2 * x + 1 + side, 2 * z + 1] = out[2 * x + 1, 2 * z + 2] = -0.25 * side, -0.25
    return out


def round_corners(zone, half, sides_):
    """{lattice point: (kind, the odd half cell there, the lattice point beside it on each of its two lines, (a, b))}: the corners faces() cuts
    across. 'wet' (rule K2, design/raised-ground-rim-corner-design-1231.md): the outer corner of a shut raised ground standing a cliff in water
    on both its lines, inside the zone (the sea past the rim keeps the rim's own corner). 'hip' and 'valley' (rule H, BUG-5e1a7c69): the
    plain corners, outer and inner, at the ends of a leaning flank one cell long between two rock tops (`sides_`: sides()'s). The sides
    keep their lean."""
    out = {}
    if zone.get('kind') not in ('town', 'route'):
        return out
    cells = zone['cells']
    inside = lambda q: 0 <= q[1] // 2 < len(cells) and 0 <= q[0] // 2 < len(cells[0])
    for (i, j), (high, role) in half.items():
        if role not in ('rock', 'lid') or not inside((i, j)) or cells[j // 2][i // 2] != '#':
            continue
        for a, b in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
            if not inside((i + a, j + b)):
                continue
            low = [half.get(n, (0, '')) for n in ((i + a, j), (i, j + b), (i + a, j + b))]
            dry = [half.get(n, (None, 'bed')) for n in ((i - a, j), (i, j - b))]
            if len({w[0] for w in low}) == 1 and all(w[1] == 'bed' for w in low) and all(d[1] != 'bed' and d[0] == high for d in dry) and cliff_in_water(high, low[0][0]):
                v = i + (a > 0), j + (b > 0)
                out[v] = ('wet', (i, j), (v[0] - a, v[1]), (v[0], v[1] - b), (a, b))
    slopes = {**flights(zone), **flights(zone, 'waterfall')}
    lines = {}
    for s in sides_:
        if s['rock'] and s['lean'] > 0 and s['low_role'] not in ('bed', 'out', 'pit', 'waterfall'):
            lines.setdefault((s['turn'], s['line'], s['high']), []).append(s)

    def plain(v, high):      # a corner of two heights, all four rock tops, the higher `high`: (kind, the odd half cell, (a, b)), else None
        four = [(v[0] - 1 + di, v[1] - 1 + dj) for di in (0, 1) for dj in (0, 1)]
        if any(g not in half or not inside(g) or half[g][1] != 'rock' or (g[0] // 2, g[1] // 2) in slopes for g in four):
            return None
        up = [g for g in four if abs(half[g][0] - high) < EDGE]
        down = [g for g in four if g not in up]
        if len(up) not in (1, 3) or len({half[g][0] for g in down}) != 1 or half[down[0]][0] > high:
            return None
        odd = up[0] if len(up) == 1 else down[0]
        return 'hip' if len(up) == 1 else 'valley', odd, (1 if odd[0] < v[0] else -1, 1 if odd[1] < v[1] else -1)
    found = {}
    for (turn, line, high), members in lines.items():
        members.sort(key=lambda s: s['start'])
        run = [members[0]]
        for s in members[1:] + [None]:
            if s is not None and abs(s['start'] - run[-1]['start'] - 0.5) < EDGE:
                run.append(s)
                continue
            if len(run) == 2:      # one cell long, from an outer corner to an inner one
                across, start = round(2 * line), round(2 * run[0]['start'])
                ends = [(start, across), (start + 2, across)] if turn in (0, 180) else [(across, start), (across, start + 2)]
                ups = [sum(half.get((v[0] - 1 + di, v[1] - 1 + dj), (-math.inf, ''))[0] > high - EDGE for di in (0, 1) for dj in (0, 1)) for v in ends]
                if sorted(ups) == [1, 3]:
                    for v in ends:
                        if corner := plain(v, high):
                            kind, odd, (a, b) = corner
                            found.setdefault(v, set()).add((kind, odd, (v[0] - a, v[1]), (v[0], v[1] - b), (a, b)))
            run = [s]
    taken = {v: next(iter(f)) for v, f in found.items() if len(f) == 1 and v not in out}
    moved = {*taken, *out}
    # a corner whose neighbour on a line is itself a moved corner keeps its place: no point hangs on another moved one
    out.update({v: f for v, f in taken.items() if f[2] not in moved and f[3] not in moved})
    return out


def beaches(half):
    """The half cells of every patch of sand that meets lawn at its own height: Let's Go lays such sand as a second layer under the lawn's
    leaf rim, as its ways (BUG-5e1a7c26: pale sand ended against the lawn in square corners). The whole patch, so no seam runs through it."""
    sand = {cell for cell, (_, role) in half.items() if role == 'sand'}
    lawn = lambda high, n: half.get(n, (None, None))[0] == high and half[n][1] in ('grass', 'tallgrass')
    out = set()
    while sand:
        patch, queue = set(), [sand.pop()]
        while queue:
            i, j = queue.pop()
            patch.add((i, j))
            for n in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                if n in sand:
                    sand.remove(n)
                    queue.append(n)
        if any(lawn(half[i, j][0], (i + a, j + b)) for i, j in patch for a in (-1, 0, 1) for b in (-1, 0, 1)):
            out |= patch
    return out


def beach_faces(shapes, beach):
    """`shapes` (faces()) with the sand's faces over `beach` (beaches()) under the role `beach`, which takes the
    rim's corners."""
    keep, moved = [], []
    for q in shapes.get('sand', ()):
        low, high = [min(p[n] for p in q) for n in (0, 2)], [max(p[n] for p in q) for n in (0, 2)]
        over = (math.floor(low[0] + high[0]), math.floor(low[1] + high[1])) in beach
        (moved if over else keep).append(q)
    if not moved:
        return shapes
    out = dict(shapes, sand=keep, beach=moved)
    return {role: quads for role, quads in out.items() if quads}


def way_rim(shapes, half, rim):
    """(`shapes`, {role: (points, band)}): the level rock faces over the cells of `rim` ({cell: its role, 'rim_way' or 'rim_beach'}) under that
    role, and where each role's soft band lies (rule B2): the corner points and side middles where a half cell of the rim meets a way at its
    own height (as apart_rim())."""
    if not rim or not shapes.get('rock'):
        return shapes, {}
    keep, out = [], {}
    for q in shapes['rock']:
        cell = tuple(math.floor((min(p[n] for p in q) + max(p[n] for p in q)) / 2) for n in (0, 2))
        level = max(p[1] for p in q) - min(p[1] for p in q) < EDGE
        out.setdefault(rim[cell], []).append(q) if level and cell in rim else keep.append(q)
    points = {role: set() for role in out}
    for (i, j), (high, role) in half.items():
        mine = rim.get((i // 2, j // 2))
        if role != 'rock' or mine not in points:
            continue
        meets = lambda n: n in half and half[n][0] == high and half[n][1] in ('path', 'sand')
        for a in (i, i + 1):
            for b in (j, j + 1):
                if any(meets(n) for n in ((a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b))):
                    points[mine].add((a / 2, b / 2))
        for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if meets((i + di, j + dj)):
                points[mine].add(((i + 0.5 + di / 2) / 2, (j + 0.5 + dj / 2) / 2))
    moved = dict(shapes, rock=keep, **out)
    return {role: quads for role, quads in moved.items() if quads}, {role: (p, made_land.SOFT_BAND) for role, p in points.items()}


def path_rim(half, beach=()):
    """{(x, z) in cells}: the corner points of surface()'s half cells where a path meets lawn at its own height, the outline a made path wears
    its leaf rim on (BUG-5e1a7bc4: the earth ended on the cell line, a flat rectangle), and the middle of each half cell's side that is outline
    (two corners may both touch lawn while the side between them is a joint of two path cells: BUG-5e1a7c21, the ring round a pillar)."""
    out = set()
    for (i, j), (high, role) in half.items():
        if role != 'path' and (i, j) not in beach:
            continue
        lawn = ((high, 'grass'), (high, 'tallgrass')) if (i, j) in beach else ((high, 'grass'),)
        for a in (i, i + 1):
            for b in (j, j + 1):
                if any(half.get(n) in lawn for n in ((a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b))):
                    out.add((a / 2, b / 2))
        for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if half.get((i + di, j + dj)) == (high, 'grass'):
                out.add(((i + 0.5 + di / 2) / 2, (j + 0.5 + dj / 2) / 2))
    return out


APART_ENDS = ('lid', 'rock', 'pit', 'waterfall', 'bed', 'stairs', 'ladder', 'ladder_up', 'nose', 'wall')      # a ground apart runs whole to these


def apart_rim(half, roles, shut=frozenset()):
    """path_rim() for a cave's ground laid apart (the roles `roles`): the corner points and side middles where such a half cell meets another
    walked ground at its own height; none toward a wall, a drop, a hole, a ladder or a stair (BUG-5e1a7c22, BUG-5e1a7c2c). `shut`: the
    cells of holes, ladders and stairs, whose half cells are drawn as the floor's."""
    out = set()
    for (i, j), (high, role) in half.items():
        if role not in roles:
            continue
        meets = lambda n: n in half and half[n][0] == high and half[n][1] != role and half[n][1] not in APART_ENDS and (n[0] // 2, n[1] // 2) not in shut
        for a in (i, i + 1):
            for b in (j, j + 1):
                if any(meets(n) for n in ((a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b))):
                    out.add((a / 2, b / 2))
        for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if meets((i + di, j + dj)):
                out.add(((i + 0.5 + di / 2) / 2, (j + 0.5 + dj / 2) / 2))
    return out


def rim_sides(q, rim):
    """For each side n -> n + 1 of the face `q`, whether it lies on the outline `rim` (path_rim)."""
    out = []
    for n in range(4):
        a, b = q[n], q[(n + 1) % 4]
        length = math.hypot(b[0] - a[0], b[2] - a[2])
        ts = [(0.25 + 0.5 * k) / length for k in range(max(1, int(round(length * 2))))] if length > 0 else []
        out.append(any((a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])) in rim for t in ts))
    return out


def rim_pieces(q, edged, sided=None, band=made_land.PATH_BAND):
    """A level path face `q` with outline corners (`edged`) as [(four corners, the blend picture's row at each)]: the leaf band made_land.RIM_WIDE
    wide inside the outline, clear soil beyond it (BUG-5e1a7c21). With three outline corners the lawn's corner is rounded (made_land.PATH_ROUND), and
    the lawn whole beyond it: nothing stands at the rim's own half-seen row but the outline."""
    if sided is None:
        sided = [edged[n] and edged[(n + 1) % 4] for n in range(4)]
    sides = [(q[n], q[(n + 1) % 4]) for n in range(4) if sided[n]]
    lone = [q[n] for n in range(4) if edged[n] and not (sided[n] or sided[n - 1])]

    def off(p, a, b):
        ux, uz = b[0] - a[0], b[2] - a[2]
        t = max(0.0, min(1.0, ((p[0] - a[0]) * ux + (p[2] - a[2]) * uz) / (ux * ux + uz * uz)))
        return math.hypot(p[0] - a[0] - t * ux, p[2] - a[2] - t * uz)
    points = lambda p: [math.hypot(p[0] - c[0], p[2] - c[2]) for c in lone]
    corners = [n for n in range(4) if sided[n] and sided[n - 1]]
    if sum(sided) == 2 and len(corners) == 1:      # two sides meet: the lawn's corner there is rounded
        o, c = q[corners[0]], q[(corners[0] + 2) % 4]      # the lawn's corner and the soil's
        sx, sz = math.copysign(1, c[0] - o[0]), math.copysign(1, c[2] - o[2])

        def far(p):      # below zero past the round corner
            a, b = (p[0] - o[0]) * sx, (p[2] - o[2]) * sz
            r = made_land.PATH_ROUND
            round_ = r - math.hypot(r - a, r - b) if a < r and b < r else min(a, b)
            return min([round_] + points(p))
    else:
        far = lambda p: min([off(p, a, b) for a, b in sides] + points(p))
    outline, inside, wide, along, past = band
    cuts = []
    for end in (q[1], q[3]):
        length = math.dist(q[0], end)
        w = min(made_land.RIM_WIDE / length, 0.5)
        ends, fine = sorted({0.0, w, 1.0 - w, 1.0}), [0.0]
        for low, high in zip(ends, ends[1:]):      # no piece wider than a path's band: a wider one's round corner reads square
            n = max(1, math.ceil((high - low) / w - 1e-9))
            fine += [low + (high - low) * k / n for k in range(1, n + 1)]
        cuts.append(fine)
    at = lambda a, b: tuple(q[0][i] + a * (q[1][i] - q[0][i]) + b * (q[3][i] - q[0][i]) + a * b * (q[0][i] - q[1][i] + q[2][i] - q[3][i]) for i in range(3))
    out_wide = (past - outline) / along      # the rows past the outline, at the same scale
    row = lambda p: 1.0 - outline - ((inside - outline) * min(1.0, far(p) / wide) if far(p) >= 0 else
                                     (past - outline) * min(1.0, -far(p) / out_wide) if out_wide else 0.0)
    out = []
    for a0, a1 in zip(cuts[0], cuts[0][1:]):
        for b0, b1 in zip(cuts[1], cuts[1][1:]):
            piece = [at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)]
            out.append((piece, [row(p) for p in piece]))
    return out


def sea_past(zone, half):
    """`half` and, where sea lies past the rim (FireRed's border is water there), one ring of bed half cells past the rim beside the rock, at
    the bed of the zone's nearest water: the mass ends there as the same cliff in water (sides()), not as a flat wall on nothing."""
    if 'border' not in zone or 'width' not in zone:
        return half
    cells, heights = zone['cells'], zone.get('heights')
    water = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~']
    if not water:
        return half
    ring = {}
    for x, z, letter, _ in skirt.past(zone):
        if letter != '~':
            continue
        for i in (2 * x, 2 * x + 1):
            for j in (2 * z, 2 * z + 1):
                if any(half.get((i + a, j + b), (0, ''))[1] in ('rock', 'lid') for a in (-1, 0, 1) for b in (-1, 0, 1)):
                    near = min(water, key=lambda w: (max(abs(w[0] - x), abs(w[1] - z)), w[1], w[0]))
                    ring[i, j] = round((heights[near[1]][near[0]] / 100 if heights else 0.0) - BED, 4), 'bed'
    return {**ring, **half}


SHOWN_LINE = 0.0      # over the floor of one who stands: what is seen over the rock south of him is all of him, a ball to its foot


VIEW = 32      # degrees: the camera's pitch out of doors (dress.json views.open)
WALKED_OVER = 1.5      # cells (a course): the most a bare mass stands over a walk north of it, more as it lies farther south


def walk_seen(zone, half):
    """surface()'s half cells of a town or a route with no bare mass of rock hiding a walk north of it in its column: a shut cell stands at most
    a course over that walk, and higher by the camera's line for each cell farther south. A mass walked on at that height is land and stays."""
    cells = zone['cells']
    if zone.get('kind') not in ('town', 'route'):
        return half
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    rise = math.tan(math.radians(zone.get('pitch', VIEW)))
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if c in '#~ ':
                continue
            floor = heights[z][x] / 100
            end = z + 1
            while end < len(cells) and cells[end][x] == '#':
                end += 1
            land = heights[end][x] / 100 if end < len(cells) and cells[end][x] not in '~ ' else floor
            if land > math.floor((floor + WALKED_OVER) * 100) / 100:
                continue      # the cell by the walk stays up and hides it, so a lower cell behind opens no view and only splits the mass in two
            for south in range(z + 1, end):
                cap = math.floor((floor + WALKED_OVER + (south - z - 1) * rise) * 100) / 100
                if land > cap:
                    continue
                for q in ((i, j) for i in (2 * x, 2 * x + 1) for j in (2 * south, 2 * south + 1)):
                    if q in half and half[q][0] > cap:
                        half[q] = cap, half[q][1]
    return half


def seen_over(zone, half, wrote=None, up=0):
    """surface()'s half cells with no shut one higher than the camera's line to somebody or a ball standing north of it in its column (`stood`:
    their cells; `pitch`: the camera's, in degrees): Two Island's ball, a man in Dunsparce Tunnel and Navel Rock's HO-OH lay behind made rock.
    Out of doors the whole level stretch of walk he stands on is seen over, so the edge runs straight: the ball's column alone was a slot two
    cells deep in Two Island's cliff, a saw's edge of leaning sides (BUG-5e1a7bc1).
    A cave's rock on whole courses (`wrote`, a course `up` high) comes up from its north line to its level over its north half cell
    (corner()): there the line is read at the cell's middle, where its crest stands, and the rock comes down by whole courses, never to
    his own floor's level. A wall one cell thick has its level top CAP short of its middle (cap_point) and keeps the line at its north
    edge, as his own cell and all other rock do (BUG-5e1a7c44)."""
    cells = zone['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in cells]
    for x, z in zone.get('stood', ()):
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z])):
            continue
        floor = heights[z][x] / 100
        along = [x]
        if zone.get('kind') in ('town', 'route') and cells[z][x] not in '#~ ':
            for step in (-1, 1):
                n = x + step
                while 0 <= n < len(cells[z]) and cells[z][n] not in '#~ ' and heights[z][n] == heights[z][x]:
                    along.append(n)
                    n += step
        for column in along:
            for south in range(z, len(cells)):
                if cells[south][column] != '#':
                    continue
                cap = floor if south == z else floor + SHOWN_LINE + (south - z - 0.5) * math.tan(math.radians(zone['pitch']))
                cap = math.floor(cap * 100) / 100
                crest = floor + SHOWN_LINE + (south - z) * math.tan(math.radians(zone['pitch']))
                course = math.floor(crest / up + EDGE) * up if up else cap
                quarters = [(i, j) for i in (2 * column, 2 * column + 1) for j in (2 * south, 2 * south + 1)]
                behind = [(i, 2 * south + 2) for i in (2 * column, 2 * column + 1)]      # the rock south of it, as surface() laid it
                level = min((min(half[q][0], course) for q in quarters if q in half), default=course)
                thick = all(q in half and half[q][1] == 'lid' and half[q][0] > level - EDGE for q in behind)
                for q in quarters:
                    if wrote and q in wrote and south != z and thick and course > floor + EDGE:
                        if q in half and half[q][0] > course + EDGE:
                            half[q] = round(course, 4), half[q][1]
                    elif q in half and half[q][0] > cap:
                        half[q] = cap, half[q][1]
    return half


def land_over(low, low_role):
    """The height a side rises from as seen: its low ground, or the land's own level over the water a bed lies under."""
    return round(low + BED + added_cells.BANK / UNITS, 4) if low_role == 'bed' else low


def cliff_in_water(high, bed):
    """Whether a wet side's top stands a cliff over its water (BANK or more over the land's level there): no low shore stands under it."""
    return high - land_over(bed, 'bed') >= BANK - EDGE


def runs_of(sides_, slopes, stairs=(), half=()):
    """The sides of a town's or a route's rock that lie on one line, face one way, touch end to end and stand under one flat are a run: it has
    one lean, so its crest is one straight line and its courses one stack. The lean is half its smallest rise, at most LEAN, and at most a
    quarter of the rock behind it (`half`: the half cells counted back from each side to lower ground, the least along the run). A run with a
    side beside one of `stairs` stands upright, those sides from the flight's low end: a stair comes up level with its flank. A run beside any
    other slope (`slopes`) leans by its lowest foot, and has that one foot. Sets `lean` and `foot` of each side marked `rock`."""
    lines = {}
    for s in sides_:
        if s['rock']:
            lines.setdefault((s['turn'], s['line'], s['high']), []).append(s)

    def behind(m):      # how many half cells of rock lie back from this side before lower ground; past the grid the rock goes on
        step = m['hi'][0] - m['lo'][0], m['hi'][1] - m['lo'][1]
        q, n = m['hi'], 0
        while q in half:
            if half[q][0] < m['high'] - EDGE:
                return n
            q, n = (q[0] + step[0], q[1] + step[1]), n + 1
        return 10 ** 6
    for members in lines.values():
        members.sort(key=lambda s: s['start'])
        run = [members[0]]
        for s in members[1:] + [None]:
            if s is not None and s['start'] - run[-1]['start'] - run[-1]['length'] < EDGE:
                run.append(s)
                continue
            # half a course of rock that wears the lawn is the lawn's edge: it stands as the walk's own bank beside it does, or the
            # edge is torn where a leaning piece meets an upright one (BUG-5e1a7bc1). Down the side of a lawn it leans still: the
            # camera looks north, and an upright face there is a hair's line where FireRed draws the ledge
            if run[0]['turn'] in (0, 180) and not any((m['lo'][0] // 2, m['lo'][1] // 2) in slopes for m in run) and all(m.get('high_role') == 'grass' and m.get('low_role') != 'bed' and m['high'] - m['low'] <= LEDGE + EDGE for m in run):
                for m in run:
                    m['rock'] = False
                run = [s]
                continue
            cell = lambda m: (m['lo'][0] // 2, m['lo'][1] // 2)
            foot = min(land_over(m['low'], m['low_role']) for m in run)
            flank = [m for m in run if cell(m) in stairs]
            sloping = any(cell(m) in slopes for m in run)
            rise = run[0]['high'] - foot if sloping else min(m['high'] - land_over(m['low'], m['low_role']) for m in run)
            lean = 0 if flank else max(0.0, min(LEAN, round(rise / 2, 4), min(behind(m) for m in run) / 8))
            for m in run:
                m['lean'] = lean
                if m in flank:
                    middle, climbs = stairs[cell(m)]
                    m['foot'] = round(middle - abs(climbs) / 2, 4)
                elif sloping and m['low_role'] != 'bed':
                    m['foot'] = foot
            run = [s]


def sides(zone, tops, half=None):
    """Every side between two half cells of different height, as dict(cell (of the high side), turn (it faces, made_edges.SIDES), line and start
    (where it runs, cells), length, low, high, low_role, high_role, foot, lean, hi, lo (the half cells), rock). `foot` is `low`, but beside a
    slope on a rock run (runs_of). `lean`: how far back from `line` the side's top lies (rock, but at a door)."""
    half = surface(zone, tops) if half is None else half
    cells = zone['cells']
    wide, deep = len(cells[0]) * 2, len(cells) * 2
    none = (0.0, 'out')      # past the zone's edge: the lowest ground's height
    cave = zone.get('kind') == 'cave'
    slopes = {**flights(zone), **flights(zone, 'waterfall')}
    upright = mouths(zone)
    rock = rocks(zone)
    out = []
    if not half:
        return out
    lows, highs = [min(k[n] for k in half) for n in (0, 1)], [max(k[n] for k in half) for n in (0, 1)]
    for j in range(lows[1] - 1, highs[1] + 1):
        for i in range(lows[0] - 1, highs[0] + 1):
            here = half.get((i, j), none)
            x0, x1, z0, z1 = i / 2, (i + 1) / 2, j / 2, (j + 1) / 2
            for there, along_x, at in ((half.get((i + 1, j), none), False, (i + 1, j)), (half.get((i, j + 1), none), True, (i, j + 1))):
                if abs(here[0] - there[0]) < EDGE:
                    continue
                if (here[1] == 'out' and there[0] < 0) or (there[1] == 'out' and here[0] < 0):      # a bed at the edge stays open
                    continue
                if (i // 2, j // 2) in slopes and (at[0] // 2, at[1] // 2) in slopes:      # a slope's own quarters meet
                    continue
                first = here[0] > there[0]      # the high side is this half
                low, high = (there, here) if first else (here, there)
                hi, lo = ((i, j), at) if first else (at, (i, j))
                turn = (0 if first else 180) if along_x else (90 if first else 270)
                lean, stony = 0, False
                # (not the camera's side of a way, the face looking north: it stood alone among leaning ones, BUG-5e1a7bee)
                way = lo[0] // 2, lo[1] // 2
                if low[1] not in ('out', 'pit') and (turn == 180 or way not in upright or (cave and turn in (90, 270) and flank(zone, way, hi[0] // 2 - way[0]))):
                    if cave and high[1] == 'lid':
                        lean = LEAN
                    elif (hi[0] // 2, hi[1] // 2) in rock:
                        stony = True
                out.append(dict(cell=(hi[0] // 2, hi[1] // 2), turn=turn, line=z1 if along_x else x1, start=x0 if along_x else z0, length=0.5,
                                low=low[0], high=high[0], low_role=low[1], high_role=high[1], foot=low[0], lean=lean, hi=hi, lo=lo, rock=stony))
    runs_of(out, slopes, flights(zone), half)
    moved = slant_points(zone, half)
    for s in out if moved else ():      # a slanting coast's face stands upright: leant, its line would break
        a, b = round(2 * s['start']), round(2 * s['line'])
        if any(v in moved for v in (((a, b), (a + 1, b)) if s['turn'] in (0, 180) else ((b, a), (b, a + 1)))):
            s['rock'], s['lean'] = False, 0
    return out


def pool_rows(half, sides_, row):
    """{(high half cell, low half cell): row} of the sides on a pool, water that touches no edge of the zone: all its walls wear one row, that
    of most of its wet sides (sand loses a tie). Water that reaches the edge keeps each side's own. (Let's Go's sand wall stands at the sea.)"""
    bed = {q for q in half if half[q][1] == 'bed'}
    if not bed:
        return {}
    last = [max(q[n] for q in half) for n in (0, 1)]
    out, seen = {}, set()
    for start in sorted(bed):
        if start in seen:
            continue
        seen.add(start)
        pool, todo = {start}, [start]
        while todo:
            i, j = todo.pop()
            for q in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                if q in bed and q not in pool:
                    pool.add(q)
                    seen.add(q)
                    todo.append(q)
        if any(i == 0 or j == 0 or i == last[0] or j == last[1] for i, j in pool):
            continue
        wet = [(s, row(s['high_role'])) for s in sides_ if s['lo'] in pool and s['high_role'] not in ('waterfall', 'pit', 'out')]
        names = [name for _, name in wet if name]
        if names:
            most = max(sorted(set(names)), key=lambda name: (names.count(name), name != 'sand'))
            out.update({(s['hi'], s['lo']): most for s, name in wet if name})
    return out


def stack(high, whole, half):
    """The courses that make a side `high` cells, bottom first: a whole course for each cell of height and a half course for a last half
    (whole, half: made_edges.profile; either may be None). What is left under a quarter cell is taken up by the courses there are."""
    if not (whole and half):
        return [whole or half] * max(1, int(round(high / (whole or half)['high'])))
    full = int(high + 1e-6)
    rest = high - full
    return [whole] * full + ([half] if rest >= 0.25 - 1e-6 or not full else [])


def courses_for(high, whole, half):
    """The courses of an open-air side `high` cells: `stack`'s where the height is within a tenth of a count of half courses; else the
    courses of the next count up, each at its own height, the lowest cut by the ground. No course is drawn out to fit (BUG-5e1a7bc1:
    FOUR ISLAND's spike was a half course at one and a half of its size)."""
    under = int(high * 2 + 1e-6) / 2.0
    if not (whole and half) or high - under < 0.1 + 1e-6:
        return stack(high, whole, half)
    made = stack(under + 0.5, whole, half)
    return [on_its_foot(cut_wall(made[0], round(made[0]['high'] - (under + 0.5 - high), 4)))] + made[1:]


def shared_whole(sides_):
    """The upright lines (as tuples) that two or more of `sides_` [(left line, right line)] stand on whole, and no side on a part or a bend of:
    there alone a course may leave the straight line by its own shape, for the sides there leave it alike. Elsewhere a row that left the
    line opened a wedge to the neighbour."""
    used, at = {}, {}
    for side in sides_:
        for line in side:
            line = tuple(line)
            used[line] = used.get(line, 0) + 1
            for p in line:
                at.setdefault(p, set()).add(line)
    return {line for line, n in used.items() if n > 1 and all(at[p] == {line} for p in line)}


def banded(left, right, courses, straight=(False, False)):
    """The bands of one side of a made ground: `left` and `right` its two upright lines (points from the foot up, x and z leaning as the side
    does), `courses` the profiles that make its height, bottom first, each its share of it. A row's point stands on the straight line
    between its course's two ends on that upright line, at the row's share of the height, drawn back by the row's share of the course's own
    lean: two sides that share a line share every row point. An end marked `straight` keeps its rows on the line itself. Every point a line
    bends at is a row of both ends. A list of dict(course, band, points (left low, right low, right high, left high), rows (the two rows
    the points carry))."""
    def at(line, y):
        for a, b in zip(line, line[1:]):
            if y <= b[1] + EDGE and b[1] - a[1] > EDGE:
                t = max(0.0, (y - a[1]) / (b[1] - a[1]))
                return a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t
        return line[-1]

    def row_at(rows, u):
        """The profile's row at the share `u` of its height: one of its own, else mixed from the two round it."""
        for a, b in zip(rows, rows[1:]):
            if u <= b['up'] + 1e-6:
                if abs(u - a['up']) < 1e-6:
                    return a
                if abs(u - b['up']) < 1e-6:
                    return b
                t = (u - a['up']) / (b['up'] - a['up'])
                mix = lambda m, n: m + (n - m) * t
                return dict(b, up=u, back=mix(a['back'], b['back']), up_value=mix(a['up_value'], b['up_value']),
                            fringe=a['fringe'] and b['fringe'] and (a['fringe'][0], mix(a['fringe'][1], b['fringe'][1])),
                            colour=tuple(int(round(mix(m, n))) for m, n in zip(a['colour'], b['colour'])))
        return rows[-1]
    total = sum(c['high'] for c in courses)
    lines = (left, right)
    bends = [(p[1] - line[0][1]) / (line[-1][1] - line[0][1]) for line in lines if line[-1][1] - line[0][1] > EDGE for p in line[1:-1]]
    out, done = [], 0.0
    for n, course in enumerate(courses):
        low, high = done / total, (done + course['high']) / total
        rows = course['rows']
        ups = sorted({r['up'] for r in rows} | {round((s - low) / (high - low), 6) for s in bends if low + 1e-4 < s < high - 1e-4})
        worn = [row_at(rows, u) for u in ups]
        full = rows[-1]['back']
        points = []
        for u, row in zip(ups, worn):
            here = []
            for line, held in zip(lines, straight):
                foot, top = line[0][1], line[-1][1]
                y = foot + (top - foot) * (low + (high - low) * u)
                p = at(line, y)
                if not held and abs(full) > 0.05:      # a wall in water stands upright: its rows are the line's
                    a, b = at(line, foot + (top - foot) * low), at(line, foot + (top - foot) * high)
                    off = row['back'] / full - u
                    p = p[0] + (b[0] - a[0]) * off, p[1], p[2] + (b[2] - a[2]) * off
                here.append((round(p[0], 4), round(p[1], 4), round(p[2], 4)))
            points.append(here)
        for k in range(len(ups) - 1):
            out.append(dict(course=n, band=k, points=(points[k][0], points[k][1], points[k + 1][1], points[k + 1][0]), rows=(worn[k], worn[k + 1])))
        done += course['high']
    return out


def slope_sides(corners):
    """The sides of a course that make one sloped half cell: `corners` its four, round the face that looks up. Each side is (left line,
    right line), foot to crest, its front the way the half cell's is: a straight slope is one side; else the half cell is folded along a
    diagonal into two, each a triangle: a hip and a valley share the line between two opposite corners and come to a point, and where the
    corners stand at three heights or more (two tiers of a cave's mass meet) a line bends at the middle one."""
    ys = [p[1] for p in corners]
    low, high = min(ys), max(ys)
    up = [high - y < EDGE for y in ys]
    if len({round(y, 4) for y in ys}) > 2:      # three heights: the fold never bends a line, whole sides stand on the corners as they are
        if up.count(True) == 2 and up[0] != up[2]:      # two neighbours up: one side; its foot follows the ground
            k = next(i for i in range(4) if not up[i] and up[i - 1])
            a, b, c, d = (corners[(k + i) % 4] for i in range(4))
            return [([a, d], [b, c])]
        if up.count(True) == 2:      # two opposite corners up: the fold is the ridge through them
            k = up.index(True)
            return [([corners[(k + 1) % 4], corners[k]], [corners[(k + 1) % 4], corners[(k + 2) % 4]]),
                    ([corners[(k + 3) % 4], corners[(k + 2) % 4]], [corners[(k + 3) % 4], corners[k]])]
        if up.count(True) == 1:      # one corner up: a hip through it, the feet whatever they are
            k = up.index(True)
            top, a, low_, b = (corners[(k + i) % 4] for i in range(4))
            return [([a, top], [low_, top]), ([low_, top], [b, top])]
    at_foot = [y - low < EDGE for y in ys]
    two = all(f or high - y < EDGE for f, y in zip(at_foot, ys))
    n = at_foot.count(True)
    if two and n == 2 and at_foot[0] != at_foot[2]:      # two neighbours down
        k = next(i for i in range(4) if at_foot[i] and not at_foot[i - 1])
        a, b, c, d = (corners[(k + i) % 4] for i in range(4))
        return [([a, d], [b, c])]
    if two:      # through the one that is alone; of two opposite corners down, through both
        fold = at_foot.index(n != 3) % 2
    else:
        middle = sorted(range(4), key=ys.__getitem__)[1:3]
        fold = 1 if sorted(middle) == [1, 3] else 0
    out = []
    for half in (((0, 1, 2), (2, 3, 0)), ((1, 2, 3), (3, 0, 1)))[fold]:
        tri = [corners[i] for i in half]
        least, most = min(p[1] for p in tri), max(p[1] for p in tri)
        if most - least < EDGE:
            continue
        down = [p[1] - least < EDGE for p in tri]
        if down.count(True) == 2:      # one line up each side to the point
            k = down.index(False)
            top, a, b = (tri[(k + i) % 3] for i in range(3))
            out.append(([a, top], [b, top]))
            continue
        k = down.index(True)
        a, b, c = (tri[(k + i) % 3] for i in range(3))
        if abs(b[1] - c[1]) < EDGE:      # one foot, two at the crest
            out.append(([a, c], [a, b]))
        elif c[1] > b[1]:      # the right line bends at the middle corner
            out.append(([a, c], [a, b, c]))
        else:
            out.append(([a, c, b], [a, b]))
    return out


class OwnRock(tuple):
    """A banded side (left line, right line) whose low side is rock of the same mass: no lip is laid out past its crest."""


class DirtTop(tuple):
    """A banded side under a path's or a beach's edge, or bare rock's over water: its lip turned out on the crest wears no grass fringe, which lay on the dirt in
    square green tabs (SAFARI ZONE EAST, BUG-5e1a7c25)."""


class OverWater(DirtTop):
    """A banded side of bare ground that stands in water: no lip is turned out past its crest (rule L; Let's Go's islet ends in one outline)."""


def faces(zone, tops, row=None, in_water=None):
    """{role: [four corners (x, y, z) in cells, round the face, its front the way they turn]}: the ground's roles, 'wall' and 'shore' (a wall
    that stands in water). With `row` (a high side's ground role -> its cliff row), a town's or a route's sides are not walls: they are
    'course_<row>' and, under water's land, 'bank_<row>', each side as its two upright lines (banded()). A mass of rock's flat top is 'rock'.
    `in_water`, a dict, is given {cell: (a, b) toward its inner corner} of each outer turn that stands on a bed (rule W): the water's
    part of it is made_water.shapes()'s."""
    half, pits = pits_cut(zone, surface(zone, tops))
    shored_cells = {t[:2] for t in floor_turns(zone, half)}      # laid a quarter at a time: shore_round() draws a quarter round
    out = {}

    def add(role, *corners):
        if len(corners) == 4 and (corners[1] == corners[3] or corners[0] == corners[2]):      # folded onto itself: it covers nothing
            return
        if len(corners) == 4 and len({p[1] for p in corners}) == 1:      # a level quad with a corner on its own side: split
            turn = lambda a, b, c: (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])      # so no half looks down
            if min(turn(*corners[:3]), turn(corners[0], *corners[2:])) < -EDGE:
                corners = corners[1:] + corners[:1]
        for n in (1, 2):      # a face of no area is no face
            a, b, c = corners[0], corners[n], corners[n + 1]
            u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
            if any(abs(u[i] * v[j] - u[j] * v[i]) > EDGE for i, j in ((0, 1), (1, 2), (2, 0))):
                out.setdefault(role, []).append(corners)
                return
    across, down = len(zone['cells'][0]), len(zone['cells'])
    cave = zone.get('kind') == 'cave'
    falls = flights(zone, 'waterfall')
    slopes = {**flights(zone), **{c: (middle - sunk_bed(zone), rise) for c, (middle, rise) in falls.items()}}
    upright = mouths(zone)
    rock = rocks(zone)      # whose sides lean
    blank = {(x, z): zone['heights'][z][x] / 100 if zone.get('heights') else 0.0
             for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == ' '} if cave else {}

    def level(q, vj):      # a quarter's own height along the lattice line z = vj / 2: flat, but on a cave's flight
        cell = q[0] // 2, q[1] // 2
        if cell in slopes:
            middle, rise = slopes[cell]
            return round(middle + rise * (0.5 - (vj / 2 - cell[1])), 4)
        return half[q][0]

    capped_ = cave and bool(row) and row('lid') == 'cave'
    GROUNDS = {role for _, role in half.values()} - {'lid', 'pit', 'out', 'plank'}
    stood_low, stands, mixed, even, joined = {}, {}, {}, {}, {}
    gaps_ = {(n[0], n[1]) for n in zone.get('notches', ())}
    if capped_:
        for x, z in sorted({(i // 2, j // 2) for (i, j), (_, r) in half.items() if r == 'lid'}):
            four_ = [(2 * x + i, 2 * z + j) for i in (0, 1) for j in (0, 1)]
            if any(half.get(q, (0, ''))[1] != 'lid' for q in four_) or len({half[q] for q in four_}) != 1:
                continue
            h_ = half[four_[0]][0]
            for a, b in ((1, 1), (1, -1), (-1, 1), (-1, -1)):      # toward the cell's inner corner
                vx, vz = 2 * x + (0 if a > 0 else 2), 2 * z + (0 if b > 0 else 2)      # the foot's corner
                ox, oz = vx - (a > 0), vz - (b > 0)
                xs, zs = [2 * x + (k if a > 0 else 1 - k) for k in (0, 1, 2)], [2 * z + (k if b > 0 else 1 - k) for k in (0, 1, 2)]
                ring_a, ring_b = [(ox, j) for j in zs], [(i, oz) for i in xs]      # beside it: the nearer the foot's corner the first
                near_ = ring_a[:2] + ring_b[:2] + [(ox, oz)]
                bad = lambda o: (o not in half or half[o][1] not in GROUNDS | {'lid'} or (o[0] // 2, o[1] // 2) in upright or (o[0] // 2, o[1] // 2) in blank or (o[0] // 2, o[1] // 2) in gaps_)
                if any(bad(o) or half[o][0] > h_ - EDGE for o in near_) or bad(ring_a[2]) or bad(ring_b[2]):
                    continue
                if any(half.get(q, (0, ''))[1] != 'lid' or half[q][0] < h_ - EDGE for q in [(xs[2], j) for j in zs] + [(i, zs[2]) for i in xs]):
                    continue
                points = [(vx, vz + 2 * b), (vx, vz + b), (vx, vz), (vx + a, vz), (vx + 2 * a, vz)]
                feet = [level(o, v[1]) for v in points for o in near_ + [ring_a[2], ring_b[2]]
                        if v[0] - 1 <= o[0] <= v[0] and v[1] - 1 <= o[1] <= v[1] and half[o][0] < h_ - EDGE]
                if max(feet) - min(feet) < EDGE:
                    even[vx + a, vz + b] = ((a, b), ring_a, ring_b, points, h_, min(feet))
                    continue
                stands.update({v: min((min(feet), h_), stands.get(v, (9e9, h_))) for v in points})
                mixed[vx + a, vz + b] = ((a, b), ring_a, ring_b)
        for _ in range(3):      # turns that share a point share the lower foot
            for w, ((a, b), _, _) in mixed.items():
                points = [(w[0] - a, w[1] + b), (w[0] - a, w[1]), (w[0] - a, w[1] - b), (w[0], w[1] - b), (w[0] + a, w[1] - b)]
                least = min(stands[v][0] for v in points)
                stands.update({v: (least, stands[v][1]) for v in points})
        for w, (ab, ring_a, ring_b, points, h_, low_) in sorted(even.items()):      # a corner of one floor whose foot ends on such a turn's lower one
            ends = [v for v in (points[0], points[-1]) if v in stands and abs(stands[v][1] - h_) < EDGE and stands[v][0] < low_ - EDGE]
            if ends and not any(v in stands for v in points[1:-1]):
                joined[w] = {v: stands[v][0] for v in ends}, low_
                mixed[w] = (ab, ring_a, ring_b)
    def corner(q, vi, vj):
        """The height of quarter `q` at the lattice point (vi, vj): a cave's mass comes down there to the lowest quarter round the point."""
        here = level(q, vj)
        if not cave or half[q][1] != 'lid':
            return here
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        # a floor at the mass's own height ends at this point: the mass stays up to it (brought down, the floor's corner stood alone over
        # the sloped rock at an opening's side, a white point)
        if any(half[o][1] not in ('lid', 'pit') and level(o, vj) >= here - EDGE for o in round_):
            return here
        # a blank cell is open sky: the mass comes down to its height too, else its side stood open to it
        sky = [blank[a // 2, b // 2] for a in (vi - 1, vi) for b in (vj - 1, vj) if (a // 2, b // 2) in blank]
        # a way's quarters do not bring the mass down (its sides stand upright), but for the rock south of them, the camera's side, which leans
        # like the rock beside it and so comes down too (BUG-5e1a7bee)
        leaning = lambda o: q[1] > o[1] or q[0] // 2 != o[0] // 2 and flank(zone, (o[0] // 2, o[1] // 2), q[0] // 2 - o[0] // 2)
        # a ladder's sunk pit does not bring the mass down; a hole FireRed draws flat in the floor is floor (BUG-5e1a7c14: Dotted Hole's
        # south rock stood as a wedge over the hole at its foot)
        holed = lambda o: flat_hole(zone, o[0] // 2, o[1] // 2)
        if (vi, vj) in stands and half[q][0] > stands[vi, vj][1] - EDGE:
            return stands[vi, vj][0]
        seen = [(level(o, vj), half[o][1]) for o in round_ if (half[o][1] != 'pit' or holed(o)) and ((o[0] // 2, o[1] // 2) not in upright or leaning(o))]
        under = [y for y in sky + [y for y, _ in seen] if y < here - EDGE]
        ran = [o for o in round_ if half[o][1] != 'lid']      # side by side: a straight wall (two rocks corner to corner are none)
        if capped_ and under and not sky and len(ran) == 2 and (ran[0][0] == ran[1][0] or ran[0][1] == ran[1][1]) and all(r in GROUNDS - {'bed', 'waterfall'} for y, r in seen if y < here - EDGE) and max(under) - min(under) > EDGE:
            stood_low[vi, vj] = min(under)      # (two floors under one wall: it stands on the lower)
            return min(under)
        return max(under) if under else here      # one level at a time: to what lies next under it, not to the lowest round the point
    ring = lambda i, j: ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))      # a quarter's corners, round the face that looks up
    heights = {q: tuple(corner(q, *v) for v in ring(*q)) for q in half}

    def shore(vi, vj):
        """(the beds, the land, the land's height over that water) round a lattice point of a town's or a route's shore; no beds elsewhere."""
        round_ = [(a, b) for a in (vi - 1, vi) for b in (vj - 1, vj) if (a, b) in half]
        bed = [q for q in round_ if half[q][1] == 'bed']
        land = [q for q in round_ if half[q][1] not in ('bed', 'waterfall', 'pit')]
        if not (bed and land and zone.get('kind') in ('town', 'route')):
            return [], land, 0.0
        return bed, land, round(min(half[q][0] for q in bed) + BED + added_cells.BANK / UNITS, 4)

    listed = sides(zone, tops, half) if rock or zone.get('kind') in ('town', 'route') else []
    side_at = {(s['hi'], s['lo']): s for s in listed}
    pooled = pool_rows(half, listed, row) if row and zone.get('kind') in ('town', 'route') else {}
    high_of = lambda q, v: heights[q][ring(*q).index(v)] if q in half else 0.0

    def quarters(v):
        """The four half cells round the lattice point `v`."""
        return [(a, b) for a in (v[0] - 1, v[0]) for b in (v[1] - 1, v[1])]

    slant = slant_points(zone, half)
    rounded = round_corners(zone, half, listed)

    def at_point(vi, vj, x=None, z=None):
        """(x, z) of the lattice point (vi, vj), or of a point standing by it: a slanting coast's corners move onto its line."""
        dx, dz = slant.get((vi, vj), (0.0, 0.0))
        return (vi / 2 if x is None else x) + dx, (vj / 2 if z is None else z) + dz

    def wall_point(vi, vj, h):
        """A point of a water wall (or of the bed at its foot): out from the cell's line by WALL_OUT, toward the water."""
        sign = lambda n: (n > 0) - (n < 0)
        bed, land, _ = shore(vi, vj)
        if not bed:
            x, z = at_point(vi, vj)
            return x, h, z
        x = vi / 2 + sign(sum(a for a, _ in bed) * len(land) - sum(a for a, _ in land) * len(bed)) * WALL_OUT
        z = vj / 2 + sign(sum(b for _, b in bed) * len(land) - sum(b for _, b in land) * len(bed)) * WALL_OUT
        x, z = at_point(vi, vj, x, z)
        return round(x, 4), h, round(z, 4)

    @cache      # read over and over from the same quarter and point (15 million times in the second dress's 51 places)
    def base_point(q, vi, vj):
        """Where the corner of the flat that `q` belongs to stands over the lattice point (vi, vj): moved back at right angles to each line on
        which THAT flat drops, by that run's lean. A side that rises from it moves nothing of it; beside a slope, the slope's own ground is
        carried under the face to the crest's line."""
        v = (vi, vj)
        h = high_of(q, v)
        if half.get(q, (0, ''))[1] == 'bed':
            return wall_point(vi, vj, h)
        four = quarters(v)
        beside = lambda g: ((2 * vi - 1 - g[0], g[1]), (g[0], 2 * vj - 1 - g[1]))      # across the line x = vi / 2, across z = vj / 2
        group, todo = {q}, [q]
        while todo:
            for n in beside(todo.pop()):
                if n in half and n not in group and n in four and half[n][1] != 'bed' and abs(high_of(n, v) - h) < EDGE:
                    group.add(n)
                    todo.append(n)
        move = [[0.0, 0.0], [0.0, 0.0]]      # by axis: the furthest toward lower numbers, toward higher
        for g in group:
            for axis, n in enumerate(beside(g)):
                s = side_at.get((g, n))
                if s and s['rock'] and high_of(n, v) < h - EDGE:      # this flat drops there
                    toward = 1 if g[axis] >= v[axis] else -1
                    move[axis][toward > 0] = max(move[axis][toward > 0], s['lean'])
                s = side_at.get((n, g))
                if s and s['rock'] and (g[0] // 2, g[1] // 2) in slopes and high_of(n, v) > h + EDGE:      # a slope under a face
                    toward = 1 if n[axis] >= v[axis] else -1
                    move[axis][toward > 0] = max(move[axis][toward > 0], s['lean'])
        # ground that drops upright of itself here keeps its line: the rock beside it turns square. At a tall corner that is asked of every
        # quarter of the flat, so the flat has ONE corner over the point (asked of `q` alone, its neighbour of the same flat stood moved back
        # by the lean, and a cheek TALL or more closed the two on one foot: BUG-5e1a7bc1)
        lowest = min(high_of(g, v) for g in four if g in half)
        for g in (group if h - lowest >= TALL - EDGE else (q,)):
            for axis, n in enumerate(beside(g)):
                s = side_at.get((g, n))
                if s and not s['rock'] and high_of(n, v) < h - EDGE:
                    move[axis][g[axis] >= v[axis]] = 0.0
        x, z = at_point(vi, vj, *(v[axis] / 2 - move[axis][0] + move[axis][1] for axis in (0, 1)))
        return round(x, 4), h, round(z, 4)

    @cache
    def flat_point(q, vi, vj):
        """The one point of quarter `q` over the lattice point: today's (base_point), but a ground's corner under a crest that goes on down to a
        lower foot stands on that lower wall's line where the piece between the two feet would be narrower than NARROW (BUG-5e1a7bc1)."""
        if (vi, vj) in rounded and q in half:      # a corner cut across (round_corners): the middle of its two neighbours' points
            kind, odd, va, vb, (a, b) = rounded[vi, vj]
            h = high_of(q, (vi, vj))
            ends = None
            if q == odd:
                ends = flat_point(q, *va), flat_point(q, *vb)
            elif kind == 'wet':
                if half[q][1] == 'bed':      # the foot
                    ends = wall_point(*va, h), wall_point(*vb, h)
            elif abs(h - high_of(odd, (vi, vj))) > EDGE:      # the three other half cells: the points of the half cells across each line
                ends = flat_point((odd[0], odd[1] + b), *va), flat_point((odd[0] + a, odd[1]), *vb)
            if ends:
                return round((ends[0][0] + ends[1][0]) / 2, 4), h, round((ends[0][2] + ends[1][2]) / 2, 4)
        p = base_point(q, vi, vj)
        return corner_line(q, (vi, vj), p) or spine(q, (vi, vj), p) or p

    def corner_line(q, v, p):
        """At a tall corner (the highest top TALL or more over the lowest ground, the sea's bed counted) a ground above the lowest stands its corner on the line from the
        lowest point to the highest top's: both faces end on it, and no cap leans between them (BUG-5e1a7bc1). A shore counts (rule F, D-2120); a flight, a fall, a pit,
        the rim, and two highest quarters that lie cornerwise keep what they had."""
        if q not in half or zone.get('kind') not in ('town', 'route') or half[q][1] == 'bed':
            return None
        four = quarters(v)
        if any(g not in half or half[g][1] in ('waterfall', 'pit') or (g[0] // 2, g[1] // 2) in slopes for g in four):
            return None
        heights_ = {g: high_of(g, v) for g in four}
        low, top, h = min(heights_.values()), max(heights_.values()), p[1]
        if top - low < TALL - EDGE or not low + EDGE < h < top - EDGE:
            return None
        lows, tops_ = ([g for g in four if abs(heights_[g] - y) < EDGE] for y in (low, top))
        if len(tops_) == 2 and tops_[0][0] != tops_[1][0] and tops_[0][1] != tops_[1][1]:
            return None
        feet, crests = ({base_point(g, *v) for g in some} for some in (lows, tops_))
        if len({f[::2] for f in feet}) != 1 or len({c[::2] for c in crests}) != 1:
            return None
        F, C = next(iter(feet)), next(iter(crests))
        k = (h - F[1]) / (C[1] - F[1])
        return round(F[0] + (C[0] - F[0]) * k, 4), h, round(F[2] + (C[2] - F[2]) * k, 4)

    def spine(q, v, p):
        if q not in half or zone.get('kind') not in ('town', 'route') or half[q][1] in ('bed', 'waterfall', 'pit'):
            return None
        h = p[1]
        beside = lambda g: ((2 * v[0] - 1 - g[0], g[1]), (g[0], 2 * v[1] - 1 - g[1]))      # across the line x = vi / 2, across z = vj / 2
        sloped = lambda g: (g[0] // 2, g[1] // 2) in slopes
        flat, todo = {q}, [q]      # the quarters of this flat round the point
        while todo:
            for n in beside(todo.pop()):
                if n in half and n not in flat and half[n][1] != 'bed' and abs(high_of(n, v) - h) < EDGE:
                    flat.add(n)
                    todo.append(n)
        if any(sloped(g) or base_point(g, *v)[::2] != (v[0] / 2, v[1] / 2) for g in flat):
            return None      # a slope, or a flat that leans back here: its own corner stays
        found = None
        for g in sorted(flat):
            for t in beside(g):
                if not (t in half and side_at.get((t, g)) and high_of(t, v) > h + EDGE) or sloped(t):
                    continue
                top = high_of(t, v)
                crest = [t] + [n for n in beside(t) if n in half and n not in flat and abs(high_of(n, v) - top) < EDGE]
                feet = [o for n in crest for o in beside(n) if o in half and o not in flat and not sloped(o) and high_of(o, v) < h - EDGE and side_at.get((n, o))
                        and (half[o][1] != 'bed' or (half[n][1] != 'plank' and cliff_in_water(half[n][0], half[o][0])))]
                if not feet:
                    continue
                o = min(feet, key=lambda o: (high_of(o, v), o))
                F, C = base_point(o, *v), base_point(t, *v)
                if found is None or (F[1], F, C) < (found[0][1], found[0], found[1]):
                    found = (F, C)
        if not found:
            return None
        F, C = found
        k = (h - F[1]) / (C[1] - F[1])
        on = round(F[0] + (C[0] - F[0]) * k, 4), h, round(F[2] + (C[2] - F[2]) * k, 4)
        d, m = [C[n] - F[n] for n in range(3)], [p[n] - F[n] for n in range(3)]
        off = [d[1] * m[2] - d[2] * m[1], d[2] * m[0] - d[0] * m[2], d[0] * m[1] - d[1] * m[0]]
        wide = math.sqrt(sum(c * c for c in off) / sum(c * c for c in d))      # how wide the piece between the two feet would stand
        return on if wide < NARROW else None

    def point(q, v):
        """The one point of quarter `q` over the lattice point `v`; past the grid's rim the lattice point at the lowest ground's height."""
        return flat_point(q, *v) if q in half else (v[0] / 2, 0.0, v[1] / 2)

    def line(a, b, v):
        """[points] from quarter `a`'s point over `v` to quarter `b`'s: the one edge that both sides and the cap of `v` take, whichever asks. It
        depends on nothing but the two quarters and the point (design 12-25, cliff corners, rule 2)."""
        first, second = half.get(a, (0.0, 'out')), half.get(b, (0.0, 'out'))
        ends = point(a, v), point(b, v)
        swapped = high_of(a, v) < high_of(b, v)      # built from the higher quarter down, turned round at the end
        (high, qh, top_point), (low, ql, foot_point) = (((second, b, ends[1]), (first, a, ends[0])) if swapped
                                                        else ((first, a, ends[0]), (second, b, ends[1])))
        run = [foot_point, top_point]
        whole = True      # one straight stretch from foot to top
        if low[1] == 'bed' and high[1] != 'bed' and zone.get('kind') in ('town', 'route') and qh in half:
            bed_y = high_of(ql, v)
            top = high_of(qh, v)
            if high[1] == 'plank':
                edge = round(top - PIER_EDGE, 4)
                run = [foot_point, (v[0] / 2, bed_y, v[1] / 2), (v[0] / 2, edge, v[1] / 2), wall_point(*v, edge), wall_point(*v, top), top_point]
                whole = False
            elif not cliff_in_water(high[0], low[0]):
                land = min(land_over(bed_y, 'bed'), top)
                moved = top_point[::2] != (v[0] / 2, v[1] / 2) and base_point(qh, *v)[::2] == (v[0] / 2, v[1] / 2)      # carried onto a spine
                under = (top_point[0], land, top_point[2]) if moved else (at_point(*v)[0], land, at_point(*v)[1])
                run = [foot_point, wall_point(*v, land), under, top_point]
                whole = False
        if whole:      # every other quarter's point that lies on the line is a point of it
            (ax, ay, az), (bx, by, bz) = run
            d = (bx - ax, by - ay, bz - az)
            long_ = sum(c * c for c in d)
            between = []
            for q in quarters(v):
                if q in (a, b) or q not in half:
                    continue
                p = point(q, v)
                t = sum((p[n] - run[0][n]) * d[n] for n in range(3)) / long_ if long_ > EDGE else 0.0
                if EDGE < t < 1 - EDGE and sum((run[0][n] + t * d[n] - p[n]) ** 2 for n in range(3)) < EDGE:
                    between.append((t, p))
            run = [run[0]] + [p for _, p in sorted(set(between))] + [run[1]]
        return run[::-1] if not swapped else run

    capped = cave and row and row('lid') == 'cave'
    inside = lambda q: 0 <= q[0] < 2 * across and 0 <= q[1] < 2 * down

    @cache
    def ridge(vi, vj):
        """By axis, whether the slopes of a wall one cell wide would meet in a ridge at the lattice point: the four half cells round it
        are the mass's at one height, and each comes down on its own far side."""
        four = quarters((vi, vj))
        if not capped or any(q not in half or half[q][1] != 'lid' for q in four):
            return False, False
        h = high_of(four[0], (vi, vj))
        if any(abs(high_of(q, (vi, vj)) - h) >= EDGE for q in four):
            return False, False
        x = vi % 2 == 1 and all(high_of(q, (vi + (1 if q[0] == vi else -1), vj)) < h - EDGE for q in four)
        z = vj % 2 == 1 and all(high_of(q, (vi, vj + (1 if q[1] == vj else -1))) < h - EDGE for q in four)
        return x, z

    def cap_moves(q, v):
        """(along x, along z): whether rule T moves quarter `q`'s point over `v` off the lattice point (cap_point's own answer and rule R's)."""
        x, z = ridge(*v)
        if capped and q in half and half[q][1] == 'lid' and not (x and z):
            p_y = high_of(q, v)
            four = quarters(v)
            if all(g in half and half[g][1] == 'lid' for g in four) and all(abs(high_of(g, v) - p_y) < EDGE for g in four):
                at_top = lambda g, w: g in half and abs(high_of(g, w) - p_y) < EDGE
                wx, cx, fx = (v[0], v[1] + (1 if q[1] == v[1] else -1)), (q[0], 2 * v[1] - 1 - q[1]), (v[0] + (1 if q[0] == v[0] else -1), v[1])
                wz, cz, fz = (v[0] + (1 if q[0] == v[0] else -1), v[1]), (2 * v[0] - 1 - q[0], q[1]), (v[0], v[1] + (1 if q[1] == v[1] else -1))
                x = x or (v[0] % 2 == 1 and ridge(*wx)[0] and at_top(q, wx)
                          and ((at_top(cx, fx) and at_top(q, fx)) or (ridge(v[0], 2 * v[1] - wx[1])[0] and at_top(cx, (v[0], 2 * v[1] - wx[1])))))
                z = z or (v[1] % 2 == 1 and ridge(*wz)[1] and at_top(q, wz)
                          and ((at_top(cz, fz) and at_top(q, fz)) or (ridge(2 * v[0] - wz[0], v[1])[1] and at_top(cz, (2 * v[0] - wz[0], v[1])))))
        return bool(x), bool(z)

    def cap_point(q, v):
        """`point`, moved to `q`'s own side of a ridge: the slopes end CAP short of the cell's middle and the top between them is
        level, as FireRed draws the top of such a wall (BUG-5e1a7c44: two sharp points beside Navel Rock's stair). At the wall's root,
        where no ridge stands on an axis, the top keeps its width if the line it runs into lies level at the top's height (the foot of a
        higher wall, the crest of a mass), or if the wall goes on past a crossing: closed to one point there it stood as a white gable on
        Icefall's wall."""
        p = point(q, v)
        x, z = cap_moves(q, v)
        return (round(p[0] + (CAP if q[0] == v[0] else -CAP) * x, 4), p[1], round(p[2] + (CAP if q[1] == v[1] else -CAP) * z, 4))

    def cap(a, b, v, w):
        """What lies between the half cells `a` and `b` along their shared edge from `v` to `w`, where a ridge parted them: level,
        or the slope at the wall's end. `a` is the west one of a north-south edge, the north one of a west-east edge."""
        va, wa, vb, wb = cap_point(a, v), cap_point(a, w), cap_point(b, v), cap_point(b, w)
        if va[::2] == vb[::2] and wa[::2] == wb[::2]:      # no ridge parted them: two heights in one place are the sides' loop's
            return
        along_z = a[0] != b[0]
        low, high = high_of(a, v), high_of(a, w)
        if abs(low - high) < EDGE:
            ring_ = [va, wa, wb, vb] if along_z else [va, vb, wb, wa]
            ring_ = [p for n, p in enumerate(ring_) if p != ring_[n - 1]]
            add('lid', *(ring_ if len(ring_) == 4 else ring_ + ring_[-1:]))
            return
        if along_z:      # the end looks north or south: left and right as seen from before it
            left, right = ([vb, wb], [va, wa]) if low < high else ([wa, va], [wb, vb])
        else:
            left, right = ([va, wa], [vb, wb]) if low < high else ([wb, vb], [wa, va])
        out.setdefault('course_cave', []).append((left, right))

    def turns():
        """Rule R (design/cave-round-edges-design-1231.md): the corners of a cave wall. {lattice point: (dx, dz)} of the crest's corner
        points at inner turns, which move TURN toward the foot's corner (into `inner`); and into `outer` the outer turns' crest corners,
        whose whole corner cell arcs() makes round. A point is read only where the four half cells round it meet at one height."""
        if not capped:
            return {}
        # (rule W, design 12-31: a bed is read too; a corner whose lower neighbours are not one height, rock with water on one side and
        # floor on the other or two crests, has no one height to turn on and stays square)
        beside_turn = {(w[0] + i, w[1] + j) for w in mixed for i in range(-2, 2) for j in range(-2, 2)}
        plain = lambda q: (q in half and (q in beside_turn or half[q][1] not in ('pit', 'waterfall') and (q[0] // 2, q[1] // 2) not in slopes)
                           and (q[0] // 2, q[1] // 2) not in upright and (q[0] // 2, q[1] // 2) not in blank)
        level_at, level_low = {}, {}
        for v in {(q[0] + dx, q[1] + dz) for q in half for dx in (0, 1) for dz in (0, 1)}:
            four = quarters(v)
            if all(plain(q) for q in four):
                own_ = stands[v][1] if v in stands else None
                hs = [high_of(q, v) for q in four if (v not in stands and v not in stood_low) or half[q][1] == 'lid' and (own_ is None or half[q][0] > own_ - EDGE)] or [0.0, 9.0]
                if max(hs) - min(hs) < EDGE:
                    level_at[v] = hs[0]
                if own_ is not None:      # the lower tier's own reading of a point where a higher one stands
                    hs = [high_of(q, v) for q in four if half[q][0] < own_ - EDGE and half[q][1] == 'lid'] + [own_] * any(half[q][0] > own_ - EDGE for q in four)
                    if any(y < own_ - EDGE for y in hs):
                        level_low[v] = (hs[0] if max(hs[:-1]) - min(hs[:-1]) < EDGE else None, own_)
        sign = lambda d: (d > EDGE) - (d < -EDGE)
        held = lambda v: any(any(cap_moves(q, v)) for q in quarters(v))      # rule T's points: the level top of a wall one cell wide
        out = {}
        for v, h in sorted(level_at.items()):
            seen_ = lambda w: level_low[w][0] if w in level_low and level_low[w][1] > h + EDGE else level_at.get(w)
            near = {(a, b): seen_((v[0] + a, v[1] + b)) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b}
            ends_, low_ = joined.get(v, ({}, None))
            near.update({(u[0] - v[0], u[1] - v[1]): low_ for u in ends_})      # (read at its own floor: the low end is arcs()'s)
            if any(n is None for n in near.values()) or not all(half[q][1] == 'lid' for q in quarters(v)):
                continue
            s = {k: sign(n - h) for k, n in near.items()}
            hits = []
            for a, b in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
                if s[a, 0] or s[0, b]:
                    continue
                others = {near[k] for k in near if k not in ((a, 0), (0, b), (a, b))}
                if s[a, b] == 0 and len(others) == 1 and next(iter(others)) < h - EDGE:
                    hits.append((a, b, 'outer'))      # the crest's corner of an outer turn: its cell's inner corner lies along (a, b)
                elif s[a, b] < 0 and all(n >= h - EDGE for n in others) and len({sign(n - h) for n in others}) == 1:
                    hits.append((a, b, 'inner'))      # the crest's corner of an inner turn: the foot's corner lies along (a, b)
            if len(hits) != 1:
                continue
            a, b, what = hits[0]
            if what == 'inner':
                if held(v):
                    continue
                out[v] = (TURN * a, TURN * b)
                inner[v] = ((a, b), h, near[a, b])
            else:
                corner = (v[0] - a, v[1] - b)      # the foot's corner
                if any(held(w) for w in (v, (v[0] + a, v[1]), (v[0], v[1] + b), (v[0] + a, v[1] + b))):
                    continue
                # the ground laid in to the foot's arc: the one bare ground the walk wears round the corner, the top where a higher course's
                # foot turns on rock, else the place's plain floor (ice, thin ice and growth end on their own cells)
                ground, floor_ = {half[q][1] for q in quarters(corner)} - {'lid'}, added_cells.PLAIN.get(zone.get('kind'), 'ground')
                outer[v] = ((a, b), near[-a, -b], h, None if v in mixed else 'lid' if not ground else ground.pop() if len(ground) == 1 and ground <= {floor_, 'sand', 'pale', 'bed'} else floor_)
                if ends_:
                    outer[v] += ((ends_.get((v[0] + a, v[1] - b), near[-a, -b]), ends_.get((v[0] - a, v[1] + b), near[-a, -b])),)
                if in_water is not None and (outer[v][3] == 'bed' or v in mixed and half[mixed[v][1][0]][1] in ('bed', 'waterfall') and half[mixed[v][2][0]][1] in ('bed', 'waterfall')
                                                and 'bed' in (half[mixed[v][1][0]][1], half[mixed[v][2][0]][1])):
                    in_water[(v[0] - 1) // 2, (v[1] - 1) // 2] = (a, b)
        return out
    inner, outer = {}, {}
    slant = {**slant, **turns()}

    def thin_walls():
        """Rule R on a wall one cell wide (design 2.4): [(cell, a, b, ground role, height, foot, bend)] of its ends and bends. A cell is
        read where its four half cells are its top at one height and the open cells round it are bare floor at one height under it: an end
        (one rock cell beside it, toward (a, b)), or a bend (two, toward (a, 0) and (0, b), the cell between them open). Roots, crossings and
        cells of a straight wall are left as they are."""
        if not capped:
            return []
        def four(x, z):
            return [(i, j) for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1)]
        def level(x, z):      # the height of the cell's half cells where all four are plain, flat ground at one height, else None
            qs = four(x, z)
            if (x, z) in slopes or (x, z) in upright or (x, z) in blank or any(q not in half or half[q][1] in ('pit', 'waterfall', 'bed') for q in qs):
                return None
            hs = [high_of(q, (i, j)) for q in qs for i in (q[0], q[0] + 1) for j in (q[1], q[1] + 1)]
            return hs[0] if max(hs) - min(hs) < EDGE else None
        out = []
        for x, z in sorted({(i // 2, j // 2) for i, j in half}, key=lambda c: (c[1], c[0])):
            if any(q not in half or half[q][1] != 'lid' for q in four(x, z)):
                continue
            h = max(half[q][0] for q in four(x, z))
            sides = ((0, -1), (-1, 0), (0, 1), (1, 0))
            rock = [(a, b) for a, b in sides if all(q in half and half[q][1] == 'lid' for q in four(x + a, z + b))]
            floor = [(a, b) for a, b in sides if (a, b) not in rock]
            if len(rock) == 1:
                (a, b), = rock
                across = [(-a + b * k, -b + a * k) for k in (-1, 1)]      # the two cells beyond the end's corners
                lows = floor + across
                bend = False
            elif len(rock) == 2 and rock[0][0] + rock[1][0] and rock[0][1] + rock[1][1]:
                a, b = rock[0][0] + rock[1][0], rock[0][1] + rock[1][1]
                lows = floor + [(a, b), (-a, -b)]      # open inside the bend, and beyond its outer corner
                bend = True
            else:
                continue
            hs = [level(x + i, z + j) for i, j in lows]
            if any(v is None for v in hs) or max(hs) - min(hs) >= EDGE or not EDGE < h - hs[0] < 1.0 + EDGE:
                continue
            ground = {half[q][1] for i, j in lows for q in four(x + i, z + j)} - {'lid'}
            plain_ = added_cells.PLAIN.get(zone.get('kind'), 'ground')
            out.append(((x, z), a, b, ground.pop() if len(ground) == 1 and ground <= {plain_, 'sand', 'pale'} else plain_, h, hs[0], bend))
        return out

    for x, z in sorted({(i // 2, j // 2) for i, j in half}, key=lambda c: (c[1], c[0])):
        own = [(i, j) for j in (2 * z, 2 * z + 1) for i in (2 * x, 2 * x + 1) if (i, j) in half]
        level_ = len({h for q in own for h in heights[q]}) == 1
        straight = level_ and all(flat_point(q, *v)[::2] == (v[0] / 2, v[1] / 2) for q in own for v in ring(*q))
        if len(own) == 4 and len({half[q] for q in own}) == 1 and straight and (x, z) not in pits and (x, z) not in shored_cells:
            h, role = heights[own[0]][0], half[own[0]][1]
            add(role, (x, h, z), (x, h, z + 1), (x + 1, h, z + 1), (x + 1, h, z))
            continue
        if capped and len(own) == 4:
            for j in (2 * z, 2 * z + 1):
                cap((2 * x, j), (2 * x + 1, j), (2 * x + 1, j), (2 * x + 1, j + 1))
            for i in (2 * x, 2 * x + 1):
                cap((i, 2 * z), (i, 2 * z + 1), (i, 2 * z + 1), (i + 1, 2 * z + 1))
            middle = [cap_point(q, (2 * x + 1, 2 * z + 1)) for q in
                      ((2 * x, 2 * z), (2 * x, 2 * z + 1), (2 * x + 1, 2 * z + 1), (2 * x + 1, 2 * z))]
            if len(set(middle)) == 4:
                add('lid', *middle)
            elif len(set(middle)) == 3:      # three tops meet: a triangle
                three = [p for n, p in enumerate(middle) if p != middle[n - 1]]
                add('lid', *three, three[-1])
        for q in own:
            corners = [cap_point(q, v) for v in ring(*q)]
            ys = [p[1] for p in corners]
            sloped = half[q][1] == 'lid' and max(ys) - min(ys) > EDGE
            coursed = slope_sides(corners) if sloped and cave and row and row('lid') == 'cave' else None
            if coursed:      # the slope is the wall (design 12-25, step 2)
                out.setdefault('course_cave', []).extend(coursed)
                continue
            odd = next((n for n in range(4) if len(set(ys[:n] + ys[n + 1:])) == 1 and ys[n] != ys[n - 1]), 0)
            if (x, z) in pits and q[1] == 2 * z and not sloped:      # the pit's own half: cut below
                continue
            add('wall' if sloped else half[q][1], *(corners[odd:] + corners[:odd]))      # the fold goes through the odd corner
    # frost along every side where a cell of ice meets one that is none
    iced = lambda x, z: 0 <= x < across and 0 <= z < down and half.get((2 * x, 2 * z), (0, 'out'))[1] in ('ice', 'thin_ice')
    wide = made_ice.FROST
    for z in range(down):
        for x in range(across):
            if not iced(x, z):
                continue
            up = round(half[2 * x, 2 * z][0] + 0.004, 4)
            for (dx, dz), (x0, z0, x1, z1) in (((0, -1), (x, z, x + 1, z + wide)), ((0, 1), (x, z + 1 - wide, x + 1, z + 1)),
                                               ((-1, 0), (x, z, x + wide, z + 1)), ((1, 0), (x + 1 - wide, z, x + 1, z + 1))):
                if not iced(x + dx, z + dz):
                    add('frost', (x0, up, z0), (x0, up, z1), (x1, up, z1), (x1, up, z0))
    # the growth's ragged edge, thrown onto the floor cell beside it at its own height (BUG-5e1a7c4b)
    grown = lambda x, z: 0 <= x < across and 0 <= z < down and half.get((2 * x, 2 * z), (0, 'out'))[1]
    for z in range(down):
        for x in range(across):
            if grown(x, z) != 'growth':
                continue
            high = half[2 * x, 2 * z][0]
            up = round(high + 0.005, 4)
            for (dx, dz), (x0, z0, x1, z1) in (((0, -1), (x, z - made_ice.GROWTH, x + 1, z)), ((0, 1), (x, z + 1, x + 1, z + 1 + made_ice.GROWTH)),
                                               ((-1, 0), (x - made_ice.GROWTH, z, x, z + 1)), ((1, 0), (x + 1, z, x + 1 + made_ice.GROWTH, z + 1))):
                if grown(x + dx, z + dz) == 'cave' and half[2 * (x + dx), 2 * (z + dz)][0] == high:
                    add('growth_edge', (x0, up, z0), (x0, up, z1), (x1, up, z1), (x1, up, z0))

    none = (0.0, 'out')
    # the higher ground runs in under the rock, and its step with it
    lapped = {}
    turned_ = {(( k[0] - 1) // 2, (k[1] - 1) // 2) for k in outer if k in mixed}
    if capped_:
        for q in sorted(half):
            if half[q][1] != 'lid':
                continue
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                g = q[0] + dx, q[1] + dz
                if g not in half or half[g][1] not in GROUNDS | {'lid'} or half[g][0] > half[q][0] - EDGE:
                    continue
                v = (q[0] + (dx > 0), q[1] + (dz > 0))
                w = (v[0] + (dz != 0), v[1] + (dx != 0))
                touched = [k for k in (v, w) if k in stands or k in stood_low]
                if any(high_of(q, k) < high_of(g, k) - EDGE for k in touched):
                    lapped[q, g] = (v, w)
    def flat(role, *ps):
        if role in ('ice', 'thin_ice', 'growth', 'growth_edge'):      # they end on their own cells: what runs in is plain floor
            role = added_cells.PLAIN.get(zone.get('kind'), 'ground')
        p, q_, r = ps[:3]
        if (q_[2] - p[2]) * (r[0] - p[0]) - (q_[0] - p[0]) * (r[2] - p[2]) < 0:
            ps = ps[::-1]
        add(role, *(ps if len(ps) == 4 else ps + ps[-1:]))
    def coursed_(one, two, toward):      # a side between two upward lines, looking `toward` (x, z)
        d = two[0][0] - one[0][0], two[0][2] - one[0][2]
        if -d[1] * toward[0] + d[0] * toward[1] < 0:
            one, two = two, one
        out.setdefault('course_cave', []).append((one, two))
    def risers(p, d, lo, hi, toward):
        if hi - lo > EDGE:
            coursed_([(p[0], lo, p[1]), (p[0], hi, p[1])], [(d[0], lo, d[1]), (d[0], hi, d[1])], toward)
    P = lambda t: (t[0] / 2, t[1] / 2)
    up_ = lambda t, y: (t[0] / 2, y, t[1] / 2)
    def run_on(g, v, w, inn, far):      # ground half cell `g`'s piece carried on `far` half cells over the line v w, the way `inn`
        yv, yw = high_of(g, v), high_of(g, w)
        v2, w2 = ((k[0] + far * inn[0], k[1] + far * inn[1]) for k in (v, w))
        if half[g][1] == 'lid' and abs(yv - yw) > EDGE:
            (lo, l2, yl), (hi, h2, yh) = sorted(((v, v2, yv), (w, w2, yw)), key=lambda t: t[2])
            coursed_([up_(lo, yl), up_(hi, yh)], [up_(l2, yl), up_(h2, yh)], (lo[0] - hi[0], lo[1] - hi[1]))
        else:
            flat(half[g][1], up_(v, yv), up_(w, yw), up_(w2, yw), up_(v2, yv))
    for (q, g), (v, w) in lapped.items():
        if (q[0] // 2, q[1] // 2) in turned_:
            continue
        inn = (q[0] - g[0], q[1] - g[1])
        run_on(g, v, w, inn, 1)
        for p, o in ((v, w), (w, v)):      # the end the step stands at
            e = (p[0] - o[0], p[1] - o[1])
            g2, q2 = (g[0] + e[0], g[1] + e[1]), (q[0] + e[0], q[1] + e[1])
            if half.get(q2, (0, ''))[1] == 'lid' and g2 in half and half[g2][0] < half[q2][0] - EDGE:
                risers(P(p), (P(p)[0] + inn[0] / 2, P(p)[1] + inn[1] / 2), high_of(g2, p), high_of(g, p), e)
    climbed, climbs = set(), flights(zone)
    for k, ((a, b), ring_a, ring_b) in mixed.items():
        if k not in outer:
            continue
        V, M, C_ = (k[0] - a, k[1] - b), k, (k[0] + a, k[1] + b)
        tier = any(half[g][1] == 'lid' for g in ring_a[:2] + ring_b[:2])
        for ring_o, along_, inn in ((ring_a, (0, b), (a, 0)), (ring_b, (a, 0), (0, b))):
            n1, n2 = (V[0] + along_[0], V[1] + along_[1]), (V[0] + 2 * along_[0], V[1] + 2 * along_[1])
            g0, g1 = ring_o[:2]
            if tier:
                run_on(g0, V, n1, inn, 2)
                run_on(g1, n1, n2, inn, 2)
            else:
                y = [high_of(g0, V), high_of(g0, n1), high_of(g1, n1), high_of(g1, n2)]
                climb = any((g[0] // 2, g[1] // 2) in climbs for g in (g0, g1)) and V in stands and all(abs(half[g][0] - stands[V][0]) < EDGE for g in (ring_b if ring_o is ring_a else ring_a)[:2])
                if climb:      # a flight keeps its own straight side: the lower floor lies between it and the turned rock
                    climbed.add(k)
                    lo = stands[V][0]
                    for p_, o_, yp, yo in ((V, n1, y[0], y[1]), (n1, n2, y[2], y[3])):
                        coursed_([up_(p_, lo), up_(p_, yp)], [up_(o_, lo), up_(o_, yo)], inn)
                    e = P(n2), (P(n2)[0] + inn[0] / 2, P(n2)[1] + inn[1] / 2)
                    risers(*e, lo, y[3], (-along_[0], -along_[1]))
                    y = [lo] * 4
                flat(half[g0][1], up_(V, y[0]), up_(n1, y[1]), up_(M, y[1]))
                flat(half[g1][1], up_(n1, y[2]), up_(n2, y[3]), up_(C_, y[3]), up_(M, y[2]))
            for n_, g_, h__ in ((n1, g0, g1), (n2, g1, ring_o[2])):
                if half[h__][1] != 'lid' and half[g_][1] != 'lid':
                    y_, z_ = high_of(g_, n_), high_of(h__, n_)
                    e = along_ if y_ > z_ else (-along_[0], -along_[1])
                    risers(P(n_), (P(n_)[0] + inn[0] / 2, P(n_)[1] + inn[1] / 2), min(y_, z_), max(y_, z_), e)
        for n, (t0, t1) in enumerate(() if tier or k in climbed else ((V, M), (M, C_))):
            ga, gb = ring_a[n], ring_b[n]
            ha = [high_of(ga, (V[0], V[1] + b * (n + e))) for e in (0, 1)]
            hb = [high_of(gb, (V[0] + a * (n + e), V[1])) for e in (0, 1)]
            if max(abs(p - q) for p, q in zip(ha, hb)) > EDGE:      # each end at its own two heights
                one, two = ([(P(t)[0], min(p, q), P(t)[1]), (P(t)[0], max(p, q), P(t)[1])] for t, p, q in zip((t0, t1), ha, hb))
                coursed_(one, two, (a, -b) if sum(ha) > sum(hb) else (-a, b))

    def strip(role, coursed, left, right, ground, own=False):
        """The face between two lines that run upward: into the courses, or as triangles. A course that climbs nothing is none: nothing where
        both lines are a point, else it lies level and wears `ground`."""
        if coursed and left[-1][1] - left[0][1] < EDGE and right[-1][1] - right[0][1] < EDGE:
            if left[0] == left[-1] and right[0] == right[-1]:
                return
            coursed, role = False, ground
        if coursed:
            bare = ground in ('path', 'sand') or (ground == 'rock' and low[1] == 'bed')
            side = OwnRock((left, right)) if own else (OverWater if low[1] == 'bed' else DirtTop)((left, right)) if bare else (left, right)
            out.setdefault(role, []).append(side)
        elif len(left) == 2 and len(right) == 2:
            quad = [left[0], right[0], right[1], left[1]]
            if right[0] == right[1]:      # it comes to a point at its far end: start at the near one, so that it says which way it looks
                quad = quad[3:] + quad[:3]
            add(role, *quad)
        else:
            m = n = 0
            while m < len(left) - 1 or n < len(right) - 1:
                if n == len(right) - 1 or (m < len(left) - 1 and left[m + 1][1] <= right[n + 1][1]):
                    add(role, left[m], right[n], left[m + 1], left[m + 1])
                    m += 1
                else:
                    add(role, left[m], right[n], right[n + 1], right[n + 1])
                    n += 1

    def named(low, high):
        """(the role a side between these two wears, its cliff row's name or None)."""
        role = 'waterfall' if high[1] == 'waterfall' else 'pit' if low[1] == 'pit' else 'shore' if low[1] == 'bed' else 'wall'
        name = row and zone.get('kind') in ('town', 'route') and role in ('wall', 'shore') and low[1] != 'out' and row(high[1])
        return role, name or None

    pairs = {(q, (q[0] + 1, q[1])) for q in half} | {(q, (q[0], q[1] + 1)) for q in half} | {((q[0] - 1, q[1]), q) for q in half} | {((q[0], q[1] - 1), q) for q in half}
    for a, b in sorted(pairs, key=lambda p: (p[0][1], p[0][0], p[1])):
        first, second = half.get(a, none), half.get(b, none)
        if (first[1] == 'out' and second[0] < 0) or (second[1] == 'out' and first[0] < 0):      # a bed at the edge stays open
            continue
        if (a, b) in lapped or (b, a) in lapped:
            continue
        # the lattice edge between them, from `v` to `w`, as `a`'s flat runs it from `w` to `v`
        v, w = ((a[0] + 1, a[1]), (a[0] + 1, a[1] + 1)) if a[0] != b[0] else ((a[0] + 1, a[1] + 1), (a[0], a[1] + 1))
        rising = high_of(a, v) + high_of(a, w) < high_of(b, v) + high_of(b, w)
        at_v, at_w = line(a, b, v), line(a, b, w)
        left, right = (at_v, at_w) if rising else (at_w[::-1], at_v[::-1])
        (low, high), qh = ((first, second), b) if rising else ((second, first), a)
        role, name = named(low, high)
        # the face over a cell FireRed draws its cliff in is the cliff's brown, whatever grows above (five_isle_meadow (17, 22))
        walls = zone.get('walls') or ()
        cliff = lambda q: q in half and 0 <= q[1] // 2 < len(walls) and 0 <= q[0] // 2 < len(walls[q[1] // 2]) and walls[q[1] // 2][q[0] // 2] == 'r'
        if name and cliff(a if rising else b) and not cliff(qh):
            name = row('rock') or name
        course, bank = (('bare', name) if name == 'sand' else (name, name)) if name else (None, None)      # Let's Go has no sand cliff
        bank = name and pooled.get((qh, a if rising else b), bank)      # a pool's one row dresses its water walls alone
        face = ('course_' + course, True) if name else (role, False)
        # in a cave whose rock wears its course every upright side is a side of it: on the plain rule the wall's stone stood twice as
        # wide, upside down and unshaded on a ledge (BUG-5e1a7c44); not the skirt past the grid's rim
        if capped and role == 'wall' and (low[1] != 'out' or inside(a if rising else b)):
            face = ('course_cave', True)
        own = low[1] in ('rock', 'lid')
        if len(left) == len(right) == 4:      # a low shore: the bank, the level strip at the land's height, the cliff
            strip(*(('bank_' + bank, True) if name else (role, False)), left[:2], right[:2], high[1])
            strip(high[1], False, left[1:3], right[1:3], high[1])
            strip(*face, left[2:], right[2:], high[1], own)
        elif len(left) == len(right) == 6:      # a pier's deck: wood from the deck to the bed
            for n in range(5):
                strip('pier' if n < 4 else high[1], False, left[n:n + 2], right[n:n + 2], 'pier')      # the last: the deck's own strip
        else:
            strip(*face, left, right, high[1], own)

    # the caps: what the four lines round one corner point leave open
    for vi, vj in sorted({(q[0] + dx, q[1] + dz) for q in half for dx in (0, 1) for dz in (0, 1)}, key=lambda v: (v[1], v[0])):
        v = (vi, vj)
        nw, sw, se, ne = (vi - 1, vj - 1), (vi - 1, vj), (vi, vj), (vi, vj - 1)
        here = [half[q] for q in (nw, sw, se, ne) if q in half]
        if len(here) < 4 and min(k[0] for k in here) < 0:
            continue
        ring_ = line(nw, sw, v) + line(sw, se, v) + line(se, ne, v) + line(ne, nw, v)
        ring_ = [p for n, p in enumerate(ring_) if p != ring_[n - 1]] or ring_[:1]
        n = 0
        while len(ring_) > 2 and n < len(ring_):
            if ring_[n - 1] == ring_[(n + 1) % len(ring_)]:      # a point whose two neighbours are one: there and back
                for k in sorted({n, (n + 1) % len(ring_)}, reverse=True):
                    del ring_[k]
                n = 0
            else:
                n += 1
        if len(ring_) < 3:
            continue
        least = min(range(len(ring_)), key=lambda k: ring_[k][1])
        ring_ = ring_[least:] + ring_[:least]
        level_ = max(p[1] for p in ring_) - ring_[0][1] < EDGE
        round_ = [q for q in (nw, sw, se, ne) if q in half]
        top_q = max(round_, key=lambda q: high_of(q, v))
        low_q = min((nw, sw, se, ne), key=lambda q: high_of(q, v))
        role, name = named(half.get(low_q, none), half[top_q])
        for c, d in zip(ring_[1:], ring_[2:]):
            if level_:
                add(next((half[q][1] for q in round_ if abs(high_of(q, v) - ring_[0][1]) < EDGE), half[top_q][1]), ring_[0], c, d, d)
            elif name:      # a cap of the cliff (design 12-28, tall corners): no piece of no area; both lines end in the higher top, so
                # that its rows lie level as a side's do (by each line's own share they ran slanted from 1 cell to 4: thin brown boards)
                u, v = [c[i] - ring_[0][i] for i in range(3)], [d[i] - ring_[0][i] for i in range(3)]
                if sum((u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2]) ** 2 for i in range(3)) < 1e-12:
                    continue
                left = [ring_[0], d] if d[1] >= c[1] - EDGE else [ring_[0], d, c]
                right = [ring_[0], c] if c[1] >= d[1] - EDGE else [ring_[0], c, d]
                out.setdefault('course_' + ('bare' if name == 'sand' else name), []).append((left, right))
            else:
                add(role, ring_[0], c, d, d)
    for (x, z), (low, high) in sorted(pits.items()):      # the pit: its bottom and four faces up to the floor, under the walls' feet
        x1, z1 = x + 1, z + 0.5
        add('pit', (x, low, z), (x, low, z1), (x1, low, z1), (x1, low, z))
        add('pit', (x, low, z), (x1, low, z), (x1, high, z), (x, high, z))
        add('pit', (x1, low, z1), (x, low, z1), (x, high, z1), (x1, high, z1))
        add('pit', (x, low, z1), (x, low, z), (x, high, z), (x, high, z1))
        add('pit', (x1, low, z), (x1, low, z1), (x1, high, z1), (x1, high, z))
    shored = floor_turns(zone, half)
    for x, z, a, b in shored if in_water is not None else ():
        in_water[x, z, a, b] = (a, b)      # (made_water.py: the sheet and the foam run round it)
    kept = {(x + i, z + k) for x, z in flights(zone) for i in (-1, 0, 1) for k in (-1, 0, 1)} | {(n[0], n[1]) for n in zone.get('notches', ())}
    return one_way(square_turns(shore_round(arcs(thin_arcs(out, thin_walls()), inner, outer), shored, half), kept))


def square_turns(shapes, kept):
    """`shapes` with every inner turn rule R skipped run round (D-2364, BUG-5e1a7c83): two flat pieces of a cave wall from one foot point
    whose crests meet square (two rock tops touching at a corner, where a turn reads as none or as two) become three, their crest on a
    quarter round about that foot point from one straight wall to the other, and the top reaches out to it. The foot, and so the floor, stays.
    `kept`: the cells whose turns stay square (beside a flight, a way out's gap)."""
    sides = shapes.get('course_cave', [])
    hip = lambda line: tuple((round(p[0], 3), round(p[1], 3), round(p[2], 3)) for p in line)
    from_ = {}      # the hip a triangle side starts at: the side's number
    for n, (a, b) in enumerate(sides):
        if len(a) == 2 and len(b) == 2 and hip(a)[0] == hip(b)[0]:
            from_[hip(a)] = n
    swapped, tops, wedges = {}, [], []
    for n, (a, b) in enumerate(sides):
        m = from_.get(hip(b)) if len(a) == 2 and len(b) == 2 and hip(a)[0] == hip(b)[0] else None
        if m is None or m == n or n in swapped or m in swapped:
            continue
        foot, first, corner, last = a[0], a[1], b[1], sides[m][1][1]
        ways_ = [(p[0] - foot[0], p[2] - foot[2]) for p in (first, last)]
        if (any(min(abs(x), abs(z)) > 0.02 or math.hypot(x, z) < 0.2 for x, z in ways_)
                or abs(ways_[0][0] * ways_[1][0] + ways_[0][1] * ways_[1][1]) > 0.02
                or math.hypot(first[0] + last[0] - foot[0] - corner[0], first[2] + last[2] - foot[2] - corner[2]) > 0.02
                or max(p[1] for p in (first, corner, last)) - min(p[1] for p in (first, corner, last)) > 0.02
                or corner[1] - foot[1] < 0.5
                or (int(math.floor((foot[0] + corner[0]) / 2)), int(math.floor((foot[2] + corner[2]) / 2))) in kept):
            continue
        round_ = [first]
        for t in (math.pi / 6, math.pi / 3):
            round_.append((round(foot[0] + ways_[0][0] * math.cos(t) + ways_[1][0] * math.sin(t), 4), corner[1],
                           round(foot[2] + ways_[0][1] * math.cos(t) + ways_[1][1] * math.sin(t), 4)))
        round_.append(last)
        # ground that stands over the foot beyond either straight wall's end: the wedge between it and the fan's edge is closed
        for end, other in ((first, ways_[1]), (last, ways_[0])):
            x, z = (foot[0] + end[0]) / 2 - 0.1 * other[0], (foot[2] + end[2]) / 2 - 0.1 * other[1]
            high = max((piece[0][1] for role, pieces in shapes.items() if not role.startswith(COURSED) for piece in pieces
                        if max(p[1] for p in piece) - min(p[1] for p in piece) < 1e-6 and foot[1] + 0.05 < piece[0][1] < corner[1] - 0.05
                        and min(p[0] for p in piece) - 1e-6 <= x <= max(p[0] for p in piece) + 1e-6
                        and min(p[2] for p in piece) - 1e-6 <= z <= max(p[2] for p in piece) + 1e-6), default=None)
            if high is not None:
                part = (high - foot[1]) / (end[1] - foot[1])
                at = (round(foot[0] + (end[0] - foot[0]) * part, 4), high, round(foot[2] + (end[2] - foot[2]) * part, 4))
                up = (foot[0], high, foot[2])
                # (a side of the course like any other, its face toward the fan's low ground: `other` points there)
                faces_ = (up[1] - foot[1]) * (at[2] - foot[2]) * other[0] - (up[1] - foot[1]) * (at[0] - foot[0]) * other[1]
                wedges.append(([foot, at], [foot, up]) if faces_ > 0 else ([foot, up], [foot, at]))
        swapped[n] = [([foot, p], [foot, q]) for p, q in zip(round_, round_[1:])]
        swapped[m] = []
        for p, q in zip(round_, round_[1:]):
            if (p[2] - corner[2]) * (q[0] - corner[0]) - (p[0] - corner[0]) * (q[2] - corner[2]) < 0:
                p, q = q, p
            tops.append((corner, p, q, q))
    if not swapped:
        return shapes
    return dict(shapes, course_cave=[new for n, side in enumerate(sides) for new in swapped.get(n, [side])] + wedges,
                lid=shapes.get('lid', []) + tops)


class Turned(tuple):
    """A banded side (left line, right line) of a cave wall's round turn. `us`: its picture's place along the wall at (the left line's
    foot, its crest), (the right line's foot, its crest): cave_along() reads it, straight between the two on each line."""
    us = ((0.0, 0.0), (0.0, 0.0))
    round = 0.0      # one_way(): the length of its wall where the wall closes on itself, else 0
    stretch = 1.0      # stretch(): what its places are multiplied by

    def worn(self, us):
        self.us = us
        return self


CHORDS = 4      # how many chords a cave wall's quarter turn runs (Let's Go's inner crest: four or five)


def thin_arcs(shapes, turns_):
    """`shapes` with the ends and bends of walls one cell wide run round (rule R, design 2.4; `turns_`: faces()'s thin_walls()).
    An end: half a round cone about the cell's middle, its foot's radius 0.5 and its top's CAP, 2 x CHORDS chords, over the half of the
    cell away from the wall. A bend: about the cell's inner corner, the outer foot 1.0, the top's edges 0.5 + CAP and 0.5 - CAP, the inner
    foot the corner itself. The ground is laid up to the outer foot's arc."""
    if not turns_:
        return shapes
    boxes, new = [], {}
    def add(role, piece):
        new.setdefault(role, []).append(piece)
    def up(piece):
        p, q, r = piece[:3]
        if (q[2] - p[2]) * (r[0] - p[0]) - (q[0] - p[0]) * (r[2] - p[2]) > 0:
            return piece
        return (piece[0], piece[2], piece[1], piece[1]) if piece[2] == piece[3] else (piece[0], piece[3], piece[2], piece[1])
    tri = lambda p, q, r: up((p, q, r, r))
    for (x, z), a, b, ground, high, low, bend in turns_:
        # the way at angle t: north, west, south, east as t grows (a side's left is the earlier one, seen from outside the arc)
        way = lambda n: (-math.sin(n * math.pi / 2 / CHORDS), -math.cos(n * math.pi / 2 / CHORDS))
        def arc(centre, first, count, r, h):
            return [(round(centre[0] + r * way(first + n)[0], 4), h, round(centre[1] + r * way(first + n)[1], 4)) for n in range(count + 1)]
        value = lambda p: p[0] - p[2]      # what cave_along gives a straight wall's line that stands at the crest point p
        if not bend:
            centre = (x + 0.5, z + 0.5)
            out_ = (-a, -b)      # the way the end points
            middle = next(n for n in range(0, 4 * CHORDS, CHORDS) if all(abs(way(n)[k] - out_[k]) < EDGE for k in (0, 1)))
            first, count = middle - CHORDS, 2 * CHORDS
            foot, crest = arc(centre, first, count, 0.5, low), arc(centre, first, count, CAP, high)
            boxes.append((x + (0.5 if a < 0 else 0), z + (0.5 if b < 0 else 0), x + (0.5 if a > 0 else 1), z + (0.5 if b > 0 else 1)))
            # the two faces read 2 x CAP apart at the end: the picture runs out from the one for 3 chords, 0.11 a chord, and back to the
            # other over the rest, so no face is pressed or drawn out 2 to 1 against the straight wall (its foot's chord 0.2, its top's 0.08)
            start, end = value(crest[0]), value(crest[-1])
            turn, step, sign = count // 2 - 1, 0.11, 1 if start >= end else -1
            back = (turn * step + abs(start - end)) / (count - turn)
            us = [start + sign * step * n if n <= turn else end + sign * back * (count - n) for n in range(count + 1)]
        else:
            centre = (x + (1 if a > 0 else 0), z + (1 if b > 0 else 0))      # the cell's inner corner
            diagonal = (-a, -b)
            first = next(n for n in range(0, 4 * CHORDS, CHORDS) if all(abs(way(n)[k] + way(n + CHORDS)[k] - diagonal[k]) < EDGE for k in (0, 1)))
            count = CHORDS
            foot, crest = arc(centre, first, count, 1.0, low), arc(centre, first, count, 0.5 + CAP, high)
            boxes.append((x, z, x + 1, z + 1))
            run = lambda ring_: (value(ring_[0]), value(ring_[-1]))
            def spread(ring_):
                start, end = run(ring_)
                if abs(end - start) > EDGE:
                    return [start + (end - start) * n / CHORDS for n in range(CHORDS + 1)]
                return [start + min(n, CHORDS - n) / CHORDS for n in range(CHORDS + 1)]
            us = spread(crest)
            inside = arc(centre, first, count, 0.5 - CAP, high)
            inner_us = spread(inside)
            point = (centre[0], low, centre[1])
            for n in range(CHORDS):      # the inner face comes to the corner; seen from inside the arc, its left is the later way
                left, right = n + 1, n
                chord = (inner_us[left] + inner_us[right]) / 2
                add('course_cave', Turned(([point, inside[left]], [point, inside[right]])).worn(((chord, inner_us[left]), (chord, inner_us[right]))))
                add('lid', up((inside[n], crest[n], crest[n + 1], inside[n + 1])))
        for n in range(count):
            add('course_cave', Turned(([foot[n], crest[n]], [foot[n + 1], crest[n + 1]])).worn(((us[n], us[n]), (us[n + 1], us[n + 1]))))
            if not bend:
                add('lid', tri((centre[0], high, centre[1]), crest[n], crest[n + 1]))
        for start in range(0, count, CHORDS):      # the ground between each old corner and its quarter of the foot's arc
            d = (way(first + start)[0] + way(first + start + CHORDS)[0], way(first + start)[1] + way(first + start + CHORDS)[1])
            size = 1.0 if bend else 0.5
            corner = (round(centre[0] + size * d[0], 4), low, round(centre[1] + size * d[1], 4))
            for n in range(start, start + CHORDS):
                add(ground, tri(corner, foot[n], foot[n + 1]))

    def gone(points):      # a piece of the old end or bend: all of it in the box, its middle inside
        middle = [sum(p[k] for p in set(points)) / len(set(points)) for k in (0, 2)]
        return any(all(x0 - EDGE <= p[0] <= x1 + EDGE and z0 - EDGE <= p[2] <= z1 + EDGE for p in points)
                   and x0 - EDGE < middle[0] < x1 + EDGE and z0 - EDGE < middle[1] < z1 + EDGE and any(p[1] > 0 for p in points)
                   for x0, z0, x1, z1 in boxes)
    out = {}
    for role, pieces in shapes.items():
        out[role] = [it for it in pieces if not gone([p for line in it for p in line] if role.startswith(COURSED) else list(it))]
    for role, pieces in new.items():
        out.setdefault(role, []).extend(pieces)
    return out


def arcs(shapes, inner, outer):
    """`shapes` (faces()'s) with a cave wall's turns run round arcs (rule R), every arc of CHORDS chords.
    `outer`: {the crest's corner point: ((a, b) toward its cell's inner corner, the foot's height, the crest's, the ground's role)}: the
    corner cell's own pieces (the hip, the slope either side of it, its level quarter) give way to a quarter of a round cone: the foot
    runs a circle of two LEAN (a whole cell) about the cell's inner corner, the crest one of LEAN about the same point; the ground
    between the old corner and the foot's arc is laid in the ground's role, the top inside the crest's arc as top. The walked cells
    keep their corners.
    `inner`: {the crest's corner point, moved TURN by faces(): ((a, b) toward the foot's corner, the crest's height, the foot's)}: the
    crest runs a circle of LEAN about the foot's corner, which stays where it is; the valley's two sides become CHORDS."""
    key = lambda p: (round(p[0], 3), round(p[1], 3), round(p[2], 3))
    steps = [n * math.pi / 2 / CHORDS for n in range(CHORDS + 1)]

    def ring(centre, first, last, r, h):      # the points of the arc about `centre` from the way `first` to the way `last` (unit, at right angles)
        return [(round(centre[0] + r * (math.cos(t) * first[0] + math.sin(t) * last[0]), 4), h,
                 round(centre[1] + r * (math.cos(t) * first[1] + math.sin(t) * last[1]), 4)) for t in steps]

    def along(crest):      # the picture's place at each point of a crest's arc: straight from the wall before it to the wall after it
        first, last = crest[0][0] - crest[0][2], crest[-1][0] - crest[-1][2]      # (what cave_along gives a straight wall's line there)
        if abs(last - first) > EDGE:
            return [first + (last - first) * n / CHORDS for n in range(CHORDS + 1)]
        return [first + min(n, CHORDS - n) / CHORDS for n in range(CHORDS + 1)]      # the same at both ends: out and back, as a hip's does

    gone, new = set(), {}
    sides = shapes.get('course_cave', [])
    index = {}
    for n, side in enumerate(sides):
        if len(side[0]) == 2 and len(side[1]) == 2:
            index.setdefault((frozenset((key(side[0][0]), key(side[1][0]))), frozenset((key(side[0][-1]), key(side[1][-1])))), []).append(n)
    tops = {}
    for n, piece in enumerate(shapes.get('lid', ())):
        tops.setdefault(frozenset(key(p) for p in piece), []).append(n)
    lids_gone = set()
    for (wi, wj), ((a, b), low, high, ground, *ends) in sorted(outer.items()):
        low0, low4 = ends[0] if ends else (low, low)      # the foot's two ends: one of them under the floor, on the next turn's foot
        at = lambda i, j, h: (i / 2, h, j / 2)
        w, c, v = at(wi, wj, high), at(wi + a, wj + b, high), at(wi - a, wj - b, low)
        n1, f0, n2, f4 = at(wi, wj - b, low), at(wi + a, wj - b, low0), at(wi - a, wj, low), at(wi - a, wj + b, low4)
        c0, c4 = at(wi + a, wj, high), at(wi, wj + b, high)
        want = [(frozenset((key(n1), key(v))), frozenset((key(w),))), (frozenset((key(v), key(n2))), frozenset((key(w),))),
                (frozenset((key(n1), key(f0))), frozenset((key(w), key(c0)))), (frozenset((key(n2), key(f4))), frozenset((key(w), key(c4))))]
        found = [index.get(k, []) for k in want]
        lid = tops.get(frozenset((key(w), key(c0), key(c), key(c4))), [])
        if any(len(f) != 1 for f in found) or len(lid) != 1 or any(f[0] in gone for f in found) or type(sides[found[2][0]]) is not tuple:
            continue      # (22 corners in 6 caves, 12-31: rock on uneven levels; they stay square)
        gone.update(f[0] for f in found)
        lids_gone.add(lid[0])
        centre, first, last = (c[0], c[2]), (0.0, -float(b)), (-float(a), 0.0)
        foot, crest = ring(centre, first, last, 2 * LEAN, low), ring(centre, first, last, LEAN, high)
        foot = [(x, round(low0 + (low4 - low0) * n / CHORDS, 4), z) for n, (x, _, z) in enumerate(foot)]
        us = along(crest)
        forward = key(sides[found[2][0]][0][0]) == key(f0)      # the slope beside the hip runs from the arc's first line on
        made = []
        for n in range(CHORDS):
            m, k = (n, n + 1) if forward else (n + 1, n)
            made.append(Turned(([foot[m], crest[m]], [foot[k], crest[k]])).worn(((us[m], us[m]), (us[k], us[k]))))
        new[found[2][0]] = made if forward else made[::-1]
        up = lambda t: t if (t[1][2] - t[0][2]) * (t[2][0] - t[0][0]) - (t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) > 0 else (t[0], t[2], t[1])
        for role, apex, arc in ((ground, v, foot), ('lid', c, crest)):
            if role is None:
                continue
            for p, q in zip(arc, arc[1:]):
                t = up((apex, p, q))
                shapes.setdefault(role, []).append((t[0], t[1], t[2], t[2]))
    if gone:
        kept = []
        for n, side in enumerate(sides):
            kept += new.get(n, []) if n in gone else [side]
        shapes = dict(shapes, course_cave=kept, lid=[p for n, p in enumerate(shapes['lid']) if n not in lids_gone])
    mid, fans = {}, {}
    for (vi, vj), ((a, b), h, low) in inner.items():
        corner = ((vi + a) / 2, (vj + b) / 2)
        crest = ring(corner, (0.0, -float(b)), (-float(a), 0.0), LEAN, h)      # from the point on the corner's north-south line to the one on its west-east line
        us = along(crest)
        for n in range(CHORDS):
            fans[key((corner[0], low, corner[1])), frozenset((key(crest[n]), key(crest[n + 1])))] = (us[n], us[n + 1])
        for n in range(0, CHORDS, 2):      # faces() gave the arc its two ends and its middle: the points between go into every piece on a chord
            mid[frozenset((key(crest[n]), key(crest[n + 2])))] = crest[n + 1]
    if not mid:
        return shapes
    at = lambda p, q: mid.get(frozenset((key(p), key(q)))) if key(p) != key(q) else None

    def ears(ring_):      # triangles of a level ring that turns one way, a point of it perhaps turned in
        ring_ = list(ring_)
        area = sum(p[0] * q[2] - q[0] * p[2] for p, q in zip(ring_, ring_[1:] + ring_[:1]))
        turn = lambda p, q, r: ((q[0] - p[0]) * (r[2] - p[2]) - (q[2] - p[2]) * (r[0] - p[0])) * (1 if area > 0 else -1)
        inside = lambda p, t: all(turn(t[k], t[(k + 1) % 3], p) > EDGE for k in range(3))
        out = []
        while len(ring_) > 3:
            for k in range(len(ring_)):
                t = ring_[k - 1], ring_[k], ring_[(k + 1) % len(ring_)]
                if turn(*t) > EDGE and not any(inside(p, t) for p in ring_ if p not in t):
                    out.append(t)
                    del ring_[k]
                    break
            else:
                break
        return out + [tuple(ring_)]

    def fan(side):      # a valley's piece on its chord: the picture runs along the crest, and the foot's corner reads the chord's middle
        us = fans.get((key(side[0][0]), frozenset((key(side[0][-1]), key(side[1][-1]))))) if key(side[0][0]) == key(side[1][0]) else None
        if us is None or type(side) is not tuple:
            return side
        left, right = us if (key(side[0][-1]), key(side[1][-1])) in fan_order else us[::-1]
        return Turned(side).worn((((left + right) / 2, left), ((left + right) / 2, right)))
    fan_order = set()
    for (vi, vj), ((a, b), h, low) in inner.items():
        crest = ring(((vi + a) / 2, (vj + b) / 2), (0.0, -float(b)), (-float(a), 0.0), LEAN, h)
        fan_order |= {(key(p), key(q)) for p, q in zip(crest, crest[1:])}
    out = {}
    for role, pieces in shapes.items():
        made = out.setdefault(role, [])
        for piece in pieces:
            if role.startswith(COURSED):
                left, right = piece
                kind = type(piece) if type(piece) is not tuple else (lambda side: side)
                low, crest = at(left[0], right[0]), at(left[-1], right[-1])
                if (low is None and crest is None) or len(left) != 2 or len(right) != 2 or isinstance(piece, Turned):
                    made.append(piece)
                    continue
                if low is not None and crest is not None:
                    line = [low, crest]
                elif low is not None:      # the crest a point, or an edge that stays whole: the new line runs to its left end
                    line = [low, left[-1]]
                else:
                    line = [left[0], crest]
                made += [fan(kind((list(left), line))), fan(kind((line, list(right))))]
                continue
            ring_ = [p for n, p in enumerate(piece) if p != piece[n - 1]]
            bent = []
            for n, p in enumerate(ring_):
                bent.append(p)
                m = at(p, ring_[(n + 1) % len(ring_)])
                if m is not None:
                    bent.append(m)
            if len(bent) == len(ring_) or len({p[1] for p in ring_}) != 1:
                made.append(piece)
                continue
            made += [(t[0], t[1], t[2], t[2]) for t in ears(bent)]
    return out


def cut_wall(profile, high):
    """A wall's profile cut to `high` cells from its top down, at its own measure: the top row keeps its values, the foot's are the donor's at
    `high` under its top (straight between its rows), and what would lie under that is cut off. Pressed to the height instead, a sand
    wall's fade into rock lay over the little that showed."""
    low = 1 - high / profile['high']      # the share of the donor's height where the cut foot lies
    rows = profile['rows']
    for a, b in zip(rows, rows[1:]):
        if a['up'] - EDGE <= low <= b['up'] + EDGE:
            t = (low - a['up']) / (b['up'] - a['up'])
            mix = lambda m, n: m + (n - m) * t
            foot = dict(a, up=0.0, back=mix(a['back'], b['back']), up_value=mix(a['up_value'], b['up_value']),
                        fringe=a['fringe'] and b['fringe'] and (a['fringe'][0], mix(a['fringe'][1], b['fringe'][1])),
                        colour=tuple(int(round(mix(m, n))) for m, n in zip(a['colour'], b['colour'])))
            break
    above = [dict(r, up=round((r['up'] - low) / (1 - low), 6)) for r in rows if r['up'] > low + EDGE]
    return dict(profile, high=high, rows=[foot] + above)


def on_its_foot(profile):
    """A cut profile whose foot stands on its side's own line. The cut is made where the donor's row lies back from the line, and drawn
    back by that the rock's foot stood behind the floor's edge with nothing between the two (BUG-5e1a7c44): the lean that is left is
    counted from the cut foot, up to the crest's own."""
    rows = profile['rows']
    foot, full = rows[0]['back'], rows[-1]['back']
    if abs(full - foot) < 0.05:
        return profile
    return dict(profile, rows=[dict(r, back=(r['back'] - foot) * full / (full - foot)) for r in rows])


def line_at(line, y):
    """(x, z) of an upward line at the height `y`."""
    for a, b in zip(line, line[1:]):
        if a[1] - EDGE <= y <= b[1] + EDGE:
            t = (y - a[1]) / (b[1] - a[1]) if b[1] - a[1] > EDGE else 1.0
            return a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t
    return line[-1][0], line[-1][2]


def one_way(shapes):
    """`shapes` with the stone run one way round every wall (rule U, design/cave-water-turns-one-way-design-1231.md): each coursed side
    of a cave says its picture's place (`us`), which grows toward the right of one who looks at it from outside (from its crest
    toward its foot; an upright side: its left line is the first). Sides that share an upright line (the foot and the crest in plan)
    are one wall; a place is the length of the crests walked so far, the same at a line's foot and crest (a valley's fan: its foot the
    middle of its two). A wall that ends starts at 0; a round says its length (`round`), for stretch()."""
    if not shapes.get('course_cave'):
        return shapes
    # (a turn's side comes with places of its own, arcs() and thin_arcs(): their difference is the length it is worn by, so that a
    # tight arc's picture is neither pressed nor drawn out)
    given = [abs(side.us[1][1] - side.us[0][1]) if isinstance(side, Turned) else 0.0 for side in shapes['course_cave']]
    sides = [Turned(side) if type(side) is tuple else side for side in shapes['course_cave']]
    key = lambda line: (round(line[0][0], 3), round(line[0][2], 3), round(line[-1][0], 3), round(line[-1][2], 3))
    order, long_, facing = [], [], []
    for side in sides:
        out_ = [sum(line[0][k] - line[-1][k] for line in side) for k in (0, 2)]
        across = [(side[1][0][k] + side[1][-1][k]) - (side[0][0][k] + side[0][-1][k]) for k in (0, 2)]
        order.append((1, 0) if across[0] * out_[1] - across[1] * out_[0] < -1e-6 else (0, 1))
        span = lambda n: abs(side[0][n][0] - side[1][n][0]) + abs(side[0][n][2] - side[1][n][2])
        long_.append(given[len(long_)] or (span(-1) if span(-1) > EDGE else span(0)))
        size = math.hypot(*across) or 1.0
        facing.append((across[0] / size, across[1] / size))
    begins, ends = {}, {}
    for n, side in enumerate(sides):
        begins.setdefault(key(side[order[n][0]]), []).append(n)
        ends.setdefault(key(side[order[n][1]]), []).append(n)
    after, led = {}, set()
    for line, before in sorted(ends.items()):      # where three share a line: the one that looks the same way, else the taller
        pairs = sorted((-(facing[a][0] * facing[b][0] + facing[a][1] * facing[b][1]), -(sides[b][order[b][0]][-1][1] - sides[b][order[b][0]][0][1]), a, b)
                       for a in before for b in begins.get(line, ()) if a != b)
        for _, _, a, b in pairs:
            if a not in after and b not in led:
                after[a] = b
                led.add(b)
    done = set()
    for start in [n for n in range(len(sides)) if n not in led] + list(range(len(sides))):
        if start in done:
            continue
        wall, n = [], start
        while n is not None and n not in done:
            done.add(n)
            wall.append(n)
            n = after.get(n)
        closed, total = n == start, 0.0
        for n in wall:
            side, (first, second) = sides[n], order[n]
            us = [None, None]
            us[first], us[second] = (total, total), (total + long_[n],) * 2
            if tuple(side[0][0]) == tuple(side[1][0]):      # a fan about its foot's one point
                middle = total + long_[n] / 2
                us = [(middle, us[0][1]), (middle, us[1][1])]
            side.us = (us[0], us[1])
            total += long_[n]
        for n in wall:
            sides[n].round = total if closed else 0.0
    return dict(shapes, course_cave=sides)


def stretch(sides, rate):
    """Each round of `sides` fitted to a whole count of pictures at `rate` pictures a cell, one at least: no seam where it meets itself."""
    for side in sides:
        length = getattr(side, 'round', 0.0)
        side.stretch = max(1, int(length * rate + 0.5)) / (length * rate) if length else 1.0


def cave_along(side, line, p):
    """How far along a cave's wall the point `p` of the side's upright line `line` lies, for its picture: one_way()'s places at the
    line's foot and crest, straight between the two, fitted on a round by stretch()."""
    low, high = side.us[0 if line is side[0] else 1]
    rise = line[-1][1] - line[0][1]
    return (low + (high - low) * ((p[1] - line[0][1]) / rise if rise > EDGE else 1.0)) * getattr(side, 'stretch', 1.0)


def course_mesh(courses, wear):
    """The mesh of the banded sides {role: [(left line, right line)]}: the donor course's own sets by row. The first set is the ground's by
    place (a third of a cell), the second the rock's (along the side, the row's height), the third the fringe's (nothing on the bare
    rock), and each corner its row's colour. Normals are smooth over a role's sides, and none is stored flatter than a side (COURSE_UP)."""
    data, polys, count = bytearray(), {}, 0
    def stacked(role, left, right):
        high = max(left[-1][1] - left[0][1], right[-1][1] - right[0][1])
        if role == 'course_cave' and courses_wear[role].get('whole'):      # whole courses from the crest down, the lowest cut by the ground
            whole = courses_wear[role]['whole']
            n = int(high / whole['high'] + 1e-6)
            rest = high - n * whole['high']
            return ([on_its_foot(cut_wall(whole, round(rest, 4)))] if rest > (EDGE if not n else 0.05) else []) + [whole] * n or [whole]
        if role.startswith('bank'):
            wall = courses_wear[role]['wall']
            return [cut_wall(wall, round(high, 4)) if EDGE < high < wall['high'] - EDGE else wall]
        return courses_for(high, courses_wear[role].get('whole'), courses_wear[role].get('half'))
    courses_wear = {role: wear[role][1] for role in courses}
    heights_of = {}      # a straight stretch of an upright line -> the row heights of each side that stands on it (a cap's line bends)
    for role, sides_ in courses.items():
        for left, right in sides_:
            made = stacked(role, left, right)
            total = sum(c['high'] for c in made)
            for line in (tuple(left), tuple(right)):
                foot, top, done, ys = line[0][1], line[-1][1], 0.0, set()
                for c in made:
                    full = c['rows'][-1]['back']
                    ys |= {(round(foot + (top - foot) * (done + r['up'] * c['high']) / total, 4),
                            round(r['back'] / full - r['up'], 3) + 0.0 if abs(full) > 0.05 else 0.0) for r in c['rows']}
                    done += c['high']
                for a, b in zip(line, line[1:]):
                    heights_of.setdefault((a, b), []).append({(y, lean) for y, lean in ys if a[1] - 1e-3 <= y <= b[1] + 1e-3})
    # two sides of different courses on one line bent it each its own way and the sky showed between them: such a line stays straight, and
    # both take every row point of either on it
    # (the same heights with other leans do too: cliff01 beside cliff04, FOUR ISLAND (38, 27))
    uneven = {stretch: {y for ys in all_ for y, _ in ys} for stretch, all_ in heights_of.items() if any(ys != all_[0] for ys in all_)}

    def with_rows(line):
        out = [line[0]]
        for a, b in zip(line, line[1:]):
            for y in sorted(y for y in uneven.get((a, b), ()) if a[1] + 1e-3 < y < b[1] - 1e-3):
                t = (y - a[1]) / (b[1] - a[1])
                out.append((a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t))
            out.append(b)
        return out
    whole = {line for line in shared_whole([side for sides_ in courses.values() for side in sides_]) if not any(s_ in uneven for s_ in zip(line, line[1:]))}
    if courses.get('course_cave'):
        if not all(hasattr(side, 'us') for side in courses['course_cave']):      # sides that did not come through faces()
            courses = dict(courses, course_cave=one_way(courses)['course_cave'])
        stretch(courses['course_cave'], next(iter(courses_wear['course_cave'].values()))['rate'])
    # a whole number that keeps a cave's rim coordinate above zero (its u goes by cave_along)
    past = 1 + math.ceil(max([-cave_along(side, line, p) for side in courses.get('course_cave', ()) for line in side for p in line], default=0))
    for role, sides_ in sorted(courses.items()):
        profiles = wear[role][1]
        faces_, lips, normals = [], [], {}
        for side in sides_:
            left, right = side
            made = stacked(role, left, right)
            held = tuple(left) not in whole, tuple(right) not in whole
            left, right = with_rows(left), with_rows(right)
            along = 0 if abs(right[0][0] - left[0][0]) >= abs(right[0][2] - left[0][2]) else 2
            if side[0][0] == side[1][0]:      # both feet one point: the axis the two lines stand further apart on, where they stand widest
                apart = [[abs(m - n) for m, n in zip(line_at(left, y), line_at(right, y))]
                         for y in {p[1] for p in left + right} if y <= min(left[-1][1], right[-1][1]) + EDGE]
                wide = max(apart, key=lambda d: d[0] * d[0] + d[1] * d[1])      # (a strip that leans back more than it is wide ran up its face)
                along = 0 if wide[0] >= wide[1] - EDGE else 2
            for band in banded(left, right, made, held):
                q = band['points']
                u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
                n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                if not any(n):
                    u, v = [q[2][i] - q[0][i] for i in range(3)], [q[3][i] - q[0][i] for i in range(3)]
                    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                    if not any(n):
                        continue
                length = math.sqrt(sum(c * c for c in n))
                for p in set(q):
                    have = normals.setdefault(p, [0.0, 0.0, 0.0])
                    for i in range(3):
                        have[i] += n[i] / length
                rows = band['rows']
                worn = all(r['fringe'] for r in rows) and not isinstance(side, DirtTop)      # no grass blades over a brown top
                feet = [cave_along(side, side[i], p) for i, p in zip((0, 1, 1, 0), q)] if role == 'course_cave' else None
                faces_.append((q, rows, worn, along, made[band['course']], feet))
                # the camera looks north: a face that looks north is never seen, and its lip with it. The lip's own band is laid again,
                # turned out on its crest, where Let's Go's strip shows on a north edge: only where the mass ends there (OwnRock)
                top = max(p[1] for p in q)
                # (a lip lies on a level crest alone: where one line ends lower, its point was thrown out by the difference)
                crest = (q[2][0] - q[3][0], q[2][2] - q[3][2])      # the crest's line: the lip turns out at right angles to it
                long_ = math.hypot(*crest)
                if (not isinstance(side, (OwnRock, OverWater)) and role != 'course_cave' and band['course'] == len(made) - 1 and n[2] < 0 and -n[2] >= abs(n[0])
                        and abs(q[2][1] - q[3][1]) < EDGE and long_ > EDGE and (1 - rows[0]['up']) * made[-1]['high'] <= LIP_BAND):
                    out_ = (-crest[1] / long_, crest[0] / long_)
                    if out_[0] * n[0] + out_[1] * n[2] < 0:
                        out_ = (-out_[0], -out_[1])
                    flat = math.hypot(n[0], n[2])
                    turned = [(round(p[0] + out_[0] * (top - p[1]), 4), round(top - (top - p[1]) * LIP_FALL, 4),
                               round(p[2] + out_[1] * (top - p[1]), 4)) for p in q]
                    for p in set(turned):
                        normals.setdefault(p, [n[0] / flat, 4.0, n[2] / flat])      # up and out, held to a side's limit below
                    # (its own two rows are the face's shaded brow: turned to the sky with no fringe over them they read as a dark ruled
                    # line, BUG-5e1a7c25; it wears the face's lit rock)
                    lit = max((r for c in made for r in c['rows']), key=lambda r: sum(r['colour']))
                    span = rows[1]['up_value'] - rows[0]['up_value']
                    worn_lit = [dict(rows[i], colour=lit['colour'], up_value=lit['up_value'] + span * i) for i in (0, 1)]
                    lips.append((turned, worn_lit, worn, along, made[band['course']], None))
        for q, rows, worn, along, profile, feet in faces_ + lips:
            for i, (p, row) in enumerate(zip(q, (rows[0], rows[0], rows[1], rows[1]))):
                n = normals[p]
                length = math.sqrt(sum(c * c for c in n)) or 1.0
                n = [c / length for c in n]
                if n[1] > COURSE_UP:      # where two top bands meet in an inside corner their sum points up past the piece writer's limit
                    level = math.sqrt(1 - COURSE_UP * COURSE_UP) / (math.hypot(n[0], n[2]) or 1.0)
                    n = [n[0] * level, COURSE_UP, n[2] * level]
                s = feet[i] if feet else p[along]
                if worn and feet:      # the piece writer lays a rim only where this u is over -0.04: past every x - z of the mesh
                    fringe = ((s + past) * abs(row['fringe'][0]), row['fringe'][1])
                else:
                    fringe = (s * row['fringe'][0], row['fringe'][1]) if worn else (-0.05, 0.9)
                data += struct.pack('<12f4B', p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *n,
                                    p[0] / 3, -p[2] / 3, s * profile['rate'], row['up_value'], *fringe, *row['colour'])
            polys.setdefault(rows[1].get('material', profile['material']), []).extend([count, count + 1, count + 2, count, count + 2, count + 3])
            count += 4
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in (3, 4, 5)] + [dict(type=7, fmt=3, count=4)]
    return dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())], attrs=attrs, data=bytes(data))


LIP_BAND = 0.17      # cells under a crest that are its lip (made_edges.LIP and a hair)
LIP_FALL = 0.25      # how far the laid-out lip falls, a cell of its width
CUT_FOOT = 0.1      # a cut bank's side goes this far under the water


def cut_faces(cut, kept, level):
    """The sides of a bank the maker cut over water (make_zone.zone_glb `banks`): one upright quad under every edge a triangle left out shares
    with a triangle kept, from the edge down to just under the water, looking over the water. Without them the cut was a bare hole in the ledge
    (Route 12, BUG-1f017983). `cut`, `kept`: triangles as three (x, y, z) in cells; `level`: the water's height."""
    point = lambda p: tuple(round(float(c), 2) for c in p)
    edges = lambda t: ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))
    stays = {frozenset((point(a), point(b))) for t in kept for a, b in edges(t)}
    quads, done = [], set()
    low = round(level - CUT_FOOT, 4)
    for t in cut:
        mid = [sum(p[i] for p in t) / 3 for i in (0, 2)]
        for a, b in edges(t):
            key = frozenset((point(a), point(b)))
            if key in done or key not in stays or max(a[1], b[1]) <= level + EDGE:
                continue
            ux, uz = b[0] - a[0], b[2] - a[2]
            if abs(ux) + abs(uz) < 0.01:      # an upright edge stands no side
                continue
            done.add(key)
            if -uz * (mid[0] - (a[0] + b[0]) / 2) + ux * (mid[1] - (a[2] + b[2]) / 2) < 0:
                a, b, ux, uz = b, a, -ux, -uz
            quads.append(((a[0], low, a[2]), (b[0], low, b[2]), tuple(b), tuple(a)))
    return quads


def model_of(shapes, wear, donor, rim=(), band=made_land.PATH_BAND, own=None):
    """A model (as gfbmdl.load gives one) of `shapes` (faces(), or some of its roles) wearing `wear` {role: (the number of a material of the
    donor model, {attribute: its two picture rows} for a flat face, or None, and the picture's repeat over a cell)}. A role of courses
    (`course_<row>`, `bank_<row>`) holds sides as their two upright lines, and is worn by the profiles of its row ({'whole', 'half'} or
    {'wall'}) in place of the picture rows. `rim` (path_rim): the corners where a road of the floor's own soil stores Let's Go's rim row; a face
    of them wears a leaf band a hand wide inside them (rim_pieces). `band`: its rows and width (made_land.PATH_BAND, a cave's CAVE_BAND);
    `own`: {role: (rim, band)} for a role with an outline of its own (way_rim())."""
    courses = {role: shapes[role] for role in shapes if role.startswith(COURSED)}
    shapes = {role: quads for role, quads in shapes.items() if role not in courses}
    kinds = sorted({kind for role in shapes for kind in (wear[role][1] or {}) if kind != 7} | {3})
    buffers = {}      # whether its corners say a soil weight (a road of the floor's own soil layer) -> (data, {material: faces})
    for role, quads in sorted(shapes.items()):
        material, rows, repeat = wear[role]
        soiled = 7 in (rows or {})
        # a coursed cave's pit and pool sides wear the walls' stone at the walls' measure, from the crest down (BUG-5e1a7c44): the
        # course's rate along, its rows' climb over its height, the same way up
        stone = role in ('pit', 'shore') and 'course_cave' in wear and wear['course_cave'][1]['whole']
        if stone:
            crest = stone['rows'][-1]['up_value']
            climb = (crest - stone['rows'][0]['up_value']) / stone['high']
        data, polys = buffers.setdefault(soiled, (bytearray(), {}))
        faced = []      # (a face's corners, the blend picture's row at each where it has the leaf band)
        line, wide = (own or {}).get(role, (rim, band))
        past = [1.0 - wide[1]] * 4 if soiled and role in (own or {}) else None      # past its own outline's band: the band's inside row, whole (rule E)
        for q in quads:
            edged = [soiled and max(p[1] for p in q) - min(p[1] for p in q) < EDGE and (p[0], p[2]) in line for p in q]
            faced += rim_pieces(q, edged, [soiled and edged[n] and edged[(n + 1) % 4] and on for n, on in enumerate(rim_sides(q, line))], wide) if any(edged) else [(q, past if max(p[1] for p in q) - min(p[1] for p in q) < EDGE else None)]
        for q, rows_at in faced:
            u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
            normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            if not any(normal):      # the first three corners in one line: the quad's two diagonals say where it looks
                u, v = [q[2][i] - q[0][i] for i in range(3)], [q[3][i] - q[1][i] for i in range(3)]
                normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            length = math.sqrt(sum(n * n for n in normal)) or 1.0
            flat = max(p[1] for p in q) - min(p[1] for p in q) < EDGE
            along = 0 if abs(normal[2]) >= abs(normal[0]) else 2      # the picture runs along the side the face looks to
            high = max(p[1] for p in q)
            at = len(data) // (4 * (6 + 2 * len(kinds) + soiled))
            stored = [n / length for n in normal]
            if role in ('wall', 'pit') and not flat and stored[1] > COURSE_UP:      # flatter, the piece writer gives it the ground's picture
                level = math.sqrt(1 - COURSE_UP * COURSE_UP) / (math.hypot(stored[0], stored[2]) or 1.0)
                stored = [stored[0] * level, COURSE_UP, stored[2] * level]
            for n, p in enumerate(q):
                values = [p[0] * UNITS, p[1] * UNITS, p[2] * UNITS, *stored]
                for kind in kinds:
                    if not flat and kind == 5:      # no lip layer on a slope: the lip is a band at a crest (zone_glb lays it where u is over it)
                        values += [-0.05, 0.0]
                    elif not flat and stone:
                        values += [p[along] * stone['rate'], crest - (high - p[1]) * climb]
                    elif not flat:
                        values += [p[along] * repeat, (high - p[1]) * repeat]
                    elif rows_at and kind == 5:      # one run of the picture's column over the whole map, never a sweep inside a piece
                        values += [(p[0] + p[2]) * band[3], rows_at[n]]
                    elif rows:
                        row = rows.get(kind) or next(iter(rows.values()))
                        values += [r[0] * p[0] + r[1] * p[2] + r[2] for r in row]
                    else:
                        values += [p[0] * repeat, p[2] * repeat]
                data += struct.pack('<%df' % len(values), *values)
                if soiled:
                    data += struct.pack('<4B', 255, 255, 255, 255)
            polys.setdefault(material, []).extend([at, at + 1, at + 2, at, at + 2, at + 3])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in kinds]
    meshes = [dict(polys=[dict(material=m, faces=f) for m, f in sorted(polys.items())],
                   attrs=attrs + ([dict(type=7, fmt=3, count=4)] if soiled else []), data=bytes(data))
              for soiled, (data, polys) in sorted(buffers.items()) if polys]
    if courses:
        meshes.append(course_mesh(courses, wear))
    return dict(textures=donor['textures'], materials=donor['materials'], bones=[dict(name='ground', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))],
                groups=[dict(bone=0, mesh=n) for n in range(len(meshes))], meshes=meshes)
